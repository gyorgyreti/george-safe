//! George Safe mag: a széffájl formátuma, titkosítás, adatmodell, összefésülés,
//! generátor, TOTP és biztonsági ellenőrzés. Platformfüggetlen, hálózat nélkül.

pub mod audit;
pub mod crypto;
pub mod generator;
pub mod merge;
pub mod model;
pub mod totp;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crypto::{KdfParams, Key, Sealed};
pub use merge::MergeStats;
pub use model::{CustomField, Entry, GeneratorSettings, HistoryItem, SharedSettings, VaultData};

pub const FORMAT: &str = "george-safe";
pub const VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Hibás mesterjelszó.")]
    WrongPassword,
    #[error("Hibás helyreállító kulcs.")]
    InvalidRecoveryKey,
    #[error("A széf nem fejthető vissza (sérült fájl vagy hibás kulcs).")]
    Crypto,
    #[error("A széffájl formátuma hibás: {0}")]
    Format(String),
    #[error("{0}")]
    Invalid(String),
    #[error("A két széf nem ugyanaz (más azonosító), nem fésülhetők össze.")]
    DifferentVault,
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// base64 szerializálás bájtsorokhoz.
pub(crate) mod b64 {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&STANDARD.encode(v))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        STANDARD.decode(s.as_bytes()).map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecoveryWrap {
    #[serde(with = "b64")]
    pub salt: Vec<u8>,
    pub wrapped: Sealed,
}

/// A széffájl fejléce: a burkolt széfkulcsok és a paraméterek. Titkot nem tartalmaz.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Header {
    pub format: String,
    pub version: u32,
    pub vault_id: String,
    pub kdf: KdfParams,
    /// A mesterjelszóval burkolt széfkulcs
    pub wrapped_key: Sealed,
    /// A helyreállító kulccsal burkolt széfkulcs (opcionális)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<RecoveryWrap>,
    /// A mesterjelszó (és a burkolás) utolsó változásának ideje
    pub key_changed: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct FileDoc {
    #[serde(flatten)]
    header: Header,
    payload: Sealed,
}

fn wrap_aad(vault_id: &str, kind: &str) -> Vec<u8> {
    format!("{FORMAT}/v{VERSION}/{vault_id}/{kind}").into_bytes()
}

/// Egy feloldott széf a memóriában.
pub struct Vault {
    header: Header,
    key: Key,
    pub data: VaultData,
}

impl Drop for Vault {
    fn drop(&mut self) {
        self.data.wipe();
    }
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault").field("vault_id", &self.header.vault_id).field("entries", &self.data.entries.len()).finish()
    }
}

/// Fejléc kiolvasása feloldás nélkül (pl. hogy van-e helyreállító kulcs).
pub fn read_header(bytes: &[u8]) -> Result<Header> {
    let doc: FileDoc = serde_json::from_slice(bytes).map_err(|e| Error::Format(e.to_string()))?;
    check_header(&doc.header)?;
    Ok(doc.header)
}

fn check_header(h: &Header) -> Result<()> {
    if h.format != FORMAT {
        return Err(Error::Format("ez nem George Safe széf".into()));
    }
    if h.version > VERSION {
        return Err(Error::Format("a széfet a program újabb verziója készítette".into()));
    }
    Ok(())
}

impl Vault {
    pub fn create(password: &str, kdf: KdfParams) -> Result<Self> {
        if password.is_empty() {
            return Err(Error::Invalid("A mesterjelszó nem lehet üres.".into()));
        }
        let vault_id = uuid::Uuid::new_v4().to_string();
        let key = crypto::random_key();
        let kek = crypto::derive_password_key(password, &kdf)?;
        let wrapped_key = crypto::seal(&kek, key.as_ref(), &wrap_aad(&vault_id, "pw"))?;
        let header = Header {
            format: FORMAT.into(),
            version: VERSION,
            vault_id,
            kdf,
            wrapped_key,
            recovery: None,
            key_changed: now_ms(),
        };
        Ok(Self { header, key, data: VaultData::default() })
    }

    pub fn open(bytes: &[u8], password: &str) -> Result<Self> {
        let doc: FileDoc = serde_json::from_slice(bytes).map_err(|e| Error::Format(e.to_string()))?;
        check_header(&doc.header)?;
        let kek = crypto::derive_password_key(password, &doc.header.kdf)?;
        let key = unwrap_key(&kek, &doc.header.wrapped_key, &wrap_aad(&doc.header.vault_id, "pw")).map_err(|_| Error::WrongPassword)?;
        let data = decrypt_payload(&key, &doc)?;
        Ok(Self { header: doc.header, key, data })
    }

    /// Feloldás helyreállító kulccsal; utána érdemes új mesterjelszót beállítani.
    pub fn open_with_recovery(bytes: &[u8], recovery: &str) -> Result<Self> {
        let doc: FileDoc = serde_json::from_slice(bytes).map_err(|e| Error::Format(e.to_string()))?;
        check_header(&doc.header)?;
        let rw = doc.header.recovery.clone().ok_or(Error::InvalidRecoveryKey)?;
        let raw = crypto::decode_recovery(recovery)?;
        let kek = crypto::derive_recovery_key(&raw, &rw.salt);
        let key = unwrap_key(&kek, &rw.wrapped, &wrap_aad(&doc.header.vault_id, "recovery")).map_err(|_| Error::InvalidRecoveryKey)?;
        let data = decrypt_payload(&key, &doc)?;
        Ok(Self { header: doc.header, key, data })
    }

