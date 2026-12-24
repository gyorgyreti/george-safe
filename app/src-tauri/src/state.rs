//! The app's shared state.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use parking_lot::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use vault_core::Vault;

use crate::clipboard::ClipRecord;
use crate::idle::Moment;
use crate::settings::LocalSettings;

pub struct AppState {
    pub data_dir: PathBuf,
    pub vault_path: PathBuf,
    pub settings_path: PathBuf,
    /// On Android shared with the floating panel, which can be there before the app
    pub vault: Arc<Mutex<Option<Vault>>>,
    /// Only one writer at a time for the vault file (snapshot → write → swap in one unit)
    pub file_lock: Mutex<()>,
    pub settings: Mutex<LocalSettings>,
    pub clip: Mutex<Option<ClipRecord>>,
    pub last_activity: Arc<Mutex<Moment>>,
    pub pinned: AtomicBool,
    pub panel_open: AtomicBool,
    pub panel_height: Mutex<f64>,
    pub ui: Mutex<UiTimers>,
    pub sync: crate::sync::SyncHandle,
    /// Import in progress: the chosen file and (after the preview) the entries read
    pub import: Mutex<Option<ImportJob>>,
}

pub struct ImportJob {
    pub bytes: zeroize::Zeroizing<Vec<u8>>,
    pub parsed: Option<vault_core::importer::Parsed>,
}

impl Drop for ImportJob {
    fn drop(&mut self) {
        if let Some(p) = self.parsed.as_mut() {
            for e in p.entries.iter_mut() {
                zeroize::Zeroize::zeroize(e);
            }
        }
    }
}

#[derive(Default)]
pub struct UiTimers {
    pub hover_since: Option<Instant>,
    pub outside_since: Option<Instant>,
    /// After closing by a click, hovering does not open it again until the mouse leaves the tab.
    pub suppress_hover: bool,
    /// Whether the tab is being dragged
    pub dragging: bool,
    pub drag_started: Option<Instant>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> Self {
        let settings_path = data_dir.join("settings.json");
        let vault_path = data_dir.join("vault.gsafe");
        let settings = LocalSettings::load(&settings_path, vault_path.exists());
        crate::lang::apply(&settings.language);
        // The language chosen at the first start must stay even if the user never touches the settings.
        if !settings_path.exists() {
            if let Err(e) = settings.save(&settings_path) {
                log::error!("saving the settings failed: {e}");
            }
        }
        #[cfg(target_os = "android")]
        let (vault, last_activity) = (crate::panel::session().vault.clone(), crate::panel::session().last_activity.clone());
        #[cfg(not(target_os = "android"))]
        let (vault, last_activity) = (Arc::default(), Arc::new(Mutex::new(Moment::now())));
        Self {
            vault_path,
            settings_path,
            data_dir,
            vault,
            file_lock: Mutex::new(()),
            settings: Mutex::new(settings),
            clip: Mutex::new(None),
            last_activity,
            pinned: AtomicBool::new(false),
            panel_open: AtomicBool::new(false),
            panel_height: Mutex::new(420.0),
            ui: Mutex::new(UiTimers::default()),
            sync: crate::sync::SyncHandle::default(),
            import: Mutex::new(None),
        }
    }

    pub fn touch(&self) {
        *self.last_activity.lock() = Moment::now();
    }

    pub fn is_unlocked(&self) -> bool {
        self.vault.lock().is_some()
    }

    pub fn is_pinned(&self) -> bool {
        self.pinned.load(Ordering::Relaxed)
    }

    pub fn save_settings(&self) {
        let s = self.settings.lock().clone();
        if let Err(e) = s.save(&self.settings_path) {
            log::error!("saving the settings failed: {e}");
        }
    }
}

/// Saves the unlocked vault to disk (without telling the sync). False if it is locked.
pub fn write_vault_file(app: &AppHandle) -> Result<bool, String> {
    let st = app.state::<AppState>();
    let _w = st.file_lock.lock();
    let bytes = {
        let guard = st.vault.lock();
        match guard.as_ref() {
            Some(v) => v.to_bytes().map_err(|e| e.to_string())?,
            None => return Ok(false),
        }
    };
    crate::store::write_atomic(&st.vault_path, &bytes, true).map_err(|e| trf!("Mentés sikertelen: {e}", "Saving failed: {e}"))?;
    Ok(true)
}

/// Saves the unlocked vault to disk, and tells the sync and the windows.
pub fn persist(app: &AppHandle) -> Result<(), String> {
    let st = app.state::<AppState>();
    if !write_vault_file(app)? {
        return Err(tr!("A széf zárolva van.", "The vault is locked.").into());
    }
    write_locked_names(app);
    st.sync.local_changed();
    let _ = app.emit("vault-changed", ());
    Ok(())
}

pub fn lock(app: &AppHandle) {
    lock_as(app, false);
}

/// `auto`: the app locks by itself (idle time, screen lock, sleep), not at the user's request. The interface needs it to
/// know when it may offer quick unlock by itself.
pub fn lock_as(app: &AppHandle, auto: bool) {
    let st = app.state::<AppState>();
    let was = st.vault.lock().take().is_some();
    st.import.lock().take();
    // A secret left on the clipboard is cleared at once when locking (and quitting).
    if let Some(rec) = st.clip.lock().take() {
        if crate::clipboard::clear_if_ours(&rec) {
            let _ = app.emit("clipboard-cleared", ());
        }
    }
    // During an update the interface does not switch to the unlock screen: the app restarts in a few seconds
    // and unlocks by itself, the flash would only disturb. If the update fails after all, the
    // updater sends the "locked" event afterwards.
    if was && !UPDATING.load(Ordering::SeqCst) {
        st.pinned.store(false, Ordering::Relaxed);
        let _ = app.emit("locked", serde_json::json!({ "auto": auto }));
    }
}

/// The titles and colours of the entries on the tab are saved unencrypted too, so that the locked
/// panel can show them (by decision the titles are not secret; there is no password in it).
pub fn write_locked_names(app: &AppHandle) {
    let st = app.state::<AppState>();
    let names: Vec<serde_json::Value> = {
        let g = st.vault.lock();
        let Some(v) = g.as_ref() else { return };
        v.data.tab_entries().iter().map(|e| serde_json::json!({ "title": e.title, "color": e.color })).collect()
    };
    let _ = crate::store::write_atomic(&st.data_dir.join("tab-names.json"), &serde_json::to_vec(&names).unwrap_or_default(), false);
}

/// True while an update is being installed: the vault gets locked, but the interface does not show the
/// unlock screen or ask for a quick unlock, because the app is about to restart and unlock by itself.
pub static UPDATING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
