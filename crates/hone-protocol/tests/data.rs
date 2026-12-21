//! The test cases of `spec/data.md`: the strict YAML profile (`schemas/tests/profile/`), the
//! canonical form (`schemas/tests/canonical/`), and the values of the common schema
//! (`schemas/tests/common/`).

use std::path::{Path, PathBuf};

use hone_protocol::{
    Hash, Id, Malformed, Scope, Time, canonical_json, check_schema, parse_json, parse_yaml,
};
use serde_json::Value;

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
        let value = parse_json(&read(&case)).expect("input is data");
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
        let accepts =
            |value| check_schema(&format!("common.schema.json#/$defs/{name}"), value).is_ok();
        for value in values["valid"].as_array().expect("valid") {
            assert!(accepts(value), "{name}: {value} is rejected");
        }
        for value in values["invalid"].as_array().expect("invalid") {
            assert!(!accepts(value), "{name}: {value} is accepted");
        }
    }
}

/// The types of the crate accept the same texts as the definitions they stand for, and write
/// them back unchanged.
#[test]
fn types_agree_with_the_definitions() {
    fn agrees<T>(cases: &Value, name: &str)
    where
        T: std::str::FromStr<Err = Malformed> + ToString,
    {
        let texts = |list: &str| {
            let values = cases[name][list].as_array().expect(list);
            values.iter().filter_map(Value::as_str).collect::<Vec<_>>()
        };
        let (valid, invalid) = (texts("valid"), texts("invalid"));
        assert!(!valid.is_empty() && !invalid.is_empty(), "{name}: texts");
        for text in valid {
            let read: T = text.parse().unwrap_or_else(|error| panic!("{error}"));
            assert_eq!(read.to_string(), text, "{name}");
        }
        for text in invalid {
            assert!(text.parse::<T>().is_err(), "{name}: {text} is accepted");
        }
    }
    let cases: Value = serde_json::from_slice(&read(&tests().join("common/values.json")))
        .expect("values.json is JSON");
    agrees::<Hash>(&cases, "Hash");
    agrees::<Id>(&cases, "Id");
    agrees::<Scope>(&cases, "Scope");
    agrees::<Time>(&cases, "Time");
}
