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
    let mut v = Vault::create("secret ÁÉŐ", kdf()).unwrap();
    v.data.upsert(entry("Gmail", "Pässword!1"));
    let bytes = v.to_bytes().unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(!text.contains("Gmail"));
    assert!(!text.contains("Pässword!1"));
    let v2 = Vault::open(&bytes, "secret ÁÉŐ").unwrap();
    assert_eq!(v2.data.entries.len(), 1);
    assert_eq!(v2.data.entries[0].password, "Pässword!1");
}

#[test]
fn wrong_password_rejected() {
    let v = Vault::create("good", kdf()).unwrap();
    let bytes = v.to_bytes().unwrap();
    assert!(matches!(Vault::open(&bytes, "wrong"), Err(Error::WrongPassword)));
}

#[test]
fn tampered_payload_rejected() {
    let v = Vault::create("pw", kdf()).unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&v.to_bytes().unwrap()).unwrap();
    doc["vault_id"] = serde_json::Value::String("another".into());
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
    let mut v = Vault::create("old", kdf()).unwrap();
    v.data.upsert(entry("A", "x"));
    v.change_password("new").unwrap();
    let bytes = v.to_bytes().unwrap();
    assert!(Vault::open(&bytes, "old").is_err());
    let v2 = Vault::open(&bytes, "new").unwrap();
    assert_eq!(v2.data.entries.len(), 1);
    assert!(v2.verify_password("new"));
    assert!(!v2.verify_password("old"));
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
    let id = d.upsert(entry("A", "one")).id.clone();
    let mut e = d.get(&id).unwrap().clone();
    e.password = "two".into();
    d.upsert(e);
    let e = d.get(&id).unwrap();
    assert_eq!(e.history.len(), 1);
    assert_eq!(e.history[0].password, "one");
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
    for t in ["Cherry", "Apple", "Banana"] {
        let mut e = entry(t, "x");
        e.on_tab = true;
        ids.push(d.upsert(e).id.clone());
    }
    d.set_tab_order(vec![ids[2].clone(), ids[0].clone(), ids[1].clone()]);
    let t: Vec<&str> = d.tab_entries().iter().map(|e| e.title.as_str()).collect();
    assert_eq!(t, vec!["Banana", "Cherry", "Apple"]);
    d.shared.tab_sort = "alpha".into();
    let t: Vec<&str> = d.tab_entries().iter().map(|e| e.title.as_str()).collect();
    assert_eq!(t, vec!["Apple", "Banana", "Cherry"]);
}

#[test]
fn merge_newer_wins_and_keeps_loser_password() {
    let mut base = VaultData::default();
    let id = base.upsert(entry("A", "original")).id.clone();
    let mut l = base.clone();
    let mut r = base.clone();
    {
        let e = l.entries.iter_mut().find(|e| e.id == id).unwrap();
        e.password = "local".into();
        e.modified = 1000;
    }
    {
        let e = r.entries.iter_mut().find(|e| e.id == id).unwrap();
        e.password = "remote".into();
        e.modified = 2000;
    }
    let (m, stats) = merge::merge(&l, &r);
    let e = m.get(&id).unwrap();
    assert_eq!(e.password, "remote");
    assert!(e.history.iter().any(|h| h.password == "local"));
    assert_eq!(stats.conflicts, 1);
    assert_eq!(stats.from_remote, 1);
}

#[test]
fn merge_union_and_tombstones() {
    let mut l = VaultData::default();
    let mut r = VaultData::default();
    let a = l.upsert(entry("Only local", "1")).id.clone();
    let b = r.upsert(entry("Only remote", "2")).id.clone();
    let c_entry = entry("Deleted", "3");
    let c = c_entry.id.clone();
    l.upsert(c_entry.clone());
    r.upsert(c_entry);
    r.purge(&c);
    let (m, _) = merge::merge(&l, &r);
    assert!(m.get(&a).is_some());
    assert!(m.get(&b).is_some());
    assert!(m.get(&c).is_none());
    // and the other way round too
    let (m2, _) = merge::merge(&r, &l);
    assert!(m2.get(&c).is_none());
}

