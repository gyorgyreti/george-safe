//! Az alkalmazás közös állapota.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use parking_lot::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use vault_core::Vault;

use crate::clipboard::ClipRecord;
use crate::settings::LocalSettings;

pub struct AppState {
    pub data_dir: PathBuf,
    pub vault_path: PathBuf,
    pub settings_path: PathBuf,
    pub vault: Mutex<Option<Vault>>,
    /// Egyszerre csak egy író a széffájlhoz (pillanatkép → írás → csere egy egységben)
    pub file_lock: Mutex<()>,
    pub settings: Mutex<LocalSettings>,
    pub clip: Mutex<Option<ClipRecord>>,
    pub last_activity: Mutex<Instant>,
    pub pinned: AtomicBool,
    pub panel_open: AtomicBool,
    pub panel_height: Mutex<f64>,
    pub ui: Mutex<UiTimers>,
    pub sync: crate::sync::SyncHandle,
    /// Folyamatban lévő import: a kiválasztott fájl és (az előnézet után) a beolvasott bejegyzések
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
    /// Kattintásos zárás után a hover addig nem nyit újra, amíg az egér el nem hagyja a fület.
    pub suppress_hover: bool,
    /// Éppen húzzák-e a fület
    pub dragging: bool,
    pub drag_started: Option<Instant>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> Self {
        let settings_path = data_dir.join("settings.json");
        let vault_path = data_dir.join("vault.gsafe");
        let settings = LocalSettings::load(&settings_path, vault_path.exists());
        crate::lang::apply(&settings.language);
        // Az első indításkor kiválasztott nyelv maradjon meg akkor is, ha a beállításokhoz nem nyúl.
        if !settings_path.exists() {
            if let Err(e) = settings.save(&settings_path) {
                log::error!("a beállítások mentése sikertelen: {e}");
            }
        }
        Self {
            vault_path,
            settings_path,
            data_dir,
            vault: Mutex::new(None),
            file_lock: Mutex::new(()),
            settings: Mutex::new(settings),
            clip: Mutex::new(None),
            last_activity: Mutex::new(Instant::now()),
            pinned: AtomicBool::new(false),
            panel_open: AtomicBool::new(false),
            panel_height: Mutex::new(420.0),
            ui: Mutex::new(UiTimers::default()),
            sync: crate::sync::SyncHandle::default(),
            import: Mutex::new(None),
        }
    }

    pub fn touch(&self) {
        *self.last_activity.lock() = Instant::now();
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
            log::error!("a beállítások mentése sikertelen: {e}");
        }
    }
}

/// A feloldott széf mentése lemezre (szinkronjelzés nélkül). Hamis, ha zárolva van.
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

/// A feloldott széf mentése lemezre, és jelzés a szinkronnak és az ablakoknak.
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
    let st = app.state::<AppState>();
    let was = st.vault.lock().take().is_some();
    st.import.lock().take();
    // A vágólapon hagyott titok zároláskor (és kilépéskor) azonnal törlődik.
    if let Some(rec) = st.clip.lock().take() {
        if crate::clipboard::clear_if_ours(&rec) {
            let _ = app.emit("clipboard-cleared", ());
        }
    }
    // Frissítés közben a felület nem vált a feloldó képernyőre: a program pár másodperc múlva
    // újraindul és magától felold, a villanás csak zavarna. Ha a frissítés mégis elbukik, az
    // updater küldi el utólag a „locked” eseményt.
    if was && !UPDATING.load(Ordering::SeqCst) {
        st.pinned.store(false, Ordering::Relaxed);
        let _ = app.emit("locked", ());
    }
}

/// A fülön lévő bejegyzések neve és színe titkosítatlanul is mentődik, hogy a zárolt
/// panel is mutathassa őket (a döntés szerint a nevek nem titkosak; jelszó nincs benne).
pub fn write_locked_names(app: &AppHandle) {
    let st = app.state::<AppState>();
    let names: Vec<serde_json::Value> = {
        let g = st.vault.lock();
        let Some(v) = g.as_ref() else { return };
        v.data.tab_entries().iter().map(|e| serde_json::json!({ "title": e.title, "color": e.color })).collect()
    };
    let _ = crate::store::write_atomic(&st.data_dir.join("tab-names.json"), &serde_json::to_vec(&names).unwrap_or_default(), false);
}

/// Frissítés telepítése közben igaz: a széf ilyenkor zárolódik, de a felület nem mutatja a
/// feloldó képernyőt és nem kér gyors feloldást, mert a program mindjárt újraindul és magától felold.
pub static UPDATING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
