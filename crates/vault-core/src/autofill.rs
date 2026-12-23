//! URL-egyezés a böngészőbővítményhez (és később az androidos automatikus kitöltéshez).
//!
//! Három mód van:
//! - `exact`: a cím a # utáni részt leszámítva pontosan egyezik (séma, gépnév, port, útvonal, paraméterek);
//! - `url`: a séma, a gépnév, a port és az útvonal egyezik, a ? és # utáni rész bármi lehet;
//! - `domain`: a gépnév a megadott domain vagy annak aldomainje.
//!
//! A gépnév mindig pontosan egyezik (kis- és nagybetű nem számít), így a hasonló nevű
//! adathalász oldalak sosem illeszkednek. https-es szabály nem illik http-s oldalra.

use serde::{Deserialize, Serialize};
use url::Url;

use crate::model::{Entry, VaultData};

pub const MODES: [&str; 3] = ["domain", "url", "exact"];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct UrlRule {
    pub url: String,
    /// domain | url | exact
    pub mode: String,
}

/// Mennyire illik egy szabály az oldalra.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strength {
    /// Aldomainen illik (domain módban): csak felajánlható, automatikusan nem tölt ki.
    Weak,
    /// Pontosan illik: automatikus kitöltés is mehet.
    Strong,
}

pub fn normalize_mode(m: &str) -> &'static str {
    match m.trim().to_ascii_lowercase().as_str() {
        "url" => "url",
        "exact" => "exact",
        _ => "domain",
    }
}

/// A böngésző által adott oldalcím; csak http(s) oldalakkal foglalkozunk.
pub fn parse_page(page: &str) -> Option<Url> {
    let u = Url::parse(page.trim()).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    u.host_str()?;
    Some(u)
}

/// A szabályban megadott címet értelmezi; séma nélkül https-t feltételez.
fn parse_rule(rule: &str) -> Option<Url> {
    let r = rule.trim();
    if r.is_empty() {
        return None;
    }
    let u = if r.contains("://") { Url::parse(r).ok()? } else { Url::parse(&format!("https://{r}")).ok()? };
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    u.host_str()?;
    Some(u)
}

fn host(u: &Url) -> String {
    u.host_str().unwrap_or("").trim_end_matches('.').to_ascii_lowercase()
}

fn path(u: &Url) -> &str {
    let p = u.path();
    if p.len() > 1 {
        p.strip_suffix('/').unwrap_or(p)
    } else {
        "/"
    }
}

pub fn rule_matches(rule: &str, mode: &str, page: &Url) -> Option<Strength> {
    let r = parse_rule(rule)?;
    // Séma nélküli szabálynál a https a feltételezett; http-s oldalra csak kifejezett http-s szabály illik.
    if r.scheme() != page.scheme() {
        return None;
    }
    let (rh, ph) = (host(&r), host(page));
    match normalize_mode(mode) {
        "exact" => {
            let same = rh == ph && r.port_or_known_default() == page.port_or_known_default() && path(&r) == path(page) && r.query().unwrap_or("") == page.query().unwrap_or("");
            same.then_some(Strength::Strong)
        }
        "url" => {
            let same = rh == ph && r.port_or_known_default() == page.port_or_known_default() && path(&r) == path(page);
            same.then_some(Strength::Strong)
        }
        _ => {
            if r.port().is_some() && r.port_or_known_default() != page.port_or_known_default() {
                return None;
            }
            let d = rh.strip_prefix("www.").unwrap_or(&rh);
            if ph == d || ph == format!("www.{d}") {
                Some(Strength::Strong)
            } else if ph.ends_with(&format!(".{d}")) {
                Some(Strength::Weak)
            } else {
                None
            }
        }
    }
}

/// Egy bejegyzés legerősebb illeszkedése az oldalra.
pub fn entry_strength(e: &Entry, page: &Url) -> Option<Strength> {
    e.urls
        .iter()
        .enumerate()
        .filter_map(|(i, u)| rule_matches(u, e.url_modes.get(i).map(String::as_str).unwrap_or("domain"), page))
        .max()
}

