use super::*;
use crate::crypto::KdfParams;
use crate::model::Entry;

fn kdf() -> KdfParams {
    KdfParams::insecure_for_tests()
}

fn entry(title: &str, pw: &str) -> Entry {
    let mut e = Entry::new(title);
    e.password = pw.into();
    e
}

#[test]
fn create_save_open_roundtrip() {
    let mut v = Vault::create("titok ÁÉŐ", kdf()).unwrap();
    v.data.upsert(entry("Gmail", "Jelszó!1"));
    let bytes = v.to_bytes().unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(!text.contains("Gmail"));
    assert!(!text.contains("Jelszó!1"));
    let v2 = Vault::open(&bytes, "titok ÁÉŐ").unwrap();
    assert_eq!(v2.data.entries.len(), 1);
    assert_eq!(v2.data.entries[0].password, "Jelszó!1");
}

#[test]
fn wrong_password_rejected() {
    let v = Vault::create("jo", kdf()).unwrap();
    let bytes = v.to_bytes().unwrap();
    assert!(matches!(Vault::open(&bytes, "rossz"), Err(Error::WrongPassword)));
}

#[test]
fn tampered_payload_rejected() {
    let v = Vault::create("pw", kdf()).unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&v.to_bytes().unwrap()).unwrap();
    doc["vault_id"] = serde_json::Value::String("masik".into());
    let bytes = serde_json::to_vec(&doc).unwrap();
    assert!(Vault::open(&bytes, "pw").is_err());
}

#[test]
fn absurd_kdf_params_rejected() {
    let v = Vault::create("pw", kdf()).unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&v.to_bytes().unwrap()).unwrap();
    doc["kdf"]["m_kib"] = serde_json::json!(100_000_000u64);
    let bytes = serde_json::to_vec(&doc).unwrap();
    assert!(Vault::open(&bytes, "pw").is_err());
}

#[test]
fn new_nonce_each_save() {
    let v = Vault::create("pw", kdf()).unwrap();
    let a: serde_json::Value = serde_json::from_slice(&v.to_bytes().unwrap()).unwrap();
    let b: serde_json::Value = serde_json::from_slice(&v.to_bytes().unwrap()).unwrap();
    assert_ne!(a["payload"]["nonce"], b["payload"]["nonce"]);
}

#[test]
fn change_password_keeps_data() {
    let mut v = Vault::create("regi", kdf()).unwrap();
    v.data.upsert(entry("A", "x"));
    v.change_password("uj").unwrap();
    let bytes = v.to_bytes().unwrap();
    assert!(Vault::open(&bytes, "regi").is_err());
    let v2 = Vault::open(&bytes, "uj").unwrap();
    assert_eq!(v2.data.entries.len(), 1);
    assert!(v2.verify_password("uj"));
    assert!(!v2.verify_password("regi"));
}

#[test]
fn recovery_key_unlocks() {
    let mut v = Vault::create("pw", kdf()).unwrap();
    v.data.upsert(entry("A", "x"));
    let rk = v.create_recovery_key().unwrap();
    assert_eq!(rk.replace('-', "").len(), 52);
    let bytes = v.to_bytes().unwrap();
    let v2 = Vault::open_with_recovery(&bytes, &rk.to_lowercase()).unwrap();
    assert_eq!(v2.data.entries[0].title, "A");
    assert!(Vault::open_with_recovery(&bytes, "AAAA-BBBB").is_err());
}

#[test]
fn quick_unlock_key_roundtrip() {
    let mut v = Vault::create("pw", kdf()).unwrap();
    v.data.upsert(entry("A", "x"));
    let bytes = v.to_bytes().unwrap();
    let k = v.export_key();
    let v2 = Vault::open_with_key(&bytes, &k).unwrap();
    assert_eq!(v2.data.entries.len(), 1);
}

#[test]
fn password_history_on_change() {
    let mut d = VaultData::default();
    let id = d.upsert(entry("A", "egy")).id.clone();
    let mut e = d.get(&id).unwrap().clone();
    e.password = "ketto".into();
    d.upsert(e);
    let e = d.get(&id).unwrap();
    assert_eq!(e.history.len(), 1);
    assert_eq!(e.history[0].password, "egy");
}

