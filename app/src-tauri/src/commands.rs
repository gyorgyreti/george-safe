//! The commands the web interface can call. Passwords go over to the interface only when shown,
//! copied or edited; the lists never contain them.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use vault_core::crypto::KdfParams;
use vault_core::{audit, generator, keys, totp, Entry, GeneratorSettings, SharedSettings, Vault};

use crate::settings::LocalSettings;
use crate::state::{persist, AppState};
use crate::windows;

type Res<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[derive(Serialize)]
pub struct Status {
    pub exists: bool,
    pub unlocked: bool,
    pub has_recovery: bool,
    pub entries: usize,
    pub sync: crate::sync::SyncStatus,
    pub platform: &'static str,
    pub version: &'static str,
}

#[tauri::command]
pub fn status(st: State<AppState>) -> Status {
    let g = st.vault.lock();
    let exists = st.vault_path.exists();
    let has_recovery = match g.as_ref() {
        Some(v) => v.has_recovery(),
        None => std::fs::read(&st.vault_path).ok().and_then(|b| vault_core::read_header(&b).ok()).map(|h| h.recovery.is_some()).unwrap_or(false),
    };
    Status {
        exists,
        unlocked: g.is_some(),
        has_recovery,
        entries: g.as_ref().map(|v| v.data.active().count()).unwrap_or(0),
        sync: st.sync.status(),
        platform: if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { "linux" },
        version: env!("CARGO_PKG_VERSION"),
    }
}

pub(crate) fn after_unlock(app: &AppHandle) {
    let st = app.state::<AppState>();
    st.touch();
    let purged = {
        let mut g = st.vault.lock();
        match g.as_mut() {
            Some(v) => {
                v.data.housekeeping(vault_core::now_ms());
                // What is left in version 0.1's trash: the trash is gone, these are deleted permanently.
                let ids: Vec<String> = v.data.entries.iter().filter(|e| e.in_trash()).map(|e| e.id.clone()).collect();
                for id in &ids {
                    v.data.purge(id);
                }
                !ids.is_empty()
            }
            None => false,
        }
    };
    if purged {
        let _ = persist(app);
    }
    let _ = app.emit("unlocked", ());
    crate::state::write_locked_names(app);
    st.sync.kick();
}

#[tauri::command]
pub async fn create_vault(app: AppHandle, password: String) -> Res<()> {
    let st = app.state::<AppState>();
    if st.vault_path.exists() {
        return Err(tr!("Már van széf ezen a gépen.", "There is already a vault on this computer.").into());
    }
    if password.chars().count() < 8 {
        return Err(tr!("A mesterjelszó legalább 8 karakter legyen.", "The master password must be at least 8 characters long.").into());
    }
    let v = tauri::async_runtime::spawn_blocking(move || Vault::create(&password, KdfParams::desktop())).await.map_err(err)?.map_err(err)?;
    {
        // Syncing may have downloaded an existing vault meanwhile: we do not overwrite that.
        let _w = st.file_lock.lock();
        if st.vault_path.exists() {
            let _ = app.emit("vault-available", ());
            return Err(tr!("Közben megérkezett a Google-fiókodban lévő széf: oldd fel annak a mesterjelszavával.", "The vault from your Google account has arrived in the meantime. Unlock it with its own master password.").into());
        }
        let bytes = v.to_bytes().map_err(err)?;
        crate::store::write_atomic(&st.vault_path, &bytes, false).map_err(err)?;
    }
    *st.vault.lock() = Some(v);
    crate::state::write_locked_names(&app);
    st.sync.local_changed();
    after_unlock(&app);
    Ok(())
}

#[tauri::command]
pub async fn unlock(app: AppHandle, password: String) -> Res<()> {
    let st = app.state::<AppState>();
    if st.is_unlocked() {
        return Ok(());
    }
    let bytes = std::fs::read(&st.vault_path).map_err(|_| tr!("Nincs széf ezen a gépen.", "There is no vault on this computer.").to_string())?;
    let v = tauri::async_runtime::spawn_blocking(move || Vault::open(&bytes, &password)).await.map_err(err)?.map_err(err)?;
    quick_password_used(&app, &v);
    *st.vault.lock() = Some(v);
    after_unlock(&app);
    Ok(())
}

/// After unlocking with the master password the timer of quick unlock starts again; if the stored key is out
/// of date (the master password was changed on another computer), quick unlock turns off, and we say so.
pub(crate) fn quick_password_used(app: &AppHandle, v: &Vault) {
    let st = app.state::<AppState>();
    if crate::biometric::password_used(&st.data_dir, &v.export_key(), v.data.shared.quick_unlock_days) {
        crate::biometric::disable(&st.data_dir);
        let _ = app.emit("quick-unlock-reset", ());
    }
}

/// At start: if we put the vault key away before the update, we unlock with it (without the master password).
pub(crate) fn resume_after_update(app: &AppHandle) -> bool {
    let st = app.state::<AppState>();
    let Ok(bytes) = std::fs::read(&st.vault_path) else {
        crate::resume::clear();
        return false;
    };
    let Ok(header) = vault_core::read_header(&bytes) else { return false };
    let Some(key) = crate::resume::take(&header.vault_id) else { return false };
    match Vault::open_with_key(&bytes, &key) {
        Ok(v) => {
            *st.vault.lock() = Some(v);
            after_unlock(app);
            true
        }
        Err(e) => {
            log::warn!("unlocking after the update failed: {e}");
            false
        }
    }
}

#[derive(Serialize)]
pub struct QuickStatus {
    /// Whether the computer has Windows Hello / Touch ID
    pub available: bool,
    pub enabled: bool,
    /// „Windows Hello” | „Touch ID”
    pub method: &'static str,
    /// If it is turned on but can't be used now: why (e.g. the number of days has passed)
    pub blocked: Option<String>,
}

#[tauri::command]
pub async fn quick_status(app: AppHandle) -> QuickStatus {
    let st = app.state::<AppState>();
    let file = crate::biometric::load(&st.data_dir);
    let available = tauri::async_runtime::spawn_blocking(crate::biometric::available).await.unwrap_or(false);
    QuickStatus {
        available,
        enabled: file.is_some(),
        method: crate::biometric::method_name(),
        blocked: if crate::state::UPDATING.load(std::sync::atomic::Ordering::SeqCst) {
            Some(tr!("Frissítés folyamatban…", "Update in progress…").into())
        } else {
            file.as_ref().and_then(|f| crate::biometric::blocked_reason(f, vault_core::now_ms()))
        },
    }
}

