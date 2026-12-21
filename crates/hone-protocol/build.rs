//! Embeds every JSON Schema of the protocol under `schemas/`, except those of design-1.

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    let mut list = String::from("&[\n");
    for directory in ["", "config", "events", "state"] {
        let path = root.join(directory);
        println!("cargo::rerun-if-changed={}", path.display());
        let mut files: Vec<_> = std::fs::read_dir(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
            .map(|entry| entry.expect("directory entry").path())
            .filter(|file| file.to_string_lossy().ends_with(".schema.json"))
            .collect();
        files.sort();
        for file in files {
            let name = file.strip_prefix(&root).expect("below the root");
            writeln!(list, "    ({name:?}, include_str!({file:?})),").expect("a String");
        }
    }
    list.push(']');
    let out = std::env::var("OUT_DIR").expect("set by cargo");
    std::fs::write(Path::new(&out).join("schemas.rs"), list).expect("OUT_DIR is writable");
}