#[test]
fn trash_restore_purge() {
    let mut d = VaultData::default();
    let id = d.upsert(entry("A", "x")).id.clone();
    d.trash(&id);
    assert_eq!(d.active().count(), 0);
    d.restore(&id);
    assert_eq!(d.active().count(), 1);
    d.purge(&id);
    assert!(d.get(&id).is_none());
    assert!(d.tombstones.contains_key(&id));
}

#[test]
fn housekeeping_purges_old_trash() {
    let mut d = VaultData::default();
    let id = d.upsert(entry("A", "x")).id.clone();
    d.trash(&id);
    let later = now_ms() + 31 * 86_400_000;
    d.housekeeping(later);
    assert!(d.get(&id).is_none());
}

#[test]
fn tab_order_manual_and_alpha() {
    let mut d = VaultData::default();
    let mut ids = vec![];
    for t in ["Céklа", "Alma", "Barack"] {
        let mut e = entry(t, "x");
        e.on_tab = true;
        ids.push(d.upsert(e).id.clone());
    }
    d.set_tab_order(vec![ids[2].clone(), ids[0].clone(), ids[1].clone()]);
    let t: Vec<&str> = d.tab_entries().iter().map(|e| e.title.as_str()).collect();
    assert_eq!(t, vec!["Barack", "Céklа", "Alma"]);
    d.shared.tab_sort = "alpha".into();
    let t: Vec<&str> = d.tab_entries().iter().map(|e| e.title.as_str()).collect();
    assert_eq!(t, vec!["Alma", "Barack", "Céklа"]);
}

#[test]
fn merge_newer_wins_and_keeps_loser_password() {
    let mut base = VaultData::default();
    let id = base.upsert(entry("A", "eredeti")).id.clone();
    let mut l = base.clone();
    let mut r = base.clone();
    {
        let e = l.entries.iter_mut().find(|e| e.id == id).unwrap();
        e.password = "helyi".into();
        e.modified = 1000;
    }
    {
        let e = r.entries.iter_mut().find(|e| e.id == id).unwrap();
        e.password = "tavoli".into();
        e.modified = 2000;
    }
    let (m, stats) = merge::merge(&l, &r);
    let e = m.get(&id).unwrap();
    assert_eq!(e.password, "tavoli");
    assert!(e.history.iter().any(|h| h.password == "helyi"));
    assert_eq!(stats.conflicts, 1);
    assert_eq!(stats.from_remote, 1);
}

#[test]
fn merge_union_and_tombstones() {
    let mut l = VaultData::default();
    let mut r = VaultData::default();
    let a = l.upsert(entry("Csak helyi", "1")).id.clone();
    let b = r.upsert(entry("Csak távoli", "2")).id.clone();
    let c_entry = entry("Törölt", "3");
    let c = c_entry.id.clone();
    l.upsert(c_entry.clone());
    r.upsert(c_entry);
    r.purge(&c);
    let (m, _) = merge::merge(&l, &r);
    assert!(m.get(&a).is_some());
    assert!(m.get(&b).is_some());
    assert!(m.get(&c).is_none());
    // és fordítva is
    let (m2, _) = merge::merge(&r, &l);
    assert!(m2.get(&c).is_none());
}

#[test]
fn vault_merge_from_adopts_newer_header() {
    let mut a = Vault::create("pw", kdf()).unwrap();
    a.data.upsert(entry("A", "1"));
    let bytes = a.to_bytes().unwrap();
    let mut b = Vault::open(&bytes, "pw").unwrap();
    b.data.upsert(entry("B", "2"));
    std::thread::sleep(std::time::Duration::from_millis(2));
    b.change_password("uj").unwrap();
    let b_bytes = b.to_bytes().unwrap();
    a.merge_from(&b_bytes).unwrap();
    assert_eq!(a.data.active().count(), 2);
    let saved = a.to_bytes().unwrap();
    assert!(Vault::open(&saved, "uj").is_ok());
    assert!(Vault::open(&saved, "pw").is_err());
}

#[test]
fn merge_from_other_vault_rejected() {
    let mut a = Vault::create("pw", kdf()).unwrap();
    let b = Vault::create("pw", kdf()).unwrap();
    assert!(matches!(a.merge_from(&b.to_bytes().unwrap()), Err(Error::DifferentVault)));
}

