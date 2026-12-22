use std::collections::{BTreeMap, BTreeSet};

use hone_protocol::{Hash, check_schema, parse_yaml};
use serde_json::Value;
use wasmparser::types::EntityType;
use wasmparser::{ValType, Validator, WasmFeatures};

use crate::schema::{Schema, children};
use crate::tree::{Tree, parse_listing};

/// The kind of a plugin, by the entry points its module exports (`spec/plugins.md`, rule 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Exports `rule`.
    Rule,
    /// Exports `check`.
    Check,
    /// Exports `resolve` and `public_api`.
    Language,
    /// Exports `generate`.
    Generator,
}

/// A plugin of a package, as its manifest and its module describe it.
#[derive(Debug)]
pub struct Plugin {
    kind: Option<Kind>,
    params: Schema,
    requests: Value,
    extensions: Vec<String>,
}

impl Plugin {
    /// The kind of its module; none for a package taken as data without its modules.
    #[must_use]
    pub fn kind(&self) -> Option<Kind> {
        self.kind
    }

    /// The capabilities it requests, as its manifest writes them.
    #[must_use]
    pub fn requests(&self) -> &Value {
        &self.requests
    }

    pub(crate) fn params(&self) -> &Schema {
        &self.params
    }

    pub(crate) fn extensions(&self) -> &[String] {
        &self.extensions
    }
}

/// Why a package cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreadable {
    /// The store below does not give the content of this hash (yet).
    Missing(Hash),
    /// The files are not a valid package (`package-invalid`).
    Invalid(String),
}

/// A valid package (`spec/plugins.md`, rules 6 to 10): its manifest, its configuration, and its
/// plugins.
#[derive(Debug)]
pub struct Package {
    hash: Hash,
    manifest: Value,
    configuration: Option<Value>,
    plugins: BTreeMap<String, Plugin>,
}

impl Package {
    /// Reads the package whose tree hash is `hash`: its listing is the content of that hash, each
    /// file the content of its own hash, both as `fetch` gives them.
    ///
    /// # Errors
    ///
    /// Returns the first hash `fetch` does not give, or why the files are not a valid package.
    pub fn read(hash: &Hash, fetch: impl Fn(&Hash) -> Option<Vec<u8>>) -> Result<Self, Unreadable> {
        let content = |hash: &Hash| {
            let content = fetch(hash).ok_or(Unreadable::Missing(*hash))?;
            if Hash::of(&content) == *hash {
                Ok(content)
            } else {
                Err(Unreadable::Invalid(format!(
                    "the content of {hash} has another hash"
                )))
            }
        };
        let listing = parse_listing(&content(hash)?).map_err(Unreadable::Invalid)?;
        let mut files = BTreeMap::new();
        for (path, file) in listing {
            files.insert(path, content(&file)?);
        }
        Self::from_tree(&Tree::new(files)).map_err(Unreadable::Invalid)
    }

    /// Reads a package from its files.
    ///
    /// # Errors
    ///
    /// Returns why the files are not a valid package.
    pub fn from_tree(tree: &Tree) -> Result<Self, String> {
        let files = tree.files();
        for path in files.keys() {
            check_schema(
                "common.schema.json#/$defs/RepositoryPath",
                &Value::String(path.clone()),
            )
            .map_err(|_| format!("`{path}` is no repository path"))?;
        }
        let yaml = |name: &str| {
            files
                .get(name)
                .map(|bytes| parse_yaml(bytes).map_err(|error| format!("{name}: {error}")))
                .transpose()
        };
        let manifest = yaml("manifest.yaml")?.ok_or("the package has no manifest.yaml")?;
        let configuration = yaml("config.yaml")?;
        let names = plugin_names(&manifest);
        for path in files.keys() {
            if let Some(module) = path.strip_prefix("plugins/")
                && !module
                    .strip_suffix(".wasm")
                    .is_some_and(|name| names.contains(name))
            {
                return Err(format!("`{path}` is no module of a plugin of the manifest"));
            }
        }
        let mut kinds = BTreeMap::new();
        for name in &names {
            let path = format!("plugins/{name}.wasm");
            let module = files
                .get(&path)
                .ok_or_else(|| format!("the module {path} is missing"))?;
            kinds.insert(
                name.clone(),
                kind(module).map_err(|reason| format!("{path}: {reason}"))?,
            );
        }
        Self::build(tree.hash(), manifest, configuration, |name| {
            kinds.get(name).copied()
        })
    }

    /// A package given as data, without its files and without checking its hash, every plugin
    /// taken as of the kind its place needs (`spec/conformance.md`, "Resolving").
    ///
    /// # Errors
    ///
    /// Returns why the manifest or the configuration break the rules of a package.
    pub fn from_data(
        hash: Hash,
        manifest: Value,
        configuration: Option<Value>,
    ) -> Result<Self, String> {
        Self::build(hash, manifest, configuration, |_| None)
    }

    fn build(
        hash: Hash,
        manifest: Value,
        configuration: Option<Value>,
        kind: impl Fn(&str) -> Option<Kind>,
    ) -> Result<Self, String> {
        check_schema("plugin.schema.json#/$defs/Manifest", &manifest)
            .map_err(|violations| format!("manifest.yaml: {}", violations.join("; ")))?;
        if let Some(configuration) = &configuration {
            check_schema("config/layer.schema.json#/$defs/Addition", configuration)
                .map_err(|violations| format!("config.yaml: {}", violations.join("; ")))?;
            for (place, schema) in schemas(configuration) {
                Schema::compile(schema)
                    .map_err(|reason| format!("config.yaml{place}: {reason}"))?;
            }
        }
        let mut plugins = BTreeMap::new();
        if let Some(Value::Object(entries)) = manifest.get("plugins") {
            for (name, entry) in entries {
                let plugin = plugin(entry, kind(name))
                    .map_err(|reason| format!("the plugin {name}: {reason}"))?;
                plugins.insert(name.clone(), plugin);
            }
        }
        Ok(Self {
            hash,
            manifest,
            configuration,
            plugins,
        })
    }

