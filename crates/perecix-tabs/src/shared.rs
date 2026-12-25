//! The folder the Perecix apps on this computer share. Only the tabs' places are in it, and locks that tell who is running.

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use crate::Wish;

/// More than this is not a place of a tab.
const MOST: u64 = 4096;

/// The user's own folder for it; no other user reads or writes it.
pub fn folder() -> Option<PathBuf> {
    let from = |k: &str| std::env::var_os(k).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = if cfg!(windows) {
        from("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        from("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        from("XDG_DATA_HOME").or_else(|| from("HOME").map(|h| h.join(".local/share")))
    };
    Some(base?.join("Perecix").join("tabs"))
}

/// A lock that lasts while this is kept (or while the program runs).
pub struct Held(#[allow(dead_code)] File);

pub struct Shared {
    dir: PathBuf,
    app: String,
    written: Mutex<Option<Wish>>,
    _alive: Option<Held>,
}

fn lock(dir: &Path, name: &str) -> Option<Held> {
    let f = File::options().create(true).truncate(false).read(true).write(true).open(dir.join(format!("{name}.lock"))).ok()?;
    // Somebody may just be looking whether it is locked.
    for _ in 0..20 {
        match f.try_lock() {
            Ok(()) => return Some(Held(f)),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
            Err(_) => return None,
        }
    }
    None
}

impl Shared {
    /// `app`: a short name in small letters. If the folder can't be used, the app goes on alone.
    pub fn open(dir: PathBuf, app: &str) -> Self {
        let _ = fs::create_dir_all(&dir);
        Self { _alive: lock(&dir, app), dir, app: app.into(), written: Mutex::default() }
    }

    /// Tells the others where my tab would like to be; `None`: it is not shown.
    pub fn publish(&self, wish: Option<&Wish>) {
        let mut last = self.written.lock().unwrap_or_else(|e| e.into_inner());
        let file = self.dir.join(format!("{}.json", self.app));
        let done = match wish {
            Some(w) if last.as_ref() == Some(w) => return,
            Some(w) => write(&file, w),
            None => fs::remove_file(&file).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
        };
        *last = wish.filter(|_| done.is_ok()).cloned();
    }

    /// The wishes of the other apps that are running.
    pub fn others(&self) -> Vec<Wish> {
        let mut out: Vec<Wish> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                let name = path.file_stem()?.to_str()?.to_string();
                if path.extension()? != "json" || name == self.app || !e.metadata().is_ok_and(|m| m.is_file() && m.len() <= MOST) || !self.running(&name) {
                    return None;
                }
                serde_json::from_slice::<Wish>(&fs::read(&path).ok()?).ok().filter(|w| w.app == name && w.sane())
            })
            .collect();
        out.sort_by(|a, b| a.app.cmp(&b.app));
        out
    }

    /// Whether that app runs, or somebody holds the lock of that name.
    pub fn running(&self, name: &str) -> bool {
        File::open(self.dir.join(format!("{name}.lock"))).is_ok_and(|f| matches!(f.try_lock_shared(), Err(TryLockError::WouldBlock)))
    }

    /// Holds a lock of another name: a sign for the other apps (`running` sees it) that goes away with this program.
    pub fn hold(&self, name: &str) -> Option<Held> {
        lock(&self.dir, name)
    }
}

/// In one step, so that nobody reads half of it.
fn write(file: &Path, w: &Wish) -> io::Result<()> {
    let part = file.with_extension("part");
    fs::write(&part, serde_json::to_vec(w)?)?;
    fs::rename(&part, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wish(app: &str) -> Wish {
        Wish { app: app.into(), edge: "right".into(), area: [0.0, 0.0, 1000.0, 800.0], ratio: 0.25, long: 84.0, short: 18.0, moved: 0, rank: 0 }
    }

    #[test]
    fn they_see_each_other_only_while_they_run() {
        let dir = std::env::temp_dir().join(format!("perecix-tabs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (a, b) = (Shared::open(dir.clone(), "safe"), Shared::open(dir.clone(), "notes"));
        assert!(b.others().is_empty());
        a.publish(Some(&wish("safe")));
        b.publish(Some(&wish("notes")));
        assert_eq!((a.others(), b.others()), (vec![wish("notes")], vec![wish("safe")]));
        a.publish(None);
        assert!(b.others().is_empty(), "a hidden tab takes no place");
        a.publish(Some(&wish("safe")));
        drop(a);
        assert!(b.others().is_empty(), "its file is there, but it does not run");
        let a = Shared::open(dir.clone(), "safe");
        assert_eq!(b.others().len(), 1);

        // Whatever is in the folder, it is only read as a place.
        for bad in ["{", "[]", r#"{"app":"x"}"#, &serde_json::to_string(&Wish { ratio: 1e9, ..wish("safe") }).unwrap(), &serde_json::to_string(&wish("other")).unwrap(), &" ".repeat(9999)] {
            fs::write(dir.join("safe.json"), bad).unwrap();
            assert!(b.others().is_empty(), "{}", &bad[..bad.len().min(40)]);
        }
        let h = b.hold("notes-out").unwrap();
        assert!(a.running("notes-out") && !a.running("nothing"));
        drop(h);
        assert!(!a.running("notes-out"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
