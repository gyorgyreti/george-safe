//! Chooses the app's language: the setting decides, and for "system" the system's language.

use vault_core::lang::{self, Lang};

/// On phones the interface tells the system's language (navigator.language).
#[cfg(mobile)]
static BROWSER: parking_lot::Mutex<String> = parking_lot::Mutex::new(String::new());

pub fn set_browser_locale(_locale: &str) {
    #[cfg(mobile)]
    {
        *BROWSER.lock() = _locale.to_string();
    }
}

#[cfg(desktop)]
fn system_locale() -> String {
    sys_locale::get_locale().unwrap_or_default()
}

#[cfg(mobile)]
fn system_locale() -> String {
    BROWSER.lock().clone()
}

/// The system's language, whatever the app's own setting is: for a text the system puts into a sentence of its own.
#[cfg(target_os = "macos")]
pub fn system() -> Lang {
    Lang::from_locale(&system_locale())
}

/// Applies the setting ("system" | "hu" | "en").
pub fn apply(setting: &str) -> Lang {
    let l = match setting {
        "hu" => Lang::Hu,
        "en" => Lang::En,
        _ => Lang::from_locale(&system_locale()),
    };
    lang::set(l);
    l
}
