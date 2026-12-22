//! Gépenkénti (nem szinkronizált) beállítások: a fül helye, megjelenés, időzítések.

use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LocalSettings {
    /// left | right | top | bottom
    pub tab_edge: String,
    /// A monitor neve, amelyiken a fül van
    pub tab_monitor: String,
    /// Az élen belüli hely (0..1, a fül közepe)
    pub tab_ratio: f64,
    pub tab_visible: bool,
    /// hover | click
    pub open_mode: String,
    pub open_delay_ms: u32,
    pub close_delay_ms: u32,
    pub tab_color: String,
    pub tab_opacity: f64,
    pub panel_width: u32,
    pub font_size: u32,
    pub show_username: bool,
    pub user_copy_button: bool,
    pub totp_button: bool,
    pub url_button: bool,
    pub autolock_minutes: u32,
    pub clipboard_seconds: u32,
    pub lock_on_screen_lock: bool,
    /// Az ablakok rejtése képernyőképen és képernyőmegosztáskor (TeamViewer, Teams…); alapból ki
    pub hide_from_capture: bool,
    pub autostart: bool,
    /// light | dark | system
    pub theme: String,
    pub google_email: String,
    pub sync_enabled: bool,
    /// Chrome-bővítmény: a kapcsolat engedélyezve (regisztráció és helyi csatorna)
    pub browser_enabled: bool,
    /// Felugró ablak a fókuszba kerülő kitölthető mezőknél
    pub browser_inline_popup: bool,
    /// Automatikus kitöltésre beállított oldalon kérdés nélkül elindítja az appot
    pub browser_launch_auto: bool,
    /// A beállítások formátumának verziója (az alapértékek átállításához)
    pub version: u32,
}

pub const SETTINGS_VERSION: u32 = 4;

impl Default for LocalSettings {
    fn default() -> Self {
        Self {
            tab_edge: "right".into(),
            tab_monitor: String::new(),
            tab_ratio: 0.25,
            tab_visible: true,
            open_mode: "hover".into(),
            open_delay_ms: 0,
            close_delay_ms: 100,
            tab_color: "#141414".into(),
            tab_opacity: 0.85,
            panel_width: 344,
            font_size: 14,
            show_username: true,
            user_copy_button: false,
            totp_button: true,
            url_button: false,
            autolock_minutes: 5,
            clipboard_seconds: 0,
            lock_on_screen_lock: true,
            hide_from_capture: false,
            autostart: false,
            theme: "light".into(),
            google_email: String::new(),
            sync_enabled: false,
            browser_enabled: false,
            browser_inline_popup: true,
            browser_launch_auto: false,
            version: SETTINGS_VERSION,
        }
    }
}

impl LocalSettings {
    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Self>(&b).ok())
            .map(|s| s.sanitized())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::store::write_atomic(path, &serde_json::to_vec_pretty(self).unwrap_or_default(), false)
    }

    pub fn sanitized(mut self) -> Self {
        // 0.1 → 0.2: a régi alapértelmezett késleltetések (150/400 ms) helyett 0/100 ms.
        if self.version < 2 {
            if self.open_delay_ms == 150 {
                self.open_delay_ms = 0;
            }
            if self.close_delay_ms == 400 {
                self.close_delay_ms = 100;
            }
        }
        // 0.2 → 0.2.1: a vágólap alapból nem törlődik (a régi 15 mp-es alapérték helyett).
        if self.version < 3 && self.clipboard_seconds == 15 {
            self.clipboard_seconds = 0;
        }
        // 0.7.0: a fül alapszíne a Perecix fekete; aki mást választott, annak marad.
        if self.version < 4 && self.tab_color.eq_ignore_ascii_case("#0F172A") {
            self.tab_color = "#141414".into();
        }
        self.version = SETTINGS_VERSION;
        if !["left", "right", "top", "bottom"].contains(&self.tab_edge.as_str()) {
            self.tab_edge = "right".into();
        }
        if !["hover", "click"].contains(&self.open_mode.as_str()) {
            self.open_mode = "hover".into();
        }
        if !["light", "dark", "system"].contains(&self.theme.as_str()) {
            self.theme = "light".into();
        }
        self.tab_ratio = if self.tab_ratio.is_finite() { self.tab_ratio.clamp(0.0, 1.0) } else { 0.25 };
        self.tab_opacity = if self.tab_opacity.is_finite() { self.tab_opacity.clamp(0.2, 1.0) } else { 0.85 };
        self.open_delay_ms = self.open_delay_ms.min(2000);
        self.close_delay_ms = self.close_delay_ms.clamp(100, 5000);
        self.panel_width = self.panel_width.clamp(260, 560);
        self.font_size = self.font_size.clamp(11, 20);
        self.autolock_minutes = self.autolock_minutes.min(24 * 60);
        self.clipboard_seconds = self.clipboard_seconds.min(600);
        self
    }
}
