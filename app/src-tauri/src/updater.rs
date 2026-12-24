//! Automatic update: from the `latest.json` of GitHub Releases, with a signature check.
//! It looks at start and then every 6 hours; it installs over the existing one (without the uninstaller),
//! then restarts. The vault and the settings stay in the user's data folder.

use std::time::Duration;

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

#[derive(Default)]
pub struct UpdateState {
    pending: Mutex<Option<Update>>,
}

#[derive(Clone, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: String,
}

fn info(u: &Update) -> UpdateInfo {
    UpdateInfo { version: u.version.clone(), current: u.current_version.clone(), notes: u.body.clone().unwrap_or_default() }
}

pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let found = match updater.check().await {
        // The Mac's files may join a release later than the others: until then there is nothing new for a Mac.
        Err(tauri_plugin_updater::Error::TargetsNotFound(_)) => None,
        r => r.map_err(|e| trf!("A frissítés nem ellenőrizhető: {e}", "Can't check for updates: {e}"))?,
    };
    let st = app.state::<UpdateState>();
    let out = found.as_ref().map(info);
    *st.pending.lock() = found;
    if let Some(i) = &out {
        let _ = app.emit("update-available", i.clone());
    }
    Ok(out)
}

pub fn pending(app: &AppHandle) -> Option<UpdateInfo> {
    app.state::<UpdateState>().pending.lock().as_ref().map(info)
}

pub async fn install(app: AppHandle) -> Result<(), String> {
    let upd = app.state::<UpdateState>().pending.lock().take();
    let upd = match upd {
        Some(u) => u,
        None => {
            check(&app).await?;
            app.state::<UpdateState>().pending.lock().take().ok_or(tr!("Nincs elérhető frissítés.", "No update is available."))?
        }
    };
    // Carries the unlocked state over the restart (valid for 5 minutes at most), then locks
    // (a secret left on the clipboard is cleared too).
    let resume = {
        let st = app.state::<crate::state::AppState>();
        let g = st.vault.lock();
        g.as_ref().map(|v| (v.vault_id().to_string(), v.export_key()))
    };
    if let Some((id, key)) = resume {
        if let Err(e) = crate::resume::save(&id, &key) {
            log::warn!("can't carry the unlocked state over the update: {e}");
        }
    }
    crate::state::UPDATING.store(true, std::sync::atomic::Ordering::SeqCst);
    crate::state::lock(&app);
    let a = app.clone();
    let mut got: u64 = 0;
    upd.download_and_install(
        move |chunk, total| {
            got += chunk as u64;
            let _ = a.emit("update-progress", serde_json::json!({ "done": got, "total": total }));
        },
        || {},
    )
    .await
    .map_err(|e| {
        crate::state::UPDATING.store(false, std::sync::atomic::Ordering::SeqCst);
        crate::resume::clear();
        app.state::<crate::state::AppState>().pinned.store(false, std::sync::atomic::Ordering::Relaxed);
        let _ = app.emit("locked", ());
        trf!("A frissítés nem sikerült: {e}", "The update failed: {e}")
    })?;
    app.restart();
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        // Do not load the computer in the first minute after the start.
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            if let Err(e) = check(&app).await {
                log::warn!("{e}");
            }
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
}
