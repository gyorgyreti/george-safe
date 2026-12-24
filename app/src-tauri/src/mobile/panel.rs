//! The floating panel of Android: it opens above the app in use when the floating padlock is tapped, and shows only the
//! entries put on the tab. The Kotlin side (`PanelActivity`) draws it and asks this module through `Safe.call`.
//!
//! The padlock is there after the phone restarts too, when the app itself (Tauri, `AppState`) has not started yet. So
//! the unlocked vault is kept in `session()`, which the app takes over when it starts, and until then the panel works
//! with the files alone.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use jni::objects::{JObject, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use vault_core::lang::{self, Lang};
use vault_core::Vault;

use crate::idle::Moment;
use crate::settings::LocalSettings;
use crate::state::AppState;

pub struct Session {
    pub vault: Arc<Mutex<Option<Vault>>>,
    pub last_activity: Arc<Mutex<Moment>>,
}

/// What the app and the panel share.
pub fn session() -> &'static Session {
    static SESSION: OnceLock<Session> = OnceLock::new();
    SESSION.get_or_init(|| Session { vault: Arc::default(), last_activity: Arc::new(Mutex::new(Moment::now())) })
}

static APP: OnceLock<AppHandle> = OnceLock::new();

/// Called when the app has started and `AppState` is in place.
pub fn init(app: &AppHandle) {
    let _ = APP.set(app.clone());
    if session().vault.lock().is_some() {
        crate::commands::after_unlock(app);
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    State,
    Unlock { password: String },
    /// The vault key as quick unlock stored it, after the fingerprint has decrypted it
    UnlockKey { key: String },
    Copy { id: String, field: String },
    Lock,
}

#[no_mangle]
pub extern "system" fn Java_hu_gyorgyreti_georgesafe_bubble_Safe_call<'l>(mut env: JNIEnv<'l>, _this: JObject<'l>, dir: JString<'l>, lang: JString<'l>, request: JString<'l>) -> jstring {
    let mut text = |s: &JString| env.get_string(s).map(String::from).unwrap_or_default();
    let (dir, lang, request) = (text(&dir), text(&lang), zeroize::Zeroizing::new(text(&request)));
    let answer = handle(Path::new(&dir), &lang, &request).unwrap_or_else(|e| json!({ "error": e }));
    env.new_string(answer.to_string()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

fn handle(dir: &Path, lang: &str, request: &str) -> Result<Value, String> {
    let data_dir = dir.join(crate::DATA_DIR);
    let vault_path = data_dir.join("vault.gsafe");
    let settings = match APP.get() {
        Some(app) => app.state::<AppState>().settings.lock().clone(),
        None => {
            lang::set(Lang::from_locale(lang));
            LocalSettings::load(&data_dir.join("settings.json"), vault_path.exists())
        }
    };
    // The clock that locks the vault may be late after the phone has slept.
    if settings.autolock_minutes > 0 && session().last_activity.lock().elapsed().as_secs() >= settings.autolock_minutes as u64 * 60 {
        lock(true);
    }
    let read = || std::fs::read(&vault_path).map_err(|_| tr!("Nincs széf ezen a gépen.", "There is no vault on this computer.").to_string());
    match serde_json::from_str(request).map_err(|e| e.to_string())? {
        Request::State => {}
        Request::Unlock { password } => {
            let password = zeroize::Zeroizing::new(password);
            let v = Vault::open(&read()?, &password).map_err(|e| e.to_string())?;
            match APP.get() {
                Some(app) => crate::commands::quick_password_used(app, &v),
                None => {
                    if crate::biometric::password_used(&data_dir, &v.export_key(), v.data.shared.quick_unlock_days) {
                        crate::biometric::disable(&data_dir);
                    }
                }
            }
            unlocked(v, settings.autolock_minutes);
        }
        Request::UnlockKey { key } => {
            let key = crate::biometric::stored_key(&data_dir, &zeroize::Zeroizing::new(key))?;
            unlocked(crate::commands::open_with_quick_key(&data_dir, &read()?, &key)?, settings.autolock_minutes);
        }
        Request::Copy { id, field } => return copy(&id, &field, settings.clipboard_seconds),
        Request::Lock => lock(false),
    }
    Ok(state(&data_dir, vault_path.exists(), &settings))
}

fn state(data_dir: &Path, exists: bool, s: &LocalSettings) -> Value {
    let guard = session().vault.lock();
    let items: Vec<Value> = match guard.as_ref() {
        Some(v) => {
            *session().last_activity.lock() = Moment::now();
            v.data
                .tab_entries()
                .iter()
                .map(|e| {
                    json!({
                        "id": e.id, "title": e.title, "color": e.color, "username": e.username,
                        "has_password": !e.password.is_empty(), "has_totp": !e.totp.trim().is_empty(),
                    })
                })
                .collect()
        }
        None => vec![],
    };
    // What the fingerprint has to decrypt; empty if quick unlock is off or the master password is due.
    let quick = crate::biometric::load(data_dir).filter(|f| crate::biometric::blocked_reason(f, vault_core::now_ms()).is_none()).map(|f| f.sealed).unwrap_or_default();
    json!({ "exists": exists, "unlocked": guard.is_some(), "items": items, "quick": quick, "theme": s.theme })
}

fn unlocked(v: Vault, autolock_minutes: u32) {
    let s = session();
    *s.last_activity.lock() = Moment::now();
    *s.vault.lock() = Some(v);
    match APP.get() {
        Some(app) => crate::commands::after_unlock(app),
        None => watch(autolock_minutes),
    }
}

fn lock(auto: bool) {
    match APP.get() {
        Some(app) => crate::state::lock_as(app, auto),
        None => drop(session().vault.lock().take()),
    }
}

/// Locks an unused vault until the app starts; from then on the app's own guard does it.
fn watch(autolock_minutes: u32) {
    static RUNNING: AtomicBool = AtomicBool::new(false);
    if autolock_minutes == 0 || RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        while APP.get().is_none() && session().vault.lock().is_some() {
            std::thread::sleep(Duration::from_secs(1));
            if session().last_activity.lock().elapsed().as_secs() >= autolock_minutes as u64 * 60 {
                lock(true);
            }
        }
        RUNNING.store(false, Ordering::SeqCst);
    });
}

/// The panel puts the text on the clipboard. `clear_after`: in how many seconds it has to be cleared; `clears`: whether the
/// panel has to do that (if the app runs, its guard does).
fn copy(id: &str, field: &str, clipboard_seconds: u32) -> Result<Value, String> {
    let s = session();
    let (text, secret) = {
        let mut g = s.vault.lock();
        let v = g.as_mut().ok_or(tr!("A széf zárolva van.", "The vault is locked."))?;
        *s.last_activity.lock() = Moment::now();
        crate::commands::field_to_copy(v, id, field)?
    };
    let clear_after = if secret { clipboard_seconds } else { 0 };
    if let Some(app) = APP.get() {
        if clear_after > 0 {
            *app.state::<AppState>().clip.lock() = Some(crate::clipboard::ClipRecord::new(&text, clear_after));
        }
        let _ = crate::state::write_vault_file(app);
    }
    Ok(json!({ "text": text, "secret": secret, "clear_after": clear_after, "clears": APP.get().is_none() }))
}
