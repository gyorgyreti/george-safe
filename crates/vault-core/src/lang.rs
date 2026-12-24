//! The app's language. Every text meant for the user is in the code in Hungarian and English side by side
//! (`tr!`, `trf!`), so a new text can't get in in only one of the languages.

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

    /// From the system's language code (e.g. "hu-HU", "en_US"): Hungarian on a Hungarian system, English on any other.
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

/// `tr!("Hungarian", "English")`: the text in the language set.
#[macro_export]
macro_rules! tr {
    ($hu:expr, $en:expr) => {
        match $crate::lang::get() {
            $crate::lang::Lang::Hu => $hu,
            $crate::lang::Lang::En => $en,
        }
    };
}

/// `trf!("Hungarian {x}", "English {x}")`: like `format!`, in the language set.
#[macro_export]
macro_rules! trf {
    ($hu:literal, $en:literal $(, $($arg:tt)*)?) => {
        match $crate::lang::get() {
            $crate::lang::Lang::Hu => format!($hu $(, $($arg)*)?),
            $crate::lang::Lang::En => format!($en $(, $($arg)*)?),
        }
    };
}