#[test]
fn password_change_on_other_device_needs_new_password() {
    let mut a = Vault::create("pw", kdf()).unwrap();
    a.data.upsert(entry("A", "1"));
    let bytes = a.to_bytes().unwrap();
    let mut b = Vault::open(&bytes, "pw").unwrap();
    b.data.upsert(entry("B", "2"));
    std::thread::sleep(std::time::Duration::from_millis(2));
    b.change_password("new").unwrap();
    let b_bytes = b.to_bytes().unwrap();
    // It can't be merged with the old key: the new password is needed.
    assert!(matches!(a.merge_from(&b_bytes), Err(Error::KeyRotated)));
    // Meanwhile a new entry was made on computer "a" too, it must not get lost.
    a.data.upsert(entry("Only on A", "3"));
    assert!(a.adopt_rotated(&b_bytes, "pw").is_err());
    let (n, out) = a.adopt_rotated(&b_bytes, "new").unwrap();
    assert_eq!(n.data.active().count(), 3);
    assert!(out.remote_outdated);
    let saved = n.to_bytes().unwrap();
    assert!(Vault::open(&saved, "new").is_ok());
    assert!(Vault::open(&saved, "pw").is_err());
}

#[test]
fn old_password_and_old_file_cannot_open_new_content() {
    let mut v = Vault::create("old", kdf()).unwrap();
    v.data.upsert(entry("A", "x"));
    let old_file = v.to_bytes().unwrap();
    v.change_password("new").unwrap();
    v.data.upsert(entry("New secret", "y"));
    let new_file = v.to_bytes().unwrap();
    // The key taken from the old file with the old password does not open the new content.
    let old = Vault::open(&old_file, "old").unwrap();
    let k = old.export_key();
    assert!(Vault::open_with_key(&new_file, &k).is_err());
}

#[test]
fn tampered_header_rejected_on_merge() {
    let mut a = Vault::create("pw", kdf()).unwrap();
    a.create_recovery_key().unwrap();
    let bytes = a.to_bytes().unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    doc["recovery"] = serde_json::Value::Null;
    doc["recovery_changed"] = serde_json::json!(i64::MAX);
    doc["key_changed"] = serde_json::json!(i64::MAX - 1);
    let evil = serde_json::to_vec(&doc).unwrap();
    assert!(a.merge_from(&evil).is_err());
    assert!(a.has_recovery());
    // Weakened KDF parameters: the unlock itself refuses them.
    let mut doc2: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    doc2["kdf"]["m_kib"] = serde_json::json!(1);
    assert!(Vault::open(&serde_json::to_vec(&doc2).unwrap(), "pw").is_err());
}

#[test]
fn recovery_and_password_wraps_merge_separately() {
    let mut a = Vault::create("pw", kdf()).unwrap();
    let bytes = a.to_bytes().unwrap();
    let mut b = Vault::open(&bytes, "pw").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2));
    let rk = a.create_recovery_key().unwrap();
    let out = b.merge_from(&a.to_bytes().unwrap()).unwrap();
    assert!(out.local_changed);
    assert!(b.has_recovery());
    assert!(Vault::open_with_recovery(&b.to_bytes().unwrap(), &rk).is_ok());
}

