//! Clipboard: keeping secrets out of the clipboard history and sync, then clearing.

use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

pub struct ClipRecord {
    hash: [u8; 32],
    pub at: Instant,
    pub clear_after: Duration,
}

fn hash(s: &str) -> [u8; 32] {
    Sha256::digest(s.as_bytes()).into()
}

/// Text to the clipboard. With `secret`, the system's history and cloud do not get it.
pub fn copy(text: &str, secret: bool, clear_after_secs: u32) -> Result<Option<ClipRecord>, String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    let set = cb.set();
    #[cfg(windows)]
    let set = {
        use arboard::SetExtWindows;
        if secret {
            set.exclude_from_history().exclude_from_cloud().exclude_from_monitoring()
        } else {
            set
        }
    };
    #[cfg(target_os = "macos")]
    let set = {
        use arboard::SetExtApple;
        if secret {
            set.exclude_from_history()
        } else {
            set
        }
    };
    set.text(text.to_string()).map_err(|e| e.to_string())?;
    if secret && clear_after_secs > 0 {
        Ok(Some(ClipRecord { hash: hash(text), at: Instant::now(), clear_after: Duration::from_secs(clear_after_secs as u64) }))
    } else {
        Ok(None)
    }
}

/// Clears the clipboard if it still holds our secret. Returns true if it did.
pub fn clear_if_ours(rec: &ClipRecord) -> bool {
    let Ok(mut cb) = arboard::Clipboard::new() else { return false };
    match cb.get_text() {
        Ok(cur) if hash(&cur) == rec.hash => {
            let _ = cb.clear();
            true
        }
        _ => false,
    }
}