/// Turning on: after the master password is entered again, the vault key goes under the system's protection.
#[tauri::command]
pub async fn quick_enable(app: AppHandle, password: String) -> Res<()> {
    let st = app.state::<AppState>();
    let (header, key, vault_id, days) = with_vault(&st, |v| Ok((v.header().clone(), v.export_key(), v.vault_id().to_string(), v.data.shared.quick_unlock_days)))?;
    let dir = st.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        vault_core::check_password(&header, &password).map_err(|_| tr!("Hibás mesterjelszó.", "Wrong master password.").to_string())?;
        crate::biometric::enroll(&dir, &vault_id, &key, days)
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub fn quick_disable(st: State<AppState>) {
    crate::biometric::disable(&st.data_dir);
}

pub(crate) fn open_with_quick_key(data_dir: &std::path::Path, vault: &[u8], key: &[u8]) -> Res<Vault> {
    Vault::open_with_key(vault, key).map_err(|e| match e {
        vault_core::Error::KeyRotated | vault_core::Error::Crypto => {
            crate::biometric::disable(data_dir);
            tr!("A mesterjelszó megváltozott: add meg az újat. Utána a gyors feloldás újra bekapcsolható.", "The master password has changed. Enter the new one, then you can turn quick unlock on again.").to_string()
        }
        e => e.to_string(),
    })
}

/// Unlocking with Windows Hello / Touch ID.
#[tauri::command]
pub async fn unlock_quick(app: AppHandle) -> Res<()> {
    let st = app.state::<AppState>();
    if st.is_unlocked() {
        return Ok(());
    }
    if crate::state::UPDATING.load(std::sync::atomic::Ordering::SeqCst) {
        return Err(tr!("Frissítés folyamatban…", "Update in progress…").into());
    }
    let bytes = std::fs::read(&st.vault_path).map_err(|_| tr!("Nincs széf ezen a gépen.", "There is no vault on this computer.").to_string())?;
    let dir = st.data_dir.clone();
    let v = tauri::async_runtime::spawn_blocking(move || {
        let key = crate::biometric::retrieve(&dir)?;
        open_with_quick_key(&dir, &bytes, &key)
    })
    .await
    .map_err(err)??;
    *st.vault.lock() = Some(v);
    after_unlock(&app);
    Ok(())
}

#[tauri::command]
pub async fn unlock_recovery(app: AppHandle, recovery: String, new_password: String) -> Res<()> {
    let st = app.state::<AppState>();
    if new_password.chars().count() < 8 {
        return Err(tr!("Az új mesterjelszó legalább 8 karakter legyen.", "The new master password must be at least 8 characters long.").into());
    }
    let bytes = std::fs::read(&st.vault_path).map_err(|_| tr!("Nincs széf ezen a gépen.", "There is no vault on this computer.").to_string())?;
    let v = tauri::async_runtime::spawn_blocking(move || {
        let mut v = Vault::open_with_recovery(&bytes, &recovery)?;
        v.change_password(&new_password)?;
        Ok::<_, vault_core::Error>(v)
    })
    .await
    .map_err(err)?
    .map_err(err)?;
    quick_password_used(&app, &v);
    *st.vault.lock() = Some(v);
    persist(&app)?;
    after_unlock(&app);
    Ok(())
}

#[derive(Serialize, Deserialize)]
pub struct LockedName {
    pub title: String,
    pub color: String,
}

#[tauri::command]
pub fn locked_names(st: State<AppState>) -> Vec<LockedName> {
    std::fs::read(st.data_dir.join("tab-names.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[tauri::command]
pub fn lock(app: AppHandle) {
    crate::state::lock(&app);
}

#[tauri::command]
pub fn activity(st: State<AppState>) {
    st.touch();
}

// ---------------------------------------------------------------------------
// Entries
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub username: String,
    pub url: String,
    pub color: String,
    pub favorite: bool,
    pub on_tab: bool,
    pub has_password: bool,
    pub has_totp: bool,
    pub tags: Vec<String>,
    pub modified: i64,
    pub deleted: i64,
    pub last_used: i64,
    /// "keys": keys; empty: password
    pub kind: String,
    /// The names of the keys (without values), only for the keys type
    pub key_names: Vec<String>,
}

fn summary(e: &Entry) -> Summary {
    Summary {
        id: e.id.clone(),
        title: e.title.clone(),
        username: e.username.clone(),
        url: e.urls.first().cloned().unwrap_or_default(),
        color: e.color.clone(),
        favorite: e.favorite,
        on_tab: e.on_tab,
        has_password: !e.password.is_empty(),
        has_totp: !e.totp.trim().is_empty(),
        tags: e.tags.clone(),
        modified: e.modified,
        deleted: e.deleted,
        last_used: e.last_used,
        kind: e.kind.clone(),
        key_names: if e.is_keys() { e.custom_fields.iter().map(|f| f.name.clone()).collect() } else { vec![] },
    }
}

pub(crate) fn with_vault<T>(st: &AppState, f: impl FnOnce(&mut Vault) -> Res<T>) -> Res<T> {
    let mut g = st.vault.lock();
    let v = g.as_mut().ok_or(tr!("A széf zárolva van.", "The vault is locked."))?;
    st.touch();
    f(v)
}

/// view: passwords | keys | favorites | tab | trash | tag:<name>
#[tauri::command]
pub fn list_entries(st: State<AppState>, view: String, query: String) -> Res<Vec<Summary>> {
    with_vault(&st, |v| {
        let d = &v.data;
        let mut out: Vec<Summary> = if view == "tab" {
            d.tab_entries().into_iter().filter(|e| e.matches(&query)).map(summary).collect()
        } else {
            d.entries
                .iter()
                .filter(|e| if view == "trash" { e.in_trash() } else { !e.in_trash() })
                .filter(|e| if view == "trash" { e.matches(&query) } else { e.listed(&view, &query) })
                .map(summary)
                .collect()
        };
        if view != "tab" {
            // Where both kinds are listed, the keys come after the passwords (under a heading of their own).
            out.sort_by_key(|s| (s.kind == keys::KIND, s.title.to_lowercase()));
        }
        Ok(out)
    })
}

#[derive(Serialize)]
pub struct Counts {
    pub passwords: usize,
    pub keys: usize,
    pub favorites: usize,
    pub tab: usize,
    pub trash: usize,
    pub tags: Vec<(String, usize)>,
    pub findings: usize,
}

#[tauri::command]
pub fn counts(st: State<AppState>) -> Res<Counts> {
    with_vault(&st, |v| {
        let d = &v.data;
        let now = vault_core::now_ms();
        Ok(Counts {
            passwords: d.active().filter(|e| !e.is_keys()).count(),
            keys: d.active().filter(|e| e.is_keys()).count(),
            favorites: d.active().filter(|e| e.favorite).count(),
            tab: d.active().filter(|e| e.on_tab).count(),
            trash: d.entries.iter().filter(|e| e.in_trash()).count(),
            tags: d.tags(),
            findings: audit::audit(d, now, &audit::date_from_ms(now)).iter().map(|f| f.entry_id.clone()).collect::<std::collections::BTreeSet<_>>().len(),
        })
    })
}

#[derive(Serialize)]
pub struct DetailField {
    pub name: String,
    pub value: String,
    pub hidden: bool,
    /// For a file its original name, otherwise empty
    pub file: String,
    /// For a file its size in bytes
    pub size: usize,
}

fn detail_field(name: &str, value: &str, hidden: bool) -> DetailField {
    let file = keys::parse_file(value);
    DetailField {
        name: name.into(),
        value: if hidden { String::new() } else { value.into() },
        hidden,
        size: file.as_ref().map(|f| f.bytes.len()).unwrap_or(0),
        file: file.map(|f| f.name).unwrap_or_default(),
    }
}

#[derive(Serialize)]
pub struct DetailFieldHistory {
    pub field: DetailField,
    pub replaced: i64,
}

#[derive(Serialize)]
pub struct Detail {
    pub kind: String,
    pub id: String,
    pub title: String,
    pub username: String,
    pub password_len: usize,
    pub strength_bits: f64,
    pub strength_label: String,
    pub urls: Vec<String>,
    pub has_totp: bool,
    pub notes: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub on_tab: bool,
    pub color: String,
    /// The value of a hidden field is empty; reveal_field returns it.
    pub custom_fields: Vec<DetailField>,
    pub field_history: Vec<DetailFieldHistory>,
    pub expires: String,
    pub created: i64,
    pub modified: i64,
    pub password_changed: i64,
    pub deleted: i64,
    pub history: Vec<i64>,
}

#[tauri::command]
pub fn get_entry(st: State<AppState>, id: String) -> Res<Detail> {
    with_vault(&st, |v| {
        let e = v.data.get(&id).ok_or(tr!("A bejegyzés nem található.", "Entry not found."))?;
        let bits = generator::entropy_bits(&e.password);
        Ok(Detail {
            id: e.id.clone(),
            title: e.title.clone(),
            username: e.username.clone(),
            password_len: e.password.chars().count(),
            strength_bits: bits,
            strength_label: generator::strength_label(bits).into(),
            urls: e.urls.clone(),
            has_totp: !e.totp.trim().is_empty(),
            notes: e.notes.clone(),
            tags: e.tags.clone(),
            favorite: e.favorite,
            on_tab: e.on_tab,
            color: e.color.clone(),
            kind: e.kind.clone(),
            custom_fields: e.custom_fields.iter().map(|f| detail_field(&f.name, &f.value, f.hidden)).collect(),
            field_history: e.field_history.iter().map(|h| DetailFieldHistory { field: detail_field(&h.name, &h.value, true), replaced: h.replaced }).collect(),
            expires: e.expires.clone(),
            created: e.created,
            modified: e.modified,
            password_changed: e.password_changed,
            deleted: e.deleted,
            history: e.history.iter().map(|h| h.replaced).collect(),
        })
    })
}

/// For the editing form: the whole entry (with the password, without the history).
#[tauri::command]
pub fn get_entry_for_edit(st: State<AppState>, id: String) -> Res<Entry> {
    with_vault(&st, |v| {
        let mut e = v.data.get(&id).cloned().ok_or(tr!("A bejegyzés nem található.", "Entry not found."))?;
        e.history.clear();
        e.field_history.clear();
        Ok(e)
    })
}

/// field: password | custom:<index> | history:<index> | fhistory:<index>
#[tauri::command]
pub fn reveal(st: State<AppState>, id: String, field: String) -> Res<String> {
    with_vault(&st, |v| {
        let e = v.data.get(&id).ok_or(tr!("A bejegyzés nem található.", "Entry not found."))?;
        secret_field(e, &field)
    })
}

/// The name and stored value of a custom field or key history item.
fn stored_field<'a>(e: &'a Entry, field: &str) -> Res<(&'a str, &'a str)> {
    let bad = || tr!("hibás mező", "invalid field").to_string();
    let (list, i) = field.split_once(':').ok_or_else(bad)?;
    let i: usize = i.parse().map_err(|_| bad())?;
    match list {
        "custom" => e.custom_fields.get(i).map(|f| (f.name.as_str(), f.value.as_str())),
        "fhistory" => e.field_history.get(i).map(|h| (h.name.as_str(), h.value.as_str())),
        _ => None,
    }
    .ok_or_else(bad)
}

fn secret_field(e: &Entry, field: &str) -> Res<String> {
    let idx = |p: &str| field.strip_prefix(p).and_then(|x| x.parse::<usize>().ok());
    Ok(match field {
        "password" => e.password.clone(),
        "username" => e.username.clone(),
        "url" => e.urls.first().cloned().unwrap_or_default(),
        "totp" => totp::current(&e.totp).map_err(err)?.code,
        f if f.starts_with("custom:") || f.starts_with("fhistory:") => keys::display(stored_field(e, f)?.1),
        f if f.starts_with("history:") => e.history.get(idx("history:").ok_or(tr!("hibás mező", "invalid field"))?).map(|h| h.password.clone()).ok_or(tr!("hibás mező", "invalid field"))?,
        _ => return Err(tr!("Ismeretlen mező.", "Unknown field.").into()),
    })
}

#[derive(Deserialize)]
pub struct SaveInput {
    pub entry: Entry,
}

#[tauri::command]
pub fn save_entry(app: AppHandle, input: SaveInput) -> Res<String> {
    let st = app.state::<AppState>();
    let id = with_vault(&st, |v| {
        let mut e = input.entry;
        e.title = e.title.trim().to_string();
        if e.title.is_empty() {
            return Err(tr!("A megnevezés kötelező.", "A name is required.").into());
        }
        if !e.totp.trim().is_empty() {
            totp::parse(&e.totp).map_err(err)?;
        }
        {
            // The URLs and their match modes stay together.
            let modes = std::mem::take(&mut e.url_modes);
            let pairs: Vec<(String, String)> = e.urls.iter().enumerate().map(|(i, u)| (u.trim().to_string(), modes.get(i).cloned().unwrap_or_default())).filter(|(u, _)| !u.is_empty()).collect();
            e.urls = pairs.iter().map(|(u, _)| u.clone()).collect();
            e.url_modes = vault_core::autofill::align_modes(&e.urls, &pairs.into_iter().map(|(_, m)| m).collect::<Vec<_>>());
        }
        if !e.autofill {
            e.autologin = false;
        }
        e.tags = {
            let mut t: Vec<String> = e.tags.into_iter().map(|t| t.trim().trim_start_matches('#').to_string()).filter(|t| !t.is_empty()).collect();
            t.sort();
            t.dedup();
            t
        };
        // The type does not change after creation.
        e.kind = match v.data.get(&e.id) {
            Some(old) => old.kind.clone(),
            None if e.is_keys() => keys::KIND.into(),
            None => String::new(),
        };
        if e.is_keys() {
            e.custom_fields = keys::normalize(std::mem::take(&mut e.custom_fields)).map_err(err)?;
            e.on_tab = false;
            e.autofill = false;
            e.autologin = false;
        }
        // The core handles the history and the existing metadata; we do not trust it with what comes from the interface.
        if let Some(old) = v.data.get(&e.id) {
            e.history = old.history.clone();
            e.field_history = old.field_history.clone();
            if e.is_keys() {
                keys::keep_replaced(&mut e, &old.custom_fields, vault_core::now_ms());
            }
            e.deleted = old.deleted;
            e.last_used = old.last_used;
            e.password_changed = old.password_changed;
        } else {
            e.history.clear();
            e.field_history.clear();
            e.id = String::new();
        }
        if e.is_keys() {
            keys::check_total(&v.data, &e).map_err(err)?;
        }
        let was_on_tab = v.data.get(&e.id).map(|x| x.on_tab).unwrap_or(false);
        let id = v.data.upsert(e).id.clone();
        let on_tab = v.data.get(&id).map(|x| x.on_tab).unwrap_or(false);
        if on_tab && !was_on_tab && !v.data.shared.tab_order.contains(&id) {
            let mut order = v.data.shared.tab_order.clone();
            order.push(id.clone());
            v.data.set_tab_order(order);
        }
        Ok(id)
    })?;
    persist(&app)?;
    Ok(id)
}

#[tauri::command]
pub fn set_flag(app: AppHandle, id: String, flag: String, value: bool) -> Res<()> {
    let st = app.state::<AppState>();
    with_vault(&st, |v| {
        let mut e = v.data.get(&id).cloned().ok_or(tr!("A bejegyzés nem található.", "Entry not found."))?;
        match flag.as_str() {
            "favorite" => e.favorite = value,
            // On the tab a password can be copied; keys have nothing to show there.
            "on_tab" if e.is_keys() && value => return Err(tr!("A kulcsok nem tehetők a fülre.", "Keys can't be shown on the tab.").into()),
            "on_tab" => e.on_tab = value,
            _ => return Err(tr!("Ismeretlen jelző.", "Unknown flag.").into()),
        }
        v.data.upsert(e);
        if flag == "on_tab" {
            let mut order: Vec<String> = v.data.shared.tab_order.iter().filter(|x| **x != id).cloned().collect();
            if value {
                order.push(id.clone());
            }
            v.data.set_tab_order(order);
        }
        Ok(())
    })?;
    persist(&app)
}

#[tauri::command]
pub fn entry_action(app: AppHandle, id: String, action: String) -> Res<()> {
    let st = app.state::<AppState>();
    with_vault(&st, |v| {
        let ok = match action.as_str() {
            "trash" => v.data.trash(&id),
            "restore" => v.data.restore(&id),
            "purge" => v.data.purge(&id),
            _ => return Err(tr!("Ismeretlen művelet.", "Unknown action.").into()),
        };
        if ok {
            Ok(())
        } else {
            Err(tr!("A bejegyzés nem található.", "Entry not found.").into())
        }
    })?;
    persist(&app)
}

#[tauri::command]
pub fn empty_trash(app: AppHandle) -> Res<usize> {
    let st = app.state::<AppState>();
    let n = with_vault(&st, |v| {
        let ids: Vec<String> = v.data.entries.iter().filter(|e| e.in_trash()).map(|e| e.id.clone()).collect();
        for id in &ids {
            v.data.purge(id);
        }
        Ok(ids.len())
    })?;
    persist(&app)?;
    Ok(n)
}

#[tauri::command]
pub fn set_tab_order(app: AppHandle, ids: Vec<String>) -> Res<()> {
    let st = app.state::<AppState>();
    with_vault(&st, |v| {
        v.data.set_tab_order(ids);
        Ok(())
    })?;
    persist(&app)
}

/// The text of a field and whether it is a secret; the entry counts as used.
pub(crate) fn field_to_copy(v: &mut Vault, id: &str, field: &str) -> Res<(String, bool)> {
    let e = v.data.get(id).ok_or(tr!("A bejegyzés nem található.", "Entry not found."))?;
    if let Some(of) = field.strip_prefix("name:") {
        let name = stored_field(e, of)?.0.to_string();
        if name.is_empty() {
            return Err(tr!("Ez a mező üres.", "This field is empty.").into());
        }
        return Ok((name, false));
    }
    let secret = !matches!(field, "username" | "url") && !(field.starts_with("custom:") && !e.custom_fields.get(field[7..].parse::<usize>().unwrap_or(usize::MAX)).map(|f| f.hidden).unwrap_or(true));
    let text = secret_field(e, field)?;
    if text.is_empty() {
        return Err(tr!("Ez a mező üres.", "This field is empty.").into());
    }
    if field == "password" || field == "totp" {
        v.data.mark_used(id);
    }
    Ok((text, secret))
}

/// Copies to the clipboard. field: password | username | totp | url | custom:<i> | history:<i> | fhistory:<i>;
/// name:custom:<i> | name:fhistory:<i>: the name of the field, which is not a secret
#[tauri::command]
pub fn copy(app: AppHandle, id: String, field: String) -> Res<u32> {
    let st = app.state::<AppState>();
    let secs = st.settings.lock().clipboard_seconds;
    let (text, secret) = with_vault(&st, |v| field_to_copy(v, &id, &field))?;
    let rec = crate::clipboard::copy(&text, secret, secs)?;
    if rec.is_some() {
        *st.clip.lock() = rec;
    }
    // For the "last used" order we save silently (without uploading; it goes up with the next change).
    let _ = crate::state::write_vault_file(&app);
    Ok(if secret { secs } else { 0 })
}

#[tauri::command]
pub fn copy_text(st: State<AppState>, text: String) -> Res<u32> {
    let secs = st.settings.lock().clipboard_seconds;
    let rec = crate::clipboard::copy(&text, true, secs)?;
    if rec.is_some() {
        *st.clip.lock() = rec;
    }
    Ok(secs)
}

#[tauri::command]
pub fn totp_code(st: State<AppState>, id: String) -> Res<totp::TotpCode> {
    with_vault(&st, |v| {
        let e = v.data.get(&id).ok_or(tr!("A bejegyzés nem található.", "Entry not found."))?;
        totp::current(&e.totp).map_err(err)
    })
}

#[tauri::command]
pub fn totp_preview(secret: String) -> Res<totp::TotpCode> {
    totp::current(&secret).map_err(err)
}

#[tauri::command]
pub fn open_url(app: AppHandle, st: State<AppState>, id: String) -> Res<()> {
    let url = with_vault(&st, |v| Ok(v.data.get(&id).and_then(|e| e.urls.first().cloned()).unwrap_or_default()))?;
    if url.is_empty() {
        return Err(tr!("Ehhez a bejegyzéshez nincs webcím.", "This entry has no web address.").into());
    }
    let url = if url.contains("://") { url } else { format!("https://{url}") };
    let parsed = url::Url::parse(&url).map_err(|_| tr!("Hibás webcím.", "Invalid web address.").to_string())?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err(tr!("Csak http(s) webcím nyitható meg.", "Only http(s) addresses can be opened.").into());
    }
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(parsed.as_str(), None::<&str>).map_err(err)
}

// ---------------------------------------------------------------------------
// Generator, check
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct Generated {
    pub password: String,
    pub bits: f64,
    pub label: String,
}

#[tauri::command]
pub fn generate(settings: GeneratorSettings) -> Res<Generated> {
    let password = generator::generate(&settings).map_err(err)?;
    let bits = if settings.mode == "words" { generator::words_entropy(settings.words, settings.digits) } else { (settings_pool(&settings) as f64).log2() * settings.length as f64 };
    Ok(Generated { password, bits, label: generator::strength_label(bits).into() })
}

fn settings_pool(s: &GeneratorSettings) -> u32 {
    let mut p = 0;
    if s.lower {
        p += if s.avoid_ambiguous { 25 } else { 26 };
    }
    if s.upper {
        p += if s.avoid_ambiguous { 24 } else { 26 };
    }
    if s.digits {
        p += if s.avoid_ambiguous { 8 } else { 10 };
    }
    if s.symbols {
        p += 27;
    }
    p.max(2)
}

#[tauri::command]
pub fn strength(password: String) -> (f64, String) {
    let b = generator::entropy_bits(&password);
    (b, generator::strength_label(b).into())
}

#[tauri::command]
pub fn run_audit(st: State<AppState>) -> Res<Vec<audit::Finding>> {
    with_vault(&st, |v| {
        let now = vault_core::now_ms();
        Ok(audit::audit(&v.data, now, &audit::date_from_ms(now)))
    })
}

#[derive(Serialize)]
pub struct Breach {
    pub entry_id: String,
    pub title: String,
    pub count: u64,
}

/// Have I Been Pwned: only the first 5 characters of the password's SHA-1 hash go out.
#[tauri::command]
pub async fn check_breaches(app: AppHandle) -> Res<Vec<Breach>> {
    let st = app.state::<AppState>();
    let items: Vec<(String, String, String, String)> = with_vault(&st, |v| {
        Ok(v.data
            .active()
            .filter(|e| !e.password.is_empty())
            .map(|e| {
                let (p, s) = audit::hibp_parts(&e.password);
                (e.id.clone(), e.title.clone(), p, s)
            })
            .collect())
    })?;
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(20)).user_agent("PerecixSafe/0.7").build().map_err(err)?;
    let mut cache: std::collections::HashMap<String, String> = Default::default();
    let mut out = vec![];
    for (id, title, prefix, suffix) in items {
        if !cache.contains_key(&prefix) {
            let body = client
                .get(format!("https://api.pwnedpasswords.com/range/{prefix}"))
                .header("Add-Padding", "true")
                .send()
                .await
                .map_err(|e| trf!("A kiszivárgás-ellenőrző szolgáltatás nem érhető el: {e}", "Can't reach the breach check service: {e}"))?
                .text()
                .await
                .map_err(err)?;
            cache.insert(prefix.clone(), body);
        }
        let n = audit::hibp_count(&cache[&prefix], &suffix);
        if n > 0 {
            out.push(Breach { entry_id: id, title, count: n });
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Settings, master password, recovery key, export
// ---------------------------------------------------------------------------

/// The interface's language ("hu" or "en"); the windows ask for it when they load.
#[tauri::command]
pub fn language(st: State<AppState>, browser: String) -> &'static str {
    crate::lang::set_browser_locale(&browser);
    crate::lang::apply(&st.settings.lock().language).code()
}

#[tauri::command]
pub fn get_settings(st: State<AppState>) -> LocalSettings {
    st.settings.lock().clone()
}

#[tauri::command]
pub fn set_settings(app: AppHandle, settings: LocalSettings) -> Res<()> {
    let st = app.state::<AppState>();
    let new = settings.sanitized();
    let old = st.settings.lock().clone();
    #[cfg(desktop)]
    if new.autostart != old.autostart {
        use tauri_plugin_autostart::ManagerExt;
        let al = app.autolaunch();
        let r = if new.autostart { al.enable() } else { al.disable() };
        r.map_err(|e| trf!("Az automatikus indítás nem állítható: {e}", "Can't change automatic startup: {e}"))?;
    }
    {
        let mut s = st.settings.lock();
        // The Google account's data is not written by the interface.
        let (email, sync) = (s.google_email.clone(), s.sync_enabled);
        *s = new.clone();
        s.google_email = email;
        s.sync_enabled = sync;
    }
    st.save_settings();
    if new.browser_enabled != old.browser_enabled {
        crate::bridge::apply(&app);
    }
    if new.hide_from_capture != old.hide_from_capture {
        windows::apply_capture_protection(&app);
    }
    if let Some(tab) = app.get_webview_window(windows::TAB) {
        if new.tab_visible {
            let _ = tab.show();
        } else {
            let _ = tab.hide();
        }
    }
    windows::place_tab(&app);
    if new.language != old.language {
        crate::lang::apply(&new.language);
        crate::language_changed(&app);
    }
    let _ = app.emit("settings-changed", ());
    Ok(())
}

#[tauri::command]
pub fn get_shared(st: State<AppState>) -> Res<SharedSettings> {
    with_vault(&st, |v| Ok(v.data.shared.clone()))
}

#[tauri::command]
pub fn set_shared(app: AppHandle, shared: SharedSettings) -> Res<()> {
    let st = app.state::<AppState>();
    with_vault(&st, |v| {
        let mut s = shared;
        s.modified = vault_core::now_ms();
        if !["manual", "alpha", "recent"].contains(&s.tab_sort.as_str()) {
            s.tab_sort = "manual".into();
        }
        s.quick_unlock_days = s.quick_unlock_days.clamp(1, 90);
        crate::biometric::set_max_days(&st.data_dir, s.quick_unlock_days);
        v.data.shared = s;
        Ok(())
    })?;
    persist(&app)
}

#[tauri::command]
pub fn locate_tab(app: AppHandle) -> String {
    let r = windows::locate_tab(&app);
    let _ = app.emit("settings-changed", ());
    r
}

#[tauri::command]
pub fn reset_tab(app: AppHandle) {
    windows::reset_tab(&app);
}

#[tauri::command]
pub async fn change_password(app: AppHandle, old: String, new: String) -> Res<bool> {
    if new.chars().count() < 8 {
        return Err(tr!("Az új mesterjelszó legalább 8 karakter legyen.", "The new master password must be at least 8 characters long.").into());
    }
    let st = app.state::<AppState>();
    let (header, kdf) = {
        let g = st.vault.lock();
        let v = g.as_ref().ok_or(tr!("A széf zárolva van.", "The vault is locked."))?;
        (v.header().clone(), v.kdf_for_change())
    };
    // The slow key derivation runs without a lock; the vault can be used meanwhile.
    let (old_key, kek) = tauri::async_runtime::spawn_blocking(move || {
        let k = vault_core::check_password(&header, &old).map_err(|_| tr!("A jelenlegi mesterjelszó hibás.", "The current master password is wrong.").to_string())?;
        let kek = vault_core::derive_password_kek(&new, &kdf).map_err(err)?;
        Ok::<_, String>((k, (kek, kdf)))
    })
    .await
    .map_err(err)??;
    let had_recovery = {
        let mut g = st.vault.lock();
        let v = g.as_mut().ok_or(tr!("A széf közben zárolódott; próbáld újra.", "The vault was locked in the meantime. Try again."))?;
        if !v.key_matches(&old_key) {
            return Err(tr!("A széf közben megváltozott; próbáld újra.", "The vault has changed in the meantime. Try again.").into());
        }
        let had = v.has_recovery();
        v.apply_password_change(&kek.0, kek.1).map_err(err)?;
        quick_password_used(&app, v);
        had
    };
    persist(&app)?;
    // We do not leave the previous version, wrapped with the old key, on the disk.
    let _ = std::fs::remove_file(crate::store::backup_path(&st.vault_path));
    Ok(had_recovery)
}

#[tauri::command]
pub fn create_recovery_key(app: AppHandle) -> Res<String> {
    let st = app.state::<AppState>();
    let k = with_vault(&st, |v| v.create_recovery_key().map_err(err))?;
    persist(&app)?;
    Ok(k)
}

#[tauri::command]
pub fn remove_recovery_key(app: AppHandle) -> Res<()> {
    let st = app.state::<AppState>();
    with_vault(&st, |v| {
        v.remove_recovery_key();
        Ok(())
    })?;
    persist(&app)
}

// ---------------------------------------------------------------------------
// Reading and writing chosen files. On Android the dialog gives not a path
// but a content:// address, which the file plugin can open.
// ---------------------------------------------------------------------------

fn picked_name(p: &tauri_plugin_dialog::FilePath) -> String {
    use tauri_plugin_dialog::FilePath;
    match p {
        FilePath::Path(path) => path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        // The content:// address does not tell the file's name.
        FilePath::Url(_) => tr!("kiválasztott fájl", "selected file").into(),
    }
}

fn read_picked(app: &AppHandle, p: &tauri_plugin_dialog::FilePath, max: u64, too_big: &str) -> Res<zeroize::Zeroizing<Vec<u8>>> {
    use tauri_plugin_dialog::FilePath;
    use tauri_plugin_fs::FsExt;
    if let FilePath::Path(path) = p {
        let meta = std::fs::metadata(path).map_err(|e| trf!("A fájl nem olvasható: {e}", "Can't read the file: {e}"))?;
        if meta.len() > max {
            return Err(too_big.into());
        }
    }
    let bytes = zeroize::Zeroizing::new(app.fs().read(p.clone()).map_err(|e| trf!("A fájl nem olvasható: {e}", "Can't read the file: {e}"))?);
    if bytes.len() as u64 > max {
        return Err(too_big.into());
    }
    Ok(bytes)
}

fn write_picked(app: &AppHandle, p: tauri_plugin_dialog::FilePath, bytes: &[u8]) -> Res<()> {
    use std::io::Write;
    use tauri_plugin_dialog::FilePath;
    use tauri_plugin_fs::{FsExt, OpenOptions};
    match p {
        FilePath::Path(path) => crate::store::write_atomic(&path, bytes, false).map_err(|e| trf!("A fájl nem írható: {e}", "Can't write the file: {e}")),
        url => {
            let mut o = OpenOptions::new();
            o.write(true).create(true).truncate(true);
            let mut f = app.fs().open(url, o).map_err(|e| trf!("A fájl nem írható: {e}", "Can't write the file: {e}"))?;
            f.write_all(bytes).and_then(|_| f.flush()).map_err(|e| trf!("A fájl nem írható: {e}", "Can't write the file: {e}"))
        }
    }
}

/// kind: backup (encrypted copy) | csv (unencrypted!). The target file is asked for by the dialog on the Rust side.
#[tauri::command]
pub async fn export(app: AppHandle, kind: String) -> Res<bool> {
    use tauri_plugin_dialog::DialogExt;
    let st = app.state::<AppState>();
    if !st.is_unlocked() {
        return Err(tr!("A széf zárolva van.", "The vault is locked.").into());
    }
    let day = vault_core::audit::date_from_ms(vault_core::now_ms());
    let (name, filter, ext) = match kind.as_str() {
        "backup" => (trf!("perecix-safe-mentes-{day}.gsafe", "perecix-safe-backup-{day}.gsafe"), tr!("Perecix Safe széf", "Perecix Safe vault"), "gsafe"),
        "csv" => (format!("perecix-safe-{day}.csv"), "CSV", "csv"),
        _ => return Err(tr!("Ismeretlen exportformátum.", "Unknown export format.").into()),
    };
    let mut dlg = app.dialog().file().set_file_name(&name);
    if cfg!(desktop) {
        dlg = dlg.add_filter(filter, &[ext]);
    }
    let Some(path) = dlg.blocking_save_file() else { return Ok(false) };
    let bytes = with_vault(&st, |v| match kind.as_str() {
        "backup" => v.to_bytes().map_err(err),
        _ => Ok(vault_core::export_csv(&v.data).into_bytes()),
    })?;
    write_picked(&app, path, &bytes)?;
    Ok(true)
}

/// A file into the keys (dialog on the Rust side). Returns its stored form, without saving.
#[tauri::command]
pub async fn key_file_pick(app: AppHandle) -> Res<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let st = app.state::<AppState>();
    if !st.is_unlocked() {
        return Err(tr!("A széf zárolva van.", "The vault is locked.").into());
    }
    let Some(path) = app.dialog().file().blocking_pick_file() else { return Ok(None) };
    let bytes = read_picked(&app, &path, keys::MAX_FILE as u64, tr!("A fájl túl nagy (legfeljebb 256 KB).", "The file is too large (256 KB at most)."))?;
    Ok(Some(keys::encode_file(&picked_name(&path), &bytes)))
}

/// A key or its old value into a file, unencrypted. field: custom:<i> | fhistory:<i>
#[tauri::command]
pub async fn key_file_save(app: AppHandle, id: String, field: String) -> Res<bool> {
    use tauri_plugin_dialog::DialogExt;
    let st = app.state::<AppState>();
    let file = with_vault(&st, |v| {
        let e = v.data.get(&id).ok_or(tr!("A bejegyzés nem található.", "Entry not found."))?;
        let (name, value) = stored_field(e, &field)?;
        Ok(keys::export(name, value))
    })?;
    let Some(path) = app.dialog().file().set_file_name(&file.name).blocking_save_file() else { return Ok(false) };
    #[cfg(unix)]
    let target = match &path {
        tauri_plugin_dialog::FilePath::Path(p) => Some(p.clone()),
        _ => None,
    };
    write_picked(&app, path, &file.bytes)?;
    // Other users must not be able to read the secret key (ssh expects this too).
    #[cfg(unix)]
    if let Some(p) = target {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600));
    }
    Ok(true)
}

