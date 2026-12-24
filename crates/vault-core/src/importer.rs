//! Import from other password managers: KeePass (KDBX and CSV), Bitwarden (JSON and CSV),
//! 1Password (CSV), Chrome, Edge, Firefox (CSV), LastPass (CSV) and Perecix Safe's own CSV.
//!
//! The format is recognised from the file's content (for CSV from the header row). The result is
//! a list of new `Entry` items; putting them into the vault is up to [`plan`] and [`VaultData::import`].

use std::collections::HashSet;

use serde::Serialize;

use crate::model::{CustomField, Entry, VaultData};
use crate::{Error, Result};

/// The kind of the file by its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// KeePass database: a password is needed to open it
    Kdbx,
    Json,
    Csv,
}

const KDBX_SIG1: [u8; 4] = [0x03, 0xd9, 0xa2, 0x9a];

pub fn detect(bytes: &[u8]) -> Kind {
    if bytes.len() >= 4 && bytes[..4] == KDBX_SIG1 {
        return Kind::Kdbx;
    }
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(64)]);
    let t = text.trim_start_matches('\u{feff}').trim_start();
    if t.starts_with('{') || t.starts_with('[') {
        Kind::Json
    } else {
        Kind::Csv
    }
}

/// The entries read and the name of the recognised source (e.g. "Bitwarden (CSV)").
#[derive(Debug, Default)]
pub struct Parsed {
    pub source: String,
    pub entries: Vec<Entry>,
}

pub fn parse(bytes: &[u8], password: Option<&str>) -> Result<Parsed> {
    match detect(bytes) {
        Kind::Kdbx => parse_kdbx(bytes, password.unwrap_or("")),
        Kind::Json => parse_json(&decode_text(bytes)),
        Kind::Csv => parse_csv(&decode_text(bytes)),
    }
}

fn decode_text(bytes: &[u8]) -> String {
    let s = String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| {
        // Older Windows exports (e.g. KeePass 1) are often Windows-1250/1252: taken over byte by byte.
        bytes.iter().map(|&b| b as char).collect()
    });
    s.trim_start_matches('\u{feff}').to_string()
}

fn new_entry(title: &str) -> Entry {
    let mut e = Entry::new(title.trim());
    // Imported entries do not go on the tab: a list of several hundred would flood it.
    e.on_tab = false;
    e
}

/// The title if the source has none: the host of the web address, or else the user name.
fn fallback_title(e: &mut Entry) {
    if !e.title.trim().is_empty() {
        return;
    }
    if let Some(u) = e.urls.first() {
        let host = url::Url::parse(u)
            .ok()
            .and_then(|x| x.host_str().map(str::to_string))
            .or_else(|| url::Url::parse(&format!("https://{u}")).ok().and_then(|x| x.host_str().map(str::to_string)));
        if let Some(h) = host {
            e.title = h.trim_start_matches("www.").to_string();
            return;
        }
    }
    e.title = if e.username.is_empty() { tr!("Névtelen", "Untitled").into() } else { e.username.clone() };
}

fn finish(mut e: Entry) -> Option<Entry> {
    e.urls = e.urls.into_iter().map(|u| u.trim().to_string()).filter(|u| !u.is_empty()).collect();
    e.urls.dedup();
    let mut tags: Vec<String> = e.tags.into_iter().map(|t| t.trim().trim_start_matches('#').to_string()).filter(|t| !t.is_empty()).collect();
    tags.sort();
    tags.dedup();
    e.tags = tags;
    e.totp = e.totp.trim().to_string();
    if !e.totp.is_empty() && crate::totp::parse(&e.totp).is_err() {
        // Invalid 2FA key: it must not get lost, but it must not stop the save either.
        e.custom_fields.push(CustomField { name: tr!("2FA (importált)", "2FA (imported)").into(), value: std::mem::take(&mut e.totp), hidden: true });
    }
    fallback_title(&mut e);
    let empty = e.username.is_empty() && e.password.is_empty() && e.urls.is_empty() && e.notes.trim().is_empty() && e.custom_fields.is_empty();
    if empty {
        None
    } else {
        Some(e)
    }
}

// ---------------------------------------------------------------------------
// KeePass KDBX
// ---------------------------------------------------------------------------

