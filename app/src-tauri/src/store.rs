//! Fájlok biztonságos írása: ideiglenes fájl, majd csere; az előző változat .bak-ba kerül.

use std::io::Write;
use std::path::{Path, PathBuf};

pub fn write_atomic(path: &Path, bytes: &[u8], keep_backup: bool) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if keep_backup && path.exists() {
        let bak = backup_path(path);
        let _ = std::fs::copy(path, bak);
    }
    let tmp = {
        use rand::RngCore;
        let mut r = [0u8; 8];
        rand::rngs::OsRng.fill_bytes(&mut r);
        let name = format!(".{}.{:016x}.tmp", path.file_name().and_then(|n| n.to_str()).unwrap_or("gsafe"), u64::from_le_bytes(r));
        path.with_file_name(name)
    };
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

pub fn backup_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".bak");
    PathBuf::from(s)
}