// ---------------------------------------------------------------------------
// Import from other password managers
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct ImportFile {
    pub name: String,
    /// kdbx | json | csv
    pub kind: vault_core::importer::Kind,
}

/// Chooses the source file (dialog on the Rust side). None if the user chose none after all.
#[tauri::command]
pub async fn import_pick(app: AppHandle) -> Res<Option<ImportFile>> {
    use tauri_plugin_dialog::DialogExt;
    let st = app.state::<AppState>();
    if !st.is_unlocked() {
        return Err(tr!("A széf zárolva van.", "The vault is locked.").into());
    }
    let mut dlg = app.dialog().file();
    if cfg!(desktop) {
        dlg = dlg.add_filter(tr!("Jelszókezelő-export", "Password manager export"), &["csv", "json", "kdbx", "txt"]).add_filter(tr!("Minden fájl", "All files"), &["*"]);
    }
    let Some(path) = dlg.blocking_pick_file() else { return Ok(None) };
    let bytes = read_picked(&app, &path, 50 * 1024 * 1024, tr!("A fájl túl nagy (legfeljebb 50 MB).", "The file is too large (50 MB at most)."))?;
    let kind = vault_core::importer::detect(&bytes);
    let name = picked_name(&path);
    *st.import.lock() = Some(crate::state::ImportJob { bytes, parsed: None });
    Ok(Some(ImportFile { name, kind }))
}

