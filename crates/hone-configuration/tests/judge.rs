use std::collections::BTreeMap;

use hone_configuration::{Code, Context, Layer, Layers, Package, Standing, Tree, judge, resolve};
use hone_protocol::{Hash, Id};
use serde_json::{Value, json};

const TOP: &str = "019b2c50-1c22-7e44-a1b2-3c4d5e6f7a8b";
const PROJECT: &str = "019b2c51-3d10-7a2c-8b4e-6f1a2c3d4e5f";
const OTHER: &str = "019b2c52-0000-7000-8000-000000000001";
const PERSON: &str = "019b2c4e-7a10-7d3e-9f21-5c8a0b6e4d12";

fn id(text: &str) -> Id {
    text.parse().expect("an ID")
}

fn manifest(name: &str, extra: Value) -> Value {
    let mut manifest = json!({
        "name": name, "version": "1.0.0", "protocol": 1, "description": "Test.",
        "authors": ["Acme"], "license": "MIT"
    });
    for (key, value) in extra.as_object().expect("an object") {
        manifest[key] = value.clone();
    }
    manifest
}

fn rule_plugin() -> Value {
    json!({
        "description": "A rule.",
        "params": { "type": "object", "properties": { "min": { "type": "integer", "default": 1, "tighten": "higher" } } },
        "capabilities": {
            "fuel": { "value": 1000, "reason": "Reads." },
            "memory": { "value": 65536, "reason": "Holds." }
        }
    })
}

fn language_plugin(extension: &str) -> Value {
    json!({
        "description": "A language.",
        "extensions": [extension],
        "capabilities": { "memory": { "value": 65536, "reason": "Holds." } }
    })
}

/// Packages given as data, each under a hash of its own.
fn packages(list: Vec<(Value, Option<Value>)>) -> BTreeMap<Hash, Package> {
    list.into_iter()
        .map(|(manifest, configuration)| {
            let hash = Hash::of(manifest.to_string().as_bytes());
            let package = Package::from_data(hash, manifest, configuration).expect("valid");
            (hash, package)
        })
        .collect()
}

fn adoption(packages: &BTreeMap<Hash, Package>, name: &str) -> Value {
    let package = packages
        .values()
        .find(|package| package.name() == name)
        .expect("the package");
    json!({ "version": package.version(), "hash": package.hash().to_string() })
}

