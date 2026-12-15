//! The test cases of `spec/data.md`: the strict YAML profile (`schemas/tests/profile/`), the
//! canonical form (`schemas/tests/canonical/`), and the values of the common schema
//! (`schemas/tests/common/`).

use std::path::{Path, PathBuf};

use hone_core::{canonical_json, parse_yaml};
use jsonschema::Registry;
use serde_json::{Value, json};

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/tests")
}

fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn files(directory: &Path, extension: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
        .map(|entry| entry.expect("directory entry").path())
        .filter(|path| path.extension().is_some_and(|found| found == extension))
        .collect();
    found.sort();
    assert!(
        !found.is_empty(),
        "no .{extension} files in {}",
        directory.display()
    );
    found
}

#[test]
fn valid_yaml_yields_the_expected_data() {
    for case in files(&tests().join("profile/valid"), "yaml") {
        let parsed = parse_yaml(&read(&case))
            .unwrap_or_else(|error| panic!("{}: {:?}", case.display(), error.violations));
        let expected: Value = serde_json::from_slice(&read(&case.with_extension("json")))
            .expect("expected data is JSON");
        assert_eq!(parsed, expected, "{}", case.display());
    }
}

#[test]
fn invalid_yaml_violates_the_profile() {
    let directory = tests().join("profile/invalid");
    let expected = String::from_utf8(read(&directory.join("expected.txt"))).expect("UTF-8");
    let mut listed: Vec<&str> = Vec::new();
    for line in expected.lines() {
        let (file, code) = line.split_once(' ').expect("`<file> <code>`");
        assert_eq!(code, "yaml-profile", "{line}");
        listed.push(file);
    }
    let cases = files(&directory, "yaml");
    let names: Vec<String> = cases
        .iter()
        .map(|case| {
            case.file_name()
                .expect("file name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names, listed, "expected.txt lists every case");
    for case in cases {
        assert!(
            parse_yaml(&read(&case)).is_err(),
            "{} is accepted",
            case.display()
        );
    }
}

#[test]
fn canonical_form_matches_byte_for_byte() {
    for case in files(&tests().join("canonical"), "json") {
        let value: Value = serde_json::from_slice(&read(&case)).expect("input is JSON");
        let expected = read(&case.with_extension("canonical"));
        assert_eq!(
            canonical_json(&value).as_bytes(),
            expected.as_slice(),
            "{}",
            case.display()
        );
    }
}

#[test]
fn common_values_follow_their_definitions() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    let common: Value = serde_json::from_slice(&read(&root.join("common.schema.json")))
        .expect("common.schema.json is JSON");
    let id = common["$id"].as_str().expect("$id").to_owned();
    let registry = Registry::new()
        .add(&id, &common)
        .expect("valid resource")
        .prepare()
        .expect("registry resolves");
    let cases: Value = serde_json::from_slice(&read(&tests().join("common/values.json")))
        .expect("values.json is JSON");
    let definitions = common["$defs"].as_object().expect("$defs");
    let cases = cases.as_object().expect("an object of definitions");
    assert_eq!(
        definitions.keys().collect::<Vec<_>>(),
        cases.keys().collect::<Vec<_>>(),
        "every definition has values"
    );
    for (name, values) in cases {
        let validator = jsonschema::draft202012::options()
            .with_registry(&registry)
            .should_validate_formats(true)
            .build(&json!({ "$ref": format!("{id}#/$defs/{name}") }))
            .expect("valid schema");
        for value in values["valid"].as_array().expect("valid") {
            assert!(validator.is_valid(value), "{name}: {value} is rejected");
        }
        for value in values["invalid"].as_array().expect("invalid") {
            assert!(!validator.is_valid(value), "{name}: {value} is accepted");
        }
    }
}
