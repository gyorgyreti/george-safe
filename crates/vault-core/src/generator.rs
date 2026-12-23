//! Jelszó- és jelmondat-generátor, erősségbecslés.

use rand::rngs::OsRng;
use rand::seq::SliceRandom;
use rand::Rng;

use crate::model::GeneratorSettings;
use crate::{Error, Result};

const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
const SYMBOLS: &str = "!@#$%^&*()-_=+[]{};:,.<>?/~";
const AMBIGUOUS: &str = "Il1O0o";

// Jelmondathoz: kiejthető szótagokból álló szavak (mássalhangzó + magánhangzó).
const CONS: &[&str] = &["b", "d", "f", "g", "h", "j", "k", "l", "m", "n", "p", "r", "s", "t", "v", "z", "sz", "cs", "gy", "ny"];
const VOWELS: &[&str] = &["a", "e", "i", "o", "u", "á", "é", "ó"];
// Angolul csak olyan betűk, amelyek minden billentyűzeten megvannak.
const CONS_EN: &[&str] = &["b", "d", "f", "g", "h", "j", "k", "l", "m", "n", "p", "r", "s", "t", "v", "w", "z", "ch", "sh", "th"];
const VOWELS_EN: &[&str] = &["a", "e", "i", "o", "u"];

fn syllables() -> (&'static [&'static str], &'static [&'static str]) {
    tr!((CONS, VOWELS), (CONS_EN, VOWELS_EN))
}

const SYLLABLES_PER_WORD: u32 = 3;

pub fn generate(s: &GeneratorSettings) -> Result<String> {
    if s.mode == "words" {
        generate_words(s.words, &s.separator, s.digits)
    } else {
        generate_chars(s)
    }
}

pub fn generate_chars(s: &GeneratorSettings) -> Result<String> {
    let mut classes: Vec<Vec<char>> = Vec::new();
    for (on, set) in [(s.lower, LOWER), (s.upper, UPPER), (s.digits, DIGITS), (s.symbols, SYMBOLS)] {
        if on {
            let v: Vec<char> = set.chars().filter(|c| !(s.avoid_ambiguous && AMBIGUOUS.contains(*c))).collect();
            classes.push(v);
        }
    }
    if classes.is_empty() {
        return Err(Error::Invalid(tr!("Legalább egy karaktertípust ki kell választani.", "Select at least one character type.").into()));
    }
    let len = s.length as usize;
    if len < classes.len() || len > 256 {
        return Err(Error::Invalid(trf!("A hossz {} és 256 között legyen.", "The length must be between {} and 256.", classes.len())));
    }
    let all: Vec<char> = classes.iter().flatten().copied().collect();
    let mut rng = OsRng;
    loop {
        let pw: Vec<char> = (0..len).map(|_| *all.choose(&mut rng).unwrap()).collect();
        if classes.iter().all(|cls| pw.iter().any(|c| cls.contains(c))) {
            return Ok(pw.into_iter().collect());
        }
    }
}

pub fn generate_words(words: u32, separator: &str, with_digit: bool) -> Result<String> {
    if !(3..=12).contains(&words) {
        return Err(Error::Invalid(tr!("A szavak száma 3 és 12 között legyen.", "The number of words must be between 3 and 12.").into()));
    }
    let (cons, vowels) = syllables();
    let mut rng = OsRng;
    let mut out: Vec<String> = (0..words)
        .map(|_| {
            (0..SYLLABLES_PER_WORD)
                .map(|_| format!("{}{}", cons.choose(&mut rng).unwrap(), vowels.choose(&mut rng).unwrap()))
                .collect::<String>()
        })
        .collect();
    if with_digit {
        let i = rng.gen_range(0..out.len());
        out[i].push(char::from(b'0' + rng.gen_range(0..10u8)));
    }
    Ok(out.join(separator))
}

/// A generált jelmondat elméleti erőssége bitben.
pub fn words_entropy(words: u32, with_digit: bool) -> f64 {
    let (cons, vowels) = syllables();
    let per_word = (SYLLABLES_PER_WORD as f64) * ((cons.len() * vowels.len()) as f64).log2();
    let mut bits = per_word * words as f64;
    if with_digit {
        bits += (10.0f64).log2() + (words as f64).log2();
    }
    bits
}

/// Durva becslés a karakterkészlet alapján (bitben).
pub fn entropy_bits(password: &str) -> f64 {
    if password.is_empty() {
        return 0.0;
    }
    let mut pool = 0u32;
    if password.chars().any(|c| c.is_ascii_lowercase()) {
        pool += 26;
    }
    if password.chars().any(|c| c.is_ascii_uppercase()) {
        pool += 26;
    }
    if password.chars().any(|c| c.is_ascii_digit()) {
        pool += 10;
    }
    if password.chars().any(|c| !c.is_ascii_alphanumeric()) {
        pool += 33;
    }
    let len = password.chars().count() as f64;
    // Ismétlődő karakterek büntetése
    let unique = {
        let mut v: Vec<char> = password.chars().collect();
        v.sort_unstable();
        v.dedup();
        v.len() as f64
    };
    let factor = (unique / len).clamp(0.3, 1.0);
    len * (pool.max(2) as f64).log2() * factor
}

pub fn strength_label(bits: f64) -> &'static str {
    if bits < 40.0 {
        tr!("Gyenge", "Weak")
    } else if bits < 60.0 {
        tr!("Közepes", "Fair")
    } else if bits < 90.0 {
        tr!("Erős", "Strong")
    } else {
        tr!("Nagyon erős", "Very strong")
    }
}
