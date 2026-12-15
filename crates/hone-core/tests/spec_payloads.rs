//! The payload test cases (`schemas/tests/payloads/`): every event type with a payload schema
//! under `schemas/events/` has valid and invalid payloads.

use std::path::{Path, PathBuf};

use jsonschema::Registry;
use serde_json::Value;

fn schemas() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas")
}

fn json(path: &Path) -> Value {
    let bytes = std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_slice(&bytes).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn names(directory: &Path, suffix: &str) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
        .map(|entry| {
            entry
                .expect("directory entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter_map(|name| name.strip_suffix(suffix).map(str::to_owned))
        .collect();
    found.sort();
    found
}

#[test]
fn payloads_follow_their_schemas() {
    let common = json(&schemas().join("common.schema.json"));
    let registry = Registry::new()
        .add(common["$id"].as_str().expect("$id"), &common)
        .expect("valid resource")
        .prepare()
        .expect("registry resolves");
    let types = names(&schemas().join("events"), ".schema.json");
    assert!(!types.is_empty(), "no payload schemas");
    assert_eq!(
        types,
        names(&schemas().join("tests/payloads"), ".json"),
        "every payload schema has test cases, and every test case a schema"
    );
    for event_type in types {
        let schema = json(&schemas().join(format!("events/{event_type}.schema.json")));
        let validator = jsonschema::draft202012::options()
            .with_registry(&registry)
            .build(&schema)
            .unwrap_or_else(|error| panic!("{event_type}: {error}"));
        let cases = json(&schemas().join(format!("tests/payloads/{event_type}.json")));
        let valid = cases["valid"].as_array().expect("valid");
        let invalid = cases["invalid"].as_array().expect("invalid");
        assert!(
            !valid.is_empty() && !invalid.is_empty(),
            "{event_type}: both lists"
        );
        for payload in valid {
            assert!(
                validator.is_valid(payload),
                "{event_type}: {payload} is rejected"
            );
        }
        for payload in invalid {
            assert!(
                !validator.is_valid(payload),
                "{event_type}: {payload} is accepted"
            );
        }
    }
}
