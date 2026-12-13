//! Host services used by compiled Kyna programs.
// Generated service adapters use the same codecs as the host.
pub use serde_json::{json, Value as Data};
pub use {serde, serde_json};
pub type Error = (&'static str, String);
pub type Result<T> = std::result::Result<T, Error>;

mod database;
mod formats;
mod network;
mod sqlite;
mod static_files;
pub use database::query;
pub use formats::*;
pub use network::*;
pub use sqlite::transaction;
pub use static_files::StaticFiles;

pub fn sha256(source: &str) -> String {
    use sha2::{Digest, Sha256};
    hex_digest(&Sha256::digest(source.as_bytes()))
}

fn hex_digest(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut hex = String::with_capacity(64);
    for byte in bytes {
        write!(hex, "{byte:02x}").expect("writing a digest into a String");
    }
    hex
}

fn signing_key(key: &str) -> ring::hmac::Key {
    ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key.as_bytes())
}

pub fn hmac_sha256(key: &str, message: &str) -> String {
    hex_digest(ring::hmac::sign(&signing_key(key), message.as_bytes()).as_ref())
}

pub fn verify_hmac_sha256(key: &str, message: &str, tag: &str) -> bool {
    if tag.len() != 64 || !tag.is_ascii() {
        return false;
    }
    let mut bytes = [0; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        let pair = &tag[2 * i..2 * i + 2];
        if !pair.bytes().all(|c| c.is_ascii_hexdigit()) {
            return false;
        }
        *byte = u8::from_str_radix(pair, 16).expect("validated hex pair");
    }
    ring::hmac::verify(&signing_key(key), message.as_bytes(), &bytes).is_ok()
}

pub mod server;
