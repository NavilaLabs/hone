use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use jsonschema::{Registry, Validator};
use serde_json::{Value, json};

const BASE: &str = "https://hone.invalid/schema/1/";
const SCHEMAS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/schemas.rs"));

static REGISTRY: LazyLock<Registry<'static>> = LazyLock::new(|| {
    let mut registry = Registry::new();
    for (name, text) in SCHEMAS {
        let schema: Value = serde_json::from_str(text).expect(name);
        registry = registry.add(format!("{BASE}{name}"), schema).expect(name);
    }
    registry.prepare().expect("the schemas refer to each other")
});

static VALIDATORS: LazyLock<Mutex<BTreeMap<String, Arc<Validator>>>> =
    LazyLock::new(Mutex::default);

/// Whether the protocol has a schema file of this name.
pub(crate) fn exists(name: &str) -> bool {
    SCHEMAS.iter().any(|(schema, _)| *schema == name)
}

/// Checks data against a schema of the protocol, named by its path below `schemas/` and
/// optionally a definition in it, such as `common.schema.json#/$defs/Name`.
///
/// # Errors
///
/// Returns every violation, with the place in the data.
///
/// # Panics
///
/// Panics when the protocol has no such schema.
pub fn check_schema(reference: &str, value: &Value) -> Result<(), Vec<String>> {
    let known = VALIDATORS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(reference)
        .cloned();
    let validator = known.unwrap_or_else(|| {
        let validator = Arc::new(build(reference));
        VALIDATORS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(reference.to_owned(), Arc::clone(&validator));
        validator
    });
    let violations: Vec<String> = validator
        .iter_errors(value)
        .map(|error| match error.instance_path().to_string() {
            place if place.is_empty() => error.to_string(),
            place => format!("{place}: {error}"),
        })
        .collect();
    if violations.is_empty() {
        Ok(())
    } else {
        Err(violations)
    }
}

fn build(reference: &str) -> Validator {
    jsonschema::draft202012::options()
        .with_registry(&REGISTRY)
        .should_validate_formats(true)
        .build(&json!({ "$ref": format!("{BASE}{reference}") }))
        .unwrap_or_else(|error| panic!("{reference}: {error}"))
}
