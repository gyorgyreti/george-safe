//! Perecix Safe mag: a széffájl formátuma, titkosítás, adatmodell, összefésülés,
//! generátor, TOTP és biztonsági ellenőrzés. Platformfüggetlen, hálózat nélkül.

#[macro_use]
pub mod lang;

pub mod audit;
pub mod autofill;
pub mod crypto;
pub mod generator;
pub mod importer;
pub mod keys;
pub mod merge;
pub mod model;
pub mod totp;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crypto::{KdfParams, Key, Sealed};
pub use merge::MergeStats;
pub use model::{CustomField, Entry, FieldHistoryItem, GeneratorSettings, HistoryItem, SharedSettings, VaultData};

/// A program régi neve, és az is marad: a meglévő széffájlokban ez áll.
pub const FORMAT: &str = "george-safe";
pub const VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}", tr!("Hibás mesterjelszó.", "Wrong master password."))]
    WrongPassword,
    #[error("{}", tr!("Hibás helyreállító kulcs.", "Wrong recovery key."))]
    InvalidRecoveryKey,
    #[error("{}", tr!("A széf nem fejthető vissza (sérült vagy módosított fájl, vagy hibás kulcs).", "The vault can't be decrypted (damaged or modified file, or wrong key)."))]
    Crypto,
    #[error("{prefix}: {0}", prefix = tr!("A széffájl formátuma hibás", "The vault file format is invalid"))]
    Format(String),
    #[error("{0}")]
    Invalid(String),
    #[error("{}", tr!("A két széf nem ugyanaz (más azonosító), nem fésülhetők össze.", "The two vaults are not the same (different identifiers) and can't be merged."))]
    DifferentVault,
    #[error("{}", tr!("A mesterjelszó egy másik gépen megváltozott: add meg az újat.", "The master password was changed on another computer. Enter the new one."))]
    KeyRotated,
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

/// A széffájl fejléce: a burkolt széfkulcsok és a paraméterek. Titkot nem tartalmaz, de a
/// teljes fejléc a tartalom hitelesített kiegészítő adata (AAD), így nem módosítható észrevétlenül.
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
    /// A mesterjelszó (és a széfkulcs) utolsó változásának ideje
    pub key_changed: i64,
    /// A helyreállító kulcs utolsó változásának ideje
    #[serde(default)]
    pub recovery_changed: i64,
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

/// A tartalom AAD-ja: a teljes fejléc kanonikus alakja.
fn payload_aad(h: &Header) -> Vec<u8> {
    let mut aad = wrap_aad(&h.vault_id, "data");
    aad.push(0);
    aad.extend_from_slice(&serde_json::to_vec(h).expect("a fejléc mindig szerializálható"));
    aad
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

/// Az összefésülés eredménye.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MergeOutcome {
    pub stats: MergeStats,
    /// Változott-e a helyi állapot (adat vagy fejléc), azaz kell-e helyben menteni
    pub local_changed: bool,
    /// Van-e a helyi oldalon olyan, ami a távoliból hiányzik (fel kell tölteni)
    pub remote_outdated: bool,
}

/// Fejléc kiolvasása feloldás nélkül (pl. hogy van-e helyreállító kulcs).
pub fn read_header(bytes: &[u8]) -> Result<Header> {
    Ok(parse(bytes)?.header)
}

fn parse(bytes: &[u8]) -> Result<FileDoc> {
    let doc: FileDoc = serde_json::from_slice(bytes).map_err(|e| Error::Format(e.to_string()))?;
    if doc.header.format != FORMAT {
        return Err(Error::Format(tr!("ez nem Perecix Safe széf", "this is not a Perecix Safe vault").into()));
    }
    if doc.header.version > VERSION {
        return Err(Error::Format(tr!("a széfet a program újabb verziója készítette", "the vault was made by a newer version of the app").into()));
    }
    Ok(doc)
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
    let plain = crypto::open(key, &doc.payload, &payload_aad(&doc.header))?;
    serde_json::from_slice(&plain).map_err(|e| Error::Format(e.to_string()))
}

/// A mesterjelszóból a burkolókulcs (lassú: Argon2id). Zár nélkül, külön szálon hívandó.
pub fn derive_password_kek(password: &str, kdf: &KdfParams) -> Result<Key> {
    crypto::derive_password_key(password, kdf)
}

