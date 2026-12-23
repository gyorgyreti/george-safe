//! A „kulcsok” típusú bejegyzés: kulcs-érték párok hosszú, akár többsoros értékekkel
//! (aláíró kulcsok, tokenek, tanúsítványok) és kisebb fájlokkal (pl. Android keystore).
//!
//! Az értékek a meglévő egyedi mezőkben vannak, rejtettként, ezért egy régebbi verzió is megnyitja
//! és szinkronizálja őket. A fájl egyetlen szöveges érték (névvel és base64 tartalommal), így a régi
//! verzió mentése után is ép marad.

use std::collections::HashSet;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use zeroize::Zeroizing;

use crate::model::{CustomField, Entry, FieldHistoryItem, VaultData};
use crate::{Error, Result};

pub const KIND: &str = "keys";
pub const MAX_TEXT: usize = 64 * 1024;
pub const MAX_FILE: usize = 256 * 1024;
/// Az összes kulcs és előzményük együtt. A széf minden változáskor egyben töltődik fel, és a Drive
/// ezt a feltöltési módot 5 MB-ig ajánlja (a titkosított fájl kb. harmadával nagyobb a tartalmánál).
pub const MAX_TOTAL: usize = 3 * 1024 * 1024;
pub const HISTORY_LIMIT: usize = 20;
/// Egy bejegyzés előzményeinek összmérete; a legutóbb lecserélt érték ettől függetlenül megmarad.
pub const HISTORY_BYTES: usize = 512 * 1024;

const FILE_PREFIX: &str = "data:application/x-perecix-file;name=";
const FILE_SEP: &str = ";base64,";

pub struct KeyFile {
    pub name: String,
    pub bytes: Zeroizing<Vec<u8>>,
}

/// Fájl tárolt alakja. A név százalékkódolt, a felület `decodeURIComponent`-tel olvassa.
pub fn encode_file(name: &str, bytes: &[u8]) -> String {
    let mut n = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_') {
            n.push(b as char);
        } else {
            n.push_str(&format!("%{b:02X}"));
        }
    }
    format!("{FILE_PREFIX}{n}{FILE_SEP}{}", STANDARD.encode(bytes))
}

fn decode_name(s: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut it = s.bytes();
    while let Some(b) = it.next() {
        if b == b'%' {
            let hex = [it.next()?, it.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).ok()
}

/// A tárolt értékből a fájl, ha az érték fájl.
pub fn parse_file(value: &str) -> Option<KeyFile> {
    let (name, data) = value.strip_prefix(FILE_PREFIX)?.split_once(FILE_SEP)?;
    Some(KeyFile { name: decode_name(name)?, bytes: Zeroizing::new(STANDARD.decode(data).ok()?) })
}

/// Mutatáshoz és másoláshoz: szöveges fájlnál a szöveg, bináris fájlnál a base64 alak.
pub fn display(value: &str) -> String {
    match parse_file(value) {
        Some(f) => match std::str::from_utf8(&f.bytes) {
            Ok(t) if !t.contains('\0') => t.to_string(),
            _ => STANDARD.encode(f.bytes.as_slice()),
        },
        None => value.to_string(),
    }
}

/// Mentés fájlba: az eredeti bájtok és a javasolt fájlnév.
pub fn export(name: &str, value: &str) -> KeyFile {
    parse_file(value).unwrap_or_else(|| KeyFile {
        name: format!("{}.txt", name.replace(['/', '\\', ':'], "_")),
        bytes: Zeroizing::new(value.as_bytes().to_vec()),
    })
}

/// A felületről jövő mezők rendezése és ellenőrzése. Az értékek bájtra pontosan megmaradnak.
pub fn normalize(fields: Vec<CustomField>) -> Result<Vec<CustomField>> {
    let mut out: Vec<CustomField> = Vec::with_capacity(fields.len());
    for mut f in fields {
        f.name = f.name.trim().to_string();
        f.hidden = true;
        if f.name.is_empty() && f.value.is_empty() {
            continue;
        }
        if f.name.is_empty() {
            return Err(Error::Invalid(tr!("Minden értéknek adj nevet.", "Give every value a name.").into()));
        }
        if out.iter().any(|x| x.name == f.name) {
            return Err(Error::Invalid(trf!("Ez a név kétszer szerepel: {}", "This name appears twice: {}", f.name)));
        }
        match parse_file(&f.value) {
            Some(file) if file.bytes.len() > MAX_FILE => {
                return Err(Error::Invalid(trf!("{}: a fájl túl nagy (legfeljebb 256 KB).", "{}: the file is too large (256 KB at most).", f.name)));
            }
            None if f.value.len() > MAX_TEXT => {
                return Err(Error::Invalid(trf!("{}: az érték túl hosszú (legfeljebb 64 KB).", "{}: the value is too long (64 KB at most).", f.name)));
            }
            _ => {}
        }
        out.push(f);
    }
    Ok(out)
}

fn size(e: &Entry) -> usize {
    e.custom_fields.iter().map(|f| f.value.len()).sum::<usize>() + e.field_history.iter().map(|h| h.value.len()).sum::<usize>()
}

/// Belefér-e a bejegyzés új változata a kulcsok közös keretébe.
pub fn check_total(data: &VaultData, entry: &Entry) -> Result<()> {
    let others: usize = data.entries.iter().filter(|e| e.is_keys() && e.id != entry.id).map(size).sum();
    if others + size(entry) > MAX_TOTAL {
        return Err(Error::Invalid(tr!("A kulcsok együtt túl nagyok (legfeljebb 3 MB). Törölj közülük, vagy tarts kevesebb fájlt a széfben.", "The keys are too large together (3 MB at most). Delete some, or keep fewer files in the vault.").into()));
    }
    Ok(())
}

/// Az új változatból hiányzó régi értékek az előzményekbe kerülnek (átnevezéskor nem).
/// Igazat ad, ha volt ilyen.
pub fn keep_replaced(entry: &mut Entry, old: &[CustomField], when: i64) -> bool {
    let mut added = false;
    for f in old {
        let known = f.value.is_empty() || entry.custom_fields.iter().any(|x| x.value == f.value) || entry.field_history.iter().any(|h| h.name == f.name && h.value == f.value);
        if !known {
            entry.field_history.push(FieldHistoryItem { name: f.name.clone(), value: f.value.clone(), replaced: when });
            added = true;
        }
    }
    trim_history(entry);
    added
}

/// Szinkronnál: a vesztes változat eltérő értékei és előzményei a nyertes előzményeibe.
/// Igazat ad, ha egy addig ismeretlen érték került oda.
pub fn merge_history(win: &mut Entry, lose: &Entry) -> bool {
    for h in &lose.field_history {
        if !win.field_history.iter().any(|x| x.name == h.name && x.value == h.value) {
            win.field_history.push(h.clone());
        }
    }
    keep_replaced(win, &lose.custom_fields, lose.modified)
}

/// Rendezés és vágás. A sorrend egyértelmű, így két gép ugyanarra az eredményre jut.
fn trim_history(e: &mut Entry) {
    e.field_history.sort_by(|a, b| b.replaced.cmp(&a.replaced).then_with(|| a.name.cmp(&b.name)).then_with(|| a.value.cmp(&b.value)));
    e.field_history.truncate(HISTORY_LIMIT);
    let mut seen = HashSet::new();
    let mut total = 0;
    e.field_history.retain(|h| {
        total += h.value.len();
        // Nevenként a legutóbbi régi érték mindig megmarad.
        seen.insert(h.name.clone()) || total <= HISTORY_BYTES
    });
}
