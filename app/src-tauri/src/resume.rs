//! Feloldott állapot átvitele a frissítés utáni újraindításon, hogy ne kelljen újra mesterjelszó.
//!
//! A telepítés előtt a széfkulcs a rendszer kulcstárába kerül (Windowson a Hitelesítőadat-kezelő,
//! DPAPI-val a felhasználóhoz kötve; macOS-en a kulcskarika), legfeljebb 5 percig érvényesen.
//! Az új verzió indításkor kiolvassa és azonnal törli; ha lejárt vagy nem ehhez a széfhez tartozik,
//! eldobja, és a szokásos módon kell feloldani.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// A program régi neve, és az is marad: a frissítés előtti (régi) változat ezen a néven adja át a kulcsot.
const SERVICE: &str = "George Safe frissítés";
const USER: &str = "resume";
const VALID_MS: i64 = 5 * 60 * 1000;

#[derive(Serialize, Deserialize)]
struct Token {
    vault_id: String,
    key: String,
    expires: i64,
}

fn entry() -> Option<crate::keystore::Entry> {
    crate::keystore::Entry::new(SERVICE, USER).ok()
}

pub fn save(vault_id: &str, key: &[u8]) -> Result<(), String> {
    let t = Zeroizing::new(
        serde_json::to_string(&Token { vault_id: vault_id.into(), key: STANDARD.encode(key), expires: vault_core::now_ms() + VALID_MS })
            .map_err(|e| e.to_string())?,
    );
    entry().ok_or(tr!("A kulcstár nem érhető el.", "The system keychain is not available."))?.set_password(&t).map_err(|e| e.to_string())
}

pub fn clear() {
    if let Some(e) = entry() {
        let _ = e.delete_credential();
    }
}

/// A tárolt kulcs kiolvasása és törlése. Csak érvényes, ehhez a széfhez tartozó kulcsot ad vissza.
pub fn take(vault_id: &str) -> Option<Zeroizing<Vec<u8>>> {
    let e = entry()?;
    let raw = Zeroizing::new(e.get_password().ok()?);
    let _ = e.delete_credential();
    let t: Token = serde_json::from_str(&raw).ok()?;
    let t_key = Zeroizing::new(t.key);
    if t.vault_id != vault_id || vault_core::now_ms() > t.expires {
        return None;
    }
    STANDARD.decode(t_key.as_bytes()).ok().map(Zeroizing::new)
}
