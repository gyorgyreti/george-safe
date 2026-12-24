//! Clipboard on Android (with the clipboard-manager plugin).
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

impl ClipRecord {
    pub fn new(text: &str, clear_after_secs: u32) -> Self {
        Self { hash: hash(text), at: Instant::now(), clear_after: Duration::from_secs(clear_after_secs as u64) }
    }
}

fn hash(s: &str) -> [u8; 32] {
    Sha256::digest(s.as_bytes()).into()
}

pub fn copy(text: &str, secret: bool, clear_after_secs: u32) -> Result<Option<ClipRecord>, String> {
    let app = APP.get().ok_or(tr!("A vágólap nem érhető el.", "The clipboard is not available."))?;
    // We mark the secret as sensitive: Android 13+ does not show it in the clipboard preview.
    if secret { app.clipboard().write_secret(text.to_string()) } else { app.clipboard().write_text(text.to_string()) }
        .map_err(|e| e.to_string())?;
    if secret && clear_after_secs > 0 {
        Ok(Some(ClipRecord::new(text, clear_after_secs)))
    } else {
        Ok(None)
    }
}

pub fn clear_if_ours(rec: &ClipRecord) -> bool {
    let Some(app) = APP.get() else { return false };
    match app.clipboard().read_text() {
        Ok(cur) if hash(&cur) == rec.hash => app.clipboard().clear().is_ok(),
        Ok(_) => false,
        // In the background Android does not allow reading the clipboard: we assume then that it
        // still holds our copy, and clear it.
        Err(_) => app.clipboard().clear().is_ok(),
    }
}
