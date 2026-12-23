//! Titkok tárolása a rendszer kulcstárában. Asztalon a `keyring` crate (Windows
//! Hitelesítőadat-kezelő, macOS kulcskarika, Linux kulcstár); Androidon az alkalmazás saját,
//! más alkalmazások számára elérhetetlen adatmappájában lévő fájl.

#[cfg(desktop)]
pub use keyring::Entry;

#[cfg(mobile)]
mod file_store {
    use std::path::PathBuf;
    use std::sync::OnceLock;

    static DIR: OnceLock<PathBuf> = OnceLock::new();

    /// Indításkor egyszer beállítandó: az alkalmazás privát adatmappája.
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
