//! Gyors feloldás biometriával: Windows Hello (Windowson), Touch ID vagy a Mac jelszava (macOS-en).
//!
//! A széfkulcs egy példányát gépenként tároljuk úgy, hogy csak a felhasználó jelenlétével legyen
//! visszanyerhető:
//! - **Windows:** a Windows Hello saját (TPM-ben tartott) kulcsával aláírunk egy véletlen kihívást;
//!   az RSA-aláírás determinisztikus, így a SHA-256 kivonata egy stabil burkolókulcs. Ezzel van
//!   lezárva a széfkulcs a `quick-unlock.json` fájlban. Aláírni csak Hello-megerősítés (PIN,
//!   ujjlenyomat, arc) után lehet.
//! - **macOS:** a széfkulcs a felhasználó kulcskarikájába kerül, és csak egy sikeres Touch ID-
//!   (vagy Mac-jelszó-) ellenőrzés után olvassuk ki.
//!
//! - **Android:** a széfkulcsot az Android Keystore egy biometriához kötött kulcsával titkosítjuk
//!   (a `quick-unlock.json`-ban), és csak sikeres ujjlenyomat- vagy arcellenőrzés után fejtjük vissza.
//!
//! A mesterjelszót `max_days` naponként így is kérjük (a közös beállításokból).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const DAY_MS: i64 = 86_400_000;

/// A gépen tárolt gyors feloldási adatok (titkot csak lezárva tartalmaz).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickUnlockFile {
    pub vault_id: String,
    /// SHA-256(„george-safe-qu” ‖ széfkulcs): annak ellenőrzésére, hogy a tárolt kulcs még érvényes-e
    pub key_check: String,
    /// Mikor adták meg utoljára a mesterjelszót ezen a gépen (ms)
    pub last_password: i64,
    /// Ennyi naponként kell a mesterjelszó (a közös beállításból másolva, hogy zárolva is tudjuk)
    pub max_days: u32,
    /// Windows: a Hello-aláírás kihívása (base64)
    pub challenge: String,
    /// Windows: a lezárt széfkulcs (base64: nonce ‖ titkosított)
    pub sealed: String,
}

pub fn file_path(data_dir: &Path) -> PathBuf {
    data_dir.join("quick-unlock.json")
}

pub fn load(data_dir: &Path) -> Option<QuickUnlockFile> {
    std::fs::read(file_path(data_dir)).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

fn save(data_dir: &Path, f: &QuickUnlockFile) -> Result<(), String> {
    crate::store::write_atomic(&file_path(data_dir), &serde_json::to_vec_pretty(f).map_err(|e| e.to_string())?, false)
        .map_err(|e| trf!("A gyors feloldás nem menthető: {e}", "Can't save quick unlock: {e}"))
}

pub fn key_check(key: &[u8]) -> String {
    use base64::Engine;
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    // A felirat a program régi neve, és az is marad: a már elmentett lenyomatokban ez van.
    h.update(b"george-safe-qu");
    h.update(key);
    base64::engine::general_purpose::STANDARD.encode(h.finalize())
}

/// Miért nem használható most a gyors feloldás (None = használható).
pub fn blocked_reason(f: &QuickUnlockFile, now: i64) -> Option<String> {
    let days = f.max_days.max(1) as i64;
    if now - f.last_password > days * DAY_MS {
        return Some(trf!("{days} naponta a mesterjelszót is meg kell adni.", "the master password is also needed every {days} days."));
    }
    None
}

/// A rendszer neve a felületen.
pub fn method_name() -> &'static str {
    if cfg!(windows) {
        "Windows Hello"
    } else if cfg!(target_os = "macos") {
        "Touch ID"
    } else if cfg!(target_os = "android") {
        "ujjlenyomat"
    } else {
        ""
    }
}

/// Van-e a gépen használható biometria (vagy Hello-PIN). Lassú lehet: külön szálon hívandó.
pub fn available() -> bool {
    platform::available()
}

/// Bekapcsolás: a széfkulcs elmentése a rendszer védelmével. Megerősítést kér (Hello / Touch ID).
pub fn enroll(data_dir: &Path, vault_id: &str, key: &[u8], max_days: u32) -> Result<(), String> {
    let mut f = QuickUnlockFile {
        vault_id: vault_id.into(),
        key_check: key_check(key),
        last_password: vault_core::now_ms(),
        max_days,
        ..Default::default()
    };
    platform::store(&mut f, key)?;
    save(data_dir, &f)
}

