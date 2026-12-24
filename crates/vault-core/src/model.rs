//! The vault's content: entries, trash, history, shared settings.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

use crate::now_ms;

pub const TRASH_DAYS: i64 = 30;
pub const TOMBSTONE_DAYS: i64 = 90;
pub const HISTORY_LIMIT: usize = 20;
const DAY_MS: i64 = 86_400_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Zeroize)]
#[serde(default)]
pub struct CustomField {
    pub name: String,
    pub value: String,
    /// Hidden field (like a password): shown as dots by default.
    pub hidden: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Zeroize)]
#[serde(default)]
pub struct HistoryItem {
    pub password: String,
    /// When this password was replaced (ms)
    pub replaced: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Zeroize)]
#[serde(default)]
pub struct FieldHistoryItem {
    pub name: String,
    pub value: String,
    /// When this value was replaced or deleted (ms)
    pub replaced: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Zeroize)]
#[serde(default)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub username: String,
    pub password: String,
    pub urls: Vec<String>,
    /// TOTP: base32 secret or otpauth:// URI
    pub totp: String,
    pub notes: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    /// Whether it is shown on the tab
    pub on_tab: bool,
    /// Icon colour (#rrggbb), automatic if empty
    pub color: String,
    pub custom_fields: Vec<CustomField>,
    /// Expiry date (YYYY-MM-DD), none if empty
    pub expires: String,
    pub created: i64,
    pub modified: i64,
    /// When the password last changed (ms)
    pub password_changed: i64,
    /// When it was put into the trash (ms), 0 = not in the trash
    pub deleted: i64,
    pub history: Vec<HistoryItem>,
    /// When it was last copied on this or another computer (for sorting by "last used")
    pub last_used: i64,
    /// How each item of `urls` matches, in the same order: domain | url | exact (missing = domain).
    pub url_modes: Vec<String>,
    /// The browser extension fills it in by itself when a matching page loads.
    pub autofill: bool,
    /// It also submits the form after the fill (only together with autofill).
    pub autologin: bool,
    /// Type: empty = password, "keys" = keys (see `keys`). It does not change after creation.
    pub kind: String,
    /// For the keys type, the replaced and deleted values of `custom_fields`
    pub field_history: Vec<FieldHistoryItem>,
}

impl Entry {
    pub fn new(title: impl Into<String>) -> Self {
        let now = now_ms();
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            title: title.into(),
            created: now,
            modified: now,
            password_changed: now,
            ..Default::default()
        }
    }

    pub fn in_trash(&self) -> bool {
        self.deleted > 0
    }

    pub fn is_keys(&self) -> bool {
        self.kind == crate::keys::KIND
    }

    /// Whether the entry is in one of the editor's lists.
    /// view: passwords | keys | favorites | tag:<name>
    /// The keys have their own list, but searching from the passwords (the start page) finds them too.
    pub fn listed(&self, view: &str, query: &str) -> bool {
        let in_view = match view {
            "keys" => self.is_keys(),
            "favorites" => self.favorite,
            v if v.starts_with("tag:") => self.tags.iter().any(|t| t == &v[4..]),
            _ => !self.is_keys() || !query.trim().is_empty(),
        };
        in_view && self.matches(query)
    }

    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        // The names of the keys can be searched, their values can't.
        let names: Vec<&str> = if self.is_keys() { self.custom_fields.iter().map(|f| f.name.as_str()).collect() } else { vec![] };
        let hay = format!(
            "{} {} {} {} {} {}",
            self.title,
            self.username,
            self.urls.join(" "),
            self.tags.join(" "),
            self.notes,
            names.join(" ")
        )
        .to_lowercase();
        q.split_whitespace().all(|w| hay.contains(w))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GeneratorSettings {
    pub mode: String, // "chars" | "words"
    pub length: u32,
    pub lower: bool,
    pub upper: bool,
    pub digits: bool,
    pub symbols: bool,
    pub avoid_ambiguous: bool,
    pub words: u32,
    pub separator: String,
}

impl Default for GeneratorSettings {
    fn default() -> Self {
        Self {
            mode: "chars".into(),
            length: 20,
            lower: true,
            upper: true,
            digits: true,
            symbols: true,
            avoid_ambiguous: false,
            words: 5,
            separator: "-".into(),
        }
    }
}

/// Settings shared by every computer (they are synced).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SharedSettings {
    /// Manual order of the entries shown on the tab (identifiers)
    pub tab_order: Vec<String>,
    /// „manual” | „alpha” | „recent”
    pub tab_sort: String,
    pub generator: GeneratorSettings,
    /// Asks for the master password every this many days, even with quick unlock
    pub quick_unlock_days: u32,
    /// The browser extension does nothing on these sites.
    pub autofill_exclusions: Vec<crate::autofill::UrlRule>,
    /// It does not offer to save the password on these sites.
    pub never_save: Vec<crate::autofill::UrlRule>,
    pub modified: i64,
}

