//! A program nyelvének kiválasztása: a beállítás dönt, „system” esetén a rendszer nyelve.

use vault_core::lang::{self, Lang};

/// Telefonon a rendszer nyelvét a felület mondja meg (navigator.language).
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

/// A beállítás („system” | „hu” | „en”) érvényesítése.
pub fn apply(setting: &str) -> Lang {
    let l = match setting {
        "hu" => Lang::Hu,
        "en" => Lang::En,
        _ => Lang::from_locale(&system_locale()),
    };
    lang::set(l);
    l
}