/// Reads the chosen file and gives the preview (how many are new, how many already exist).
#[tauri::command]
pub async fn import_preview(app: AppHandle, password: Option<String>) -> Res<vault_core::importer::Plan> {
    let st = app.state::<AppState>();
    let bytes = {
        let g = st.import.lock();
        let job = g.as_ref().ok_or(tr!("Nincs kiválasztott fájl.", "No file is selected."))?;
        job.bytes.clone()
    };
    let password = password.map(zeroize::Zeroizing::new);
    // The key derivation of a KDBX can take seconds: it should not run on the interface's thread.
    let parsed = tauri::async_runtime::spawn_blocking(move || vault_core::importer::parse(&bytes, password.as_deref().map(String::as_str)))
        .await
        .map_err(err)?
        .map_err(err)?;
    let plan = with_vault(&st, |v| Ok(vault_core::importer::plan(&v.data, &parsed)))?;
    if let Some(job) = st.import.lock().as_mut() {
        job.parsed = Some(parsed);
    }
    Ok(plan)
}

/// Adds the new entries shown in the preview to the vault. Returns how many were added.
#[tauri::command]
pub fn import_commit(app: AppHandle) -> Res<usize> {
    let st = app.state::<AppState>();
    let mut job = st.import.lock().take().ok_or(tr!("Nincs előkészített import.", "No import is prepared."))?;
    let parsed = job.parsed.take().ok_or(tr!("Előbb nézd meg az előnézetet.", "Look at the preview first."))?;
    let n = with_vault(&st, |v| Ok(v.data.import(parsed)))?;
    persist(&app)?;
    Ok(n)
}

