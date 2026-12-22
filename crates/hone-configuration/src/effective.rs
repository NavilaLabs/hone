use std::collections::BTreeMap;

use hone_protocol::Hash;
use serde_json::Value;

use crate::failure::{Code, Failure};
use crate::node::{Content, Node};
use crate::package::{Kind, Package};
use crate::resolve::Layer;
use crate::schema::{escape, tokens};
use crate::shape::{Direction, Shape};

/// The keys of the settings and of the adoptions, which are not process configuration
/// (`spec/configuration.md`, rule 3).
const NOT_PROCESS: [&str; 6] = [
    "packages",
    "weight",
    "reads",
    "signatures",
    "capabilities",
    "sessions",
];

/// The adoptions of a layer, by the package's name in the order of their UTF-8 bytes.
pub(crate) fn adoptions(configuration: &Value) -> Vec<(&str, &Value)> {
    configuration
        .get("packages")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(name, adoption)| (name.as_str(), adoption))
        .collect()
}

pub(crate) fn adopted_hash(adoption: &Value) -> Option<Hash> {
    adoption.get("hash")?.as_str()?.parse().ok()
}

/// The adopted package of a name, by its adoption, checked against its manifest.
pub(crate) fn adopted<'a>(
    name: &str,
    adoption: &Value,
    packages: &'a BTreeMap<Hash, Package>,
) -> Result<&'a Package, Failure> {
    let invalid = |message: String| Failure::new(Code::PackageInvalid, message);
    let package = adopted_hash(adoption)
        .and_then(|hash| packages.get(&hash))
        .ok_or_else(|| invalid(format!("{name}: the files are no valid package")))?;
    if package.name() != name || Some(package.version()) != adoption["version"].as_str() {
        return Err(invalid(format!(
            "{name}: the manifest names {} {}",
            package.name(),
            package.version()
        )));
    }
    Ok(package)
}

/// A package's configuration with the values at the pointers of `omit` removed.
pub(crate) fn omitted(name: &str, adoption: &Value, package: &Package) -> Result<Value, Failure> {
    let mut configuration = package
        .configuration()
        .cloned()
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
    for pointer in adoption
        .get("omit")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if !remove(&mut configuration, pointer) {
            return Err(Failure::new(
                Code::OmitWithoutTarget,
                format!("{name}: `{pointer}` names no value"),
            ));
        }
    }
    Ok(configuration)
}

fn remove(value: &mut Value, pointer: &str) -> bool {
    let mut parts = tokens(pointer);
    let Some(last) = parts.pop() else {
        return false;
    };
    let parent = parts.iter().try_fold(value, |value, token| match value {
        Value::Object(members) => members.get_mut(token),
        Value::Array(items) => token
            .parse::<usize>()
            .ok()
            .and_then(|index| items.get_mut(index)),
        _ => None,
    });
    match parent {
        Some(Value::Object(members)) => members.remove(&last).is_some(),
        Some(Value::Array(items)) => match last.parse::<usize>() {
            Ok(index) if index < items.len() && last == index.to_string() => {
                items.remove(index);
                true
            }
            _ => false,
        },
        _ => false,
    }
}