#[test]
fn merge_reports_local_change_for_tombstones() {
    let mut a = Vault::create("pw", kdf()).unwrap();
    let id = a.data.upsert(entry("To delete", "x")).id.clone();
    let mut b = Vault::open(&a.to_bytes().unwrap(), "pw").unwrap();
    b.data.purge(&id);
    let out = a.merge_from(&b.to_bytes().unwrap()).unwrap();
    assert!(out.local_changed);
    assert!(a.data.get(&id).is_none());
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
    let spec = totp::parse(&format!("otpauth://totp/Test?secret={secret}&digits=8")).unwrap();
    assert_eq!(totp::code_at(&spec, 59).code, "94287082");
    assert_eq!(totp::code_at(&spec, 1111111109).code, "07081804");
    assert_eq!(totp::code_at(&spec, 20000000000).code, "65353130");
    let six = totp::parse(&secret.to_lowercase()).unwrap();
    assert_eq!(totp::code_at(&six, 59).code, "287082");
    assert_eq!(totp::code_at(&six, 59).remaining, 1);
    assert!(totp::parse("not base32 !!").is_err());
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
    let mut e = entry("Name, with a comma", "pw\"quote");
    e.notes = "two\nlines".into();
    d.upsert(e);
    let csv = export_csv(&d);
    assert!(csv.contains("\"Name, with a comma\""));
    assert!(csv.contains("\"pw\"\"quote\""));
}

#[test]
fn search_matches_multiple_words() {
    let mut e = entry("Sample intranet", "x");
    e.username = "gyorgy".into();
    assert!(e.matches("sample gyo"));
    assert!(!e.matches("gmail"));
}

// ---------------------------------------------------------------------------
// Import
// ---------------------------------------------------------------------------

#[test]
fn import_detects_formats() {
    use importer::{detect, Kind};
    assert_eq!(detect(&[0x03, 0xd9, 0xa2, 0x9a, 0x67, 0xfb]), Kind::Kdbx);
    assert_eq!(detect(b"\xef\xbb\xbf{\"items\":[]}"), Kind::Json);
    assert_eq!(detect(b"name,url,username,password\n"), Kind::Csv);
}

#[test]
fn import_chrome_csv() {
    let csv = "name,url,username,password,note\nexample.com,https://www.example.com/login,anna,secret1,\n,https://accounts.google.com/,anna@gmail.com,g00gle,a note é\n";
    let p = importer::parse(csv.as_bytes(), None).unwrap();
    assert_eq!(p.source, "Chrome / Edge (CSV)");
    assert_eq!(p.entries.len(), 2);
    assert_eq!(p.entries[0].title, "example.com");
    assert_eq!(p.entries[0].urls, vec!["https://www.example.com/login"]);
    assert_eq!(p.entries[1].title, "accounts.google.com");
    assert_eq!(p.entries[1].notes, "a note é");
    assert!(!p.entries[0].on_tab, "an imported entry must not go on the tab");
}

#[test]
fn import_firefox_csv_skips_internal() {
    let csv = "\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\",\"guid\",\"timeCreated\",\"timeLastUsed\",\"timePasswordChanged\"\n\"https://www.reddit.com\",\"bob\",\"pw\",,\"https://www.reddit.com\",\"{1}\",\"1\",\"1\",\"1\"\n\"chrome://FirefoxAccounts\",\"x\",\"y\",\"Firefox Accounts credentials\",,\"{2}\",\"1\",\"1\",\"1\"\n";
    let p = importer::parse(csv.as_bytes(), None).unwrap();
    assert_eq!(p.source, "Firefox (CSV)");
    assert_eq!(p.entries.len(), 1);
    assert_eq!(p.entries[0].title, "reddit.com");
}

#[test]
fn import_bitwarden_csv() {
    let csv = "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\nWork,1,login,Jira,,\"PIN: 1234\nRegion: EU\",0,\"https://jira.example.com,https://jira2.example.com\",gy,pw1,JBSWY3DPEHPK3PXP\n,,note,Secret note,only text,,0,,,,\n";
    let p = importer::parse(csv.as_bytes(), None).unwrap();
    assert_eq!(p.source, "Bitwarden (CSV)");
    assert_eq!(p.entries.len(), 2);
    let j = &p.entries[0];
    assert!(j.favorite);
    assert_eq!(j.tags, vec!["Work"]);
    assert_eq!(j.urls.len(), 2);
    assert_eq!(j.totp, "JBSWY3DPEHPK3PXP");
    assert_eq!(j.custom_fields.len(), 2);
    assert_eq!(p.entries[1].notes, "only text");
}