    /// Feloldás egy korábban (pl. az OS kulcstárában) eltett széfkulccsal.
    pub fn open_with_key(bytes: &[u8], raw_key: &[u8]) -> Result<Self> {
        let doc: FileDoc = serde_json::from_slice(bytes).map_err(|e| Error::Format(e.to_string()))?;
        check_header(&doc.header)?;
        if raw_key.len() != 32 {
            return Err(Error::Crypto);
        }
        let mut key = Zeroizing::new([0u8; 32]);
        key.copy_from_slice(raw_key);
        let data = decrypt_payload(&key, &doc)?;
        Ok(Self { header: doc.header, key, data })
    }

    /// A széfkulcs nyers bájtjai (csak a gyors feloldáshoz, az OS kulcstárába).
    pub fn export_key(&self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(self.key.to_vec())
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    pub fn vault_id(&self) -> &str {
        &self.header.vault_id
    }

    pub fn has_recovery(&self) -> bool {
        self.header.recovery.is_some()
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let plain = Zeroizing::new(serde_json::to_vec(&self.data).map_err(|e| Error::Format(e.to_string()))?);
        let payload = crypto::seal(&self.key, &plain, &wrap_aad(&self.header.vault_id, "data"))?;
        let doc = FileDoc { header: self.header.clone(), payload };
        serde_json::to_vec_pretty(&doc).map_err(|e| Error::Format(e.to_string()))
    }

    pub fn verify_password(&self, password: &str) -> bool {
        crypto::derive_password_key(password, &self.header.kdf)
            .and_then(|kek| unwrap_key(&kek, &self.header.wrapped_key, &wrap_aad(&self.header.vault_id, "pw")))
            .map(|k| k.as_ref() == self.key.as_ref())
            .unwrap_or(false)
    }

    pub fn change_password(&mut self, new_password: &str) -> Result<()> {
        if new_password.is_empty() {
            return Err(Error::Invalid("A mesterjelszó nem lehet üres.".into()));
        }
        let kdf = self.header.kdf.with_new_salt();
        let kek = crypto::derive_password_key(new_password, &kdf)?;
        self.header.wrapped_key = crypto::seal(&kek, self.key.as_ref(), &wrap_aad(&self.header.vault_id, "pw"))?;
        self.header.kdf = kdf;
        self.header.key_changed = now_ms();
        Ok(())
    }

    /// Új helyreállító kulcs; a régi ezzel érvénytelen. A visszaadott szöveget egyszer kell megmutatni.
    pub fn create_recovery_key(&mut self) -> Result<String> {
        let raw = Zeroizing::new(crypto::random_bytes(32));
        let salt = crypto::random_bytes(16);
        let kek = crypto::derive_recovery_key(&raw, &salt);
        let wrapped = crypto::seal(&kek, self.key.as_ref(), &wrap_aad(&self.header.vault_id, "recovery"))?;
        self.header.recovery = Some(RecoveryWrap { salt, wrapped });
        self.header.key_changed = now_ms();
        Ok(crypto::encode_recovery(&raw))
    }

    pub fn remove_recovery_key(&mut self) {
        self.header.recovery = None;
        self.header.key_changed = now_ms();
    }

    /// Egy másik (pl. a Drive-ról letöltött) változat összefésülése ebbe.
    pub fn merge_from(&mut self, remote_bytes: &[u8]) -> Result<MergeStats> {
        let doc: FileDoc = serde_json::from_slice(remote_bytes).map_err(|e| Error::Format(e.to_string()))?;
        check_header(&doc.header)?;
        if doc.header.vault_id != self.header.vault_id {
            return Err(Error::DifferentVault);
        }
        let remote = decrypt_payload(&self.key, &doc)?;
        let (merged, stats) = merge::merge(&self.data, &remote);
        self.data = merged;
        // A mesterjelszót utoljára módosító gép fejléce nyer (a széfkulcs ugyanaz).
        if doc.header.key_changed > self.header.key_changed {
            self.header = doc.header;
        }
        Ok(stats)
    }

    pub fn header_changed_since(&self, other: &Header) -> bool {
        self.header.key_changed != other.key_changed
    }
}

fn unwrap_key(kek: &[u8; 32], sealed: &Sealed, aad: &[u8]) -> Result<Key> {
    let raw = crypto::open(kek, sealed, aad)?;
    if raw.len() != 32 {
        return Err(Error::Crypto);
    }
    let mut key = Zeroizing::new([0u8; 32]);
    key.copy_from_slice(&raw);
    Ok(key)
}

fn decrypt_payload(key: &[u8; 32], doc: &FileDoc) -> Result<VaultData> {
    let plain = crypto::open(key, &doc.payload, &wrap_aad(&doc.header.vault_id, "data"))?;
    serde_json::from_slice(&plain).map_err(|e| Error::Format(e.to_string()))
}

/// CSV export (titkosítatlan!). Oszlopok: name,url,username,password,totp,notes,tags
pub fn export_csv(data: &VaultData) -> String {
    fn q(s: &str) -> String {
        let needs = s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r');
        if needs {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    }
    let mut out = String::from("name,url,username,password,totp,notes,tags\n");
    for e in data.active() {
        out.push_str(&[
            q(&e.title),
            q(e.urls.first().map(String::as_str).unwrap_or("")),
            q(&e.username),
            q(&e.password),
            q(&e.totp),
            q(&e.notes),
            q(&e.tags.join(";")),
        ]
        .join(","));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests;
