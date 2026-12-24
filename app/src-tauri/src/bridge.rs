//! Connection with the Chrome extension. Chrome starts the `george-safe-bridge` bridge
//! (native messaging), and the bridge connects here over a local channel: a named pipe on
//! Windows, a Unix socket in the user's data folder elsewhere. One JSON message goes in each
//! line in both directions.
//!
//! Security:
//! - only a paired extension can ask for anything (the app asks the user at the first connection);
//! - the lists hold only the title and the user name; a password or TOTP code goes over only
//!   for a fill, only for an entry matching the page, and the match is checked here;
//! - a locked vault gives out nothing.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Listener, Manager};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{broadcast, mpsc};
use vault_core::autofill::{self, UrlRule};
use vault_core::{generator, totp, Entry};

use crate::state::{persist, AppState};

/// The name of the native messaging host (the extension connects with it). It keeps its old name: during
/// an update Chrome still runs the old extension, and that has to reach the app too.
pub const HOST_NAME: &str = "hu.gyorgyreti.georgesafe";
/// The extension's fixed identifier (from the manifest's "key" field).
pub const EXTENSION_ID: &str = "hddmibpmdhgncihjhnadmlcbkfadobni";

static EVENTS: OnceLock<broadcast::Sender<String>> = OnceLock::new();
static SERVER: Mutex<Option<tauri::async_runtime::JoinHandle<()>>> = Mutex::new(None);
static PAIRING: Mutex<()> = Mutex::new(());

fn events() -> &'static broadcast::Sender<String> {
    EVENTS.get_or_init(|| broadcast::channel(64).0)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Pairing {
    /// SHA-256 fingerprint of the extension's secret key (hex)
    pub key_hash: String,
    pub name: String,
    pub created: i64,
    pub last_seen: i64,
}

fn pairings_path(dir: &Path) -> PathBuf {
    dir.join("browser-pairings.json")
}

