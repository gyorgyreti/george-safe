//! Kulcsszármaztatás és hitelesített titkosítás.
//!
//! - Mesterjelszó → Argon2id → burkolókulcs (KEK)
//! - Helyreállító kulcs (256 bit véletlen) → HKDF-SHA256 → burkolókulcs
//! - A széfkulcs (DEK, 256 bit) XChaCha20-Poly1305-tel burkolva
//! - A tartalom XChaCha20-Poly1305-tel titkosítva, minden mentéskor új nonce-szal

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::{b64, Error, Result};

pub type Key = Zeroizing<[u8; 32]>;

/// A legalább elvárt Argon2id-paraméterek (19 MiB, 2 kör – az OWASP ajánlása szerint).
/// Csak a crate saját tesztjei futhatnak gyengébbel.
pub const MIN_M_KIB: u32 = if cfg!(test) { 8 } else { 19 * 1024 };
pub const MIN_T: u32 = if cfg!(test) { 1 } else { 2 };

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct KdfParams {
    pub alg: String,
    /// Memória KiB-ban
    pub m_kib: u32,
    pub t: u32,
    pub p: u32,
    #[serde(with = "b64")]
    pub salt: Vec<u8>,
}

impl KdfParams {
    /// Asztali alapérték: 64 MiB, 3 kör.
    pub fn desktop() -> Self {
        Self::new(64 * 1024, 3, 1)
    }

    /// Csak tesztekhez: gyors, gyenge paraméterek.
    pub fn insecure_for_tests() -> Self {
        Self::new(256, 1, 1)
    }

    pub fn new(m_kib: u32, t: u32, p: u32) -> Self {
        Self { alg: "argon2id".into(), m_kib, t, p, salt: random_bytes(16) }
    }

    pub fn with_new_salt(&self) -> Self {
        Self { salt: random_bytes(16), ..self.clone() }
    }

    /// Mesterjelszó-cseréhez: a jelenlegi és az asztali alapérték közül az erősebb, új sóval.
    pub fn strengthened(&self) -> Self {
        let d = Self::desktop();
        if cfg!(test) {
            return self.with_new_salt();
        }
        Self::new(self.m_kib.max(d.m_kib), self.t.max(d.t), self.p.max(1))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Sealed {
    #[serde(with = "b64")]
    pub nonce: Vec<u8>,
    #[serde(with = "b64")]
    pub ct: Vec<u8>,
}

pub fn random_bytes(n: usize) -> Vec<u8> {
    let mut v = vec![0u8; n];
    OsRng.fill_bytes(&mut v);
    v
}

pub fn random_key() -> Key {
    let mut k = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(k.as_mut());
    k
}

pub fn derive_password_key(password: &str, p: &KdfParams) -> Result<Key> {
    if p.alg != "argon2id" {
        return Err(Error::Format(trf!("ismeretlen kulcsszármaztatás: {}", "unknown key derivation: {}", p.alg)));
    }
    // Ésszerűtlen (túl gyenge vagy szándékosan felfújt) paraméterek elutasítása.
    if p.m_kib < MIN_M_KIB || p.t < MIN_T || p.m_kib > 1024 * 1024 || p.t > 32 || p.p == 0 || p.p > 16 || p.salt.len() < 8 {
        return Err(Error::Format(tr!("érvénytelen kulcsszármaztatási paraméterek", "invalid key derivation parameters").into()));
    }
    let params = Params::new(p.m_kib, p.t, p.p, Some(32)).map_err(|e| Error::Format(e.to_string()))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = Zeroizing::new([0u8; 32]);
    argon
        .hash_password_into(password.as_bytes(), &p.salt, out.as_mut())
        .map_err(|e| Error::Format(e.to_string()))?;
    Ok(out)
}

pub fn derive_recovery_key(recovery: &[u8], salt: &[u8]) -> Key {
    let hk = Hkdf::<Sha256>::new(Some(salt), recovery);
    let mut out = Zeroizing::new([0u8; 32]);
    // A felirat a program régi neve, és az is marad: ettől függ a meglévő helyreállító kulcsok érvényessége.
    hk.expand(b"george-safe recovery v1", out.as_mut()).expect("32 bájt mindig érvényes HKDF-hossz");
    out
}

pub fn seal(key: &[u8; 32], plaintext: &[u8], aad: &[u8]) -> Result<Sealed> {
    let cipher = XChaCha20Poly1305::new(key.into());
    let nonce = random_bytes(24);
    let ct = cipher
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: plaintext, aad })
        .map_err(|_| Error::Crypto)?;
    Ok(Sealed { nonce, ct })
}

pub fn open(key: &[u8; 32], sealed: &Sealed, aad: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    if sealed.nonce.len() != 24 {
        return Err(Error::Format(tr!("hibás nonce-hossz", "invalid nonce length").into()));
    }
    let cipher = XChaCha20Poly1305::new(key.into());
    cipher
        .decrypt(XNonce::from_slice(&sealed.nonce), Payload { msg: &sealed.ct, aad })
        .map(Zeroizing::new)
        .map_err(|_| Error::Crypto)
}

/// A helyreállító kulcs olvasható formája: 52 base32 karakter négyes csoportokban.
pub fn encode_recovery(bytes: &[u8]) -> String {
    let s = data_encoding::BASE32_NOPAD.encode(bytes);
    s.as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect::<Vec<_>>()
        .join("-")
}

pub fn decode_recovery(s: &str) -> Result<Zeroizing<Vec<u8>>> {
    let clean: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let bytes = data_encoding::BASE32_NOPAD
        .decode(clean.as_bytes())
        .map_err(|_| Error::InvalidRecoveryKey)?;
    if bytes.len() != 32 {
        return Err(Error::InvalidRecoveryKey);
    }
    Ok(Zeroizing::new(bytes))
}
