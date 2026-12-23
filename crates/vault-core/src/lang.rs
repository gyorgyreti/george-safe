//! A program nyelve. Minden, a felhasználónak szóló szöveg magyarul és angolul egymás mellett áll a
//! kódban (`tr!`, `trf!`), így új szöveg nem kerülhet be csak az egyik nyelven.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Hu,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Hu => "hu",
            Lang::En => "en",
        }
    }

    /// A rendszer nyelvkódjából (pl. „hu-HU”, „en_US”): magyar rendszeren magyar, minden máson angol.
    pub fn from_locale(locale: &str) -> Lang {
        let main = locale.split(['-', '_', '.']).next().unwrap_or("");
        if main.eq_ignore_ascii_case("hu") {
            Lang::Hu
        } else {
            Lang::En
        }
    }
}

pub fn set(lang: Lang) {
    ENGLISH.store(lang == Lang::En, Ordering::Relaxed);
}

pub fn get() -> Lang {
    if ENGLISH.load(Ordering::Relaxed) {
        Lang::En
    } else {
        Lang::Hu
    }
}

/// `tr!("magyar", "English")`: a szöveg a beállított nyelven.
#[macro_export]
macro_rules! tr {
    ($hu:expr, $en:expr) => {
        match $crate::lang::get() {
            $crate::lang::Lang::Hu => $hu,
            $crate::lang::Lang::En => $en,
        }
    };
}

/// `trf!("magyar {x}", "English {x}")`: mint a `format!`, a beállított nyelven.
#[macro_export]
macro_rules! trf {
    ($hu:literal, $en:literal $(, $($arg:tt)*)?) => {
        match $crate::lang::get() {
            $crate::lang::Lang::Hu => format!($hu $(, $($arg)*)?),
            $crate::lang::Lang::En => format!($en $(, $($arg)*)?),
        }
    };
}
