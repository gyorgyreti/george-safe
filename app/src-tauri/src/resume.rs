//! Carries the unlocked state over the restart after an update, so that the master password is not needed again.
//!
//! Before the install the vault key goes into the system's keychain (on Windows the Credential Manager,
//! bound to the user with DPAPI; on macOS the keychain), valid for 5 minutes at most.
//! The new version reads it at start and deletes it at once; if it has expired or belongs to another vault,
//! it throws it away, and unlocking goes the usual way.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const SERVICE: &str = "Perecix Safe update";
/// The entry's name before 0.9.2: updating from such a version, the key is handed over under this name.
const OLD_SERVICE: &str = "George Safe frissítés";
const USER: &str = "resume";
const VALID_MS: i64 = 5 * 60 * 1000;

#[derive(Serialize, Deserialize)]
struct Token {
    vault_id: String,
    key: String,
    expires: i64,
}

fn entry(service: &str) -> Option<crate::keystore::Entry> {
    crate::keystore::Entry::new(service, USER).ok()
}

pub fn save(vault_id: &str, key: &[u8]) -> Result<(), String> {
    let t = Zeroizing::new(
        serde_json::to_string(&Token { vault_id: vault_id.into(), key: STANDARD.encode(key), expires: vault_core::now_ms() + VALID_MS })
            .map_err(|e| e.to_string())?,
    );
    entry(SERVICE).ok_or(tr!("A kulcstár nem érhető el.", "The system keychain is not available."))?.set_password(&t).map_err(|e| e.to_string())
}

pub fn clear() {
    for e in [SERVICE, OLD_SERVICE].into_iter().filter_map(entry) {
        let _ = e.delete_credential();
    }
}

/// Reads and deletes the stored key. Returns only a valid key that belongs to this vault.
pub fn take(vault_id: &str) -> Option<Zeroizing<Vec<u8>>> {
    let raw = [SERVICE, OLD_SERVICE].into_iter().filter_map(entry).find_map(|e| e.get_password().ok()).map(Zeroizing::new);
    clear();
    let raw = raw?;
    let t: Token = serde_json::from_str(&raw).ok()?;
    let t_key = Zeroizing::new(t.key);
    if t.vault_id != vault_id || vault_core::now_ms() > t.expires {
        return None;
    }
    STANDARD.decode(t_key.as_bytes()).ok().map(Zeroizing::new)
}
