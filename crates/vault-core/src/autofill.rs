//! URL matching for the browser extension (and later for Android's autofill).
//!
//! There are three modes:
//! - `exact`: the address matches exactly apart from the part after # (scheme, host, port, path, parameters);
//! - `url`: the scheme, host, port and path match, the part after ? and # can be anything;
//! - `domain`: the host is the given domain or a subdomain of it.
//!
//! The host always matches exactly (letter case does not count), so phishing sites with similar
//! names never match. An https rule does not match an http page.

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

/// How well a rule matches the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strength {
    /// Matches on a subdomain (in domain mode): can only be offered, it is not filled in automatically.
    Weak,
    /// Matches exactly: an automatic fill is allowed too.
    Strong,
}

pub fn normalize_mode(m: &str) -> &'static str {
    match m.trim().to_ascii_lowercase().as_str() {
        "url" => "url",
        "exact" => "exact",
        _ => "domain",
    }
}

/// The page address given by the browser; only http(s) pages are handled.
pub fn parse_page(page: &str) -> Option<Url> {
    let u = Url::parse(page.trim()).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    u.host_str()?;
    Some(u)
}

/// Parses the address given in the rule; without a scheme it assumes https.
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
    // A rule without a scheme assumes https; only an explicit http rule matches an http page.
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

/// The strongest match of an entry for the page.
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
    /// Whether it can be filled in automatically (without a click).
    pub fn auto(&self) -> bool {
        self.entry.autofill && self.strength == Strength::Strong
    }
}

/// The active entries matching the page, the stronger and the last used first.
/// Empty on an excluded page.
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

/// The rule made when saving: the page address without parameters and #, in url mode.
pub fn rule_for_page(page: &str) -> Option<String> {
    let mut u = parse_page(page)?;
    u.set_query(None);
    u.set_fragment(None);
    Some(u.to_string())
}

/// The page's host (without "www."), e.g. to name a new entry.
pub fn site_name(page: &str) -> String {
    parse_page(page).map(|u| {
        let h = host(&u);
        h.strip_prefix("www.").unwrap_or(&h).to_string()
    }).unwrap_or_default()
}

/// Fits the list of modes coming from the editor to the URLs (length and valid values).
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
        let r = "https://something.hu/apple?pear=cherry";
        assert_eq!(m(r, "exact", "https://something.hu/apple?pear=cherry"), Some(Strength::Strong));
        assert_eq!(m(r, "exact", "https://something.hu/apple?pear=cherry#x"), Some(Strength::Strong));
        assert_eq!(m(r, "exact", "https://SOMETHING.hu/apple?pear=cherry"), Some(Strength::Strong));
        assert_eq!(m(r, "exact", "https://something.hu/alma?pear=peach"), None);
        assert_eq!(m(r, "exact", "https://something.hu/apple"), None);
        assert_eq!(m(r, "exact", "http://something.hu/apple?pear=cherry"), None);
        assert_eq!(m(r, "exact", "https://www.something.hu/apple?pear=cherry"), None);
    }

    #[test]
    fn url_mode() {
        let r = "https://something.hu/login";
        assert_eq!(m(r, "url", "https://something.hu/login"), Some(Strength::Strong));
        assert_eq!(m(r, "url", "https://something.hu/login/"), Some(Strength::Strong));
        assert_eq!(m(r, "url", "https://something.hu/login?next=/account"), Some(Strength::Strong));
        assert_eq!(m(r, "url", "https://something.hu/login#x"), Some(Strength::Strong));
        assert_eq!(m(r, "url", "https://something.hu/loginx"), None);
        assert_eq!(m(r, "url", "https://something.hu/login/sso"), None);
        assert_eq!(m(r, "url", "http://something.hu/login"), None);
        assert_eq!(m(r, "url", "https://something.hu:8443/login"), None);
        assert_eq!(m(r, "url", "https://something.hu.phisher.com/login"), None);
    }

    #[test]
    fn domain_mode() {
        for r in ["something.hu", "https://something.hu", "https://www.something.hu/login?x=1"] {
            assert_eq!(m(r, "domain", "https://something.hu/anything"), Some(Strength::Strong), "{r}");
            assert_eq!(m(r, "domain", "https://www.something.hu"), Some(Strength::Strong), "{r}");
            assert_eq!(m(r, "domain", "https://login.something.hu/x"), Some(Strength::Weak), "{r}");
            assert_eq!(m(r, "domain", "https://something.hu.phisher.com"), None, "{r}");
            assert_eq!(m(r, "domain", "https://something-hu.com"), None, "{r}");
            assert_eq!(m(r, "domain", "https://csalosomething.hu"), None, "{r}");
            assert_eq!(m(r, "domain", "http://something.hu"), None, "{r}");
        }
        assert_eq!(m("http://something.hu", "domain", "http://something.hu/x"), Some(Strength::Strong));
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
        a.urls = vec!["something.hu".into()];
        a.autofill = true;
        let mut b = Entry::new("B");
        b.urls = vec!["https://login.something.hu/login".into(), "other.hu".into()];
        b.url_modes = vec!["url".into()];
        b.autofill = true;
        let mut c = Entry::new("C");
        c.urls = vec!["mas.hu".into()];
        d.entries = vec![a, b, c];

        let f = find(&d, "https://login.something.hu/login?x=1");
        assert_eq!(f.iter().map(|x| x.entry.title.as_str()).collect::<Vec<_>>(), vec!["B", "A"]);
        assert!(f[0].auto());
        assert!(!f[1].auto(), "it does not fill in by itself on a subdomain");

        assert_eq!(find(&d, "https://other.hu/").len(), 1);
        d.entries[1].deleted = 1;
        assert!(find(&d, "https://other.hu/").is_empty(), "one in the trash does not match");

        d.shared.autofill_exclusions = vec![UrlRule { url: "something.hu".into(), mode: "domain".into() }];
        assert!(find(&d, "https://something.hu/").is_empty());
        assert!(is_excluded(&d, "https://x.something.hu/"));
    }

    #[test]
    fn helpers() {
        assert_eq!(rule_for_page("https://something.hu/login?next=1#a").as_deref(), Some("https://something.hu/login"));
        assert_eq!(site_name("https://www.something.hu/login"), "something.hu");
        assert_eq!(align_modes(&["a".into(), "b".into()], &["URL".into(), "x".into(), "exact".into()]), vec!["url", "domain"]);
    }

    #[test]
    fn old_vault_without_new_fields_loads() {
        let e: Entry = serde_json::from_str(r#"{"id":"1","title":"T","urls":["something.hu"]}"#).unwrap();
        assert!(e.url_modes.is_empty() && !e.autofill && !e.autologin);
        assert_eq!(entry_strength(&e, &parse_page("https://something.hu").unwrap()), Some(Strength::Strong));
    }
}
