//! A széf tartalma: bejegyzések, kuka, előzmények, közös beállítások.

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
    /// Rejtett mező (mint a jelszó): alapból pöttyökkel látszik.
    pub hidden: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Zeroize)]
#[serde(default)]
pub struct HistoryItem {
    pub password: String,
    /// Mikor cserélték le erről a jelszóról (ms)
    pub replaced: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Zeroize)]
#[serde(default)]
pub struct FieldHistoryItem {
    pub name: String,
    pub value: String,
    /// Mikor cserélték le vagy törölték ezt az értéket (ms)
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
    /// TOTP: base32 titok vagy otpauth:// URI
    pub totp: String,
    pub notes: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    /// Látszik-e a fülön
    pub on_tab: bool,
    /// Ikon színe (#rrggbb), üresen automatikus
    pub color: String,
    pub custom_fields: Vec<CustomField>,
    /// Lejárati dátum (ÉÉÉÉ-HH-NN), üresen nincs
    pub expires: String,
    pub created: i64,
    pub modified: i64,
    /// Mikor változott utoljára a jelszó (ms)
    pub password_changed: i64,
    /// Kukába helyezés ideje (ms), 0 = nincs a kukában
    pub deleted: i64,
    pub history: Vec<HistoryItem>,
    /// Legutóbbi másolás ideje ezen vagy másik gépen (a „legutóbb használt” rendezéshez)
    pub last_used: i64,
    /// Az `urls` elemeinek egyezési módja azonos sorrendben: domain | url | exact (hiányzó = domain).
    pub url_modes: Vec<String>,
    /// A böngészőbővítmény betöltéskor magától kitölti az illeszkedő oldalon.
    pub autofill: bool,
    /// Kitöltés után el is küldi az űrlapot (csak az autofill mellett).
    pub autologin: bool,
    /// Típus: üres = jelszó, „keys” = kulcsok (lásd `keys`). Létrehozás után nem változik.
    pub kind: String,
    /// A kulcsok típusnál a `custom_fields` lecserélt és törölt értékei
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

    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        // A kulcsok neve kereshető, az értékük nem.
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

/// Minden gépen közös beállítások (szinkronizálódnak).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SharedSettings {
    /// A fülön látható bejegyzések kézi sorrendje (azonosítók)
    pub tab_order: Vec<String>,
    /// „manual” | „alpha” | „recent”
    pub tab_sort: String,
    pub generator: GeneratorSettings,
    /// Ennyi naponként kéri a mesterjelszót a gyors feloldás mellett is
    pub quick_unlock_days: u32,
    /// A böngészőbővítmény ezeken az oldalakon semmit nem csinál.
    pub autofill_exclusions: Vec<crate::autofill::UrlRule>,
    /// Ezeken az oldalakon nem ajánlja fel a jelszó mentését.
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
    /// Véglegesen törölt bejegyzések: azonosító → törlés ideje (ms)
    pub tombstones: BTreeMap<String, i64>,
}

impl VaultData {
    /// A titkok felülírása a memóriában (zároláskor hívandó).
    pub fn wipe(&mut self) {
        for e in self.entries.iter_mut() {
            e.zeroize();
        }
        self.entries.clear();
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Új bejegyzés vagy módosítás. Jelszócsere esetén a régi jelszó az előzményekbe kerül.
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
        // A használat nem számít tartalmi módosításnak, ezért a modified nem változik.
        match self.entries.iter_mut().find(|e| e.id == id) {
            Some(e) => {
                e.last_used = now_ms();
                true
            }
            None => false,
        }
    }

    /// Végleges törlés (a kukából). Sírkövet hagy, hogy a szinkron ne hozza vissza.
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

    /// A 30 napnál régebben kukában lévő elemek végleges törlése és a régi sírkövek takarítása.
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

    /// A fülön mutatott bejegyzések a beállított sorrendben.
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
