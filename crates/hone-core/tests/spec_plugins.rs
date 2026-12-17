//! The tree hash test cases of `spec/plugins.md` (`schemas/tests/tree/`): each directory is a
//! tree of files whose hash `expected.txt` names.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

fn tree_tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/tests/tree")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Every file and symbolic link below `root`, as a path relative to it joined by `/`.
fn entries(root: &Path, directory: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(directory).expect("readable directory") {
        let path = entry.expect("directory entry").path();
        let kind = std::fs::symlink_metadata(&path)
            .expect("metadata")
            .file_type();
        if kind.is_dir() {
            entries(root, &path, found);
        } else {
            let relative = path.strip_prefix(root).expect("below the root");
            let parts: Vec<&str> = relative
                .components()
                .map(|part| part.as_os_str().to_str().expect("UTF-8 path"))
                .collect();
            found.push(parts.join("/"));
        }
    }
}

fn tree_hash(root: &Path) -> String {
    let mut paths = Vec::new();
    entries(root, root, &mut paths);
    paths.sort_by(|left, right| left.as_bytes().cmp(right.as_bytes()));
    let mut listing = String::new();
    for path in paths {
        let full = root.join(&path);
        let content = if std::fs::symlink_metadata(&full)
            .expect("metadata")
            .file_type()
            .is_symlink()
        {
            let target = std::fs::read_link(&full).expect("link target");
            target.to_str().expect("UTF-8 target").as_bytes().to_vec()
        } else {
            std::fs::read(&full).expect("readable file")
        };
        listing.push_str(&format!("{}  {path}\n", hex(&Sha256::digest(&content))));
    }
    format!("sha256:{}", hex(&Sha256::digest(listing.as_bytes())))
}

#[test]
fn tree_hashes_match() {
    let expected =
        std::fs::read_to_string(tree_tests().join("expected.txt")).expect("expected.txt");
    let mut listed = Vec::new();
    for line in expected.lines() {
        let (case, hash) = line.split_once(' ').expect("`<case> <hash>`");
        assert_eq!(tree_hash(&tree_tests().join(case)), hash, "{case}");
        listed.push(case.to_owned());
    }
    let mut cases: Vec<String> = std::fs::read_dir(tree_tests())
        .expect("tree tests")
        .map(|entry| entry.expect("directory entry"))
        .filter(|entry| entry.file_type().expect("file type").is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    cases.sort();
    assert_eq!(listed, cases, "expected.txt lists every case, sorted");
}
