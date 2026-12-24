//! The "keys" type of entry: key-value pairs with long, even multi-line values
//! (signing keys, tokens, certificates) and smaller files (e.g. an Android keystore).
//!
//! The values are in the existing custom fields, as hidden ones, so an older version can open
//! and sync them too. A file is a single text value (with its name and base64 content), so it stays
//! intact even after a save by the old version.

use std::collections::HashSet;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use zeroize::Zeroizing;

use crate::model::{CustomField, Entry, FieldHistoryItem, VaultData};
use crate::{Error, Result};

pub const KIND: &str = "keys";
pub const MAX_TEXT: usize = 64 * 1024;
pub const MAX_FILE: usize = 256 * 1024;
/// All the keys and their history together. The vault is uploaded as a whole at every change, and Drive
/// recommends this way of uploading up to 5 MB (the encrypted file is about a third larger than its content).
pub const MAX_TOTAL: usize = 3 * 1024 * 1024;
pub const HISTORY_LIMIT: usize = 20;
/// Total size of an entry's history; the value replaced last is kept regardless.
pub const HISTORY_BYTES: usize = 512 * 1024;

const FILE_PREFIX: &str = "data:application/x-perecix-file;name=";
const FILE_SEP: &str = ";base64,";

pub struct KeyFile {
    pub name: String,
    pub bytes: Zeroizing<Vec<u8>>,
}

/// The stored form of a file. The name is percent-encoded, the interface reads it with `decodeURIComponent`.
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

/// The file from the stored value, if the value is a file.
pub fn parse_file(value: &str) -> Option<KeyFile> {
    let (name, data) = value.strip_prefix(FILE_PREFIX)?.split_once(FILE_SEP)?;
    Some(KeyFile { name: decode_name(name)?, bytes: Zeroizing::new(STANDARD.decode(data).ok()?) })
}

/// For showing and copying: the text of a text file, the base64 form of a binary file.
pub fn display(value: &str) -> String {
    match parse_file(value) {
        Some(f) => match std::str::from_utf8(&f.bytes) {
            Ok(t) if !t.contains('\0') => t.to_string(),
            _ => STANDARD.encode(f.bytes.as_slice()),
        },
        None => value.to_string(),
    }
}

/// Saving to a file: the original bytes and the suggested file name.
pub fn export(name: &str, value: &str) -> KeyFile {
    parse_file(value).unwrap_or_else(|| KeyFile {
        name: format!("{}.txt", name.replace(['/', '\\', ':'], "_")),
        bytes: Zeroizing::new(value.as_bytes().to_vec()),
    })
}

/// Tidies and checks the fields coming from the interface. The values are kept byte for byte.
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

/// Whether the entry's new version fits into the shared limit of the keys.
pub fn check_total(data: &VaultData, entry: &Entry) -> Result<()> {
    let others: usize = data.entries.iter().filter(|e| e.is_keys() && e.id != entry.id).map(size).sum();
    if others + size(entry) > MAX_TOTAL {
        return Err(Error::Invalid(tr!("A kulcsok együtt túl nagyok (legfeljebb 3 MB). Törölj közülük, vagy tarts kevesebb fájlt a széfben.", "The keys are too large together (3 MB at most). Delete some, or keep fewer files in the vault.").into()));
    }
    Ok(())
}

/// Old values missing from the new version go into the history (not when renamed).
/// Returns true if there was any.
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

/// When syncing: the losing version's different values and history go into the winner's history.
/// Returns true if a value not known before got there.
pub fn merge_history(win: &mut Entry, lose: &Entry) -> bool {
    for h in &lose.field_history {
        if !win.field_history.iter().any(|x| x.name == h.name && x.value == h.value) {
            win.field_history.push(h.clone());
        }
    }
    keep_replaced(win, &lose.custom_fields, lose.modified)
}

/// Sorts and trims. The order is unambiguous, so two computers get the same result.
fn trim_history(e: &mut Entry) {
    e.field_history.sort_by(|a, b| b.replaced.cmp(&a.replaced).then_with(|| a.name.cmp(&b.name)).then_with(|| a.value.cmp(&b.value)));
    e.field_history.truncate(HISTORY_LIMIT);
    let mut seen = HashSet::new();
    let mut total = 0;
    e.field_history.retain(|h| {
        total += h.value.len();
        // The latest old value of each name is always kept.
        seen.insert(h.name.clone()) || total <= HISTORY_BYTES
    });
}