/// A széfkulcs visszanyerése. Megerősítést kér (Hello / Touch ID).
pub fn retrieve(data_dir: &Path) -> Result<Zeroizing<Vec<u8>>, String> {
    let f = load(data_dir).ok_or(tr!("A gyors feloldás nincs bekapcsolva.", "Quick unlock is not turned on."))?;
    if let Some(r) = blocked_reason(&f, vault_core::now_ms()) {
        return Err(r);
    }
    let key = platform::load(&f)?;
    if key_check(&key) != f.key_check {
        return Err(tr!("A tárolt kulcs érvénytelen. Add meg a mesterjelszót.", "The stored key is invalid. Enter the master password.").into());
    }
    Ok(key)
}

/// Mesterjelszavas feloldás után: az időbélyeg és a napok frissítése. Igaz, ha a tárolt kulcs
/// elavult (pl. a mesterjelszó egy másik gépen megváltozott), és újra be kell kapcsolni.
pub fn password_used(data_dir: &Path, key: &[u8], max_days: u32) -> bool {
    let Some(mut f) = load(data_dir) else { return false };
    f.last_password = vault_core::now_ms();
    f.max_days = max_days;
    let stale = f.key_check != key_check(key);
    let _ = save(data_dir, &f);
    stale
}

/// A közös beállítás (napok) frissítése zárolás nélkül.
pub fn set_max_days(data_dir: &Path, max_days: u32) {
    if let Some(mut f) = load(data_dir) {
        if f.max_days != max_days {
            f.max_days = max_days;
            let _ = save(data_dir, &f);
        }
    }
}

pub fn disable(data_dir: &Path) {
    #[cfg(target_os = "macos")]
    if let Some(f) = load(data_dir) {
        platform::remove_for(&f.vault_id);
    }
    platform::remove();
    let _ = std::fs::remove_file(file_path(data_dir));
}

// ---------------------------------------------------------------------------
// Windows Hello
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod platform {
    use super::QuickUnlockFile;
    use ::windows::core::HSTRING;
    use ::windows::Security::Credentials::{KeyCredentialCreationOption, KeyCredentialManager, KeyCredentialStatus};
    use ::windows::Security::Cryptography::CryptographicBuffer;
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use sha2::Digest;
    use zeroize::Zeroizing;

    /// A program régi neve, és az is marad: ezen a néven van a felhasználók Hello-kulcsa.
    const CREDENTIAL: &str = "George Safe gyors feloldás";

    pub fn available() -> bool {
        KeyCredentialManager::IsSupportedAsync().and_then(|op| op.join()).unwrap_or(false)
    }

    /// A Windows biztonsági ablaka (Hello) gyakran a többi ablak mögött nyílik meg: előrehozzuk.
    fn bring_prompt_to_front() {
        std::thread::spawn(|| {
            use ::windows::core::w;
            use ::windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow};
            for _ in 0..40 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                unsafe {
                    if let Ok(h) = FindWindowW(w!("Credential Dialog Xaml Host"), None) {
                        if !h.is_invalid() {
                            let _ = SetForegroundWindow(h);
                            return;
                        }
                    }
                }
            }
        });
    }

    fn status_msg(s: KeyCredentialStatus) -> String {
        match s {
            KeyCredentialStatus::UserCanceled => tr!("Megszakítva.", "Cancelled.").into(),
            KeyCredentialStatus::NotFound => tr!("A Windows Hello-kulcs nem található: kapcsold be újra a gyors feloldást.", "The Windows Hello key was not found. Turn quick unlock on again.").into(),
            KeyCredentialStatus::UserPrefersPassword => tr!("Mesterjelszó választva.", "Master password chosen.").into(),
            KeyCredentialStatus::SecurityDeviceLocked => tr!("A biztonsági eszköz zárolva van. Próbáld később, vagy add meg a mesterjelszót.", "The security device is locked. Try again later, or enter the master password.").into(),
            _ => tr!("A Windows Hello nem érhető el.", "Windows Hello is not available.").into(),
        }
    }

    /// A kihívás aláírása a Hello-kulccsal; a burkolókulcs az aláírás SHA-256 kivonata.
    fn kek(challenge: &[u8], create: bool) -> Result<Zeroizing<[u8; 32]>, String> {
        let name = HSTRING::from(CREDENTIAL);
        bring_prompt_to_front();
        let res = if create {
            KeyCredentialManager::RequestCreateAsync(&name, KeyCredentialCreationOption::ReplaceExisting)
        } else {
            KeyCredentialManager::OpenAsync(&name)
        }
        .and_then(|op| op.join())
        .map_err(|e| trf!("Windows Hello hiba: {e}", "Windows Hello error: {e}"))?;
        let status = res.Status().map_err(|e| e.to_string())?;
        if status != KeyCredentialStatus::Success {
            return Err(status_msg(status));
        }
        let cred = res.Credential().map_err(|e| e.to_string())?;
        let buf = CryptographicBuffer::CreateFromByteArray(challenge).map_err(|e| e.to_string())?;
        if !create {
            bring_prompt_to_front();
        }
        let signed = cred.RequestSignAsync(&buf).and_then(|op| op.join()).map_err(|e| trf!("Windows Hello hiba: {e}", "Windows Hello error: {e}"))?;
        let status = signed.Status().map_err(|e| e.to_string())?;
        if status != KeyCredentialStatus::Success {
            return Err(status_msg(status));
        }
        let sig_buf = signed.Result().map_err(|e| e.to_string())?;
        let mut sig = ::windows::core::Array::<u8>::new();
        CryptographicBuffer::CopyToByteArray(&sig_buf, &mut sig).map_err(|e| e.to_string())?;
        let mut out = Zeroizing::new([0u8; 32]);
        out.copy_from_slice(&sha2::Sha256::digest(&sig[..]));
        Ok(out)
    }

    pub fn store(f: &mut QuickUnlockFile, key: &[u8]) -> Result<(), String> {
        let challenge = vault_core::crypto::random_bytes(32);
        let kek = kek(&challenge, true)?;
        let sealed = vault_core::crypto::seal(&kek, key, f.vault_id.as_bytes()).map_err(|e| e.to_string())?;
        f.challenge = STANDARD.encode(&challenge);
        f.sealed = serde_json::to_string(&sealed).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load(f: &QuickUnlockFile) -> Result<Zeroizing<Vec<u8>>, String> {
        let challenge = STANDARD.decode(&f.challenge).map_err(|e| e.to_string())?;
        let sealed: vault_core::crypto::Sealed = serde_json::from_str(&f.sealed).map_err(|e| e.to_string())?;
        let kek = kek(&challenge, false)?;
        vault_core::crypto::open(&kek, &sealed, f.vault_id.as_bytes())
            .map_err(|_| tr!("A gyors feloldás adatai nem fejthetők vissza: add meg a mesterjelszót, és kapcsold be újra.", "The quick unlock data can't be decrypted. Enter the master password and turn it on again.").into())
    }

    pub fn remove() {
        let _ = KeyCredentialManager::DeleteAsync(&HSTRING::from(CREDENTIAL)).and_then(|op| op.join());
    }
}

