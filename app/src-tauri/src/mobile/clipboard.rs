//! Vágólap Androidon (a clipboard-manager bővítménnyel).
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;

static APP: OnceLock<AppHandle> = OnceLock::new();

pub fn init(app: AppHandle) {
    let _ = APP.set(app);
}

pub struct ClipRecord {
    hash: [u8; 32],
    pub at: Instant,
    pub clear_after: Duration,
}

fn hash(s: &str) -> [u8; 32] {
    Sha256::digest(s.as_bytes()).into()
}

pub fn copy(text: &str, secret: bool, clear_after_secs: u32) -> Result<Option<ClipRecord>, String> {
    let app = APP.get().ok_or(tr!("A vágólap nem érhető el.", "The clipboard is not available."))?;
    // A titkot érzékenynek jelöljük: az Android 13+ nem mutatja a vágólap-előnézetben.
    if secret { app.clipboard().write_secret(text.to_string()) } else { app.clipboard().write_text(text.to_string()) }
        .map_err(|e| e.to_string())?;
    if secret && clear_after_secs > 0 {
        Ok(Some(ClipRecord { hash: hash(text), at: Instant::now(), clear_after: Duration::from_secs(clear_after_secs as u64) }))
    } else {
        Ok(None)
    }
}

pub fn clear_if_ours(rec: &ClipRecord) -> bool {
    let Some(app) = APP.get() else { return false };
    match app.clipboard().read_text() {
        Ok(cur) if hash(&cur) == rec.hash => app.clipboard().clear().is_ok(),
        Ok(_) => false,
        // Háttérben az Android nem engedi olvasni a vágólapot: ilyenkor feltételezzük, hogy
        // még a mi másolatunk van rajta, és töröljük.
        Err(_) => app.clipboard().clear().is_ok(),
    }
}
