//! Vágólap: a titkok kizárása a vágólap-előzményekből és -szinkronból, majd törlés.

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

/// Szöveg a vágólapra. `secret` esetén a rendszer előzményei és felhője nem kapja meg.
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

/// Törli a vágólapot, ha még a mi titkunk van rajta. Igazat ad, ha törölt.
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
