//! The secrets behind sessions and links. Only their SHA-256 is stored, so
//! reading the database gives nobody a way in.

use sha2::{Digest, Sha256};

/// 32 random bytes from the operating system.
pub(super) fn random() -> [u8; 32] {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).expect("the operating system gives no random bytes");
    bytes
}

/// A new token, safe in an address and in a cookie.
pub(super) fn new() -> String {
    random().iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(super) fn digest(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}
