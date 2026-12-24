//! Security check: weak, reused, old and expired passwords.
//! For the leak check (Have I Been Pwned) only the hash is made here:
//! only the first 5 characters of the SHA-1 go out to the network (k-anonymity).

use std::collections::HashMap;

use serde::Serialize;
use sha1::{Digest, Sha1};

use crate::generator::entropy_bits;
use crate::model::VaultData;

pub const WEAK_BITS: f64 = 50.0;
pub const OLD_DAYS: i64 = 365;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Finding {
    pub entry_id: String,
    pub title: String,
    /// „weak” | „reused” | „old” | „expired” | „expiring”
    pub kind: String,
    pub detail: String,
}

pub fn audit(data: &VaultData, now_ms: i64, today: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut by_pw: HashMap<&str, Vec<&str>> = HashMap::new();
    for e in data.active() {
        if !e.password.is_empty() {
            by_pw.entry(e.password.as_str()).or_default().push(e.title.as_str());
        }
    }
    for e in data.active() {
        let f = |kind: &str, detail: String| Finding { entry_id: e.id.clone(), title: e.title.clone(), kind: kind.into(), detail };
        if !e.password.is_empty() {
            let bits = entropy_bits(&e.password);
            if bits < WEAK_BITS {
                out.push(f("weak", trf!("Becsült erősség: {:.0} bit", "Estimated strength: {:.0} bits", bits)));
            }
            let others: Vec<&str> = by_pw[e.password.as_str()].iter().copied().filter(|t| *t != e.title).collect();
            if by_pw[e.password.as_str()].len() > 1 {
                let names = if others.is_empty() { tr!("egy másik bejegyzés", "another entry").to_string() } else { others.join(", ") };
                out.push(f("reused", trf!("Ugyanez a jelszó: {}", "Same password as: {}", names)));
            }
            let age_days = (now_ms - e.password_changed) / 86_400_000;
            if e.password_changed > 0 && age_days > OLD_DAYS {
                out.push(f("old", trf!("{} napja nem változott", "Not changed for {} days", age_days)));
            }
        }
        if !e.expires.is_empty() {
            if e.expires.as_str() < today {
                out.push(f("expired", trf!("Lejárt: {}", "Expired: {}", e.expires)));
            } else if days_between(today, &e.expires).map(|d| d <= 14).unwrap_or(false) {
                out.push(f("expiring", trf!("Hamarosan lejár: {}", "Expires soon: {}", e.expires)));
            }
        }
    }
    out
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn parse_date(s: &str) -> Option<i64> {
    let p: Vec<i64> = s.split('-').filter_map(|x| x.parse().ok()).collect();
    if p.len() == 3 {
        Some(days_from_civil(p[0], p[1], p[2]))
    } else {
        None
    }
}

pub fn days_between(a: &str, b: &str) -> Option<i64> {
    Some(parse_date(b)? - parse_date(a)?)
}

/// Date in YYYY-MM-DD form, in UTC.
pub fn date_from_ms(ms: i64) -> String {
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}", y, m, d)
}

/// For the HIBP query: (first 5 hex characters, the rest), in capitals.
pub fn hibp_parts(password: &str) -> (String, String) {
    let h = Sha1::digest(password.as_bytes());
    let hex: String = h.iter().map(|b| format!("{:02X}", b)).collect();
    (hex[..5].to_string(), hex[5..].to_string())
}

/// Reads from the HIBP range answer how many times the password was seen.
pub fn hibp_count(response: &str, suffix: &str) -> u64 {
    response
        .lines()
        .filter_map(|l| l.trim().split_once(':'))
        .find(|(s, _)| s.eq_ignore_ascii_case(suffix))
        .and_then(|(_, n)| n.trim().parse().ok())
        .unwrap_or(0)
}
