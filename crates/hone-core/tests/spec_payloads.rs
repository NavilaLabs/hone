//! The payload test cases (`schemas/tests/payloads/`), where every event type with a payload
//! schema under `schemas/events/` has valid and invalid payloads, the event test cases
//! (`schemas/tests/events/`) of `spec/history.md`, the values of the plugin formats
//! (`schemas/tests/plugin/`), the shape of the state test cases (`schemas/tests/state/`), of
//! the content hash test cases (`schemas/tests/hash/`), and of the resolve test cases
//! (`schemas/tests/resolve/`), the manifest of `hone/core`
//! (`schemas/packages/hone/core/`), and the shape of its rule test cases
//! (`schemas/tests/rules/`).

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

/// Checks a list of positioned events with verdicts, as state and rule test cases hold them, and
/// returns the time of the last one.
fn check_history<'a>(
    registry: &jsonschema::Registry<'_>,
    name: &str,
    events: &'a Value,
) -> &'a str {
    let mut previous_time = "";
    let mut ids = std::collections::BTreeSet::new();
    for (index, positioned) in events.as_array().expect("events").iter().enumerate() {
        assert_eq!(
            positioned["position"],
            index + 1,
            "{name}: positions from 1 without gaps"
        );
        assert!(
            ids.insert(positioned["event"]["id"].as_str().expect("id")),
            "{name}: the event ID at {} is positioned twice",
            index + 1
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
            check_done_result(name, result);
        }
        assert_eq!(
            check_event(registry, &positioned["event"]),
            None,
            "{name}: event at {}",
            index + 1
        );
    }
    previous_time
}

fn check_done_result(name: &str, result: &Value) {
    let object = result.as_object().expect("result is an object");
    assert!(
        object.len() == 1 && object["outcome"].is_string(),
        "{name}: a result names only an outcome"
    );
}

/// Checks the shape of a state test case: positioned events with verdicts and results, and the
/// expected state of every ticket, document, thread, question, page, session, and change it names. The states themselves
/// are computed by an implementation, not here.
#[test]
fn state_cases_are_well_formed() {
    let registry = registry();
    let objects = [
        ("accounts", "account"),
        ("layers", "layer"),
        ("tickets", "ticket"),
        ("documents", "document"),
        ("threads", "thread"),
        ("questions", "question"),
        ("pages", "page"),
        ("sessions", "session"),
        ("changes", "change"),
    ]
    .map(|(member, object)| {
        let state = jsonschema::draft202012::options()
            .with_registry(&registry)
            .build(&json(
                &schemas().join(format!("state/{object}.schema.json")),
            ))
            .expect("state schema is valid");
        (member, object, state)
    });
    let cases = names(&schemas().join("tests/state"), ".json");
    assert!(!cases.is_empty(), "no state cases");
    for name in cases {
        let case = json(&schemas().join(format!("tests/state/{name}.json")));
        assert!(case["description"].is_string(), "{name}: description");
        check_history(&registry, &name, &case["events"]);
        let mut named = 0;
        for (member, object, state) in &objects {
            let Some(expected_states) = case.get(*member) else {
                continue;
            };
            let expected_states = expected_states.as_object().expect(member);
            assert!(!expected_states.is_empty(), "{name}: {member}");
            for (id, expected) in expected_states {
                assert!(state.is_valid(expected), "{name}: state of {id}");
                assert_eq!(expected[*object], **id, "{name}: key of {id}");
            }
            named += 1;
        }
        assert!(named > 0, "{name}: no objects");
    }
}

