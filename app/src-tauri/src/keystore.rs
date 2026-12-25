//! Stores secrets in the system's keychain. On desktops the `keyring` crate (Windows
//! Credential Manager, macOS keychain, Linux keyring); on Android a file in the app's own
//! data folder, which other apps can't reach.

#[cfg(desktop)]
pub use keyring::Entry;

/// A secret whose entry got a new name: read from the new entry, else from the old one, and then moved to the new name.
/// The old entry is deleted only once the new one is written, so the secret is never lost.
#[cfg(any(target_os = "macos", test))]
pub fn read_renamed(new: &Entry, old: &Entry) -> Result<Option<zeroize::Zeroizing<String>>, String> {
    if let Some(s) = read(new)? {
        return Ok(Some(s));
    }
    let Some(s) = read(old)? else { return Ok(None) };
    if new.set_password(&s).is_ok() {
        let _ = old.delete_credential();
    }
    Ok(Some(s))
}

/// None if there is no such entry. An error if the system does not give it: then turning something on again or signing in
/// again would not help either, so it must not look like a missing one.
#[cfg(desktop)]
pub fn read(e: &Entry) -> Result<Option<zeroize::Zeroizing<String>>, String> {
    match e.get_password() {
        Ok(s) => Ok(Some(zeroize::Zeroizing::new(s))),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(refused(&e)),
    }
}

#[cfg(desktop)]
pub fn refused(e: &keyring::Error) -> String {
    if cfg!(target_os = "macos") {
        trf!("A macOS kulcskarikája most nem használható ({e}). Ha ez ismétlődik, indítsd újra a Macet.", "The macOS keychain can't be used now ({e}). If this keeps happening, restart the Mac.")
    } else {
        trf!("A rendszer kulcstára most nem használható ({e}).", "The system's key store can't be used now ({e}).")
    }
}

#[cfg(mobile)]
pub fn read(e: &Entry) -> Result<Option<zeroize::Zeroizing<String>>, String> {
    Ok(e.get_password().ok().map(zeroize::Zeroizing::new))
}

#[cfg(mobile)]
mod file_store {
    use std::path::PathBuf;
    use std::sync::OnceLock;

    static DIR: OnceLock<PathBuf> = OnceLock::new();

    /// To be set once at start: the app's private data folder.
    pub fn init(dir: PathBuf) {
        let _ = DIR.set(dir.join("secrets"));
    }

    pub struct Entry {
        path: PathBuf,
    }

    impl Entry {
        pub fn new(service: &str, user: &str) -> Result<Self, String> {
            let dir = DIR.get().ok_or(tr!("A kulcstár nincs előkészítve.", "The key store is not ready."))?;
            let name: String = format!("{service}-{user}").chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
            Ok(Self { path: dir.join(name) })
        }
        pub fn get_password(&self) -> Result<String, String> {
            std::fs::read_to_string(&self.path).map_err(|e| e.to_string())
        }
        pub fn set_password(&self, v: &str) -> Result<(), String> {
            if let Some(d) = self.path.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            crate::store::write_atomic(&self.path, v.as_bytes(), false).map_err(|e| e.to_string())
        }
        pub fn delete_credential(&self) -> Result<(), String> {
            std::fs::remove_file(&self.path).map_err(|e| e.to_string())
        }
    }
}

#[cfg(mobile)]
pub use file_store::{init, Entry};

#[cfg(all(test, any(windows, target_os = "macos")))]
mod tests {
    use super::{read_renamed, Entry};

    /// On the machine's real keychain, under names of the test's own.
    #[test]
    fn a_secret_moves_to_the_new_name() {
        let user = format!("test-{}", std::process::id());
        let (new, old) = (Entry::new("Perecix Safe test new", &user).unwrap(), Entry::new("Perecix Safe test old", &user).unwrap());
        assert!(read_renamed(&new, &old).unwrap().is_none());
        old.set_password("secret").unwrap();
        assert_eq!(read_renamed(&new, &old).unwrap().unwrap().as_str(), "secret");
        assert!(old.get_password().is_err(), "the old entry is gone");
        assert_eq!(read_renamed(&new, &old).unwrap().unwrap().as_str(), "secret");
        new.delete_credential().unwrap();
    }

    /// A key store that refuses is not the same as a missing entry.
    #[test]
    fn a_refusal_is_told() {
        use keyring::{mock::MockCredential, Entry as E, Error};
        let e = E::new_with_credential(Box::<MockCredential>::default());
        assert!(super::read(&e).unwrap().is_none());
        e.get_credential().downcast_ref::<MockCredential>().unwrap().set_error(Error::NoStorageAccess("refused".into()));
        assert!(super::read(&e).unwrap_err().contains("refused"));
        e.set_password("secret").unwrap();
        assert_eq!(super::read(&e).unwrap().unwrap().as_str(), "secret");
    }
}
