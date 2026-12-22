use std::collections::BTreeMap;

use hone_configuration::{Kind, Package, Tree, Unreadable};
use hone_protocol::Hash;

const RULE: &str = r#"(module (memory (export "memory") 1)
    (func (export "rule") (result i32) i32.const 0)
    (func (export "x-helper") (result i32) i32.const 1))"#;
const LANGUAGE: &str = r#"(module
    (func (export "resolve") (result i32) i32.const 0)
    (func (export "public_api") (result i32) i32.const 0))"#;

fn manifest(plugins: &str) -> String {
    format!(
        "name: acme/process\nversion: 1.0.0\nprotocol: 1\ndescription: Test.\nauthors:\n  - Acme\nlicense: MIT\n{plugins}"
    )
}

const GATE: &str = "plugins:
  gate:
    description: A rule.
    params:
      type: object
      properties:
        min:
          type: integer
          default: 1
          tighten: higher
    capabilities:
      fuel:
        value: 1000
        reason: Reads.
      memory:
        value: 65536
        reason: Holds.
";

/// Files of a tree by their paths.
type Files<'a> = Vec<(&'a str, &'a [u8])>;

fn tree(files: &[(&str, &[u8])]) -> Tree {
    Tree::new(
        files
            .iter()
            .map(|(path, content)| ((*path).to_owned(), content.to_vec()))
            .collect(),
    )
}

fn module(text: &str) -> Vec<u8> {
    wat::parse_str(text).expect("a module")
}

#[test]
fn a_package_names_the_kinds_of_its_plugins() {
    let rule = module(RULE);
    let package = Package::from_tree(&tree(&[
        ("manifest.yaml", manifest(GATE).as_bytes()),
        ("plugins/gate.wasm", &rule),
        ("README.md", b"Not part of the package's rules."),
    ]))
    .expect("a valid package");
    assert_eq!(package.name(), "acme/process");
    assert_eq!(package.plugins()["gate"].kind(), Some(Kind::Rule));

    let language = module(LANGUAGE);
    let language_manifest = manifest(
        "plugins:\n  rust:\n    description: Rust.\n    extensions:\n      - rs\n    capabilities:\n      memory:\n        value: 65536\n        reason: Holds.\n",
    );
    let package = Package::from_tree(&tree(&[
        ("manifest.yaml", language_manifest.as_bytes()),
        ("plugins/rust.wasm", &language),
    ]))
    .expect("a valid package");
    assert_eq!(package.plugins()["rust"].kind(), Some(Kind::Language));
}