/// Ellenőrzi a mesterjelszót egy fejléc ellen; helyes jelszónál a széfkulcsot adja (lassú).
pub fn check_password(header: &Header, password: &str) -> Result<Key> {
    let kek = crypto::derive_password_key(password, &header.kdf)?;
    unwrap_key(&kek, &header.wrapped_key, &wrap_aad(&header.vault_id, "pw")).map_err(|_| Error::WrongPassword)
}

impl Vault {
    pub fn create(password: &str, kdf: KdfParams) -> Result<Self> {
        if password.is_empty() {
            return Err(Error::Invalid(tr!("A mesterjelszó nem lehet üres.", "The master password can't be empty.").into()));
        }
        let vault_id = uuid::Uuid::new_v4().to_string();
        let key = crypto::random_key();
        let kek = crypto::derive_password_key(password, &kdf)?;
        let wrapped_key = crypto::seal(&kek, key.as_ref(), &wrap_aad(&vault_id, "pw"))?;
        let now = now_ms();
        let header = Header {
            format: FORMAT.into(),
            version: VERSION,
            vault_id,
            kdf,
            wrapped_key,
            recovery: None,
            key_changed: now,
            recovery_changed: now,
        };
        Ok(Self { header, key, data: VaultData::default() })
    }

    pub fn open(bytes: &[u8], password: &str) -> Result<Self> {
        let doc = parse(bytes)?;
        let key = check_password(&doc.header, password)?;
        let data = decrypt_payload(&key, &doc)?;
        Ok(Self { header: doc.header, key, data })
    }

    /// Feloldás helyreállító kulccsal; utána új mesterjelszót kell beállítani.
    pub fn open_with_recovery(bytes: &[u8], recovery: &str) -> Result<Self> {
        let doc = parse(bytes)?;
        let rw = doc.header.recovery.clone().ok_or(Error::InvalidRecoveryKey)?;
        let raw = crypto::decode_recovery(recovery)?;
        let kek = crypto::derive_recovery_key(&raw, &rw.salt);
        let key = unwrap_key(&kek, &rw.wrapped, &wrap_aad(&doc.header.vault_id, "recovery")).map_err(|_| Error::InvalidRecoveryKey)?;
        let data = decrypt_payload(&key, &doc)?;
        Ok(Self { header: doc.header, key, data })
    }