#[test]
fn import_bitwarden_json() {
    let json = r#"{"encrypted":false,"folders":[{"id":"f1","name":"Shop"}],"items":[
      {"type":1,"name":"Sample Shop","notes":null,"favorite":false,"folderId":"f1",
       "login":{"username":"u","password":"p","totp":null,"uris":[{"uri":"https://shop.example"}]},
       "fields":[{"name":"Customer number","value":"42","type":1}]}]}"#;
    let p = importer::parse(json.as_bytes(), None).unwrap();
    assert_eq!(p.entries.len(), 1);
    let e = &p.entries[0];
    assert_eq!(e.tags, vec!["Shop"]);
    assert_eq!(e.urls, vec!["https://shop.example"]);
    assert!(e.custom_fields[0].hidden);
    let enc = importer::parse(br#"{"encrypted":true,"data":"x"}"#, None);
    assert!(enc.is_err());
}

#[test]
fn import_1password_and_keepass_csv() {
    let op = "Title,Url,Username,Password,OTPAuth,Favorite,Archived,Tags,Notes\nGmail,https://mail.google.com,a@b.hu,pw,,true,false,\"private,mail\",\n";
    let p = importer::parse(op.as_bytes(), None).unwrap();
    assert_eq!(p.source, "1Password (CSV)");
    assert_eq!(p.entries[0].tags, vec!["mail", "private"]);
    assert!(p.entries[0].favorite);

    let kx = "\"Group\",\"Title\",\"Username\",\"Password\",\"URL\",\"Notes\",\"TOTP\",\"Icon\",\"Last Modified\",\"Created\"\n\"Root/Internet\",\"Forum\",\"me\",\"pw\",\"https://f.hu\",\"\",\"\",\"0\",\"2024\",\"2024\"\n\"Root/Recycle Bin\",\"Old\",\"me\",\"pw\",\"\",\"\",\"\",\"0\",\"2024\",\"2024\"\n";
    let p = importer::parse(kx.as_bytes(), None).unwrap();
    assert_eq!(p.source, "KeePassXC (CSV)");
    assert_eq!(p.entries.len(), 1);
    assert_eq!(p.entries[0].tags, vec!["Internet"]);
}

#[test]
fn import_semicolon_csv_and_unknown_header() {
    let csv = "name;url;username;password\nTest;https://t.hu;u;p\n";
    let p = importer::parse(csv.as_bytes(), None).unwrap();
    assert_eq!(p.entries.len(), 1);
    assert_eq!(p.entries[0].username, "u");
    assert!(importer::parse(b"a,b,c\n1,2,3\n", None).is_err());
}

#[test]
fn import_roundtrips_own_csv_and_skips_duplicates() {
    let mut d = VaultData::default();
    let mut e = entry("Own", "pw;1");
    e.tags = vec!["a".into(), "b".into()];
    e.urls = vec!["https://s.hu".into()];
    d.upsert(e);
    let csv = export_csv(&d);
    let p = importer::parse(csv.as_bytes(), None).unwrap();
    assert_eq!(p.source, "Perecix Safe (CSV)");
    assert_eq!(p.entries[0].tags, vec!["a", "b"]);
    let plan = importer::plan(&d, &p);
    assert_eq!((plan.new, plan.duplicates), (0, 1));
    assert_eq!(d.import(p), 0);

    let p2 = importer::parse(b"name,url,username,password\nNew,https://u.hu,x,y\nNew,https://u.hu,x,y\n", None).unwrap();
    let plan = importer::plan(&d, &p2);
    assert_eq!((plan.new, plan.duplicates), (1, 1));
    assert_eq!(d.import(p2), 1);
    assert_eq!(d.active().count(), 2);
}

#[test]
fn import_invalid_totp_kept_as_field() {
    let p = importer::parse(b"name,url,username,password,totp\nX,,u,p,not-a-key!!\n", None).unwrap();
    assert!(p.entries[0].totp.is_empty());
    assert_eq!(p.entries[0].custom_fields[0].value, "not-a-key!!");
}