#[tauri::command]
pub fn import_cancel(st: State<AppState>) {
    st.import.lock().take();
}

// ---------------------------------------------------------------------------
// Windows
// ---------------------------------------------------------------------------

// Asynchronous, because it may create a window (from a synchronous command this can deadlock on Windows).
#[tauri::command]
pub async fn open_editor(app: AppHandle, route: Option<String>) {
    windows::hide_panel(&app);
    windows::open_editor(&app, route.as_deref());
}

#[tauri::command]
pub fn panel_pin(app: AppHandle, pinned: bool) {
    let st = app.state::<AppState>();
    st.pinned.store(pinned, std::sync::atomic::Ordering::Relaxed);
    if pinned && !st.panel_open.load(std::sync::atomic::Ordering::Relaxed) {
        windows::show_panel(&app, true);
    }
    let _ = app.emit("pin-state", pinned);
}

#[tauri::command]
pub fn panel_toggle_from_tab(app: AppHandle) {
    windows::toggle_from_tab(&app);
}

#[tauri::command]
pub fn tab_drag_start(app: AppHandle) {
    windows::start_drag(&app);
}

#[tauri::command]
pub fn tab_drag_end(app: AppHandle) {
    windows::end_drag(&app);
}

#[tauri::command]
pub fn panel_close(app: AppHandle) {
    windows::hide_panel(&app);
}