#[test]
fn generator_chars() {
    let s = GeneratorSettings { length: 12, ..Default::default() };
    for _ in 0..100 {
        let p = generator::generate(&s).unwrap();
        assert_eq!(p.chars().count(), 12);
        assert!(p.chars().any(|c| c.is_ascii_lowercase()));
        assert!(p.chars().any(|c| c.is_ascii_uppercase()));
        assert!(p.chars().any(|c| c.is_ascii_digit()));
        assert!(p.chars().any(|c| !c.is_ascii_alphanumeric()));
    }
    let amb = GeneratorSettings { length: 60, avoid_ambiguous: true, ..Default::default() };
    for _ in 0..30 {
        assert!(!generator::generate(&amb).unwrap().chars().any(|c| "Il1O0o".contains(c)));
    }
    let none = GeneratorSettings { lower: false, upper: false, digits: false, symbols: false, ..Default::default() };
    assert!(generator::generate(&none).is_err());
}

#[test]
fn generator_words() {
    let p = generator::generate_words(5, "-", true).unwrap();
    assert_eq!(p.split('-').count(), 5);
    assert!(p.chars().any(|c| c.is_ascii_digit()));
    assert!(generator::words_entropy(5, false) > 60.0);
}

#[test]
fn strength_estimates() {
    assert!(generator::entropy_bits("aaaaaa") < 20.0);
    assert!(generator::entropy_bits("Kj8#mP2$xQ9!vL4@") > 90.0);
}

#[test]
fn totp_rfc6238_vectors() {
    // RFC 6238 SHA1 tesztkulcs: "12345678901234567890"
    let secret = data_encoding::BASE32_NOPAD.encode(b"12345678901234567890");
    let spec = totp::parse(&format!("otpauth://totp/Teszt?secret={secret}&digits=8")).unwrap();
    assert_eq!(totp::code_at(&spec, 59).code, "94287082");
    assert_eq!(totp::code_at(&spec, 1111111109).code, "07081804");
    assert_eq!(totp::code_at(&spec, 20000000000).code, "65353130");
    let six = totp::parse(&secret.to_lowercase()).unwrap();
    assert_eq!(totp::code_at(&six, 59).code, "287082");
    assert_eq!(totp::code_at(&six, 59).remaining, 1);
    assert!(totp::parse("nem base32 !!").is_err());
}

#[test]
fn audit_findings() {
    let mut d = VaultData::default();
    d.upsert(entry("Gyenge", "alma"));
    let mut a = entry("A", "Kj8#mP2$xQ9!vL4@");
    let b = entry("B", "Kj8#mP2$xQ9!vL4@");
    a.expires = "2020-01-01".into();
    d.upsert(a);
    d.upsert(b);
    let today = audit::date_from_ms(now_ms());
    let f = audit::audit(&d, now_ms(), &today);
    assert!(f.iter().any(|x| x.kind == "weak" && x.title == "Gyenge"));
    assert_eq!(f.iter().filter(|x| x.kind == "reused").count(), 2);
    assert!(f.iter().any(|x| x.kind == "expired" && x.title == "A"));
}

#[test]
fn dates() {
    assert_eq!(audit::date_from_ms(0), "1970-01-01");
    assert_eq!(audit::date_from_ms(1_766_275_200_000), "2025-12-21");
    assert_eq!(audit::days_between("2026-12-21", "2027-01-04"), Some(14));
}

#[test]
fn hibp_helpers() {
    let (p, s) = audit::hibp_parts("password");
    assert_eq!(p, "5BAA6");
    assert_eq!(s, "1E4C9B93F3F0682250B6CF8331B7EE68FD8");
    let resp = "0018A45C4D1DEF81644B54AB7F969B88D65:1\r\n1E4C9B93F3F0682250B6CF8331B7EE68FD8:9545824\r\n";
    assert_eq!(audit::hibp_count(resp, &s), 9545824);
    assert_eq!(audit::hibp_count(resp, "FFFF"), 0);
}

#[test]
fn csv_export_escapes() {
    let mut d = VaultData::default();
    let mut e = entry("Név, vesszővel", "pw\"idéző");
    e.notes = "két\nsor".into();
    d.upsert(e);
    let csv = export_csv(&d);
    assert!(csv.contains("\"Név, vesszővel\""));
    assert!(csv.contains("\"pw\"\"idéző\""));
}

#[test]
fn search_matches_multiple_words() {
    let mut e = entry("MBH intranet", "x");
    e.username = "gyorgy".into();
    assert!(e.matches("mbh gyo"));
    assert!(!e.matches("gmail"));
}