pub fn rules_match(rules: &[UrlRule], page: &Url) -> bool {
    rules.iter().any(|r| rule_matches(&r.url, &r.mode, page).is_some())
}

#[derive(Clone, Debug)]
pub struct Found<'a> {
    pub entry: &'a Entry,
    pub strength: Strength,
}

impl Found<'_> {
    /// Automatikusan (kattintás nélkül) kitölthető-e.
    pub fn auto(&self) -> bool {
        self.entry.autofill && self.strength == Strength::Strong
    }
}

/// Az oldalra illő aktív bejegyzések, az erősebb és a legutóbb használt elöl.
/// Kizárt oldalon üres.
pub fn find<'a>(data: &'a VaultData, page: &str) -> Vec<Found<'a>> {
    let Some(p) = parse_page(page) else { return vec![] };
    if rules_match(&data.shared.autofill_exclusions, &p) {
        return vec![];
    }
    let mut out: Vec<Found> = data.active().filter(|e| !e.is_keys()).filter_map(|e| entry_strength(e, &p).map(|strength| Found { entry: e, strength })).collect();
    out.sort_by(|a, b| b.strength.cmp(&a.strength).then(b.entry.last_used.cmp(&a.entry.last_used)).then(a.entry.title.to_lowercase().cmp(&b.entry.title.to_lowercase())));
    out
}

pub fn is_excluded(data: &VaultData, page: &str) -> bool {
    parse_page(page).map(|p| rules_match(&data.shared.autofill_exclusions, &p)).unwrap_or(false)
}

pub fn is_never_save(data: &VaultData, page: &str) -> bool {
    parse_page(page).map(|p| rules_match(&data.shared.never_save, &p)).unwrap_or(false)
}

/// Mentéskor létrejövő szabály: az oldal címe paraméterek és # nélkül, url módban.
pub fn rule_for_page(page: &str) -> Option<String> {
    let mut u = parse_page(page)?;
    u.set_query(None);
    u.set_fragment(None);
    Some(u.to_string())
}

/// Az oldal gépneve (a „www.” nélkül), például új bejegyzés megnevezéséhez.
pub fn site_name(page: &str) -> String {
    parse_page(page).map(|u| {
        let h = host(&u);
        h.strip_prefix("www.").unwrap_or(&h).to_string()
    }).unwrap_or_default()
}

