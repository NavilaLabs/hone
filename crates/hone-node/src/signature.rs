use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, VerifyingKey};
use hone_protocol::Event;
use serde_json::Value;
use ssh_key::encoding::{Decode, Decoder};
use ssh_key::{Algorithm, HashAlg, PublicKey, SshSig};

const NAMESPACE: &str = "hone";
const SMALLEST_RSA: usize = 3072;
const USER_PRESENT: u8 = 1;

/// Whether a signature of a device or authority key over a message verifies. Key and signature
/// are in the Base64 of the protocol.
#[must_use]
pub fn verify_device(key: &str, message: &[u8], signature: &str) -> bool {
    let bytes = |text: &str| STANDARD.decode(text).ok();
    let key = bytes(key)
        .and_then(|key| key.try_into().ok())
        .and_then(|key| VerifyingKey::from_bytes(&key).ok());
    let signature = bytes(signature).and_then(|bytes| Signature::from_slice(&bytes).ok());
    // Strict: other verifiers disagree about keys of small order, and nodes must not.
    key.zip(signature)
        .is_some_and(|(key, signature)| key.verify_strict(message, &signature).is_ok())
}

/// The SSH key, in the form of the protocol, whose signature an event carries, or `None` where it
/// carries none that verifies. Whether the key belongs to an account is not checked.
#[must_use]
pub fn signer(event: &Event) -> Option<String> {
    let signature = event.document()["signatures"].get("account")?;
    verify_account(signature, &event.signed_message()).ok()
}

/// Verifies the member `account` of an event's signatures and returns the SSH key that signed, in
/// the form of the protocol.
pub(crate) fn verify_account(signature: &Value, message: &[u8]) -> Result<String, String> {
    let text = |member: &str| signature[member].as_str().unwrap_or_default();
    let blob = STANDARD
        .decode(text("value"))
        .map_err(|error| error.to_string())?;
    let signature = decode(&blob).map_err(|error| error.to_string())?;
    let key = PublicKey::from(signature.public_key().clone());
    if signature.hash_alg() != HashAlg::Sha512 {
        return Err("the hash algorithm is not sha512".into());
    }
    let written = key.to_openssh().map_err(|error| error.to_string())?;
    if written.split(' ').next() != Some(text("algorithm")) {
        return Err("the algorithm is not the type of the key".into());
    }
    match signature.signature().algorithm() {
        Algorithm::Rsa {
            hash: Some(HashAlg::Sha512),
        } => {}
        Algorithm::Rsa { .. } => return Err("an RSA signature must be rsa-sha2-512".into()),
        // A flag byte and a counter of four bytes follow the signature.
        Algorithm::SkEd25519 => {
            let bytes = signature.signature_bytes();
            let flags = bytes.len().checked_sub(5).map_or(0, |index| bytes[index]);
            if flags & USER_PRESENT == 0 {
                return Err("nobody touched the security key".into());
            }
        }
        _ => {}
    }
    key.verify(NAMESPACE, message, &signature)
        .map_err(|error| error.to_string())?;
    Ok(written)
}

fn decode(blob: &[u8]) -> ssh_key::Result<SshSig> {
    let mut decoder = Decoder::from_bytes(blob)?;
    let signature = SshSig::decode(&mut decoder)?;
    Ok(decoder.finish(signature)?)
}

/// Checks that a text of the form `<type> <base64>` is a key an account may have.
pub(crate) fn check_key(text: &str) -> Result<(), String> {
    let key = PublicKey::from_openssh(text).map_err(|error| error.to_string())?;
    if key.to_openssh().ok().as_deref() != Some(text) {
        return Err("the key is not written in its one form".into());
    }
    if let Some(rsa) = key.key_data().rsa() {
        let bits = rsa.key_size() as usize;
        if bits < SMALLEST_RSA {
            return Err(format!("an RSA key of {bits} bits is too short"));
        }
    }
    Ok(())
}
