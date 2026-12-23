//! Külön folyamatban fut, mert a nyelv az egész programra érvényes beállítás.

use vault_core::lang::{self, Lang};
use vault_core::{generator, Error};

#[test]
fn system_locale() {
    for l in ["hu", "hu-HU", "HU_hu.UTF-8"] {
        assert_eq!(Lang::from_locale(l), Lang::Hu, "{l}");
    }
    for l in ["en-US", "de-DE", "hr-HR", "", "C"] {
        assert_eq!(Lang::from_locale(l), Lang::En, "{l}");
    }
}

#[test]
fn english_texts() {
    lang::set(Lang::En);
    assert_eq!(Error::WrongPassword.to_string(), "Wrong master password.");
    assert_eq!(Error::Format("x".into()).to_string(), "The vault file format is invalid: x");
    assert_eq!(generator::strength_label(95.0), "Very strong");
    // Az angol jelmondat ékezet nélküli, és az erősségét a kisebb készletből számoljuk.
    for _ in 0..50 {
        assert!(generator::generate_words(5, "-", true).unwrap().is_ascii());
    }
    assert!((generator::words_entropy(1, false) - 3.0 * 100f64.log2()).abs() < 1e-9);
    lang::set(Lang::Hu);
    assert_eq!(Error::WrongPassword.to_string(), "Hibás mesterjelszó.");
}