/// Checks the shape of the content hash test cases (`schemas/tests/hash/`): a document's content
/// and its hash. The hashes themselves are computed by an implementation, not here.
#[test]
fn hash_cases_are_well_formed() {
    let registry = registry();
    let id = json(&schemas().join("common.schema.json"))["$id"]
        .as_str()
        .expect("$id")
        .to_owned();
    let content = jsonschema::draft202012::options()
        .with_registry(&registry)
        .build(&serde_json::json!({
            "type": "object",
            "required": ["fields", "links", "body"],
            "properties": {
                "fields": { "$ref": format!("{id}#/$defs/DocumentFields") },
                "links": { "$ref": format!("{id}#/$defs/StatementLinks") },
                "sources": { "$ref": format!("{id}#/$defs/Sources"), "minItems": 1 },
                "body": { "type": "string" }
            },
            "additionalProperties": false
        }))
        .expect("content schema");
    let hash = jsonschema::draft202012::options()
        .with_registry(&registry)
        .build(&serde_json::json!({ "$ref": format!("{id}#/$defs/Hash") }))
        .expect("Hash");
    let cases = names(&schemas().join("tests/hash"), ".json");
    assert!(!cases.is_empty(), "no hash cases");
    for name in cases {
        let case = json(&schemas().join(format!("tests/hash/{name}.json")));
        assert!(case["description"].is_string(), "{name}: description");
        assert!(content.is_valid(&case["content"]), "{name}: content");
        assert!(hash.is_valid(&case["hash"]), "{name}: hash");
    }
}

/// The manifest of `hone/core`, checked against `#/$defs/Manifest` and the rules of a valid
/// manifest that a schema cannot state.
/// The plugins of `hone/core` that are checks over a working copy; every other one is a rule.
const CHECKS: [&str; 1] = ["api"];

fn core_manifest(registry: &jsonschema::Registry<'_>) -> Value {
    let path = schemas().join("packages/hone/core/manifest.yaml");
    let bytes = std::fs::read(&path).expect("manifest of hone/core");
    let manifest = hone_core::parse_yaml(&bytes)
        .unwrap_or_else(|error| panic!("manifest: {:?}", error.violations));
    let id = json(&schemas().join("plugin.schema.json"))["$id"]
        .as_str()
        .expect("$id")
        .to_owned();
    let validator = jsonschema::draft202012::options()
        .with_registry(registry)
        .build(&serde_json::json!({ "$ref": format!("{id}#/$defs/Manifest") }))
        .expect("Manifest");
    assert!(validator.is_valid(&manifest), "manifest of hone/core");
    assert_eq!(manifest["name"], "hone/core");
    for (plugin, definition) in manifest["plugins"].as_object().expect("plugins") {
        let mut requested: Vec<&String> = definition["capabilities"]
            .as_object()
            .expect("capabilities")
            .keys()
            .collect();
        requested.sort();
        if CHECKS.contains(&plugin.as_str()) {
            assert_eq!(requested, ["memory", "time"], "{plugin}: a check");
        } else {
            assert_eq!(requested, ["fuel", "memory"], "{plugin}: a rule");
        }
        let params = &definition["params"];
        jsonschema::draft202012::new(params)
            .unwrap_or_else(|error| panic!("{plugin}: params schema: {error}"));
        assert_eq!(params["type"], "object", "{plugin}: params of an object");
    }
    manifest
}

#[test]
fn core_manifest_is_valid() {
    core_manifest(&registry());
}

/// The slots a standard plugin is called in, and whether it judges a recorded check (`check`)
/// or is itself a check of a step (`label` only).
fn slots_of(plugin: &str) -> (&'static [&'static str], bool, bool) {
    match plugin {
        "select" => (&["select"], false, false),
        "next" => (&["next"], false, false),
        "done" => (&["done"], false, false),
        "variants" => (&["variants"], false, false),
        "fields" => (&["fields"], false, false),
        "template" => (&["template"], false, false),
        "reasons" => (&["change"], false, false),
        "recorded" => (&["before-start", "before-complete"], true, true),
        "unblocked" | "approvals" | "threads" | "answered" | "sourced" | "documents" | "bound" => {
            (&["before-start", "before-complete"], true, false)
        }
        other => panic!("no slots known for {other}"),
    }
}