/// The effective configuration of `layers[index]` (`spec/configuration.md`, rule 13), its plugins
/// in their resolved form where `plugins` is set.
pub(crate) fn effective(
    layers: &[Layer<'_>],
    index: usize,
    packages: &BTreeMap<Hash, Package>,
    plugins: bool,
) -> Result<Node, Failure> {
    let configuration = layers[index].configuration;
    let mut result = Node::new(&Value::Object(serde_json::Map::new()), None);
    for (name, adoption) in adoptions(configuration) {
        let package = adopted(name, adoption, packages)?;
        let own = omitted(name, adoption, package)?;
        join(
            &mut result,
            Node::new(&own, Some(name)),
            &Shape::layer(),
            "",
        )?;
    }
    let own: serde_json::Map<String, Value> = configuration
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| !NOT_PROCESS.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    overlay(&mut result, Node::new(&Value::Object(own), None));
    if plugins {
        let mut places = Vec::new();
        find_plugins(&result, &Shape::layer(), String::new(), &mut places);
        places.sort_by(|one, other| one.as_bytes().cmp(other.as_bytes()));
        for place in places {
            resolve_plugin(&mut result, &place, layers, index, packages)?;
        }
    }
    Ok(result)
}

/// Joins the configuration of a later package into those of the packages before it
/// (`spec/configuration.md`, rule 13.2).
fn join(joined: &mut Node, next: Node, shape: &Shape<'_>, at: &str) -> Result<(), Failure> {
    let conflict = || Failure::new(Code::PackageConflict, format!("{at}: two packages set it"));
    let direction = shape.direction();
    match (&mut joined.content, next.content) {
        (Content::Object(members), Content::Object(more))
            if direction.is_none() || direction == Some(Direction::Add) =>
        {
            for (key, member) in more {
                let here = format!("{at}/{}", escape(&key));
                match members.get_mut(&key) {
                    None => {
                        members.insert(key, member);
                    }
                    Some(_) if direction == Some(Direction::Add) => {
                        return Err(Failure::new(
                            Code::PackageConflict,
                            format!("{here}: two packages set it"),
                        ));
                    }
                    Some(existing) => join(existing, member, &shape.child(&key), &here)?,
                }
            }
            Ok(())
        }
        (Content::Array(items), Content::Array(more)) if direction == Some(Direction::Add) => {
            for item in more {
                let value = item.value();
                if !items.iter().any(|existing| existing.value() == value) {
                    items.push(item);
                }
            }
            Ok(())
        }
        _ => Err(conflict()),
    }
}

/// Merges the layer's own process configuration over its packages: objects key by key, every
/// other value replaced (`spec/configuration.md`, rule 13.3).
fn overlay(base: &mut Node, own: Node) {
    match (base.members_mut(), own.content) {
        (Some(members), Content::Object(more)) => {
            for (key, member) in more {
                match members.get_mut(&key) {
                    Some(existing)
                        if existing.members().is_some() && member.members().is_some() =>
                    {
                        overlay(existing, member);
                    }
                    _ => {
                        members.insert(key, member);
                    }
                }
            }
        }
        (_, content) => {
            *base = Node {
                content,
                source: own.source,
            };
        }
    }
}

fn find_plugins(node: &Node, shape: &Shape<'_>, at: String, places: &mut Vec<String>) {
    if shape.is_plugin_use() {
        places.push(at);
        return;
    }
    match &node.content {
        Content::Object(members) => {
            for (key, member) in members {
                find_plugins(
                    member,
                    &shape.child(key),
                    format!("{at}/{}", escape(key)),
                    places,
                );
            }
        }
        Content::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                find_plugins(item, &shape.item(index), format!("{at}/{index}"), places);
            }
        }
        Content::Leaf(_) => {}
    }
}

/// The kinds a plugin may have at a place (`spec/plugins.md`, rule 12).
fn kinds(place: &str) -> &'static [Kind] {
    match tokens(place).first().map(String::as_str) {
        Some("slots") => &[Kind::Rule],
        Some("languages") => &[Kind::Language],
        _ => &[Kind::Rule, Kind::Check],
    }
}

/// The package a layer means by a name: its own adoption, or that of the nearest layer above
/// (`spec/plugins.md`, rule 11).
fn meant(layers: &[Layer<'_>], index: usize, name: &str) -> Option<Hash> {
    layers[..=index].iter().rev().find_map(|layer| {
        layer
            .configuration
            .get("packages")?
            .get(name)
            .and_then(adopted_hash)
    })
}

fn resolve_plugin(
    root: &mut Node,
    place: &str,
    layers: &[Layer<'_>],
    index: usize,
    packages: &BTreeMap<Hash, Package>,
) -> Result<(), Failure> {
    let node = tokens(place)
        .iter()
        .try_fold(&mut *root, |node, token| node.members_mut()?.get_mut(token))
        .expect("the place was found in the tree");
    let source = node.source.clone();
    let members = node.members_mut().expect("checked by the schema");
    let name = members
        .get("plugin")
        .map(Node::value)
        .and_then(|name| name.as_str().map(str::to_owned))
        .expect("checked by the schema");
    let unknown = || Failure::new(Code::PluginUnknown, format!("{place}: `{name}`"));
    let (package_name, plugin_name) = name.rsplit_once('/').ok_or_else(unknown)?;
    let hash = meant(layers, index, package_name).ok_or_else(unknown)?;
    let package = packages.get(&hash).ok_or_else(unknown)?;
    let plugin = package.plugins().get(plugin_name).ok_or_else(unknown)?;
    if let Some(kind) = plugin.kind()
        && !kinds(place).contains(&kind)
    {
        return Err(Failure::new(
            Code::PluginKind,
            format!("{place}: `{name}` is a {kind:?}").to_lowercase(),
        ));
    }
    let mut params = members
        .get("params")
        .map_or_else(|| Value::Object(serde_json::Map::new()), Node::value);
    Shape::params(plugin.params()).write_defaults(&mut params);
    if let Some(mismatch) = plugin.params().mismatch(&params) {
        return Err(Failure::new(
            Code::ParamsInvalid,
            format!("{place}/params: {mismatch}"),
        ));
    }
    members.insert(
        "package".to_owned(),
        Node::new(&Value::String(hash.to_string()), source.as_deref()),
    );
    members
        .entry("params".to_owned())
        .or_insert_with(|| Node::new(&Value::Object(serde_json::Map::new()), source.as_deref()));
    Ok(())
}
