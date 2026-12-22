use std::path::{Path, PathBuf};

use hone_configuration::{Schema, Tree};
use serde_json::Value;

fn suite(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../schemas/tests")
        .join(name)
}

fn cases(name: &str) -> Vec<(String, Value)> {
    let mut cases: Vec<_> = std::fs::read_dir(suite(name))
        .expect("the suite exists")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .map(|path| {
            let text = std::fs::read(&path).expect("a case");
            let name = path
                .file_stem()
                .expect("a name")
                .to_string_lossy()
                .into_owned();
            (name, serde_json::from_slice(&text).expect("JSON"))
        })
        .collect();
    cases.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(!cases.is_empty(), "{name} has cases");
    cases
}

#[test]
fn schemas_follow_the_profile() {
    for (name, case) in cases("schema") {
        let compiled = Schema::compile(&case["schema"]);
        if case["outside"] == true {
            assert!(compiled.is_err(), "{name}: accepted");
            continue;
        }
        let schema = compiled.unwrap_or_else(|reason| panic!("{name}: {reason}"));
        for value in case["valid"].as_array().expect("valid") {
            assert!(schema.is_valid(value), "{name}: rejects {value}");
        }
        for value in case["invalid"].as_array().expect("invalid") {
            assert!(!schema.is_valid(value), "{name}: accepts {value}");
        }
    }
}

#[test]
fn trees_have_their_hashes() {
    let expected = std::fs::read_to_string(suite("tree/expected.txt")).expect("expected.txt");
    for line in expected.lines() {
        let (name, hash) = line.split_once(' ').expect("a name and a hash");
        let tree = Tree::read(&suite("tree").join(name)).expect("a tree");
        assert_eq!(tree.hash().to_string(), hash, "{name}");
    }
}

fn layer(entry: &Value) -> hone_configuration::Layer<'_> {
    hone_configuration::Layer {
        id: entry["layer"]
            .as_str()
            .and_then(|id| id.parse::<hone_protocol::Id>().ok())
            .expect("an ID"),
        configuration: &entry["configuration"],
    }
}

#[test]
fn configurations_resolve() {
    use std::collections::BTreeMap;

    use hone_configuration::{Layers, Package, resolve};
    use hone_protocol::Hash;

    for (name, case) in cases("resolve") {
        let packages: BTreeMap<Hash, Package> = case["packages"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(hash, package)| {
                let hash: Hash = hash.parse().expect("a hash");
                let package = Package::from_data(
                    hash,
                    package["manifest"].clone(),
                    package.get("configuration").cloned(),
                )
                .unwrap_or_else(|reason| panic!("{name}: {reason}"));
                (hash, package)
            })
            .collect();
        let layers = Layers {
            path: case["layers"]
                .as_array()
                .expect("layers")
                .iter()
                .map(layer)
                .collect(),
            personal: case.get("personal").map(layer),
            packages: &packages,
        };
        let expected = &case["expected"];
        match resolve(&layers) {
            Ok(resolution) => {
                assert!(expected.get("codes").is_none(), "{name}: resolves");
                assert_eq!(
                    resolution.resolved, expected["resolved"],
                    "{name}: resolved"
                );
                assert_eq!(resolution.origins, expected["origins"], "{name}: origins");
                let conflicts: Vec<Value> = resolution
                    .conflicts
                    .iter()
                    .map(|conflict| {
                        serde_json::json!({ "pointer": conflict.pointer, "layer": conflict.layer.to_string() })
                    })
                    .collect();
                let none = Vec::new();
                let wanted = expected
                    .get("conflicts")
                    .and_then(Value::as_array)
                    .unwrap_or(&none);
                assert_eq!(&conflicts, wanted, "{name}: conflicts");
            }
            Err(failure) => {
                assert_eq!(
                    expected["codes"],
                    serde_json::json!([failure.code.as_str()]),
                    "{name}: {failure}"
                );
            }
        }
    }
}