/// Checks the shape of the rule test cases (`schemas/tests/rules/<plugin>/`): the history, the
/// input of the rule, the parameters against the manifest of `hone/core`, and the expected
/// verdict. The verdicts themselves are computed by the plugins, not here.
#[test]
fn rule_cases_are_well_formed() {
    let registry = registry();
    let manifest = core_manifest(&registry);
    let id = json(&schemas().join("plugin.schema.json"))["$id"]
        .as_str()
        .expect("$id")
        .to_owned();
    let rule_input = jsonschema::draft202012::options()
        .with_registry(&registry)
        .build(&serde_json::json!({ "$ref": format!("{id}#/$defs/RuleInput") }))
        .expect("RuleInput");
    let plugins = manifest["plugins"].as_object().expect("plugins");
    let directory = schemas().join("tests/rules");
    let mut tested: Vec<String> = std::fs::read_dir(&directory)
        .expect("rule cases")
        .map(|entry| {
            entry
                .expect("directory entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    tested.sort();
    let mut defined: Vec<String> = plugins
        .keys()
        .filter(|plugin| !CHECKS.contains(&plugin.as_str()))
        .cloned()
        .collect();
    defined.sort();
    assert_eq!(defined, tested, "every plugin of hone/core has cases");
    for (plugin, definition) in plugins {
        if CHECKS.contains(&plugin.as_str()) {
            continue;
        }
        let params_schema = &definition["params"];
        let params_validator = jsonschema::draft202012::new(params_schema).expect("params schema");
        let (slots, labelled, judges_check) = slots_of(plugin);
        let cases = names(&directory.join(plugin), ".json");
        assert!(!cases.is_empty(), "{plugin}: no cases");
        for case_name in cases {
            let name = format!("{plugin}/{case_name}");
            let case = json(&directory.join(plugin).join(format!("{case_name}.json")));
            assert!(case["description"].is_string(), "{name}: description");
            let last_time = check_history(&registry, &name, &case["events"]);
            let input = &case["input"];
            assert!(rule_input.is_valid(input), "{name}: input is no RuleInput");
            let judged = &input["event"];
            assert_eq!(
                judged["position"],
                case["events"].as_array().expect("events").len() + 1,
                "{name}: the judged event follows the history"
            );
            assert!(
                judged["time"].as_str().expect("time") >= last_time,
                "{name}: time of the judged event"
            );
            assert_eq!(
                check_event(&registry, &judged["event"]),
                None,
                "{name}: judged event"
            );
            let slot = input["slot"].as_str().expect("slot");
            assert!(slots.contains(&slot), "{name}: slot {slot}");
            assert_eq!(input.get("label").is_some(), labelled, "{name}: label");
            assert_eq!(input.get("check").is_some(), judges_check, "{name}: check");
            let params = &input["params"];
            assert!(params_validator.is_valid(params), "{name}: params");
            if let Some(properties) = params_schema["properties"].as_object() {
                for (key, property) in properties {
                    if property.get("default").is_some() {
                        assert!(
                            params.get(key).is_some(),
                            "{name}: default of {key} written out"
                        );
                    }
                }
            }
            let configuration = &input["configuration"];
            let named = if labelled {
                let step = judged["event"]["payload"]["step"].as_str().expect("step");
                let label = input["label"].as_str().expect("label");
                let entry = &configuration["steps"][step]["checks"][slot][label];
                if judges_check {
                    assert_eq!(*entry, input["check"], "{name}: check of the step");
                    configuration["slots"][slot].clone()
                } else {
                    entry.clone()
                }
            } else {
                configuration["slots"][slot].clone()
            };
            assert_eq!(
                named["plugin"],
                format!("hone/core/{plugin}"),
                "{name}: plugin"
            );
            if !labelled || !judges_check {
                if slot == "done" {
                    let step = judged["event"]["payload"]["step"].as_str().expect("step");
                    assert_eq!(
                        configuration["steps"][step]["done"], *params,
                        "{name}: the done rule gets the step's done"
                    );
                } else {
                    assert_eq!(named["params"], *params, "{name}: params as configured");
                }
            }
            let expected = &case["expected"];
            match expected["verdict"].as_str() {
                Some("accepted") => {
                    assert!(expected.get("codes").is_none(), "{name}: codes");
                    if let Some(result) = expected.get("result") {
                        assert_eq!(slot, "done", "{name}: only the done rule has a result");
                        check_done_result(&name, result);
                    }
                }
                Some("rejected") => {
                    assert!(expected.get("result").is_none(), "{name}: result");
                    let codes = expected["codes"].as_array().expect("codes");
                    assert!(!codes.is_empty(), "{name}: at least one code");
                    assert!(codes.iter().all(Value::is_string), "{name}: codes");
                }
                _ => panic!("{name}: expected verdict"),
            }
        }
    }
}

/// Checks the shape of the check test cases (`schemas/tests/checks/<plugin>/`): the input of
/// `check`, the parameters against the manifest of `hone/core`, the files of the working copy and
/// the base, the results of the language plugins, and the expected codes and facts. The results
/// themselves are computed by the checks, not here.
#[test]
fn check_cases_are_well_formed() {
    let registry = registry();
    let manifest = core_manifest(&registry);
    let id = json(&schemas().join("plugin.schema.json"))["$id"]
        .as_str()
        .expect("$id")
        .to_owned();
    let definition = |name: &str| {
        jsonschema::draft202012::options()
            .with_registry(&registry)
            .build(&serde_json::json!({ "$ref": format!("{id}#/$defs/{name}") }))
            .expect(name)
    };
    let check_input = definition("CheckInput");
    let api_output = definition("PublicApiOutput");
    let facts = definition("Facts");
    let common = json(&schemas().join("common.schema.json"))["$id"]
        .as_str()
        .expect("$id")
        .to_owned();
    let path = jsonschema::draft202012::options()
        .with_registry(&registry)
        .build(&serde_json::json!({ "$ref": format!("{common}#/$defs/RepositoryPath") }))
        .expect("RepositoryPath");
    let directory = schemas().join("tests/checks");
    let mut tested = names(&directory, "");
    tested.sort();
    assert_eq!(tested, CHECKS, "every check of hone/core has cases");
    for plugin in CHECKS {
        let params_validator = jsonschema::draft202012::new(&manifest["plugins"][plugin]["params"])
            .expect("params schema");
        let cases = names(&directory.join(plugin), ".json");
        assert!(!cases.is_empty(), "{plugin}: no cases");
        for case_name in cases {
            let name = format!("{plugin}/{case_name}");
            let case = json(&directory.join(plugin).join(format!("{case_name}.json")));
            assert!(case["description"].is_string(), "{name}: description");
            let input = &case["input"];
            assert!(
                check_input.is_valid(input),
                "{name}: input is no CheckInput"
            );
            assert!(
                params_validator.is_valid(&input["params"]),
                "{name}: params"
            );
            assert_eq!(
                input.get("base").is_some(),
                case.get("base").is_some(),
                "{name}: a base exactly when the input says so"
            );
            for tree in ["work", "base"] {
                let Some(files) = case.get(tree) else {
                    continue;
                };
                for (file, content) in files.as_object().expect(tree) {
                    assert!(path.is_valid(&Value::from(file.as_str())), "{name}: {file}");
                    assert!(content.is_string(), "{name}: {file} is text");
                }
                for (file, result) in case["public_api"][tree]
                    .as_object()
                    .unwrap_or(&serde_json::Map::new())
                {
                    assert!(
                        files.get(file).is_some(),
                        "{name}: a result for {file}, which {tree} lacks"
                    );
                    let output = serde_json::json!({ "results": [result] });
                    assert!(api_output.is_valid(&output), "{name}: result for {file}");
                }
            }
            let expected = &case["expected"];
            let codes = expected["codes"].as_array().expect("codes");
            assert!(codes.iter().all(Value::is_string), "{name}: codes");
            if let Some(found) = expected.get("facts") {
                assert!(facts.is_valid(found), "{name}: facts");
            }
        }
    }
}

/// Checks the shape of the resolve test cases (`schemas/tests/resolve/`): packages as data, the
/// configurations of a path and a personal layer, and either the resolution with its origins and
/// conflicts or the codes of a failure. The resolution itself is computed by an implementation,
/// not here.
#[test]
fn resolve_cases_are_well_formed() {
    let registry = registry();
    let reference = |file: &str, definition: &str| {
        let id = json(&schemas().join(file))["$id"]
            .as_str()
            .expect("$id")
            .to_owned();
        jsonschema::draft202012::options()
            .with_registry(&registry)
            .build(&serde_json::json!({ "$ref": format!("{id}{definition}") }))
            .unwrap_or_else(|error| panic!("{file}{definition}: {error}"))
    };
    let hash = reference("common.schema.json", "#/$defs/Hash");
    let id = reference("common.schema.json", "#/$defs/Id");
    let manifest = reference("plugin.schema.json", "#/$defs/Manifest");
    let addition = reference("config/layer.schema.json", "#/$defs/Addition");
    let configuration = reference("config/layer.schema.json", "");
    let pointer = reference("config/layer.schema.json", "#/$defs/Pointer");
    let resolved = reference("config/resolved.schema.json", "");
    let origins = reference("config/resolved.schema.json", "#/$defs/Origins");
    let cases = names(&schemas().join("tests/resolve"), ".json");
    assert!(!cases.is_empty(), "no resolve cases");
    for name in cases {
        let case = json(&schemas().join(format!("tests/resolve/{name}.json")));
        assert!(case["description"].is_string(), "{name}: description");
        let empty = serde_json::Map::new();
        let packages = case
            .get("packages")
            .map_or(&empty, |packages| packages.as_object().expect("packages"));
        for (package_hash, package) in packages {
            assert!(
                hash.is_valid(&Value::from(package_hash.as_str())),
                "{name}: {package_hash}"
            );
            assert!(
                manifest.is_valid(&package["manifest"]),
                "{name}: manifest of {package_hash}"
            );
            if let Some(package_configuration) = package.get("configuration") {
                assert!(
                    addition.is_valid(package_configuration),
                    "{name}: configuration of {package_hash}"
                );
            }
        }
        let layers = case["layers"].as_array().expect("layers");
        assert!(!layers.is_empty(), "{name}: layers");
        let mut known = Vec::new();
        for layer in layers.iter().chain(case.get("personal")) {
            assert!(
                id.is_valid(&layer["layer"]),
                "{name}: layer {}",
                layer["layer"]
            );
            assert!(
                configuration.is_valid(&layer["configuration"]),
                "{name}: configuration of {}",
                layer["layer"]
            );
            for adoption in layer["configuration"]["packages"]
                .as_object()
                .unwrap_or(&empty)
                .values()
            {
                let adopted = adoption["hash"].as_str().expect("hash");
                assert!(
                    packages.contains_key(adopted),
                    "{name}: package {adopted} is missing"
                );
            }
            known.push(layer["layer"].clone());
        }
        let expected = &case["expected"];
        if let Some(codes) = expected.get("codes") {
            let codes = codes.as_array().expect("codes");
            assert!(
                !codes.is_empty() && codes.iter().all(Value::is_string),
                "{name}: codes"
            );
            assert_eq!(
                expected.as_object().expect("expected").len(),
                1,
                "{name}: codes stand alone"
            );
            continue;
        }
        assert!(resolved.is_valid(&expected["resolved"]), "{name}: resolved");
        assert!(origins.is_valid(&expected["origins"]), "{name}: origins");
        for origin in expected["origins"].as_object().expect("origins").values() {
            let above = origin["above"].as_array().map_or(&[][..], Vec::as_slice);
            for entry in std::iter::once(origin).chain(above) {
                assert!(
                    known.contains(&entry["layer"]),
                    "{name}: origin names {}, not a layer of the case",
                    entry["layer"]
                );
            }
        }
        if let Some(conflicts) = expected.get("conflicts") {
            let conflicts = conflicts.as_array().expect("conflicts");
            assert!(!conflicts.is_empty(), "{name}: conflicts");
            for conflict in conflicts {
                assert!(pointer.is_valid(&conflict["pointer"]), "{name}: pointer");
                assert!(
                    known.contains(&conflict["layer"]),
                    "{name}: conflict names {}, not a layer of the case",
                    conflict["layer"]
                );
            }
        }
    }
}