fn parse_kdbx(bytes: &[u8], password: &str) -> Result<Parsed> {
    use keepass::{Database, DatabaseKey};
    if password.is_empty() {
        return Err(Error::Invalid(tr!("A KeePass-adatbázis megnyitásához add meg a jelszavát.", "Enter the password of the KeePass database to open it.").into()));
    }
    let db = Database::parse(bytes, DatabaseKey::new().with_password(password)).map_err(|e| {
        let msg = e.to_string().to_lowercase();
        if msg.contains("key") || msg.contains("hmac") || msg.contains("credential") || msg.contains("password") {
            Error::Invalid(tr!("Hibás jelszó, vagy a KeePass-adatbázishoz kulcsfájl is kell (az nem támogatott).", "Wrong password, or the KeePass database also needs a key file (not supported).").into())
        } else {
            Error::Invalid(trf!("A KeePass-fájl nem olvasható: {e}", "Can't read the KeePass file: {e}"))
        }
    })?;
    let bin = db.recycle_bin().map(|g| g.id());
    let root = db.root().id();
    let mut out = vec![];
    for en in db.iter_all_entries() {
        // Group path without the root; the ones in the Recycle Bin are left out.
        let mut path = vec![];
        let mut in_bin = false;
        let mut gid = Some(en.parent().id());
        while let Some(gr) = gid.and_then(|id| db.group(id)) {
            if Some(gr.id()) == bin {
                in_bin = true;
                break;
            }
            if gr.id() != root {
                path.push(gr.name.clone());
            }
            gid = gr.parent().map(|p| p.id());
        }
        if in_bin {
            continue;
        }
        path.reverse();
        let get = |k: &str| en.get(k).unwrap_or("").to_string();
        let mut e = new_entry(&get("Title"));
        e.username = get("UserName");
        e.password = get("Password");
        e.urls = vec![get("URL")];
        e.notes = get("Notes");
        e.totp = en.get("otp").or_else(|| en.get("TOTP Seed")).unwrap_or("").to_string();
        e.tags = en.tags.clone();
        if !path.is_empty() {
            e.tags.push(path.join("/"));
        }
        let mut keys: Vec<&String> = en.fields.keys().collect();
        keys.sort();
        for k in keys {
            if ["Title", "UserName", "Password", "URL", "Notes", "otp", "TOTP Seed", "TOTP Settings"].contains(&k.as_str()) {
                continue;
            }
            let v = en.fields[k].get().to_string();
            if v.is_empty() {
                continue;
            }
            if k.starts_with("KP2A_URL") || k.starts_with("URL_") {
                e.urls.push(v);
                continue;
            }
            e.custom_fields.push(CustomField { name: k.clone(), hidden: en.fields[k].is_protected(), value: v });
        }
        if let Some(e) = finish(e) {
            out.push(e);
        }
    }
    Ok(Parsed { source: "KeePass (KDBX)".into(), entries: out })
}

// ---------------------------------------------------------------------------
// JSON (Bitwarden, unencrypted export)
// ---------------------------------------------------------------------------

