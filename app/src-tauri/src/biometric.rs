//! Quick unlock with biometrics: Windows Hello (on Windows), Touch ID or the Mac's password (on macOS).
//!
//! A copy of the vault key is stored on each computer in a way that it can be recovered only with
//! the user present:
//! - **Windows:** a random challenge is signed with Windows Hello's own key (held in the TPM);
//!   the RSA signature is deterministic, so its SHA-256 digest is a stable wrapping key. The vault key
//!   is sealed with this in the `quick-unlock.json` file. Signing is possible only after a Hello
//!   confirmation (PIN, fingerprint, face).
//! - **macOS:** the vault key goes into the user's keychain, and we read it only after a successful
//!   Touch ID (or Mac password) check.
//!
//! - **Android:** the vault key is encrypted with an Android Keystore key bound to biometrics
//!   (in `quick-unlock.json`), and decrypted only after a successful fingerprint or face check.
//!
//! The master password is still asked for every `max_days` days (from the shared settings).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const DAY_MS: i64 = 86_400_000;

/// The quick unlock data stored on the computer (it holds the secret only sealed).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickUnlockFile {
    pub vault_id: String,
    /// SHA-256("george-safe-qu" ‖ vault key): to check whether the stored key is still valid
    pub key_check: String,
    /// When the master password was last entered on this computer (ms)
    pub last_password: i64,
    /// The master password is needed every this many days (copied from the shared setting, to know it when locked too)
    pub max_days: u32,
    /// Windows: the challenge of the Hello signature (base64)
    pub challenge: String,
    /// Windows: the sealed vault key (base64: nonce ‖ ciphertext)
    pub sealed: String,
    /// Windows: the name of the Hello key that signs the challenge (empty: turned on before 0.9.2, the old name)
    pub credential: String,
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
    // The label is the app's old name and stays so: the fingerprints already saved hold it.
    h.update(b"george-safe-qu");
    h.update(key);
    base64::engine::general_purpose::STANDARD.encode(h.finalize())
}

/// Why quick unlock can't be used now (None = it can).
pub fn blocked_reason(f: &QuickUnlockFile, now: i64) -> Option<String> {
    let days = f.max_days.max(1) as i64;
    if now - f.last_password > days * DAY_MS {
        return Some(trf!("{days} naponta a mesterjelszót is meg kell adni.", "the master password is also needed every {days} days."));
    }
    None
}

/// The system's name on the interface.
pub fn method_name() -> &'static str {
    if cfg!(windows) {
        "Windows Hello"
    } else if cfg!(target_os = "macos") {
        "Touch ID"
    } else if cfg!(target_os = "android") {
        tr!("ujjlenyomat", "Fingerprint")
    } else {
        ""
    }
}

/// Whether the computer has usable biometrics (or a Hello PIN). It can be slow: call it on a separate thread.
pub fn available() -> bool {
    platform::available()
}

/// Turning on: saves the vault key under the system's protection. Asks for a confirmation (Hello / Touch ID).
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

/// Recovers the vault key. Asks for a confirmation (Hello / Touch ID).
pub fn retrieve(data_dir: &Path) -> Result<Zeroizing<Vec<u8>>, String> {
    let f = load(data_dir).ok_or(tr!("A gyors feloldás nincs bekapcsolva.", "Quick unlock is not turned on."))?;
    if let Some(r) = blocked_reason(&f, vault_core::now_ms()) {
        return Err(r);
    }
    checked(&f, platform::load(&f)?)
}

fn checked(f: &QuickUnlockFile, key: Zeroizing<Vec<u8>>) -> Result<Zeroizing<Vec<u8>>, String> {
    if key_check(&key) != f.key_check {
        return Err(tr!("A tárolt kulcs érvénytelen. Add meg a mesterjelszót.", "The stored key is invalid. Enter the master password.").into());
    }
    Ok(key)
}

/// The vault key from what the floating panel decrypted with the fingerprint.
#[cfg(target_os = "android")]
pub fn stored_key(data_dir: &Path, decrypted: &str) -> Result<Zeroizing<Vec<u8>>, String> {
    use base64::Engine;
    let f = load(data_dir).ok_or(tr!("A gyors feloldás nincs bekapcsolva.", "Quick unlock is not turned on."))?;
    if let Some(r) = blocked_reason(&f, vault_core::now_ms()) {
        return Err(r);
    }
    checked(&f, base64::engine::general_purpose::STANDARD.decode(decrypted).map(Zeroizing::new).map_err(|e| e.to_string())?)
}

/// After unlocking with the master password: refreshes the time stamp and the days. True if the stored key
/// is out of date (e.g. the master password was changed on another computer) and it has to be turned on again.
pub fn password_used(data_dir: &Path, key: &[u8], max_days: u32) -> bool {
    let Some(mut f) = load(data_dir) else { return false };
    f.last_password = vault_core::now_ms();
    f.max_days = max_days;
    let stale = f.key_check != key_check(key);
    let _ = save(data_dir, &f);
    stale
}