#[test]
fn import_kdbx() {
    use keepass::db::fields;
    use keepass::{Database, DatabaseKey};
    let mut db = Database::new();
    db.config.kdf_config = keepass::config::KdfConfig::Aes { rounds: 10 };
    {
        let mut root = db.root_mut();
        let mut g = root.add_group();
        g.name = "Shop".into();
        let mut e = g.add_entry();
        e.set_unprotected(fields::TITLE, "Web shop");
        e.set_unprotected(fields::USERNAME, "gyuri");
        e.set_protected(fields::PASSWORD, "s3cret");
        e.set_unprotected(fields::URL, "https://webshop.example");
        e.set_unprotected("otp", "otpauth://totp/x?secret=JBSWY3DPEHPK3PXP");
        e.set_protected("PIN", "9999");
    }
    let mut buf = Vec::new();
    db.save(&mut buf, DatabaseKey::new().with_password("demo")).unwrap();
    assert!(importer::parse(&buf, Some("wrong")).is_err());
    assert!(importer::parse(&buf, None).is_err());
    let p = importer::parse(&buf, Some("demo")).unwrap();
    assert_eq!(p.entries.len(), 1);
    let e = &p.entries[0];
    assert_eq!(e.title, "Web shop");
    assert_eq!(e.password, "s3cret");
    assert_eq!(e.tags, vec!["Shop"]);
    assert!(e.totp.starts_with("otpauth://"));
    assert_eq!(e.custom_fields[0].name, "PIN");
    assert!(e.custom_fields[0].hidden);
}

/// George Safe 0.6.7 still opens: a vault it wrote, after the renaming, with the master password and with the recovery key too.
#[test]
fn george_safe_vault_still_opens() {
    let bytes = include_bytes!("../tests-data/george-safe-0.6.7.json");
    for v in [Vault::open(bytes, "régi mesterjelszó").unwrap(), Vault::open_with_recovery(bytes, "UNMJ-K6JI-OFVS-CE6R-2HAK-VSI5-GLUP-IDIU-GPTU-BB4O-UMD5-UZW3-LYVA").unwrap()] {
        assert_eq!(v.data.entries.len(), 1);
        assert_eq!(v.data.entries[0].password, "Jelszó!1");
    }
}

// ---------------------------------------------------------------------------
// The keys type
// ---------------------------------------------------------------------------

fn field(name: &str, value: &str) -> CustomField {
    CustomField { name: name.into(), value: value.into(), hidden: true }
}

fn keys_entry(fields: &[(&str, &str)]) -> Entry {
    let mut e = Entry::new("Keys");
    e.kind = keys::KIND.into();
    e.custom_fields = fields.iter().map(|(n, v)| field(n, v)).collect();
    e
}

/// What a version not knowing the type (0.8.2 or older) leaves after a save.
fn as_old_version(d: &VaultData) -> VaultData {
    let mut v = serde_json::to_value(d).unwrap();
    for e in v["entries"].as_array_mut().unwrap() {
        let o = e.as_object_mut().unwrap();
        o.remove("kind");
        o.remove("field_history");
    }
    serde_json::from_value(v).unwrap()
}

const PEM: &str = "-----BEGIN PRIVATE KEY-----\nMIIabc+/=\r\nxyz\n-----END PRIVATE KEY-----\n";

#[test]
fn keys_survive_save_and_open() {
    let mut v = Vault::create("pw", kdf()).unwrap();
    let file = keys::encode_file("relèase; 1%.jks", &[0, 255, 1, 2]);
    v.data.upsert(keys_entry(&[("PEM", PEM), ("KEYSTORE", &file)]));
    let v2 = Vault::open(&v.to_bytes().unwrap(), "pw").unwrap();
    let e = &v2.data.entries[0];
    assert!(e.is_keys());
    assert_eq!(e.custom_fields[0].value, PEM);
    let f = keys::parse_file(&e.custom_fields[1].value).unwrap();
    assert_eq!(f.name, "relèase; 1%.jks");
    assert_eq!(f.bytes.as_slice(), [0, 255, 1, 2]);
}

