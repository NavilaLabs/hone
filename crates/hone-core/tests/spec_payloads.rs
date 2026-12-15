//! The payload test cases (`schemas/tests/payloads/`), where every event type with a payload
//! schema under `schemas/events/` has valid and invalid payloads, and the event test cases
//! (`schemas/tests/events/`) of `spec/history.md`.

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
    let registry = registry();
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

/// The schemas that payload schemas refer to: the common definitions and the configuration.
fn registry() -> jsonschema::Registry<'static> {
    let mut paths = vec![schemas().join("common.schema.json")];
    paths.extend(
        names(&schemas().join("config"), ".schema.json")
            .into_iter()
            .map(|name| schemas().join(format!("config/{name}.schema.json"))),
    );
    let mut registry = Registry::new();
    for path in paths {
        let schema = json(&path);
        let id = schema["$id"].as_str().expect("$id").to_owned();
        registry = registry.add(id, schema).expect("valid resource");
    }
    registry.prepare().expect("registry resolves")
}

/// The code of `spec/history.md`, rule 3, for an event, or `None` for a valid one.
fn check_event(registry: &jsonschema::Registry<'_>, event: &Value) -> Option<&'static str> {
    let envelope = jsonschema::draft202012::options()
        .with_registry(registry)
        .build(&json(&schemas().join("event.schema.json")))
        .expect("event.schema.json is valid");
    if !envelope.is_valid(event) {
        return Some("invalid-envelope");
    }
    let event_type = event["type"].as_str().expect("type is a string");
    if event_type.starts_with("x-") {
        return None;
    }
    let path = schemas().join(format!("events/{event_type}.schema.json"));
    if !path.exists() {
        return Some("type-unknown");
    }
    let payload = jsonschema::draft202012::options()
        .with_registry(registry)
        .build(&json(&path))
        .expect("payload schema is valid");
    (!payload.is_valid(&event["payload"])).then_some("invalid-payload")
}

#[test]
fn events_follow_the_envelope_and_their_payload() {
    let registry = registry();
    let directory = schemas().join("tests/events");
    let valid = names(&directory.join("valid"), ".json");
    assert!(!valid.is_empty(), "no valid events");
    for name in valid {
        let event = json(&directory.join(format!("valid/{name}.json")));
        assert_eq!(check_event(&registry, &event), None, "{name}");
    }
    let expected = std::fs::read_to_string(directory.join("invalid/expected.txt"))
        .expect("invalid/expected.txt");
    let mut listed = Vec::new();
    for line in expected.lines() {
        let (file, code) = line.split_once(' ').expect("`<file> <code>`");
        let event = json(&directory.join("invalid").join(file));
        assert_eq!(check_event(&registry, &event), Some(code), "{file}");
        listed.push(file.trim_end_matches(".json").to_owned());
    }
    assert_eq!(
        listed,
        names(&directory.join("invalid"), ".json"),
        "expected.txt lists every case, sorted"
    );
}