/// Refreshes the shared setting (days) without locking.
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

    const CREDENTIAL: &str = "Perecix Safe quick unlock";
    /// The key's name before 0.9.2. A Hello key can't be renamed, and a new one would ask for Hello again: who turned
    /// quick unlock on with this one keeps it until quick unlock is turned on again.
    const OLD_CREDENTIAL: &str = "George Safe gyors feloldás";

    pub fn available() -> bool {
        KeyCredentialManager::IsSupportedAsync().and_then(|op| op.join()).unwrap_or(false)
    }

    /// Windows's security window (Hello) often opens behind the other windows: we bring it forward.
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

    /// Signs the challenge with the Hello key; the wrapping key is the signature's SHA-256 digest.
    fn kek(name: &str, challenge: &[u8], create: bool) -> Result<Zeroizing<[u8; 32]>, String> {
        let name = HSTRING::from(name);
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
        let kek = kek(CREDENTIAL, &challenge, true)?;
        let sealed = vault_core::crypto::seal(&kek, key, f.vault_id.as_bytes()).map_err(|e| e.to_string())?;
        f.credential = CREDENTIAL.into();
        f.challenge = STANDARD.encode(&challenge);
        f.sealed = serde_json::to_string(&sealed).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load(f: &QuickUnlockFile) -> Result<Zeroizing<Vec<u8>>, String> {
        let challenge = STANDARD.decode(&f.challenge).map_err(|e| e.to_string())?;
        let sealed: vault_core::crypto::Sealed = serde_json::from_str(&f.sealed).map_err(|e| e.to_string())?;
        let kek = kek(if f.credential.is_empty() { OLD_CREDENTIAL } else { f.credential.as_str() }, &challenge, false)?;
        vault_core::crypto::open(&kek, &sealed, f.vault_id.as_bytes())
            .map_err(|_| tr!("A gyors feloldás adatai nem fejthetők vissza: add meg a mesterjelszót, és kapcsold be újra.", "The quick unlock data can't be decrypted. Enter the master password and turn it on again.").into())
    }

    pub fn remove() {
        for name in [CREDENTIAL, OLD_CREDENTIAL] {
            let _ = KeyCredentialManager::DeleteAsync(&HSTRING::from(name)).and_then(|op| op.join());
        }
    }
}

// ---------------------------------------------------------------------------
// macOS: Touch ID + keychain
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod platform {
    use super::QuickUnlockFile;
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use objc2_foundation::{NSError, NSString};
    use objc2_local_authentication::{LAContext, LAPolicy};
    use zeroize::Zeroizing;

    const SERVICE: &str = "Perecix Safe quick unlock";
    /// The entry's name before 0.9.2: the key moves to the new name at the first quick unlock.
    const OLD_SERVICE: &str = "George Safe gyors feloldás";

    fn entry(service: &str, vault_id: &str) -> Result<crate::keystore::Entry, String> {
        crate::keystore::Entry::new(service, vault_id).map_err(|e| e.to_string())
    }

    pub fn available() -> bool {
        unsafe {
            let ctx = LAContext::new();
            ctx.canEvaluatePolicy_error(LAPolicy::DeviceOwnerAuthentication).is_ok()
        }
    }

    /// The reason goes into macOS's own sentence ("Perecix Safe is trying to …"), so it is in the system's language.
    fn reason(hu: &'static str, en: &'static str) -> &'static str {
        match crate::lang::system() {
            vault_core::lang::Lang::Hu => hu,
            vault_core::lang::Lang::En => en,
        }
    }

    /// Touch ID confirmation (or the Mac's password if there is no Touch ID); blocks until the user answers.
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
                    // -2 cancelled by the user, -4 by the system, -9 by the app
                    Err(if code == -2 || code == -4 || code == -9 { tr!("Megszakítva.", "Cancelled.").to_string() } else { (*err).localizedDescription().to_string() })
                };
                if let Some(tx) = tx.lock().ok().and_then(|mut g| g.take()) {
                    let _ = tx.send(r);
                }
            });
            ctx.evaluatePolicy_localizedReason_reply(LAPolicy::DeviceOwnerAuthentication, &NSString::from_str(reason), &block);
            // The context has to live until the answer.
            let r = rx.recv_timeout(std::time::Duration::from_secs(120)).unwrap_or(Err(tr!("Időtúllépés.", "Timed out.").into()));
            drop(ctx);
            r
        }
    }

    pub fn store(f: &mut QuickUnlockFile, key: &[u8]) -> Result<(), String> {
        confirm(reason("bekapcsolja a gyors feloldást", "turn on quick unlock"))?;
        entry(SERVICE, &f.vault_id)?.set_password(&STANDARD.encode(key)).map_err(|e| trf!("A kulcskarika nem írható: {e}", "Can't write to the keychain: {e}"))
    }

    pub fn load(f: &QuickUnlockFile) -> Result<Zeroizing<Vec<u8>>, String> {
        confirm(reason("feloldja a széfet", "unlock the vault"))?;
        let s = crate::keystore::read_renamed(&entry(SERVICE, &f.vault_id)?, &entry(OLD_SERVICE, &f.vault_id)?)
            .ok_or_else(|| tr!("A kulcs nincs a kulcskarikában: kapcsold be újra a gyors feloldást.", "The key is not in the keychain. Turn quick unlock on again.").to_string())?;
        STANDARD.decode(s.as_bytes()).map(Zeroizing::new).map_err(|e| e.to_string())
    }

    pub fn remove() {}

    pub fn remove_for(vault_id: &str) {
        for service in [SERVICE, OLD_SERVICE] {
            if let Ok(e) = entry(service, vault_id) {
                let _ = e.delete_credential();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Android: fingerprint (or face) + a key of the Android Keystore bound to biometrics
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