    /// Feloldás egy korábban (pl. az OS kulcstárában) eltett széfkulccsal.
    pub fn open_with_key(bytes: &[u8], raw_key: &[u8]) -> Result<Self> {
        let doc = parse(bytes)?;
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

    /// Igaz, ha a megadott kulcs ennek a széfnek a jelenlegi kulcsa.
    pub fn key_matches(&self, key: &[u8; 32]) -> bool {
        use subtle_eq::ct_eq;
        ct_eq(key, &self.key)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let plain = Zeroizing::new(serde_json::to_vec(&self.data).map_err(|e| Error::Format(e.to_string()))?);
        let payload = crypto::seal(&self.key, &plain, &payload_aad(&self.header))?;
        let doc = FileDoc { header: self.header.clone(), payload };
        serde_json::to_vec_pretty(&doc).map_err(|e| Error::Format(e.to_string()))
    }

    pub fn verify_password(&self, password: &str) -> bool {
        check_password(&self.header, password).map(|k| self.key_matches(&k)).unwrap_or(false)
    }

    /// A mesterjelszó cseréjéhez használandó (erősített) paraméterek.
    pub fn kdf_for_change(&self) -> KdfParams {
        self.header.kdf.strengthened()
    }

    /// Mesterjelszó-csere egy előre (zár nélkül) kiszámolt burkolókulccsal.
    /// Új széfkulcs készül, így a régi jelszó a régi fájlokkal sem nyitja az új tartalmat.
    /// A helyreállító kulcs ilyenkor érvényét veszti (újat kell készíteni).
    pub fn apply_password_change(&mut self, kek: &Key, kdf: KdfParams) -> Result<()> {
        let new_key = crypto::random_key();
        let wrapped_key = crypto::seal(kek, new_key.as_ref(), &wrap_aad(&self.header.vault_id, "pw"))?;
        let now = now_ms();
        self.key = new_key;
        self.header.kdf = kdf;
        self.header.wrapped_key = wrapped_key;
        self.header.key_changed = now;
        if self.header.recovery.take().is_some() {
            self.header.recovery_changed = now;
        }
        Ok(())
    }

    pub fn change_password(&mut self, new_password: &str) -> Result<()> {
        if new_password.is_empty() {
            return Err(Error::Invalid(tr!("A mesterjelszó nem lehet üres.", "The master password can't be empty.").into()));
        }
        let kdf = self.kdf_for_change();
        let kek = crypto::derive_password_key(new_password, &kdf)?;
        self.apply_password_change(&kek, kdf)
    }

    /// Új helyreállító kulcs; a régi ezzel érvénytelen. A visszaadott szöveget egyszer kell megmutatni.
    pub fn create_recovery_key(&mut self) -> Result<String> {
        let raw = Zeroizing::new(crypto::random_bytes(32));
        let salt = crypto::random_bytes(16);
        let kek = crypto::derive_recovery_key(&raw, &salt);
        let wrapped = crypto::seal(&kek, self.key.as_ref(), &wrap_aad(&self.header.vault_id, "recovery"))?;
        self.header.recovery = Some(RecoveryWrap { salt, wrapped });
        self.header.recovery_changed = now_ms();
        Ok(crypto::encode_recovery(&raw))
    }

    pub fn remove_recovery_key(&mut self) {
        self.header.recovery = None;
        self.header.recovery_changed = now_ms();
    }

    /// Egy másik (pl. a Drive-ról letöltött) változat összefésülése ebbe.
    ///
    /// A távoli fejlécet a tartalom AAD-ja hitelesíti, ezért csak sértetlen fejléc fogadható el.
    /// Ha a távoli fájl más széfkulccsal készült (egy másik gépen megváltozott a mesterjelszó),
    /// `KeyRotated` hibát ad: ilyenkor az `adopt_rotated` kell az új jelszóval.
    pub fn merge_from(&mut self, remote_bytes: &[u8]) -> Result<MergeOutcome> {
        let doc = parse(remote_bytes)?;
        if doc.header.vault_id != self.header.vault_id {
            return Err(Error::DifferentVault);
        }
        let mut remote = match decrypt_payload(&self.key, &doc) {
            Ok(d) => d,
            Err(Error::Crypto) if doc.header.key_changed > self.header.key_changed => return Err(Error::KeyRotated),
            Err(e) => return Err(e),
        };
        let before_header = self.header.clone();
        let (merged, stats) = merge::merge(&self.data, &remote);
        let data_changed = merged != self.data;
        let remote_outdated = merged != remote;
        remote.wipe();
        let mut old = std::mem::replace(&mut self.data, merged);
        old.wipe();

        // A jelszóburok és a helyreállító burok külön-külön: a később módosított nyer.
        // Ugyanazzal a széfkulccsal készült, ezt a sikeres visszafejtés igazolja.
        let h = doc.header;
        if h.key_changed > self.header.key_changed {
            self.header.kdf = h.kdf.clone();
            self.header.wrapped_key = h.wrapped_key.clone();
            self.header.key_changed = h.key_changed;
        }
        if h.recovery_changed > self.header.recovery_changed {
            self.header.recovery = h.recovery.clone();
            self.header.recovery_changed = h.recovery_changed;
        }
        let header_changed = self.header != before_header;
        let header_outdated = self.header != h;
        Ok(MergeOutcome { stats, local_changed: data_changed || header_changed, remote_outdated: remote_outdated || header_outdated })
    }

    /// Ha egy másik gépen megváltozott a mesterjelszó (új széfkulcs): a távoli széf megnyitása
    /// az új jelszóval, és a helyi (még fel nem töltött) változások átvétele bele.
    pub fn adopt_rotated(&self, remote_bytes: &[u8], new_password: &str) -> Result<(Vault, MergeOutcome)> {
        let mut remote = Vault::open(remote_bytes, new_password)?;
        if remote.header.vault_id != self.header.vault_id {
            return Err(Error::DifferentVault);
        }
        let (merged, stats) = merge::merge(&self.data, &remote.data);
        let remote_outdated = merged != remote.data;
        let mut old = std::mem::replace(&mut remote.data, merged);
        old.wipe();
        Ok((remote, MergeOutcome { stats, local_changed: true, remote_outdated }))
    }
}

mod subtle_eq {
    /// Állandó idejű összehasonlítás.
    pub fn ct_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
        let mut d = 0u8;
        for i in 0..32 {
            d |= a[i] ^ b[i];
        }
        d == 0
    }
}

/// CSV export (titkosítatlan!). Oszlopok: name,url,username,password,totp,notes,tags
/// A kulcsok típusú elemek kimaradnak: az értékeik ebben a formában nem férnek el.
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
    for e in data.active().filter(|e| !e.is_keys()) {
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