#[tauri::command]
pub fn panel_resize(app: AppHandle, height: f64) {
    windows::set_panel_height(&app, height);
}

#[tauri::command]
pub fn panel_state(st: State<AppState>) -> (bool, bool) {
    (st.panel_open.load(std::sync::atomic::Ordering::Relaxed), st.is_pinned())
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    crate::state::lock(&app);
    app.exit(0);
}

// ---------------------------------------------------------------------------
// Sync
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn sync_login(app: AppHandle) -> Res<String> {
    crate::sync::login(app).await
}

#[tauri::command]
pub fn sync_logout(app: AppHandle) {
    crate::sync::logout(&app);
}

#[tauri::command]
pub fn sync_now(st: State<AppState>) {
    st.sync.local_changed();
}

#[tauri::command]
pub fn sync_status(st: State<AppState>) -> crate::sync::SyncStatus {
    st.sync.status()
}

#[tauri::command]
pub async fn sync_resolve(app: AppHandle, keep: String) -> Res<()> {
    match keep.as_str() {
        "remote" => crate::sync::use_remote(app).await,
        "local" => crate::sync::use_local(app).await,
        _ => Err(tr!("Ismeretlen választás.", "Unknown choice.").into()),
    }
}

#[tauri::command]
pub async fn install_google_client(app: AppHandle) -> Res<bool> {
    use tauri_plugin_dialog::DialogExt;
    let mut dlg = app.dialog().file();
    if cfg!(desktop) {
        dlg = dlg.add_filter(tr!("Google OAuth-kliens", "Google OAuth client"), &["json"]);
    }
    let Some(path) = dlg.blocking_pick_file() else { return Ok(false) };
    let bytes = read_picked(&app, &path, 64 * 1024, tr!("Ez nem Google OAuth-kliensfájl (túl nagy).", "This is not a Google OAuth client file (too large)."))?;
    let raw = String::from_utf8(bytes.to_vec()).map_err(|_| tr!("Ez nem Google OAuth-kliensfájl.", "This is not a Google OAuth client file.").to_string())?;
    crate::sync::install_client_file(&app, &raw)?;
    Ok(true)
}

