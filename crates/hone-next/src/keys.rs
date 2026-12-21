use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer as _, SigningKey};
use serde_json::{Value, json};

/// A new Ed25519 key for a device or an authority, in Base64.
pub(crate) fn generate() -> String {
    let mut secret = [0; 32];
    getrandom::fill(&mut secret).expect("the operating system provides random numbers");
    STANDARD.encode(secret)
}

fn signing(secret: &str) -> Result<SigningKey, String> {
    let bytes = STANDARD.decode(secret).ok();
    let bytes = bytes.and_then(|bytes| <[u8; 32]>::try_from(bytes).ok());
    bytes
        .map(|bytes| SigningKey::from_bytes(&bytes))
        .ok_or_else(|| "a key of this home is damaged".into())
}

pub(crate) fn public(secret: &str) -> Result<String, String> {
    Ok(STANDARD.encode(signing(secret)?.verifying_key().to_bytes()))
}

pub(crate) fn sign(secret: &str, message: &[u8]) -> Result<String, String> {
    Ok(STANDARD.encode(signing(secret)?.sign(message).to_bytes()))
}

/// The public key in a file of OpenSSH, without its comment.
pub(crate) fn ssh_public(path: &Path) -> Result<String, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut words = text.split_whitespace();
    match (words.next(), words.next()) {
        (Some(algorithm), Some(key)) if !algorithm.starts_with('-') => {
            Ok(format!("{algorithm} {key}"))
        }
        _ => Err(format!("{} is no SSH public key", path.display())),
    }
}

/// Signs with the private key beside a public one, or with the SSH agent that holds it.
pub(crate) fn ssh_sign(public: &Path, message: &[u8]) -> Result<Value, String> {
    let failed = |error: std::io::Error| format!("ssh-keygen: {error}");
    let mut child = Command::new("ssh-keygen")
        .args([
            "-q",
            "-Y",
            "sign",
            "-n",
            "hone",
            "-O",
            "hashalg=sha512",
            "-f",
        ])
        .arg(public)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    let mut input = child.stdin.take().expect("piped");
    // Where ssh-keygen ends early, its exit code says so below.
    let _ = input.write_all(message);
    drop(input);
    let output = child.wait_with_output().map_err(failed)?;
    if !output.status.success() {
        return Err("ssh-keygen did not sign".into());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let value: String = text.lines().filter(|line| !line.starts_with('-')).collect();
    let key = ssh_public(public)?;
    let algorithm = key.split(' ').next().unwrap_or_default();
    Ok(json!({ "algorithm": algorithm, "value": value }))
}
