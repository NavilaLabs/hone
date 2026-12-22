use std::collections::BTreeMap;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use hone_protocol::{Hash, check_schema};
use serde_json::Value;

/// A tree of files (`spec/plugins.md`, rules 6 and 7): the content of each file by its path
/// relative to the tree's root, with `/` between its parts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tree {
    files: BTreeMap<String, Vec<u8>>,
}

impl Tree {
    /// A tree of the given files.
    #[must_use]
    pub fn new(files: BTreeMap<String, Vec<u8>>) -> Self {
        Self { files }
    }

    /// Reads the files below a directory. A symbolic link counts as a file whose content is its
    /// target; directories themselves, modes, and times do not count.
    ///
    /// # Errors
    ///
    /// Fails when a file cannot be read or a name is not UTF-8.
    pub fn read(directory: &Path) -> io::Result<Self> {
        let mut files = BTreeMap::new();
        collect(directory, "", &mut files)?;
        Ok(Self { files })
    }

    /// The files by their paths.
    #[must_use]
    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    /// The listing: one line per file, sorted by the UTF-8 bytes of its path, with the SHA-256 of
    /// its content in lowercase hexadecimal, two spaces, and the path.
    #[must_use]
    pub fn listing(&self) -> String {
        self.files
            .iter()
            .map(|(path, content)| {
                let hash = Hash::of(content).to_string();
                format!("{}  {path}\n", &hash["sha256:".len()..])
            })
            .collect()
    }

    /// The tree hash: the hash of the listing.
    #[must_use]
    pub fn hash(&self) -> Hash {
        Hash::of(self.listing().as_bytes())
    }
}

fn collect(
    directory: &Path,
    prefix: &str,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> io::Result<()> {
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name().into_string().map_err(|name| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: the name is not UTF-8", name.display()),
            )
        })?;
        let path = format!("{prefix}{name}");
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            let target = std::fs::read_link(entry.path())?;
            files.insert(path, target.as_os_str().as_bytes().to_vec());
        } else if kind.is_dir() {
            collect(&entry.path(), &format!("{path}/"), files)?;
        } else {
            files.insert(path, std::fs::read(entry.path())?);
        }
    }
    Ok(())
}

/// Reads a listing: its files by their paths, each with the hash of its content.
///
/// # Errors
///
/// Returns why the text is no listing of repository paths in their order.
pub(crate) fn parse_listing(text: &[u8]) -> Result<BTreeMap<String, Hash>, String> {
    let text = std::str::from_utf8(text).map_err(|_| "the listing is not UTF-8".to_owned())?;
    let mut files = BTreeMap::new();
    let mut previous: Option<&str> = None;
    for line in text.split_inclusive('\n') {
        let line = line
            .strip_suffix('\n')
            .ok_or("the listing does not end with a line feed")?;
        let (digits, path) = line
            .split_once("  ")
            .ok_or_else(|| format!("`{line}` is no line of a listing"))?;
        let hash = format!("sha256:{digits}")
            .parse::<Hash>()
            .map_err(|error| error.to_string())?;
        if check_schema(
            "common.schema.json#/$defs/RepositoryPath",
            &Value::String(path.to_owned()),
        )
        .is_err()
        {
            return Err(format!("`{path}` is no repository path"));
        }
        if previous.is_some_and(|previous| previous.as_bytes() >= path.as_bytes()) {
            return Err(format!("`{path}` is out of order or repeated"));
        }
        previous = Some(path);
        files.insert(path.to_owned(), hash);
    }
    Ok(files)
}