// ---------------------------------------------------------------------------
// macOS: Touch ID + kulcskarika
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod platform {
    use super::QuickUnlockFile;
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use objc2_foundation::{NSError, NSString};
    use objc2_local_authentication::{LAContext, LAPolicy};
    use zeroize::Zeroizing;

    /// A program régi neve, és az is marad: ezen a néven van a kulcs a kulcskarikában.
    const SERVICE: &str = "George Safe gyors feloldás";

    fn entry(vault_id: &str) -> Result<crate::keystore::Entry, String> {
        crate::keystore::Entry::new(SERVICE, vault_id).map_err(|e| e.to_string())
    }

    pub fn available() -> bool {
        unsafe {
            let ctx = LAContext::new();
            ctx.canEvaluatePolicy_error(LAPolicy::DeviceOwnerAuthentication).is_ok()
        }
    }

    /// Touch ID (vagy a Mac jelszava, ha nincs Touch ID) megerősítés; blokkol, amíg a felhasználó válaszol.
    fn confirm(reason: &str) -> Result<(), String> {
        let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
        unsafe {
            let ctx = LAContext::new();
            ctx.setLocalizedFallbackTitle(Some(&NSString::from_str("")));
            let tx = std::sync::Mutex::new(Some(tx));
            let block = block2::RcBlock::new(move |ok: objc2::runtime::Bool, err: *mut NSError| {
                let r = if ok.as_bool() {
                    Ok(())
                } else if err.is_null() {
                    Err(tr!("Megszakítva.", "Cancelled.").to_string())
                } else {
                    let code = (*err).code();
                    // -2 felhasználó megszakította, -4 rendszer, -9 alkalmazás
                    Err(if code == -2 || code == -4 || code == -9 { tr!("Megszakítva.", "Cancelled.").to_string() } else { (*err).localizedDescription().to_string() })
                };
                if let Some(tx) = tx.lock().ok().and_then(|mut g| g.take()) {
                    let _ = tx.send(r);
                }
            });
            ctx.evaluatePolicy_localizedReason_reply(LAPolicy::DeviceOwnerAuthentication, &NSString::from_str(reason), &block);
            // A kontextusnak a válaszig élnie kell.
            let r = rx.recv_timeout(std::time::Duration::from_secs(120)).unwrap_or(Err(tr!("Időtúllépés.", "Timed out.").into()));
            drop(ctx);
            r
        }
    }

    pub fn store(f: &mut QuickUnlockFile, key: &[u8]) -> Result<(), String> {
        confirm(tr!("bekapcsolja a gyors feloldást", "turn on quick unlock"))?;
        entry(&f.vault_id)?.set_password(&STANDARD.encode(key)).map_err(|e| trf!("A kulcskarika nem írható: {e}", "Can't write to the keychain: {e}"))
    }

    pub fn load(f: &QuickUnlockFile) -> Result<Zeroizing<Vec<u8>>, String> {
        confirm(tr!("feloldja a széfet", "unlock the vault"))?;
        let s = Zeroizing::new(entry(&f.vault_id)?.get_password().map_err(|_| tr!("A kulcs nincs a kulcskarikában: kapcsold be újra a gyors feloldást.", "The key is not in the keychain. Turn quick unlock on again.").to_string())?);
        STANDARD.decode(s.as_bytes()).map(Zeroizing::new).map_err(|e| e.to_string())
    }

    pub fn remove() {}

    pub fn remove_for(vault_id: &str) {
        if let Ok(e) = entry(vault_id) {
            let _ = e.delete_credential();
        }
    }
}