fn parse_json(text: &str) -> Result<Parsed> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| Error::Invalid(trf!("A JSON-fájl hibás: {e}", "The JSON file is invalid: {e}")))?;
    if v.get("encrypted").and_then(|x| x.as_bool()) == Some(true) {
        return Err(Error::Invalid(
            tr!("Ez egy titkosított Bitwarden-export. Exportáld újra „.json” (titkosítatlan) vagy „.csv” formátumban.", "This is an encrypted Bitwarden export. Export it again as “.json” (unencrypted) or “.csv”.").into(),
        ));
    }
    let Some(items) = v.get("items").and_then(|x| x.as_array()) else {
        return Err(Error::Invalid(tr!("Ismeretlen JSON-formátum. Bitwarden titkosítatlan JSON-exportja vagy CSV fájl importálható.", "Unknown JSON format. You can import an unencrypted Bitwarden JSON export or a CSV file.").into()));
    };
    let folders: std::collections::HashMap<String, String> = v
        .get("folders")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|f| Some((f.get("id")?.as_str()?.to_string(), f.get("name")?.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default();
    let s = |x: Option<&serde_json::Value>| x.and_then(|y| y.as_str()).unwrap_or("").to_string();
    let mut out = vec![];
    for it in items {
        let mut e = new_entry(&s(it.get("name")));
        e.notes = s(it.get("notes"));
        e.favorite = it.get("favorite").and_then(|x| x.as_bool()).unwrap_or(false);
        if let Some(f) = it.get("folderId").and_then(|x| x.as_str()).and_then(|id| folders.get(id)) {
            e.tags.push(f.clone());
        }
        if let Some(l) = it.get("login") {
            e.username = s(l.get("username"));
            e.password = s(l.get("password"));
            e.totp = s(l.get("totp"));
            if let Some(uris) = l.get("uris").and_then(|x| x.as_array()) {
                e.urls = uris.iter().map(|u| s(u.get("uri"))).collect();
            }
        }
        if let Some(c) = it.get("card") {
            for (k, name, hidden) in [("cardholderName", tr!("Kártyabirtokos", "Cardholder"), false), ("number", tr!("Kártyaszám", "Card number"), true), ("expMonth", tr!("Lejárat hónap", "Expiry month"), false), ("expYear", tr!("Lejárat év", "Expiry year"), false), ("code", tr!("Biztonsági kód", "Security code"), true)] {
                let val = s(c.get(k));
                if !val.is_empty() {
                    e.custom_fields.push(CustomField { name: name.into(), value: val, hidden });
                }
            }
        }
        if let Some(fs) = it.get("fields").and_then(|x| x.as_array()) {
            for f in fs {
                let val = s(f.get("value"));
                if val.is_empty() {
                    continue;
                }
                // Bitwarden: 0 = text, 1 = hidden, 2 = checkbox, 3 = linked
                let hidden = f.get("type").and_then(|x| x.as_i64()) == Some(1);
                e.custom_fields.push(CustomField { name: s(f.get("name")), value: val, hidden });
            }
        }
        if let Some(e) = finish(e) {
            out.push(e);
        }
    }
    Ok(Parsed { source: "Bitwarden (JSON)".into(), entries: out })
}

// ---------------------------------------------------------------------------
// CSV
// ---------------------------------------------------------------------------

/// The header's columns for each field (in lower case, with the possible names).
struct Columns {
    title: Option<usize>,
    url: Option<usize>,
    username: Option<usize>,
    password: Option<usize>,
    totp: Option<usize>,
    notes: Option<usize>,
    tags: Option<usize>,
    group: Option<usize>,
    favorite: Option<usize>,
    fields: Option<usize>,
}

fn find(header: &[String], names: &[&str]) -> Option<usize> {
    names.iter().find_map(|n| header.iter().position(|h| h == n))
}

fn source_name(h: &[String]) -> &'static str {
    let has = |n: &str| h.iter().any(|x| x == n);
    if has("login_uri") || has("login_username") {
        "Bitwarden (CSV)"
    } else if has("otpauth") && has("archived") {
        "1Password (CSV)"
    } else if has("httprealm") || has("formactionorigin") {
        "Firefox (CSV)"
    } else if has("grouping") && has("extra") {
        "LastPass (CSV)"
    } else if has("login name") && has("web site") {
        "KeePass (CSV)"
    } else if has("group") && has("title") && has("last modified") {
        "KeePassXC (CSV)"
    } else if has("name") && has("url") && has("note") {
        "Chrome / Edge (CSV)"
    } else if has("name") && has("totp") && has("tags") {
        "Perecix Safe (CSV)"
    } else {
        "CSV"
    }
}

