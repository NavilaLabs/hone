//! The payload test cases (`schemas/tests/payloads/`), where every event type with a payload
//! schema under `schemas/events/` has valid and invalid payloads, the event test cases
//! (`schemas/tests/events/`) of `spec/history.md`, the values of the plugin formats
//! (`schemas/tests/plugin/`), and the shape of the state test cases (`schemas/tests/state/`).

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

/// The schemas that other schemas refer to: the common definitions, the envelope, the plugin
/// formats, the configuration, the payloads, and the states.
fn registry() -> jsonschema::Registry<'static> {
    let mut paths: Vec<PathBuf> = ["common", "event", "plugin"]
        .iter()
        .map(|name| schemas().join(format!("{name}.schema.json")))
        .collect();
    for directory in ["config", "events", "state"] {
        paths.extend(
            names(&schemas().join(directory), ".schema.json")
                .into_iter()
                .map(|name| schemas().join(format!("{directory}/{name}.schema.json"))),
        );
    }
    let mut registry = Registry::new();
    for path in paths {
        let schema = json(&path);
        let id = schema["$id"].as_str().expect("$id").to_owned();
        registry = registry.add(id, schema).expect("valid resource");
    }
    registry.prepare().expect("registry resolves")
}

#[test]
fn plugin_values_follow_their_definitions() {
    let registry = registry();
    let plugin = json(&schemas().join("plugin.schema.json"));
    let id = plugin["$id"].as_str().expect("$id");
    let cases = json(&schemas().join("tests/plugin/values.json"));
    let cases = cases.as_object().expect("an object of definitions");
    let mut definitions: Vec<&String> =
        plugin["$defs"].as_object().expect("$defs").keys().collect();
    definitions.sort();
    let mut tested: Vec<&String> = cases.keys().collect();
    tested.sort();
    assert_eq!(definitions, tested, "every definition has values");
    for (name, values) in cases {
        let validator = jsonschema::draft202012::options()
            .with_registry(&registry)
            .should_validate_formats(true)
            .build(&serde_json::json!({ "$ref": format!("{id}#/$defs/{name}") }))
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let valid = values["valid"].as_array().expect("valid");
        let invalid = values["invalid"].as_array().expect("invalid");
        assert!(
            !valid.is_empty() && !invalid.is_empty(),
            "{name}: both lists"
        );
        for value in valid {
            assert!(validator.is_valid(value), "{name}: {value} is rejected");
        }
        for value in invalid {
            assert!(!validator.is_valid(value), "{name}: {value} is accepted");
        }
    }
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

/// Checks the shape of a state test case: positioned events with verdicts and results, and the expected
/// state of every ticket. The states themselves are computed by an implementation, not here.
#[test]
fn state_cases_are_well_formed() {
    let registry = registry();
    let state = jsonschema::draft202012::options()
        .with_registry(&registry)
        .build(&json(&schemas().join("state/ticket.schema.json")))
        .expect("state schema is valid");
    let cases = names(&schemas().join("tests/state"), ".json");
    assert!(!cases.is_empty(), "no state cases");
    for name in cases {
        let case = json(&schemas().join(format!("tests/state/{name}.json")));
        assert!(case["description"].is_string(), "{name}: description");
        let mut previous_time = "";
        for (index, positioned) in case["events"]
            .as_array()
            .expect("events")
            .iter()
            .enumerate()
        {
            assert_eq!(
                positioned["position"],
                index + 1,
                "{name}: positions from 1 without gaps"
            );
            let time = positioned["time"].as_str().expect("time");
            assert!(
                time >= previous_time,
                "{name}: time goes back at {}",
                index + 1
            );
            previous_time = time;
            match positioned["verdict"].as_str() {
                Some("accepted") => assert!(positioned.get("code").is_none(), "{name}: code"),
                Some("rejected") => {
                    assert!(positioned["code"].is_string(), "{name}: code");
                    assert!(positioned.get("result").is_none(), "{name}: result");
                }
                _ => panic!("{name}: verdict at {}", index + 1),
            }
            if let Some(result) = positioned.get("result") {
                assert_eq!(
                    positioned["event"]["type"],
                    "step.stated",
                    "{name}: only the done rule has a result, at {}",
                    index + 1
                );
                let object = result.as_object().expect("result is an object");
                assert!(
                    object.len() == 1 && object["outcome"].is_string(),
                    "{name}: a result names only an outcome, at {}",
                    index + 1
                );
            }
            assert_eq!(
                check_event(&registry, &positioned["event"]),
                None,
                "{name}: event at {}",
                index + 1
            );
        }
        let tickets = case["tickets"].as_object().expect("tickets");
        assert!(!tickets.is_empty(), "{name}: tickets");
        for (ticket, expected) in tickets {
            assert!(state.is_valid(expected), "{name}: state of {ticket}");
            assert_eq!(expected["ticket"], **ticket, "{name}: key of {ticket}");
        }
    }
}
