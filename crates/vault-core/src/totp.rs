//! TOTP (RFC 6238) kódok: base32 titok vagy otpauth:// URI.

use hmac::{Hmac, Mac};

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TotpSpec {
    pub secret: Vec<u8>,
    pub digits: u32,
    pub period: u64,
    pub algorithm: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TotpCode {
    pub code: String,
    /// Hátralévő másodpercek
    pub remaining: u64,
    pub period: u64,
}

pub fn parse(input: &str) -> Result<TotpSpec> {
    let input = input.trim();
    if input.is_empty() {
        return Err(Error::Invalid(tr!("Üres 2FA-kulcs.", "The 2FA key is empty.").into()));
    }
    let (secret_txt, mut digits, mut period, mut algorithm) = if input.to_lowercase().starts_with("otpauth://") {
        let u = url::Url::parse(input).map_err(|_| Error::Invalid(tr!("Hibás otpauth cím.", "Invalid otpauth address.").into()))?;
        let mut secret = String::new();
        let (mut d, mut p, mut a) = (6, 30, "SHA1".to_string());
        for (k, v) in u.query_pairs() {
            match k.to_lowercase().as_str() {
                "secret" => secret = v.to_string(),
                "digits" => d = v.parse().unwrap_or(6),
                "period" => p = v.parse().unwrap_or(30),
                "algorithm" => a = v.to_uppercase(),
                _ => {}
            }
        }
        (secret, d, p, a)
    } else {
        (input.to_string(), 6, 30, "SHA1".to_string())
    };
    let clean: String = secret_txt.chars().filter(|c| !c.is_whitespace() && *c != '-' && *c != '=').map(|c| c.to_ascii_uppercase()).collect();
    let secret = data_encoding::BASE32_NOPAD
        .decode(clean.as_bytes())
        .map_err(|_| Error::Invalid(tr!("A 2FA-kulcs nem érvényes base32 szöveg.", "The 2FA key is not valid base32 text.").into()))?;
    if secret.is_empty() {
        return Err(Error::Invalid(tr!("Üres 2FA-kulcs.", "The 2FA key is empty.").into()));
    }
    if !(6..=8).contains(&digits) {
        digits = 6;
    }
    if period == 0 || period > 300 {
        period = 30;
    }
    if !["SHA1", "SHA256", "SHA512"].contains(&algorithm.as_str()) {
        algorithm = "SHA1".into();
    }
    Ok(TotpSpec { secret, digits, period, algorithm })
}

fn hmac_digest(alg: &str, key: &[u8], msg: &[u8]) -> Vec<u8> {
    macro_rules! run {
        ($t:ty) => {{
            let mut m = <Hmac<$t> as Mac>::new_from_slice(key).expect("HMAC bármilyen kulcshosszt elfogad");
            m.update(msg);
            m.finalize().into_bytes().to_vec()
        }};
    }
    match alg {
        "SHA256" => run!(sha2::Sha256),
        "SHA512" => run!(sha2::Sha512),
        _ => run!(sha1::Sha1),
    }
}

pub fn code_at(spec: &TotpSpec, unix_secs: u64) -> TotpCode {
    let counter = unix_secs / spec.period;
    let d = hmac_digest(&spec.algorithm, &spec.secret, &counter.to_be_bytes());
    let off = (d[d.len() - 1] & 0x0f) as usize;
    let bin = ((d[off] as u32 & 0x7f) << 24) | ((d[off + 1] as u32) << 16) | ((d[off + 2] as u32) << 8) | d[off + 3] as u32;
    let code = bin % 10u32.pow(spec.digits);
    TotpCode {
        code: format!("{:0width$}", code, width = spec.digits as usize),
        remaining: spec.period - (unix_secs % spec.period),
        period: spec.period,
    }
}

pub fn current(input: &str) -> Result<TotpCode> {
    let spec = parse(input)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    Ok(code_at(&spec, now))
}
