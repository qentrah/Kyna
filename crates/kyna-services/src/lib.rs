//! Host services used by compiled Kyna programs.
pub use serde_json::{json, Value as Data};
pub type Error = (&'static str, String);
pub type Result<T> = std::result::Result<T, Error>;

mod database;
mod formats;
mod network;
pub use database::query;
pub use formats::*;
pub use network::*;

pub fn sha256(source: &str) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write;
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(source.as_bytes()) {
        write!(hex, "{byte:02x}").expect("writing a digest into a String");
    }
    hex
}

pub mod server;