#[test]
fn keys_are_not_among_the_passwords() {
    let mut key = keys_entry(&[("TOKEN", "x")]);
    key.favorite = true;
    key.tags = vec!["work".into()];
    let mut password = Entry::new("Mail");
    password.tags = vec!["work".into()];
    assert!(password.listed("passwords", "") && !password.listed("keys", ""));
    assert!(key.listed("keys", "") && !key.listed("passwords", "") && !key.listed("passwords", "  "));
    // Searching from the passwords finds the keys too.
    assert!(key.listed("passwords", "token") && !key.listed("passwords", "mail"));
    assert!(!password.listed("keys", "mail"));
    // The favorites and the tags hold both kinds.
    assert!(key.listed("favorites", "") && !password.listed("favorites", ""));
    assert!(key.listed("tag:work", "") && password.listed("tag:work", "") && !key.listed("tag:home", ""));
}

#[test]
fn key_display_and_export() {
    assert_eq!(keys::display(PEM), PEM);
    assert_eq!(keys::display(&keys::encode_file("a.pem", PEM.as_bytes())), PEM);
    assert_eq!(keys::display(&keys::encode_file("a.jks", &[0, 255])), "AP8=");
    let f = keys::export("A/B", PEM);
    assert_eq!((f.name.as_str(), f.bytes.as_slice()), ("A_B.txt", PEM.as_bytes()));
    assert_eq!(keys::export("A", &keys::encode_file("a.jks", &[0, 255])).bytes.as_slice(), [0, 255]);
    assert!(keys::parse_file("data:text/plain;base64,QQ==").is_none());
}

#[test]
fn key_fields_are_checked() {
    let ok = keys::normalize(vec![field(" A ", PEM), field("", "")]).unwrap();
    assert_eq!(ok, vec![field("A", PEM)]);
    assert!(keys::normalize(vec![field("", "x")]).is_err());
    assert!(keys::normalize(vec![field("A", "x"), field("A ", "y")]).is_err());
    assert!(keys::normalize(vec![field("A", &"x".repeat(keys::MAX_TEXT))]).is_ok());
    assert!(keys::normalize(vec![field("A", &"x".repeat(keys::MAX_TEXT + 1))]).is_err());
    assert!(keys::normalize(vec![field("A", &keys::encode_file("a", &vec![0; keys::MAX_FILE]))]).is_ok());
    assert!(keys::normalize(vec![field("A", &keys::encode_file("a", &vec![0; keys::MAX_FILE + 1]))]).is_err());
}

#[test]
fn keys_total_is_limited() {
    let mut d = VaultData::default();
    let big = "x".repeat(keys::MAX_TOTAL - 10);
    let id = d.upsert(keys_entry(&[("A", &big)])).id.clone();
    assert!(keys::check_total(&d, &keys_entry(&[("B", "12345678901")])).is_err());
    assert!(keys::check_total(&d, &keys_entry(&[("B", "1234567890")])).is_ok());
    // Its own old version does not count.
    assert!(keys::check_total(&d, d.get(&id).unwrap()).is_ok());
}

#[test]
fn replaced_and_deleted_keys_go_to_history() {
    let mut d = VaultData::default();
    let id = d.upsert(keys_entry(&[("A", "one"), ("B", "two"), ("C", "three")])).id.clone();
    let mut e = d.get(&id).unwrap().clone();
    // A replaced, B renamed, C deleted.
    e.custom_fields = vec![field("A", "new"), field("B2", "two")];
    d.upsert(e);
    let h = &d.get(&id).unwrap().field_history;
    let got: Vec<_> = h.iter().map(|h| (h.name.as_str(), h.value.as_str())).collect();
    assert_eq!(got, [("A", "one"), ("C", "three")]);
}