struct Case {
    path: Vec<(&'static str, Value)>,
    personal: Option<Value>,
    standing: Standing,
    approved: bool,
}

impl Case {
    fn new(path: Vec<(&'static str, Value)>) -> Self {
        Self {
            path,
            personal: None,
            standing: Standing::Project,
            approved: true,
        }
    }

    fn judge(&self, packages: &BTreeMap<Hash, Package>) -> Result<(), (Code, String)> {
        let layers = Layers {
            path: self
                .path
                .iter()
                .map(|(layer, configuration)| Layer {
                    id: id(layer),
                    configuration,
                })
                .collect(),
            personal: self.personal.as_ref().map(|configuration| Layer {
                id: id(PERSON),
                configuration,
            }),
            packages,
        };
        let approved = |_: &Hash| self.approved;
        let claimed = |project: &Id| *project == id(OTHER);
        let context = Context {
            standing: self.standing,
            protocol: 1,
            approved: &approved,
            claimed: &claimed,
        };
        judge(&layers, &context).map_err(|failure| (failure.code, failure.message))
    }
}

fn code(result: Result<(), (Code, String)>) -> Option<Code> {
    result.err().map(|(code, _)| code)
}

fn step(skip: bool) -> Value {
    json!({ "title": "Review", "works": ["reviewer"], "skip": { "allowed": skip } })
}

#[test]
fn settings_stand_only_where_they_may() {
    let none = BTreeMap::new();
    let case = Case::new(vec![
        (TOP, json!({})),
        (PROJECT, json!({ "signatures": { "ssh": ["ssh-ed25519"] } })),
    ]);
    assert_eq!(code(case.judge(&none)), Some(Code::SettingMisplaced));
    let mut top = Case::new(vec![(TOP, json!({ "reads": [OTHER] }))]);
    top.standing = Standing::Top;
    assert_eq!(code(top.judge(&none)), Some(Code::SettingMisplaced));
    let mut personal = Case::new(vec![]);
    personal.standing = Standing::Personal;
    personal.personal = Some(json!({ "weight": ["comment.written"] }));
    assert_eq!(code(personal.judge(&none)), Some(Code::SettingMisplaced));

    for (reads, expected) in [
        (OTHER, None),
        (PROJECT, Some(Code::ReadsInvalid)),
        (TOP, Some(Code::ReadsInvalid)),
    ] {
        let case = Case::new(vec![
            (TOP, json!({})),
            (PROJECT, json!({ "reads": [reads] })),
        ]);
        assert_eq!(code(case.judge(&none)), expected, "{reads}");
    }
}

#[test]
fn schemas_of_a_configuration_follow_the_profile() {
    let none = BTreeMap::new();
    let kind = |schema: Value| json!({ "kinds": { "adr": { "label": "ADR", "title": "Decision", "lifecycle": "living", "schema": schema } } });
    let case = Case::new(vec![
        (TOP, json!({})),
        (PROJECT, kind(json!({ "$ref": "#" }))),
    ]);
    assert_eq!(code(case.judge(&none)), Some(Code::SchemaInvalid));
    let case = Case::new(vec![
        (TOP, json!({})),
        (PROJECT, kind(json!({ "type": "object" }))),
    ]);
    assert_eq!(code(case.judge(&none)), None);
}

#[test]
fn adopted_packages_are_valid_approved_within_limits_and_complete() {
    let packages = packages(vec![
        (
            manifest(
                "acme/process",
                json!({ "plugins": { "gate": rule_plugin() } }),
            ),
            None,
        ),
        (manifest("acme/later", json!({ "protocol": 2 })), None),
        (
            manifest(
                "acme/needs",
                json!({ "dependencies": { "acme/base": "1.2.0" } }),
            ),
            None,
        ),
        (manifest("acme/base", json!({ "version": "1.3.0" })), None),
    ]);
    let adopt = |names: &[&str]| {
        let entries: serde_json::Map<String, Value> = names
            .iter()
            .map(|name| ((*name).to_owned(), adoption(&packages, name)))
            .collect();
        json!({ "packages": entries })
    };

    let case = Case::new(vec![(TOP, json!({})), (PROJECT, adopt(&["acme/process"]))]);
    assert_eq!(code(case.judge(&packages)), None);

    let unknown = json!({ "packages": { "acme/ghost": { "version": "1.0.0", "hash": Hash::of(b"none").to_string() } } });
    let case = Case::new(vec![(TOP, json!({})), (PROJECT, unknown)]);
    assert_eq!(code(case.judge(&packages)), Some(Code::PackageInvalid));

    let mut wrong_version = adopt(&["acme/process"]);
    wrong_version["packages"]["acme/process"]["version"] = json!("1.0.1");
    let case = Case::new(vec![(TOP, json!({})), (PROJECT, wrong_version)]);
    assert_eq!(code(case.judge(&packages)), Some(Code::PackageInvalid));

    let case = Case::new(vec![(TOP, json!({})), (PROJECT, adopt(&["acme/later"]))]);
    assert_eq!(code(case.judge(&packages)), Some(Code::PackageInvalid));

    let mut unapproved = Case::new(vec![(TOP, json!({})), (PROJECT, adopt(&["acme/process"]))]);
    unapproved.approved = false;
    assert_eq!(
        code(unapproved.judge(&packages)),
        Some(Code::PackageUnapproved)
    );

    let limited = json!({ "capabilities": { "fuel": 10 } });
    let case = Case::new(vec![(TOP, limited), (PROJECT, adopt(&["acme/process"]))]);
    assert_eq!(code(case.judge(&packages)), Some(Code::CapabilityForbidden));

    let case = Case::new(vec![(TOP, json!({})), (PROJECT, adopt(&["acme/needs"]))]);
    assert_eq!(code(case.judge(&packages)), Some(Code::DependencyMissing));
    let case = Case::new(vec![
        (TOP, adopt(&["acme/base"])),
        (PROJECT, adopt(&["acme/needs"])),
    ]);
    assert_eq!(code(case.judge(&packages)), None);
}

#[test]
fn a_plugin_of_the_wrong_kind_is_rejected() {
    let rule = wat::parse_str(r#"(module (func (export "rule") (result i32) i32.const 0))"#)
        .expect("a module");
    let manifest = "name: acme/process\nversion: 1.0.0\nprotocol: 1\ndescription: Test.\nauthors:\n  - Acme\nlicense: MIT\nplugins:\n  gate:\n    description: A rule.\n    params:\n      type: object\n    capabilities:\n      fuel:\n        value: 1000\n        reason: Reads.\n      memory:\n        value: 65536\n        reason: Holds.\n";
    let tree = Tree::new(BTreeMap::from([
        ("manifest.yaml".to_owned(), manifest.as_bytes().to_vec()),
        ("plugins/gate.wasm".to_owned(), rule),
    ]));
    let package = Package::from_tree(&tree).expect("valid");
    let hash = package.hash();
    let packages = BTreeMap::from([(hash, package)]);
    let adopt = json!({ "acme/process": { "version": "1.0.0", "hash": hash.to_string() } });
    let slot = Case::new(vec![(
        TOP,
        json!({ "packages": adopt, "slots": { "done": { "plugin": "acme/process/gate" } } }),
    )]);
    assert_eq!(code(slot.judge(&packages)), None);
    let language = Case::new(vec![(
        TOP,
        json!({ "packages": adopt, "languages": { "rust": { "plugin": "acme/process/gate" } } }),
    )]);
    assert_eq!(code(language.judge(&packages)), Some(Code::PluginKind));
}

#[test]
fn a_lower_layer_only_adds_and_tightens() {
    let none = BTreeMap::new();
    let top = json!({ "steps": { "review": step(false) } });
    let case = Case::new(vec![
        (TOP, top.clone()),
        (PROJECT, json!({ "steps": { "review": step(true) } })),
    ]);
    let (code, message) = case.judge(&none).expect_err("loosens");
    assert_eq!(code, Code::Loosens);
    assert!(
        message.starts_with("/steps/review/skip/allowed"),
        "{message}"
    );

    let top = json!({ "steps": { "review": step(true) } });
    let case = Case::new(vec![
        (TOP, top),
        (PROJECT, json!({ "steps": { "review": step(false) } })),
    ]);
    assert_eq!(case.judge(&none).err(), None);

    // A layer above that later sets a value differently is never blamed on the layer judged.
    let case = Case::new(vec![
        (TOP, json!({ "steps": { "review": step(false) } })),
        (OTHER, json!({ "steps": { "review": step(true) } })),
        (PROJECT, json!({})),
    ]);
    assert_eq!(case.judge(&none).err(), None);
}

#[test]
fn the_resolution_stays_consistent() {
    let none = BTreeMap::new();
    let packages = packages(vec![
        (
            manifest(
                "acme/rust",
                json!({ "plugins": { "rust": language_plugin("rs") } }),
            ),
            None,
        ),
        (
            manifest(
                "acme/other",
                json!({ "plugins": { "other": language_plugin("rs") } }),
            ),
            None,
        ),
    ]);
    let review = json!({ "title": "Review", "works": ["reviewer"] });
    let cases = [
        (
            json!({ "kinds": { "adr": { "label": "ADR", "title": "Decision", "lifecycle": "decided" } } }),
            Code::ResolvedInvalid,
        ),
        (
            json!({ "required-steps": ["missing"] }),
            Code::DefinitionMissing,
        ),
        (
            json!({ "steps": { "review": review }, "select": [{ "profile": "missing" }] }),
            Code::DefinitionMissing,
        ),
        (
            json!({ "steps": { "review": { "title": "Review", "works": ["reviewer"], "inputs": ["adr"] } } }),
            Code::DefinitionMissing,
        ),
        (
            json!({
                "steps": {
                    "a": { "title": "A", "works": ["x"], "requires": ["b"] },
                    "b": { "title": "B", "works": ["x"], "requires": ["a"] }
                },
                "required-steps": ["a", "b"]
            }),
            Code::OrderCycle,
        ),
        (
            json!({
                "kinds": {
                    "adr": { "label": "ADR", "title": "Decision", "lifecycle": "living" },
                    "rfc": { "label": "ADR", "title": "Request", "lifecycle": "living" }
                }
            }),
            Code::LabelTaken,
        ),
    ];
    for (configuration, expected) in cases {
        let case = Case::new(vec![(TOP, json!({})), (PROJECT, configuration.clone())]);
        assert_eq!(code(case.judge(&none)), Some(expected), "{configuration}");
    }

    let languages = json!({
        "packages": { "acme/rust": adoption(&packages, "acme/rust"), "acme/other": adoption(&packages, "acme/other") },
        "languages": { "rust": { "plugin": "acme/rust/rust" }, "other": { "plugin": "acme/other/other" } }
    });
    let case = Case::new(vec![(TOP, languages)]);
    assert_eq!(code(case.judge(&packages)), Some(Code::ExtensionTaken));
}

#[test]
fn the_first_failure_in_the_order_of_the_core_decides() {
    let none = BTreeMap::new();
    let configuration = json!({
        "steps": { "review": step(true) },
        "kinds": { "adr": { "label": "ADR", "title": "Decision", "lifecycle": "living", "schema": { "$ref": "#" } } },
        "required-steps": ["missing"]
    });
    let top = json!({ "steps": { "review": step(false) } });
    let case = Case::new(vec![(TOP, top), (PROJECT, configuration)]);
    assert_eq!(code(case.judge(&none)), Some(Code::SchemaInvalid));
}

#[test]
fn a_personal_layer_resolves_its_plugins_per_ticket() {
    let packages = packages(vec![
        (
            manifest(
                "acme/process",
                json!({ "plugins": { "gate": rule_plugin() } }),
            ),
            None,
        ),
        (
            manifest("acme/words", json!({})),
            Some(json!({ "statuses": { "open": { "title": "Open", "rank": 1 } } })),
        ),
    ]);
    let mut case = Case::new(vec![]);
    case.standing = Standing::Personal;
    case.personal = Some(json!({
        "packages": { "acme/words": adoption(&packages, "acme/words") },
        "slots": { "done": { "plugin": "acme/process/gate" } }
    }));
    assert_eq!(code(case.judge(&packages)), None);
    case.personal =
        Some(json!({ "packages": { "acme/process": adoption(&packages, "acme/process") } }));
    assert_eq!(code(case.judge(&packages)), Some(Code::PackageUnapproved));
}

#[test]
fn a_personal_layer_that_makes_the_resolution_inconsistent_is_left_out() {
    let none = BTreeMap::new();
    let top = json!({ "statuses": { "open": { "title": "Open", "rank": 1 } } });
    let personal = json!({ "required-steps": ["missing"], "statuses": { "mine": { "title": "Mine", "rank": 2 } } });
    let layers = Layers {
        path: vec![Layer {
            id: id(TOP),
            configuration: &top,
        }],
        personal: Some(Layer {
            id: id(PERSON),
            configuration: &personal,
        }),
        packages: &none,
    };
    let resolution = resolve(&layers).expect("resolves");
    assert!(resolution.inconsistency().is_none());
    assert_eq!(resolution.resolved["statuses"], top["statuses"]);
    assert_eq!(resolution.conflicts.len(), 1);
    assert_eq!(resolution.conflicts[0].pointer, "");
    assert_eq!(resolution.conflicts[0].layer, id(PERSON));

    // Where the path alone is inconsistent, the personal layer stays.
    let broken = json!({ "required-steps": ["gone"] });
    let layers = Layers {
        path: vec![Layer {
            id: id(TOP),
            configuration: &broken,
        }],
        personal: Some(Layer {
            id: id(PERSON),
            configuration: &personal,
        }),
        packages: &none,
    };
    let resolution = resolve(&layers).expect("resolves");
    assert_eq!(resolution.resolved["statuses"]["mine"]["rank"], 2);
    assert!(resolution.conflicts.is_empty());
}