    /// The tree hash of its files.
    #[must_use]
    pub fn hash(&self) -> Hash {
        self.hash
    }

    /// Its name, such as `hone/core`.
    #[must_use]
    pub fn name(&self) -> &str {
        self.manifest["name"]
            .as_str()
            .expect("checked by the schema")
    }

    /// Its version, such as `1.0.0`.
    #[must_use]
    pub fn version(&self) -> &str {
        self.manifest["version"]
            .as_str()
            .expect("checked by the schema")
    }

    /// The protocol version it is written for.
    #[must_use]
    pub fn protocol(&self) -> u64 {
        self.manifest["protocol"]
            .as_u64()
            .expect("checked by the schema")
    }

    /// Its manifest.
    #[must_use]
    pub fn manifest(&self) -> &Value {
        &self.manifest
    }

    /// Its plugins by name.
    #[must_use]
    pub fn plugins(&self) -> &BTreeMap<String, Plugin> {
        &self.plugins
    }

    pub(crate) fn configuration(&self) -> Option<&Value> {
        self.configuration.as_ref()
    }

    /// The packages it depends on, each with the least compatible version.
    pub(crate) fn dependencies(&self) -> impl Iterator<Item = (&str, &str)> {
        self.manifest
            .get("dependencies")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(name, version)| {
                (
                    name.as_str(),
                    version.as_str().expect("checked by the schema"),
                )
            })
    }
}

fn plugin_names(manifest: &Value) -> BTreeSet<String> {
    manifest
        .get("plugins")
        .and_then(Value::as_object)
        .map(|plugins| plugins.keys().cloned().collect())
        .unwrap_or_default()
}

/// The JSON Schemas a configuration carries: the `schema` of each document kind, by its pointer.
pub(crate) fn schemas(configuration: &Value) -> Vec<(String, &Value)> {
    configuration
        .get("kinds")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(name, kind)| {
            let place = format!("/kinds/{}/schema", crate::schema::escape(name));
            kind.get("schema").map(|schema| (place, schema))
        })
        .collect()
}

fn plugin(entry: &Value, kind: Option<Kind>) -> Result<Plugin, String> {
    let requests = entry
        .get("capabilities")
        .cloned()
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
    let requested: BTreeSet<&str> = requests
        .as_object()
        .expect("checked by the schema")
        .keys()
        .map(String::as_str)
        .filter(|name| !name.starts_with("x-"))
        .collect();
    let extensions: Vec<String> = entry
        .get("extensions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|extension| {
            extension
                .as_str()
                .expect("checked by the schema")
                .to_owned()
        })
        .collect();
    if let Some(kind) = kind {
        let allowed = match kind {
            Kind::Rule => requested == BTreeSet::from(["fuel", "memory"]),
            Kind::Check => !requested.contains("fuel"),
            Kind::Language | Kind::Generator => {
                !requested.contains("fuel") && !requested.contains("commands")
            }
        };
        if !allowed {
            return Err(format!("a {kind:?} may not request {requested:?}").to_lowercase());
        }
        if (kind == Kind::Language) == extensions.is_empty() {
            return Err("only a language plugin, and every one, names extensions".to_owned());
        }
    }
    // A plugin without a parameter schema takes no parameters.
    let params = entry
        .get("params")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({ "type": "object", "maxProperties": 0 }));
    if params.get("type") != Some(&Value::String("object".to_owned())) {
        return Err("its parameter schema does not limit its instances to objects".to_owned());
    }
    check_directions(&params)?;
    let params =
        Schema::compile(&params).map_err(|reason| format!("its parameter schema: {reason}"))?;
    Ok(Plugin {
        kind,
        params,
        requests,
        extensions,
    })
}

/// Every `tighten` of a parameter schema names a direction of `spec/configuration.md`, rule 7.
fn check_directions(schema: &Value) -> Result<(), String> {
    if let Some(direction) = schema.get("tighten")
        && crate::shape::Direction::read(direction).is_none()
    {
        return Err(format!("`tighten: {direction}` names no direction"));
    }
    children(schema)
        .into_iter()
        .try_for_each(|(_, child, _)| check_directions(child))
}

fn kind(module: &[u8]) -> Result<Kind, String> {
    let mut validator = Validator::new_with_features(WasmFeatures::WASM2);
    let types = validator
        .validate_all(module)
        .map_err(|error| error.to_string())?;
    let types = types.as_ref();
    let exports = types
        .core_exports()
        .ok_or("it is a component, not a module")?;
    let entries: BTreeSet<&str> = exports
        .filter(|(_, entity)| {
            matches!(entity, EntityType::Func(id) if {
                let function = types[*id].unwrap_func();
                function.params().is_empty() && function.results() == [ValType::I32]
            })
        })
        .map(|(name, _)| name)
        .filter(|name| !name.starts_with("x-"))
        .collect();
    match entries.into_iter().collect::<Vec<_>>().as_slice() {
        ["rule"] => Ok(Kind::Rule),
        ["check"] => Ok(Kind::Check),
        ["public_api", "resolve"] => Ok(Kind::Language),
        ["generate"] => Ok(Kind::Generator),
        other => Err(format!(
            "its entry points {other:?} are not those of exactly one kind"
        )),
    }
}