pub fn load_pairings(dir: &Path) -> Vec<Pairing> {
    std::fs::read(pairings_path(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save_pairings(dir: &Path, p: &[Pairing]) {
    let _ = crate::store::write_atomic(&pairings_path(dir), &serde_json::to_vec_pretty(p).unwrap_or_default(), false);
}

pub fn remove_pairing(dir: &Path, key_hash: &str) {
    let mut p = load_pairings(dir);
    p.retain(|x| x.key_hash != key_hash);
    save_pairings(dir, &p);
    let _ = events().send(json!({ "event": "unpaired" }).to_string());
}

/// The extension follows the app's language.
pub fn language_changed() {
    let _ = events().send(json!({ "event": "language", "lang": vault_core::lang::get().code() }).to_string());
}

fn hash_key(k: &str) -> String {
    Sha256::digest(k.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// Starting, stopping, registering
// ---------------------------------------------------------------------------

/// At the app's start and when the setting changes: if it is turned on, registers and listens.
/// During an update the installer puts aside the bridge that Chrome is running
/// (george-safe-bridge.old1.exe …), because a running file can't be overwritten; we delete them here.
fn remove_old_bridges() {
    let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) else { return };
    let Ok(rd) = std::fs::read_dir(&dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_lowercase();
        if name.starts_with("george-safe-bridge.old") && name.ends_with(".exe") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

pub fn apply(app: &AppHandle) {
    let enabled = app.state::<AppState>().settings.lock().browser_enabled;
    let mut srv = SERVER.lock();
    if enabled {
        remove_old_bridges();
        if let Err(e) = register(app) {
            log::error!("registering the browser extension failed: {e}");
        }
        if let Err(e) = install_extension_files(app) {
            log::error!("can't copy the extension's files: {e}");
        }
        if srv.is_none() {
            let a = app.clone();
            *srv = Some(tauri::async_runtime::spawn(async move {
                if let Err(e) = serve(a).await {
                    log::error!("the browser channel has stopped: {e}");
                }
            }));
        }
    } else if let Some(h) = srv.take() {
        h.abort();
        let _ = events().send(json!({ "event": "disabled" }).to_string());
    }
}

/// Forwards the events meant for the windows to the extension.
pub fn listen(app: &AppHandle) {
    for (ev, out) in [("locked", "locked"), ("unlocked", "unlocked"), ("vault-changed", "changed")] {
        app.listen_any(ev, move |_| {
            let _ = events().send(json!({ "event": out }).to_string());
        });
    }
}

fn bridge_exe() -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().ok_or_else(|| std::io::Error::other("there is no program folder"))?;
    Ok(dir.join(if cfg!(windows) { "george-safe-bridge.exe" } else { "george-safe-bridge" }))
}

fn manifest(path: &Path) -> Value {
    json!({
        "name": HOST_NAME,
        "description": "Perecix Safe",
        "path": path.to_string_lossy(),
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{EXTENSION_ID}/")],
    })
}

/// Registers the native messaging host with Chrome (only for the current user).
pub fn register(app: &AppHandle) -> Result<(), String> {
    let bridge = bridge_exe().map_err(|e| e.to_string())?;
    let body = serde_json::to_vec_pretty(&manifest(&bridge)).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        let st = app.state::<AppState>();
        let file = st.data_dir.join(format!("{HOST_NAME}.json"));
        crate::store::write_atomic(&file, &body, false).map_err(|e| e.to_string())?;
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey(format!(r"Software\Google\Chrome\NativeMessagingHosts\{HOST_NAME}")).map_err(|e| e.to_string())?;
        key.set_value("", &file.to_string_lossy().to_string()).map_err(|e| e.to_string())?;
    }
    #[cfg(unix)]
    {
        let _ = app;
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let dir = if cfg!(target_os = "macos") { home.join("Library/Application Support/Google/Chrome/NativeMessagingHosts") } else { home.join(".config/google-chrome/NativeMessagingHosts") };
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        crate::store::write_atomic(&dir.join(format!("{HOST_NAME}.json")), &body, false).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The extension's folder, which has to be loaded into Chrome as an unpacked one.
pub fn extension_dir(app: &AppHandle) -> PathBuf {
    app.state::<AppState>().data_dir.join("chrome-extension")
}

/// Copies the extension files that came with the installer into the permanent folder, if they are newer.
/// The extension notices the new version at its next connection and reloads itself.
pub fn install_extension_files(app: &AppHandle) -> Result<(), String> {
    let src = app.path().resource_dir().map_err(|e| e.to_string())?.join("extension");
    if !src.join("manifest.json").exists() {
        return Ok(()); // during development the repository's extension/ folder has to be loaded
    }
    let dst = extension_dir(app);
    let version = env!("CARGO_PKG_VERSION");
    let current = std::fs::read(dst.join("manifest.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v["version"].as_str().map(String::from));
    if current.as_deref() == Some(version) {
        return Ok(());
    }
    copy_dir(&src, &dst).map_err(|e| e.to_string())?;
    // The extension's version is the app's, so the extension knows when it has to reload itself.
    let mut m: Value = serde_json::from_slice(&std::fs::read(dst.join("manifest.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    m["version"] = Value::String(version.into());
    std::fs::write(dst.join("manifest.json"), serde_json::to_vec_pretty(&m).unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok(())
}

fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &to)?;
        } else {
            std::fs::copy(e.path(), to)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Csatorna
// ---------------------------------------------------------------------------

#[cfg(windows)]
pub fn pipe_name() -> String {
    let user: String = std::env::var("USERNAME").unwrap_or_default().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    format!(r"\\.\pipe\george-safe-bridge-{user}")
}

#[cfg(windows)]
async fn serve(app: AppHandle) -> std::io::Result<()> {
    use tokio::net::windows::named_pipe::ServerOptions;
    let name = pipe_name();
    // The first instance is ours: if another program has already created this name, we do not connect to it.
    let mut server = ServerOptions::new().first_pipe_instance(true).reject_remote_clients(true).create(&name)?;
    loop {
        server.connect().await?;
        let conn = server;
        server = ServerOptions::new().reject_remote_clients(true).create(&name)?;
        tauri::async_runtime::spawn(serve_conn(app.clone(), conn));
    }
}

#[cfg(unix)]
async fn serve(app: AppHandle) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let path = app.state::<AppState>().data_dir.join("bridge.sock");
    let _ = std::fs::remove_file(&path);
    let listener = tokio::net::UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    loop {
        let (conn, _) = listener.accept().await?;
        tauri::async_runtime::spawn(serve_conn(app.clone(), conn));
    }
}

async fn serve_conn<S: AsyncRead + AsyncWrite + Send + 'static>(app: AppHandle, stream: S) {
    let (r, mut w) = tokio::io::split(stream);
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let paired: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

    // Writer: answers and (after pairing) events.
    let mut ev = events().subscribe();
    let paired_w = paired.clone();
    let writer = tauri::async_runtime::spawn(async move {
        loop {
            let line = tokio::select! {
                m = rx.recv() => match m { Some(m) => m, None => break },
                e = ev.recv() => match e {
                    Ok(e) if paired_w.lock().is_some() => e,
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                },
            };
            if w.write_all(line.as_bytes()).await.is_err() || w.write_all(b"\n").await.is_err() || w.flush().await.is_err() {
                break;
            }
        }
    });

    let mut lines = BufReader::new(r).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        let (app, tx, paired) = (app.clone(), tx.clone(), paired.clone());
        tauri::async_runtime::spawn_blocking(move || {
            let id = msg.get("id").cloned().unwrap_or(Value::Null);
            let mut out = match handle(&app, &msg, &paired) {
                Ok(v) => v,
                Err(e) => json!({ "error": e }),
            };
            if let Some(o) = out.as_object_mut() {
                o.insert("id".into(), id);
            }
            let _ = tx.send(out.to_string());
        });
    }
    drop(tx);
    let _ = writer.await;
}

// ---------------------------------------------------------------------------
// Requests
// ---------------------------------------------------------------------------

type Res = Result<Value, String>;

fn s<'a>(m: &'a Value, k: &str) -> &'a str {
    m.get(k).and_then(Value::as_str).unwrap_or("")
}

fn with_vault<T>(app: &AppHandle, f: impl FnOnce(&mut vault_core::Vault) -> Result<T, String>) -> Result<T, String> {
    let st = app.state::<AppState>();
    let mut g = st.vault.lock();
    let v = g.as_mut().ok_or("locked")?;
    f(v)
}

fn state_name(app: &AppHandle) -> &'static str {
    let st = app.state::<AppState>();
    if st.is_unlocked() {
        "unlocked"
    } else if st.vault_path.exists() {
        "locked"
    } else {
        "no_vault"
    }
}

fn status(app: &AppHandle) -> Value {
    let s = app.state::<AppState>().settings.lock().clone();
    json!({
        "ok": true,
        "state": state_name(app),
        "version": env!("CARGO_PKG_VERSION"),
        "inline_popup": s.browser_inline_popup,
        "launch_auto": s.browser_launch_auto,
        "lang": vault_core::lang::get().code(),
    })
}

fn summary(f: &autofill::Found) -> Value {
    let e = f.entry;
    json!({
        "id": e.id,
        "title": e.title,
        "username": e.username,
        "color": e.color,
        "auto": f.auto(),
        "autologin": f.auto() && e.autologin,
        "strong": f.strength == autofill::Strength::Strong,
        "has_totp": !e.totp.trim().is_empty(),
        "has_password": !e.password.is_empty(),
    })
}

/// The entry to fill in, if it really matches the page.
fn matching<'a>(v: &'a vault_core::Vault, id: &str, url: &str) -> Result<&'a Entry, String> {
    autofill::find(&v.data, url).into_iter().find(|f| f.entry.id == id).map(|f| f.entry).ok_or_else(|| tr!("Ez a bejegyzés nem illik erre az oldalra.", "This entry doesn't match this site.").to_string())
}

fn handle(app: &AppHandle, m: &Value, paired: &Mutex<Option<String>>) -> Res {
    let st = app.state::<AppState>();
    if !st.settings.lock().browser_enabled {
        return Err("disabled".into());
    }
    let kind = s(m, "type");
    if kind == "hello" {
        return hello(app, m, paired);
    }
    // The pairing can be withdrawn in the app at any time: we check it at every request.
    let key_hash = paired.lock().clone();
    match key_hash {
        Some(h) if load_pairings(&st.data_dir).iter().any(|p| p.key_hash == h) => {}
        _ => {
            *paired.lock() = None;
            return Err("not_paired".into());
        }
    }
    let url = s(m, "url");
    match kind {
        "status" => Ok(status(app)),
        "unlock" => {
            crate::windows::open_editor(app, None);
            Ok(json!({ "ok": true }))
        }
        "open" => {
            // Opening the editor: an entry, or a new entry with the page's address.
            let id = s(m, "entry");
            let route = if !id.is_empty() { format!("entry:{id}") } else { format!("new:{}", autofill::rule_for_page(url).unwrap_or_default()) };
            crate::windows::open_editor(app, Some(&route));
            Ok(json!({ "ok": true }))
        }
        "match" => {
            if !st.is_unlocked() {
                return Ok(json!({ "ok": true, "state": state_name(app), "entries": [] }));
            }
            with_vault(app, |v| {
                let found = autofill::find(&v.data, url);
                Ok(json!({
                    "ok": true,
                    "state": "unlocked",
                    "excluded": autofill::is_excluded(&v.data, url),
                    "never_save": autofill::is_never_save(&v.data, url),
                    "entries": found.iter().map(summary).collect::<Vec<_>>(),
                }))
            })
        }
        "fill" => {
            let id = s(m, "entry").to_string();
            let r = with_vault(app, |v| {
                let e = matching(v, &id, url)?;
                let code = if e.totp.trim().is_empty() { String::new() } else { totp::current(&e.totp).map(|c| c.code).unwrap_or_default() };
                let out = json!({ "ok": true, "username": e.username, "password": e.password, "totp": code });
                v.data.mark_used(&id);
                Ok(out)
            })?;
            let _ = crate::state::write_vault_file(app);
            Ok(r)
        }
        "totp" => with_vault(app, |v| {
            let e = matching(v, s(m, "entry"), url)?;
            let c = totp::current(&e.totp).map_err(|e| e.to_string())?;
            Ok(json!({ "ok": true, "code": c.code }))
        }),
        "search" => with_vault(app, |v| {
            let q = s(m, "query");
            let list: Vec<Value> = v.data.active().filter(|e| !e.is_keys() && e.matches(q)).take(30).map(|e| json!({ "id": e.id, "title": e.title, "username": e.username, "color": e.color, "has_totp": !e.totp.trim().is_empty() })).collect();
            Ok(json!({ "ok": true, "entries": list }))
        }),
        "copy" => {
            // The app puts it on the clipboard (with the clearing set), the password does not go over to the extension.
            let field = s(m, "field");
            if !["username", "password", "totp"].contains(&field) {
                return Err(tr!("Ismeretlen mező.", "Unknown field.").into());
            }
            let secs = crate::commands::copy(app.clone(), s(m, "entry").to_string(), field.to_string())?;
            Ok(json!({ "ok": true, "clear_after": secs }))
        }
        "generate" => with_vault(app, |v| {
            let pw = generator::generate(&v.data.shared.generator).map_err(|e| e.to_string())?;
            Ok(json!({ "ok": true, "password": pw }))
        }),
        "check_save" => with_vault(app, |v| Ok(check_save(v, url, s(m, "username"), s(m, "password")))),
        "save" => {
            let r = with_vault(app, |v| save(v, url, s(m, "username"), s(m, "password"), s(m, "entry")))?;
            persist(app)?;
            Ok(r)
        }
        "exclude" | "never_save" => {
            with_vault(app, |v| {
                let site = autofill::site_name(url);
                if site.is_empty() {
                    return Err(tr!("Ezt az oldalt nem lehet kizárni.", "This site can't be excluded.").into());
                }
                let rule = UrlRule { url: site, mode: "domain".into() };
                let list = if kind == "exclude" { &mut v.data.shared.autofill_exclusions } else { &mut v.data.shared.never_save };
                if !list.contains(&rule) {
                    list.push(rule);
                }
                v.data.shared.modified = vault_core::now_ms();
                Ok(())
            })?;
            persist(app)?;
            Ok(json!({ "ok": true }))
        }
        _ => Err(tr!("Ismeretlen kérés.", "Unknown request.").into()),
    }
}

fn hello(app: &AppHandle, m: &Value, paired: &Mutex<Option<String>>) -> Res {
    let st = app.state::<AppState>();
    let key = s(m, "key");
    if key.len() < 32 {
        return Err(tr!("Hibás kulcs.", "Invalid key.").into());
    }
    let h = hash_key(key);
    let _g = PAIRING.lock();
    let mut list = load_pairings(&st.data_dir);
    let now = vault_core::now_ms();
    if let Some(p) = list.iter_mut().find(|p| p.key_hash == h) {
        p.last_seen = now;
        save_pairings(&st.data_dir, &list);
        *paired.lock() = Some(h);
        let mut v = status(app);
        v["paired"] = json!(true);
        return Ok(v);
    }
    if !m.get("pair").and_then(Value::as_bool).unwrap_or(false) {
        let mut v = status(app);
        v["paired"] = json!(false);
        return Ok(v);
    }
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    let name = match s(m, "browser") {
        "" => "Chrome".to_string(),
        b => b.chars().take(40).collect(),
    };
    // The question should come in front of the other windows: we bring the editor window forward and tie it to that.
    let mut dlg = app.dialog().message(trf!("A Perecix Safe Chrome-bővítménye ({name}) kapcsolódni szeretne.\n\nHa engedélyezed, a bővítmény kitöltheti a jelszavaidat az oldalakon, amelyekre szabályt adtál meg. Ha nem te indítottad, válaszd az Elutasítást.", "The Perecix Safe extension in Chrome ({name}) wants to connect.\n\nIf you allow it, the extension can fill in your passwords on the sites you have set rules for. If you did not start this, choose Decline."))
        .title(tr!("Böngészőbővítmény párosítása", "Pair browser extension"))
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(tr!("Engedélyezés", "Allow").into(), tr!("Elutasítás", "Decline").into()));
    // Without a parent Windows would open it in the background (behind Chrome), and the user would not see it.
    crate::windows::open_editor(app, None);
    #[cfg(desktop)]
    if let Some(w) = app.get_webview_window(crate::windows::EDITOR) {
        dlg = dlg.parent(&w);
    }
    let ok = dlg.blocking_show();
    if !ok {
        return Err(tr!("A párosítást elutasítottad az appban.", "You declined the pairing in the app.").into());
    }
    list.push(Pairing { key_hash: h.clone(), name, created: now, last_seen: now });
    save_pairings(&st.data_dir, &list);
    *paired.lock() = Some(h);
    let _ = app.emit_to(crate::windows::EDITOR, "settings-changed", ());
    let mut v = status(app);
    v["paired"] = json!(true);
    Ok(v)
}

/// Whether to offer saving: "none", "new" or "update" (an existing entry with a new password).
fn check_save(v: &vault_core::Vault, url: &str, username: &str, password: &str) -> Value {
    if password.is_empty() || autofill::is_never_save(&v.data, url) || autofill::is_excluded(&v.data, url) || autofill::parse_page(url).is_none() {
        return json!({ "ok": true, "action": "none" });
    }
    let found = autofill::find(&v.data, url);
    if found.iter().any(|f| f.entry.password == password && (username.is_empty() || f.entry.username == username)) {
        return json!({ "ok": true, "action": "none" });
    }
    let same_user = found.iter().find(|f| !username.is_empty() && f.entry.username == username).or_else(|| if username.is_empty() && found.len() == 1 { found.first() } else { None });
    match same_user {
        Some(f) => json!({ "ok": true, "action": "update", "entry": f.entry.id, "title": f.entry.title }),
        None => json!({ "ok": true, "action": "new", "title": autofill::site_name(url) }),
    }
}

fn save(v: &mut vault_core::Vault, url: &str, username: &str, password: &str, entry: &str) -> Res {
    if password.is_empty() {
        return Err(tr!("Nincs jelszó.", "There is no password.").into());
    }
    if !entry.is_empty() {
        let mut e = v.data.get(entry).cloned().ok_or(tr!("A bejegyzés nem található.", "Entry not found."))?;
        if autofill::parse_page(url).map(|p| autofill::entry_strength(&e, &p).is_none()).unwrap_or(true) {
            return Err(tr!("Ez a bejegyzés nem illik erre az oldalra.", "This entry doesn't match this site.").into());
        }
        e.password = password.to_string();
        if !username.is_empty() {
            e.username = username.to_string();
        }
        let id = v.data.upsert(e).id.clone();
        return Ok(json!({ "ok": true, "entry": id, "updated": true }));
    }
    let rule = autofill::rule_for_page(url).ok_or(tr!("Erre az oldalra nem menthető bejegyzés.", "An entry can't be saved for this page."))?;
    let mut e = Entry::new(autofill::site_name(url));
    e.username = username.to_string();
    e.password = password.to_string();
    e.urls = vec![rule];
    e.url_modes = vec!["url".into()];
    e.autofill = true;
    let id = v.data.upsert(e).id.clone();
    Ok(json!({ "ok": true, "entry": id, "updated": false }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_points_to_extension() {
        let m = manifest(Path::new("/x/george-safe-bridge"));
        assert_eq!(m["name"], HOST_NAME);
        assert_eq!(m["allowed_origins"][0], format!("chrome-extension://{EXTENSION_ID}/"));
    }
}