fn parse_csv(text: &str) -> Result<Parsed> {
    // The separator from the header row: comma, semicolon or tab (a Hungarian Excel saves semicolons).
    let first = text.lines().next().unwrap_or("");
    let delim = [b',', b';', b'\t'].into_iter().max_by_key(|d| first.bytes().filter(|b| b == d).count()).unwrap_or(b',');
    let mut rd = csv::ReaderBuilder::new().delimiter(delim).flexible(true).has_headers(true).from_reader(text.as_bytes());
    let header: Vec<String> = rd
        .headers()
        .map_err(|e| Error::Invalid(trf!("A CSV-fájl nem olvasható: {e}", "Can't read the CSV file: {e}")))?
        .iter()
        .map(|h| h.trim().to_lowercase())
        .collect();
    let c = Columns {
        title: find(&header, &["name", "title", "account", "megnevezés", "név"]),
        url: find(&header, &["login_uri", "url", "web site", "website", "uri", "webcím", "origin_url"]),
        username: find(&header, &["login_username", "username", "login name", "user name", "login", "email", "felhasználónév"]),
        password: find(&header, &["login_password", "password", "jelszó"]),
        totp: find(&header, &["login_totp", "totp", "otpauth", "otp", "one-time password"]),
        notes: find(&header, &["notes", "note", "comments", "extra", "megjegyzés"]),
        tags: find(&header, &["tags", "címkék"]),
        group: find(&header, &["folder", "group", "grouping", "collections"]),
        favorite: find(&header, &["favorite", "fav"]),
        fields: find(&header, &["fields"]),
    };
    if c.password.is_none() || (c.title.is_none() && c.url.is_none()) {
        return Err(Error::Invalid(
            tr!("A CSV fejléce ismeretlen: nem találom a jelszó és a megnevezés vagy webcím oszlopát.", "Unknown CSV header: can't find the password column and a name or web address column.").into(),
        ));
    }
    let source = source_name(&header);
    let mut out = vec![];
    for rec in rd.records() {
        let rec = rec.map_err(|e| Error::Invalid(trf!("Hibás CSV-sor: {e}", "Invalid CSV row: {e}")))?;
        let col = |i: Option<usize>| i.and_then(|i| rec.get(i)).unwrap_or("").to_string();
        let url = col(c.url);
        // Firefox exports the entry of its own account too; that is not needed.
        if url.starts_with("chrome://") {
            continue;
        }
        let mut e = new_entry(&col(c.title));
        e.urls = url.split([',', '\n']).map(str::to_string).collect();
        if source.starts_with("Firefox") || source.starts_with("Chrome") {
            e.urls.truncate(1);
        }
        e.username = col(c.username);
        e.password = col(c.password);
        e.totp = col(c.totp);
        e.notes = col(c.notes);
        let tag_sep: &[char] = if source.starts_with("Perecix") { &[';'] } else { &[';', ','] };
        e.tags = col(c.tags).split(tag_sep).map(str::to_string).collect();
        let group = col(c.group);
        let group = group.trim().trim_start_matches("Root/").trim_start_matches("Gyökér/");
        if !group.is_empty() && !matches!(group, "Root" | "Gyökér") {
            if group.ends_with("Recycle Bin") || group.ends_with("Lomtár") || group.ends_with("Trash") {
                continue;
            }
            e.tags.push(group.replace('\\', "/"));
        }
        let fav = col(c.favorite).to_lowercase();
        e.favorite = matches!(fav.as_str(), "1" | "true" | "yes" | "igen");
        // Bitwarden: "name: value" in each line
        for line in col(c.fields).lines() {
            if let Some((k, v)) = line.split_once(": ") {
                if !v.trim().is_empty() {
                    e.custom_fields.push(CustomField { name: k.trim().into(), value: v.trim().into(), hidden: false });
                }
            }
        }
        if let Some(e) = finish(e) {
            out.push(e);
        }
    }
    Ok(Parsed { source: source.into(), entries: out })
}

// ---------------------------------------------------------------------------
// Planning: what is new, what is already there
// ---------------------------------------------------------------------------

fn dup_key(e: &Entry) -> (String, String, String) {
    (e.title.trim().to_lowercase(), e.username.trim().to_lowercase(), e.password.clone())
}

/// Preview of the import.
#[derive(Debug, Default, Serialize)]
pub struct Plan {
    pub source: String,
    pub total: usize,
    /// An entry with the same title, user name and password already exists (or the file has it twice)
    pub duplicates: usize,
    pub new: usize,
    pub with_totp: usize,
    /// Titles of the first few new entries
    pub sample: Vec<String>,
}

pub fn plan(data: &VaultData, parsed: &Parsed) -> Plan {
    let mut seen: HashSet<_> = data.active().map(dup_key).collect();
    let mut p = Plan { source: parsed.source.clone(), total: parsed.entries.len(), ..Default::default() };
    for e in &parsed.entries {
        if seen.insert(dup_key(e)) {
            p.new += 1;
            if !e.totp.is_empty() {
                p.with_totp += 1;
            }
            if p.sample.len() < 8 {
                p.sample.push(e.title.clone());
            }
        } else {
            p.duplicates += 1;
        }
    }
    p
}

impl VaultData {
    /// Adds the imported entries; skips the ones that match existing ones. Returns how many were added.
    pub fn import(&mut self, parsed: Parsed) -> usize {
        let mut seen: HashSet<_> = self.active().map(dup_key).collect();
        let mut n = 0;
        for e in parsed.entries {
            if seen.insert(dup_key(&e)) {
                self.upsert(e);
                n += 1;
            }
        }
        n
    }
}