#[test]
fn invalid_packages_name_their_fault() {
    let rule = module(RULE);
    let shared =
        module("(module (memory 1 1 shared) (func (export \"rule\") (result i32) i32.const 0))");
    let two_kinds = module(
        "(module (func (export \"rule\") (result i32) i32.const 0) (func (export \"check\") (result i32) i32.const 0))",
    );
    let other_entry = module(
        "(module (func (export \"rule\") (result i32) i32.const 0) (func (export \"helper\") (result i32) i32.const 0))",
    );
    let gate = manifest(GATE);
    let with_time = gate.replace(
        "      memory:",
        "      time:\n        value: 5\n        reason: Waits.\n      memory:",
    );
    let untyped = gate.replace("      type: object\n", "");
    let wrong_direction = gate.replace("tighten: higher", "tighten: upward");
    let bare = manifest("");
    let lookahead = gate.replace(
        "tighten: higher",
        "tighten: higher\n          pattern: \"(?=a)\"",
    );
    let cases: Vec<(&str, Files<'_>, &str)> = vec![
        ("no manifest", vec![("plugins/gate.wasm", &rule)], "no manifest.yaml"),
        ("a missing module", vec![("manifest.yaml", gate.as_bytes())], "is missing"),
        (
            "a stray module",
            vec![
                ("manifest.yaml", gate.as_bytes()),
                ("plugins/gate.wasm", &rule),
                ("plugins/other.wasm", &rule),
            ],
            "no module of a plugin",
        ),
        (
            "threads",
            vec![("manifest.yaml", gate.as_bytes()), ("plugins/gate.wasm", &shared)],
            "threads",
        ),
        (
            "two kinds",
            vec![("manifest.yaml", gate.as_bytes()), ("plugins/gate.wasm", &two_kinds)],
            "exactly one kind",
        ),
        (
            "an entry point of no kind",
            vec![("manifest.yaml", gate.as_bytes()), ("plugins/gate.wasm", &other_entry)],
            "exactly one kind",
        ),
        (
            "a rule that requests time",
            vec![("manifest.yaml", with_time.as_bytes()), ("plugins/gate.wasm", &rule)],
            "may not request",
        ),
        (
            "parameters that are not objects",
            vec![("manifest.yaml", untyped.as_bytes()), ("plugins/gate.wasm", &rule)],
            "to objects",
        ),
        (
            "an unknown direction",
            vec![("manifest.yaml", wrong_direction.as_bytes()), ("plugins/gate.wasm", &rule)],
            "names no direction",
        ),
        (
            "a parameter schema outside the profile",
            vec![("manifest.yaml", lookahead.as_bytes()), ("plugins/gate.wasm", &rule)],
            "parameter schema",
        ),
        (
            "a kind schema outside the profile",
            vec![
                ("manifest.yaml", bare.as_bytes()),
                (
                    "config.yaml",
                    b"kinds:\n  adr:\n    label: ADR\n    title: Decision\n    lifecycle: living\n    schema:\n      $ref: \"#/definitions/x\"\n      definitions:\n        x: {}\n",
                ),
            ],
            "config.yaml/kinds/adr/schema",
        ),
        (
            "a path outside the repository",
            vec![("manifest.yaml", bare.as_bytes()), ("../escape", b"x")],
            "no repository path",
        ),
    ];
    for (name, files, expected) in cases {
        let reason = Package::from_tree(&tree(&files)).expect_err(name);
        assert!(reason.contains(expected), "{name}: {reason}");
    }
}

#[test]
fn a_package_is_read_from_the_store_by_its_tree_hash() {
    let rule = module(RULE);
    let files = tree(&[
        ("manifest.yaml", manifest(GATE).as_bytes()),
        ("plugins/gate.wasm", &rule),
    ]);
    let mut store: BTreeMap<Hash, Vec<u8>> = files
        .files()
        .values()
        .map(|content| (Hash::of(content), content.clone()))
        .collect();
    store.insert(files.hash(), files.listing().into_bytes());
    let fetch = |store: &BTreeMap<Hash, Vec<u8>>| {
        let store = store.clone();
        move |hash: &Hash| store.get(hash).cloned()
    };
    let package = Package::read(&files.hash(), fetch(&store)).expect("a package");
    assert_eq!(package.hash(), files.hash());

    let module_hash = Hash::of(&rule);
    let mut lacking = store.clone();
    lacking.remove(&module_hash);
    assert_eq!(
        Package::read(&files.hash(), fetch(&lacking)).err(),
        Some(Unreadable::Missing(module_hash))
    );

    let mut forged = store.clone();
    forged.insert(module_hash, b"other bytes".to_vec());
    assert!(matches!(
        Package::read(&files.hash(), fetch(&forged)),
        Err(Unreadable::Invalid(reason)) if reason.contains("another hash")
    ));

    let unsorted = "0000000000000000000000000000000000000000000000000000000000000000  b\n\
                    0000000000000000000000000000000000000000000000000000000000000000  a\n";
    let mut disordered = store.clone();
    disordered.insert(Hash::of(unsorted.as_bytes()), unsorted.as_bytes().to_vec());
    assert!(matches!(
        Package::read(&Hash::of(unsorted.as_bytes()), fetch(&disordered)),
        Err(Unreadable::Invalid(reason)) if reason.contains("out of order")
    ));
}