impl Default for SharedSettings {
    fn default() -> Self {
        Self {
            tab_order: vec![],
            tab_sort: "manual".into(),
            generator: GeneratorSettings::default(),
            quick_unlock_days: 14,
            autofill_exclusions: vec![],
            never_save: vec![],
            modified: 0,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct VaultData {
    pub entries: Vec<Entry>,
    pub shared: SharedSettings,
    /// Permanently deleted entries: identifier → time of deletion (ms)
    pub tombstones: BTreeMap<String, i64>,
}

impl VaultData {
    /// Overwrites the secrets in memory (to be called when locking).
    pub fn wipe(&mut self) {
        for e in self.entries.iter_mut() {
            e.zeroize();
        }
        self.entries.clear();
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// A new entry or a change. When the password changes, the old one goes into the history.
    pub fn upsert(&mut self, mut entry: Entry) -> &Entry {
        let now = now_ms();
        entry.modified = now;
        if entry.id.is_empty() {
            entry.id = uuid::Uuid::new_v4().to_string();
        }
        match self.entries.iter().position(|e| e.id == entry.id) {
            Some(i) => {
                let old = &self.entries[i];
                if old.password != entry.password {
                    if !old.password.is_empty() {
                        entry.history.insert(0, HistoryItem { password: old.password.clone(), replaced: now });
                        entry.history.truncate(HISTORY_LIMIT);
                    }
                    entry.password_changed = now;
                }
                if entry.is_keys() {
                    crate::keys::keep_replaced(&mut entry, &old.custom_fields, now);
                }
                entry.created = old.created;
                self.entries[i] = entry;
                &self.entries[i]
            }
            None => {
                if entry.created == 0 {
                    entry.created = now;
                }
                entry.password_changed = now;
                self.entries.push(entry);
                self.entries.last().unwrap()
            }
        }
    }

    pub fn trash(&mut self, id: &str) -> bool {
        self.touch(id, |e| e.deleted = now_ms())
    }

    pub fn restore(&mut self, id: &str) -> bool {
        self.touch(id, |e| e.deleted = 0)
    }

    pub fn mark_used(&mut self, id: &str) -> bool {
        // Usage does not count as a change of content, so modified does not change.
        match self.entries.iter_mut().find(|e| e.id == id) {
            Some(e) => {
                e.last_used = now_ms();
                true
            }
            None => false,
        }
    }

    /// Permanent deletion (from the trash). It leaves a tombstone, so that syncing does not bring it back.
    pub fn purge(&mut self, id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        if self.entries.len() != before {
            self.tombstones.insert(id.to_string(), now_ms());
            self.shared.tab_order.retain(|x| x != id);
            true
        } else {
            false
        }
    }

    /// Permanently deletes what has been in the trash for over 30 days, and cleans up old tombstones.
    pub fn housekeeping(&mut self, now: i64) {
        let old: Vec<String> = self
            .entries
            .iter()
            .filter(|e| e.in_trash() && now - e.deleted > TRASH_DAYS * DAY_MS)
            .map(|e| e.id.clone())
            .collect();
        for id in old {
            self.entries.retain(|e| e.id != id);
            self.tombstones.insert(id, now);
        }
        self.tombstones.retain(|_, t| now - *t <= TOMBSTONE_DAYS * DAY_MS);
    }

    pub fn active(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| !e.in_trash())
    }

    /// The entries shown on the tab in the order set.
    pub fn tab_entries(&self) -> Vec<&Entry> {
        let mut list: Vec<&Entry> = self.active().filter(|e| e.on_tab).collect();
        match self.shared.tab_sort.as_str() {
            "alpha" => list.sort_by_key(|e| e.title.to_lowercase()),
            "recent" => list.sort_by(|a, b| b.last_used.cmp(&a.last_used).then(a.title.cmp(&b.title))),
            _ => {
                let pos = |id: &str| self.shared.tab_order.iter().position(|x| x == id).unwrap_or(usize::MAX);
                list.sort_by(|a, b| pos(&a.id).cmp(&pos(&b.id)).then(a.title.to_lowercase().cmp(&b.title.to_lowercase())));
            }
        }
        list
    }

    pub fn set_tab_order(&mut self, order: Vec<String>) {
        self.shared.tab_order = order;
        self.shared.modified = now_ms();
    }

    pub fn tags(&self) -> Vec<(String, usize)> {
        let mut m: BTreeMap<String, usize> = BTreeMap::new();
        for e in self.active() {
            for t in &e.tags {
                *m.entry(t.clone()).or_default() += 1;
            }
        }
        m.into_iter().collect()
    }

    fn touch(&mut self, id: &str, f: impl FnOnce(&mut Entry)) -> bool {
        match self.entries.iter_mut().find(|e| e.id == id) {
            Some(e) => {
                f(e);
                e.modified = now_ms();
                true
            }
            None => false,
        }
    }
}