/// A szerkesztőből jövő módlista igazítása az URL-ekhez (hossz és érvényes értékek).
pub fn align_modes(urls: &[String], modes: &[String]) -> Vec<String> {
    (0..urls.len()).map(|i| normalize_mode(modes.get(i).map(String::as_str).unwrap_or("domain")).to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(rule: &str, mode: &str, page: &str) -> Option<Strength> {
        rule_matches(rule, mode, &parse_page(page).unwrap())
    }

    #[test]
    fn exact_mode() {
        let r = "https://valami.hu/alma?korte=meggy";
        assert_eq!(m(r, "exact", "https://valami.hu/alma?korte=meggy"), Some(Strength::Strong));
        assert_eq!(m(r, "exact", "https://valami.hu/alma?korte=meggy#x"), Some(Strength::Strong));
        assert_eq!(m(r, "exact", "https://VALAMI.hu/alma?korte=meggy"), Some(Strength::Strong));
        assert_eq!(m(r, "exact", "https://valami.hu/alma?korte=barack"), None);
        assert_eq!(m(r, "exact", "https://valami.hu/alma"), None);
        assert_eq!(m(r, "exact", "http://valami.hu/alma?korte=meggy"), None);
        assert_eq!(m(r, "exact", "https://www.valami.hu/alma?korte=meggy"), None);
    }

    #[test]
    fn url_mode() {
        let r = "https://valami.hu/login";
        assert_eq!(m(r, "url", "https://valami.hu/login"), Some(Strength::Strong));
        assert_eq!(m(r, "url", "https://valami.hu/login/"), Some(Strength::Strong));
        assert_eq!(m(r, "url", "https://valami.hu/login?next=/fiok"), Some(Strength::Strong));
        assert_eq!(m(r, "url", "https://valami.hu/login#x"), Some(Strength::Strong));
        assert_eq!(m(r, "url", "https://valami.hu/loginx"), None);
        assert_eq!(m(r, "url", "https://valami.hu/login/sso"), None);
        assert_eq!(m(r, "url", "http://valami.hu/login"), None);
        assert_eq!(m(r, "url", "https://valami.hu:8443/login"), None);
        assert_eq!(m(r, "url", "https://valami.hu.csalo.com/login"), None);
    }

    #[test]
    fn domain_mode() {
        for r in ["valami.hu", "https://valami.hu", "https://www.valami.hu/login?x=1"] {
            assert_eq!(m(r, "domain", "https://valami.hu/barmi"), Some(Strength::Strong), "{r}");
            assert_eq!(m(r, "domain", "https://www.valami.hu"), Some(Strength::Strong), "{r}");
            assert_eq!(m(r, "domain", "https://belepes.valami.hu/x"), Some(Strength::Weak), "{r}");
            assert_eq!(m(r, "domain", "https://valami.hu.csalo.com"), None, "{r}");
            assert_eq!(m(r, "domain", "https://valami-hu.com"), None, "{r}");
            assert_eq!(m(r, "domain", "https://csalovalami.hu"), None, "{r}");
            assert_eq!(m(r, "domain", "http://valami.hu"), None, "{r}");
        }
        assert_eq!(m("http://valami.hu", "domain", "http://valami.hu/x"), Some(Strength::Strong));
        assert_eq!(m("http://localhost:8080", "domain", "http://localhost:8080/x"), Some(Strength::Strong));
        assert_eq!(m("http://localhost:8080", "domain", "http://localhost:9090/x"), None);
    }

    #[test]
    fn non_web_pages_ignored() {
        assert!(parse_page("chrome://settings").is_none());
        assert!(parse_page("file:///C:/a.html").is_none());
        assert!(parse_page("javascript:alert(1)").is_none());
    }

    #[test]
    fn find_orders_and_excludes() {
        let mut d = VaultData::default();
        let mut a = Entry::new("A");
        a.urls = vec!["valami.hu".into()];
        a.autofill = true;
        let mut b = Entry::new("B");
        b.urls = vec!["https://belepes.valami.hu/login".into(), "masik.hu".into()];
        b.url_modes = vec!["url".into()];
        b.autofill = true;
        let mut c = Entry::new("C");
        c.urls = vec!["mas.hu".into()];
        d.entries = vec![a, b, c];

        let f = find(&d, "https://belepes.valami.hu/login?x=1");
        assert_eq!(f.iter().map(|x| x.entry.title.as_str()).collect::<Vec<_>>(), vec!["B", "A"]);
        assert!(f[0].auto());
        assert!(!f[1].auto(), "aldomainen nem tölt ki magától");

        assert_eq!(find(&d, "https://masik.hu/").len(), 1);
        d.entries[1].deleted = 1;
        assert!(find(&d, "https://masik.hu/").is_empty(), "a kukában lévő nem illik");

        d.shared.autofill_exclusions = vec![UrlRule { url: "valami.hu".into(), mode: "domain".into() }];
        assert!(find(&d, "https://valami.hu/").is_empty());
        assert!(is_excluded(&d, "https://x.valami.hu/"));
    }

    #[test]
    fn helpers() {
        assert_eq!(rule_for_page("https://valami.hu/login?next=1#a").as_deref(), Some("https://valami.hu/login"));
        assert_eq!(site_name("https://www.valami.hu/login"), "valami.hu");
        assert_eq!(align_modes(&["a".into(), "b".into()], &["URL".into(), "x".into(), "exact".into()]), vec!["url", "domain"]);
    }

    #[test]
    fn old_vault_without_new_fields_loads() {
        let e: Entry = serde_json::from_str(r#"{"id":"1","title":"T","urls":["valami.hu"]}"#).unwrap();
        assert!(e.url_modes.is_empty() && !e.autofill && !e.autologin);
        assert_eq!(entry_strength(&e, &parse_page("https://valami.hu").unwrap()), Some(Strength::Strong));
    }
}
