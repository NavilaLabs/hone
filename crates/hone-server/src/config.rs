use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use hone_protocol::{check_schema, parse_yaml};
use serde_json::Value;

/// The configuration of a server.
#[derive(Debug, Clone)]
pub struct Config {
    /// The address to listen on.
    pub listen: SocketAddr,
    /// The address devices reach the server at, such as `https://hone.example.com`. Devices sign
    /// it when they log in.
    pub url: String,
    /// The directory that holds one file per tenant.
    pub data: PathBuf,
    /// The SSH public keys that may create a tenant, each `<type> <base64>`.
    pub creators: BTreeSet<String>,
}

impl Config {
    /// Reads a YAML file with the members `listen`, `url`, `data`, and `creators`. A relative
    /// `data` starts at the directory of the file.
    ///
    /// # Errors
    ///
    /// Fails with a message that names the file and the first problem.
    pub fn load(path: &Path) -> Result<Self, String> {
        let read = || {
            let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
            let document = parse_yaml(&bytes).map_err(|error| error.to_string())?;
            parse(&document, path.parent().unwrap_or(Path::new(".")))
        };
        read().map_err(|message| format!("{}: {message}", path.display()))
    }
}

fn parse(document: &Value, base: &Path) -> Result<Config, String> {
    let members = document
        .as_object()
        .ok_or("the configuration is no mapping")?;
    let known = ["listen", "url", "data", "creators"];
    if let Some(unknown) = members.keys().find(|key| !known.contains(&key.as_str())) {
        return Err(format!("`{unknown}` is unknown"));
    }
    let text = |member: &str| {
        let found = members.get(member).and_then(Value::as_str);
        found.ok_or_else(|| format!("`{member}` is missing or no text"))
    };
    let listen = text("listen")?
        .parse()
        .map_err(|_| "`listen` is no address with a port, such as 127.0.0.1:8470")?;
    let url = text("url")?;
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.ends_with('/') {
        return Err("`url` starts with https:// or http:// and ends without a slash".into());
    }
    let creators = members
        .get("creators")
        .and_then(Value::as_array)
        .ok_or("`creators` is missing or no list")?
        .iter()
        .map(|key| {
            check_schema("common.schema.json#/$defs/SshKey", key)
                .map_err(|_| format!("{key} is no SSH key without a comment"))?;
            Ok(key.as_str().unwrap_or_default().to_owned())
        })
        .collect::<Result<_, String>>()?;
    Ok(Config {
        listen,
        url: url.to_owned(),
        data: base.join(text("data")?),
        creators,
    })
}