// ---------------------------------------------------------------------------
// Android: ujjlenyomat (vagy arc) + az Android Keystore biometriához kötött kulcsa
// ---------------------------------------------------------------------------

#[cfg(target_os = "android")]
pub use platform::init;

#[cfg(target_os = "android")]
mod platform {
    use super::QuickUnlockFile;
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use std::sync::OnceLock;
    use tauri::AppHandle;
    use tauri_plugin_biometric::{AuthOptions, BiometricExt};
    use zeroize::Zeroizing;

    static APP: OnceLock<AppHandle> = OnceLock::new();

    pub fn init(app: &AppHandle) {
        let _ = APP.set(app.clone());
    }

    fn app() -> Result<&'static AppHandle, String> {
        APP.get().ok_or_else(|| tr!("Az alkalmazás még nem indult el.", "The app has not started yet.").to_string())
    }

    pub fn available() -> bool {
        app().ok().and_then(|a| a.biometric().status().ok()).map(|s| s.is_available).unwrap_or(false)
    }

    fn opts(reason: &str) -> AuthOptions {
        AuthOptions {
            title: Some("Perecix Safe".into()),
            subtitle: Some(reason.into()),
            cancel_title: Some(tr!("Mégse", "Cancel").into()),
            ..Default::default()
        }
    }

    fn msg(e: tauri_plugin_biometric::Error) -> String {
        let t = e.to_string();
        if t.contains("cancel") || t.contains("Cancel") {
            tr!("Megszakítva.", "Cancelled.").into()
        } else if t.contains("invalidated") || t.contains("KeyPermanentlyInvalidated") {
            tr!("Megváltoztak az ujjlenyomatok: kapcsold be újra a gyors feloldást.", "The fingerprints have changed. Turn quick unlock on again.").into()
        } else {
            trf!("Az ujjlenyomatos feloldás nem sikerült: {t}", "Fingerprint unlock failed: {t}")
        }
    }

    pub fn store(f: &mut QuickUnlockFile, key: &[u8]) -> Result<(), String> {
        let plain = Zeroizing::new(STANDARD.encode(key));
        let mut o = opts(tr!("A gyors feloldás bekapcsolása", "Turn on quick unlock"));
        o.data_to_encrypt = Some(plain.to_string());
        let r = app()?.biometric().biometric_cipher(tr!("A gyors feloldás bekapcsolása", "Turn on quick unlock").into(), o).map_err(msg)?;
        f.sealed = r.data;
        Ok(())
    }

    pub fn load(f: &QuickUnlockFile) -> Result<Zeroizing<Vec<u8>>, String> {
        if f.sealed.is_empty() {
            return Err(tr!("Kapcsold be újra a gyors feloldást.", "Turn quick unlock on again.").into());
        }
        let mut o = opts(tr!("A széf feloldása", "Unlock the vault"));
        o.data_to_decrypt = Some(f.sealed.clone());
        let r = app()?.biometric().biometric_cipher(tr!("A széf feloldása", "Unlock the vault").into(), o).map_err(msg)?;
        let s = Zeroizing::new(r.data);
        STANDARD.decode(s.as_bytes()).map(Zeroizing::new).map_err(|e| e.to_string())
    }

    pub fn remove() {}
}

#[cfg(not(any(windows, target_os = "macos", target_os = "android")))]
mod platform {
    use super::QuickUnlockFile;
    use zeroize::Zeroizing;

    pub fn available() -> bool {
        false
    }
    pub fn store(_: &mut QuickUnlockFile, _: &[u8]) -> Result<(), String> {
        Err(tr!("Ezen a rendszeren nincs gyors feloldás.", "Quick unlock is not available on this system.").into())
    }
    pub fn load(_: &QuickUnlockFile) -> Result<Zeroizing<Vec<u8>>, String> {
        Err(tr!("Ezen a rendszeren nincs gyors feloldás.", "Quick unlock is not available on this system.").into())
    }
    pub fn remove() {}
}