#[test]
fn key_history_keeps_latest_of_each_name() {
    let mut e = keys_entry(&[("A", "now")]);
    let big = |c: &str| c.repeat(keys::HISTORY_BYTES);
    keys::keep_replaced(&mut e, &[field("A", &big("1"))], 1);
    keys::keep_replaced(&mut e, &[field("A", &big("2"))], 2);
    keys::keep_replaced(&mut e, &[field("B", &big("3"))], 3);
    let got: Vec<_> = e.field_history.iter().map(|h| (h.name.as_str(), h.replaced)).collect();
    assert_eq!(got, [("B", 3), ("A", 2)]);
}

#[test]
fn merge_conflict_keeps_both_keys() {
    let mut a = VaultData::default();
    let id = a.upsert(keys_entry(&[("A", "base")])).id.clone();
    let mut b = a.clone();
    let edit = |d: &mut VaultData, v: &str, t: i64| {
        let mut e = d.get(&id).unwrap().clone();
        e.custom_fields[0].value = v.into();
        d.upsert(e);
        d.entries[0].modified = t;
    };
    let t = now_ms();
    edit(&mut a, "first", t + 1);
    edit(&mut b, "second", t + 2);
    let (m, stats) = merge::merge(&a, &b);
    assert_eq!(stats.conflicts, 1);
    assert_eq!(m.entries[0].custom_fields[0].value, "second");
    assert!(m.entries[0].field_history.iter().any(|h| h.value == "first"));
    assert!(m.entries[0].field_history.iter().any(|h| h.value == "base"));
    // The other computer gets the same result, and there is no more change from then on.
    let (m2, _) = merge::merge(&b, &a);
    assert_eq!(m.entries, m2.entries);
    assert_eq!(merge::merge(&m, &m2).0.entries, m.entries);
}

#[test]
fn old_version_does_not_lose_keys() {
    let mut new = VaultData::default();
    let file = keys::encode_file("a.jks", &[0, 255]);
    let id = new.upsert(keys_entry(&[("A", "old"), ("F", &file)])).id.clone();
    let mut e = new.get(&id).unwrap().clone();
    e.custom_fields[0].value = PEM.into();
    new.upsert(e);

    // The old version only passed it on: the mark and the history come back, in both directions.
    let old = as_old_version(&new);
    assert!(!old.entries[0].is_keys());
    assert_eq!(old.entries[0].custom_fields, new.entries[0].custom_fields);
    assert_eq!(merge::merge(&new, &old).0.entries, new.entries);
    assert_eq!(merge::merge(&old, &new).0.entries, new.entries);

    // It was edited in the old version: the value from there wins, the type and the previous value are kept.
    let mut old = old;
    let mut e = old.get(&id).unwrap().clone();
    e.custom_fields[0].value = "rewritten there".into();
    old.upsert(e);
    old.entries[0].modified = new.entries[0].modified + 1;
    let (m, _) = merge::merge(&new, &old);
    let e = &m.entries[0];
    assert!(e.is_keys());
    assert_eq!(e.custom_fields[0].value, "rewritten there");
    assert_eq!(keys::parse_file(&e.custom_fields[1].value).unwrap().bytes.as_slice(), [0, 255]);
    assert!(e.field_history.iter().any(|h| h.value == PEM));
    assert!(e.field_history.iter().any(|h| h.value == "old"));
}

#[test]
fn keys_stay_out_of_autofill_and_csv() {
    let mut d = VaultData::default();
    let mut e = keys_entry(&[("SIGNING_KEY", "secret-value")]);
    e.urls = vec!["something.hu".into()];
    d.upsert(e);
    assert!(autofill::find(&d, "https://something.hu/").is_empty());
    assert_eq!(export_csv(&d).lines().count(), 1);
    // The key's name can be searched, its value can't.
    assert!(d.entries[0].matches("signing_key"));
    assert!(!d.entries[0].matches("secret-value"));
}