#[tauri::command]
pub async fn sync_adopt_password(app: AppHandle, password: String) -> Res<()> {
    crate::sync::adopt_new_password(app, password).await
}

// ---------------------------------------------------------------------------
// Update
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Res<Option<crate::updater::UpdateInfo>> {
    crate::updater::check(&app).await
}

#[tauri::command]
pub fn update_pending(app: AppHandle) -> Option<crate::updater::UpdateInfo> {
    crate::updater::pending(&app)
}

#[tauri::command]
pub async fn update_install(app: AppHandle) -> Res<()> {
    crate::updater::install(app).await
}

#[derive(Serialize)]
pub struct BrowserInfo {
    pub extension_dir: String,
    pub extension_id: &'static str,
    pub pairings: Vec<crate::bridge::Pairing>,
}

#[tauri::command]
pub fn browser_info(app: AppHandle) -> BrowserInfo {
    let st = app.state::<AppState>();
    BrowserInfo {
        extension_dir: crate::bridge::extension_dir(&app).to_string_lossy().to_string(),
        extension_id: crate::bridge::EXTENSION_ID,
        pairings: crate::bridge::load_pairings(&st.data_dir),
    }
}

#[tauri::command]
pub fn browser_unpair(app: AppHandle, key_hash: String) {
    let st = app.state::<AppState>();
    crate::bridge::remove_pairing(&st.data_dir, &key_hash);
}
