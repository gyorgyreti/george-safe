//! A fül, a panel és a szerkesztő ablak kezelése: elhelyezés, széltapadás, nyitás és zárás.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use crate::state::AppState;

pub const TAB: &str = "tab";
pub const PANEL: &str = "panel";
pub const EDITOR: &str = "editor";

const TAB_LONG: f64 = 84.0;
const TAB_SHORT: f64 = 18.0;
/// A panelablak szélén hagyott hely az árnyéknak (logikai px)
pub const PANEL_MARGIN: f64 = 14.0;
const GAP: f64 = 4.0;

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    fn contains(&self, x: f64, y: f64, pad: f64) -> bool {
        x >= self.x - pad && x <= self.x + self.w + pad && y >= self.y - pad && y <= self.y + self.h + pad
    }
}

fn work_rect(m: &Monitor) -> Rect {
    let wa = m.work_area();
    Rect { x: wa.position.x as f64, y: wa.position.y as f64, w: wa.size.width as f64, h: wa.size.height as f64 }
}

fn window_rect(w: &WebviewWindow) -> Option<Rect> {
    let p = w.outer_position().ok()?;
    let s = w.outer_size().ok()?;
    Some(Rect { x: p.x as f64, y: p.y as f64, w: s.width as f64, h: s.height as f64 })
}

pub fn create_tab_and_panel(app: &AppHandle) -> tauri::Result<()> {
    let tab = WebviewWindowBuilder::new(app, TAB, WebviewUrl::App("index.html#tab".into()))
        .title("George Safe fül")
        .inner_size(TAB_SHORT, TAB_LONG)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible_on_all_workspaces(true)
        .content_protected(true)
        .visible(false)
        .build()?;
    let app2 = app.clone();
    tab.on_window_event(move |ev| {
        if let WindowEvent::Moved(_) = ev {
            let st = app2.state::<AppState>();
            let mut ui = st.ui.lock();
            let ignore = ui.ignore_moves_until.map(|t| Instant::now() < t).unwrap_or(false);
            if !ignore {
                ui.tab_moved_at = Some(Instant::now());
            }
        }
    });

    let width = app.state::<AppState>().settings.lock().panel_width as f64;
    let panel = WebviewWindowBuilder::new(app, PANEL, WebviewUrl::App("index.html#panel".into()))
        .title("George Safe")
        .inner_size(width + 2.0 * PANEL_MARGIN, 420.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible_on_all_workspaces(true)
        .content_protected(true)
        .visible(false)
        .build()?;
    let app3 = app.clone();
    panel.on_window_event(move |ev| {
        if let WindowEvent::Focused(false) = ev {
            let st = app3.state::<AppState>();
            let click_mode = st.settings.lock().open_mode == "click";
            if click_mode && !st.is_pinned() {
                hide_panel(&app3);
            }
        }
    });

    place_tab(app);
    if app.state::<AppState>().settings.lock().tab_visible {
        let _ = tab.show();
    }
    Ok(())
}

pub fn open_editor(app: &AppHandle, route: Option<&str>) {
    if let Some(w) = app.get_webview_window(EDITOR) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        if let Some(r) = route {
            let _ = w.emit("navigate", r.to_string());
        }
        return;
    }
    let url = format!("index.html#editor{}", route.map(|r| format!("/{r}")).unwrap_or_default());
    let built = WebviewWindowBuilder::new(app, EDITOR, WebviewUrl::App(url.into()))
        .title("George Safe")
        .inner_size(1180.0, 760.0)
        .min_inner_size(820.0, 560.0)
        .center()
        .content_protected(true)
        .build();
    if let Ok(w) = built {
        let w2 = w.clone();
        w.on_window_event(move |ev| {
            if let WindowEvent::CloseRequested { api, .. } = ev {
                // A program a tálcán fut tovább, csak az ablak tűnik el.
                api.prevent_close();
                let _ = w2.hide();
            }
        });
        let _ = w.set_focus();
    }
}

fn find_monitor(app: &AppHandle, name: &str) -> Option<Monitor> {
    let mons = app.available_monitors().ok()?;
    if !name.is_empty() {
        if let Some(m) = mons.iter().find(|m| m.name().map(|n| n == name).unwrap_or(false)) {
            return Some(m.clone());
        }
    }
    app.primary_monitor().ok().flatten().or_else(|| mons.into_iter().next())
}

/// A fül elhelyezése a mentett él és arány szerint.
pub fn place_tab(app: &AppHandle) {
    let Some(tab) = app.get_webview_window(TAB) else { return };
    let st = app.state::<AppState>();
    let s = st.settings.lock().clone();
    let Some(m) = find_monitor(app, &s.tab_monitor) else { return };
    let scale = m.scale_factor();
    let wa = work_rect(&m);
    let vertical = s.tab_edge == "left" || s.tab_edge == "right";
    let (lw, lh) = if vertical { (TAB_SHORT, TAB_LONG) } else { (TAB_LONG, TAB_SHORT) };
    let (pw, ph) = (lw * scale, lh * scale);
    let (x, y) = match s.tab_edge.as_str() {
        "left" => (wa.x, wa.y + (wa.h - ph) * s.tab_ratio),
        "top" => (wa.x + (wa.w - pw) * s.tab_ratio, wa.y),
        "bottom" => (wa.x + (wa.w - pw) * s.tab_ratio, wa.y + wa.h - ph),
        _ => (wa.x + wa.w - pw, wa.y + (wa.h - ph) * s.tab_ratio),
    };
    st.ui.lock().ignore_moves_until = Some(Instant::now() + Duration::from_millis(600));
    let _ = tab.set_size(LogicalSize::new(lw, lh));
    let _ = tab.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
    let _ = tab.emit("tab-edge", s.tab_edge.clone());
    if st.panel_open.load(Ordering::Relaxed) {
        position_panel(app);
    }
}

/// Húzás után: a legközelebbi képernyőszélhez tapad, és elmenti a helyet.
pub fn snap_tab(app: &AppHandle) {
    let Some(tab) = app.get_webview_window(TAB) else { return };
    let Some(r) = window_rect(&tab) else { return };
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let m = app.monitor_from_point(cx, cy).ok().flatten().or_else(|| find_monitor(app, ""));
    let Some(m) = m else { return };
    let wa = work_rect(&m);
    let cx = cx.clamp(wa.x, wa.x + wa.w);
    let cy = cy.clamp(wa.y, wa.y + wa.h);
    let d = [("left", cx - wa.x), ("right", wa.x + wa.w - cx), ("top", cy - wa.y), ("bottom", wa.y + wa.h - cy)];
    let edge = d.iter().min_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).map(|x| x.0).unwrap_or("right");
    let ratio = if edge == "left" || edge == "right" { (cy - wa.y) / wa.h } else { (cx - wa.x) / wa.w };
    let st = app.state::<AppState>();
    {
        let mut s = st.settings.lock();
        s.tab_edge = edge.to_string();
        s.tab_ratio = ratio.clamp(0.0, 1.0);
        s.tab_monitor = m.name().cloned().unwrap_or_default();
    }
    st.save_settings();
    place_tab(app);
    let _ = app.emit("settings-changed", ());
}

pub fn reset_tab(app: &AppHandle) {
    let st = app.state::<AppState>();
    {
        let mut s = st.settings.lock();
        s.tab_edge = "right".into();
        s.tab_ratio = 0.25;
        s.tab_monitor = String::new();
        s.tab_visible = true;
    }
    st.save_settings();
    place_tab(app);
    if let Some(t) = app.get_webview_window(TAB) {
        let _ = t.show();
    }
}

fn position_panel(app: &AppHandle) {
    let (Some(tab), Some(panel)) = (app.get_webview_window(TAB), app.get_webview_window(PANEL)) else { return };
    let Some(t) = window_rect(&tab) else { return };
    let st = app.state::<AppState>();
    let s = st.settings.lock().clone();
    let m = app.monitor_from_point(t.x + t.w / 2.0, t.y + t.h / 2.0).ok().flatten().or_else(|| find_monitor(app, &s.tab_monitor));
    let Some(m) = m else { return };
    let scale = m.scale_factor();
    let wa = work_rect(&m);
    let lw = s.panel_width as f64 + 2.0 * PANEL_MARGIN;
    let lh = (*st.panel_height.lock() + 2.0 * PANEL_MARGIN).min(wa.h / scale);
    let (pw, ph) = (lw * scale, lh * scale);
    let gap = (GAP - PANEL_MARGIN) * scale;
    let (mut x, mut y) = match s.tab_edge.as_str() {
        "left" => (t.x + t.w + gap, t.y + t.h / 2.0 - ph * 0.3),
        "top" => (t.x + t.w / 2.0 - pw / 2.0, t.y + t.h + gap),
        "bottom" => (t.x + t.w / 2.0 - pw / 2.0, t.y - ph - gap),
        _ => (t.x - pw - gap, t.y + t.h / 2.0 - ph * 0.3),
    };
    x = x.clamp(wa.x - PANEL_MARGIN * scale, wa.x + wa.w - pw + PANEL_MARGIN * scale);
    y = y.clamp(wa.y - PANEL_MARGIN * scale, wa.y + wa.h - ph + PANEL_MARGIN * scale);
    let _ = panel.set_size(PhysicalSize::new(pw.round() as u32, ph.round() as u32));
    let _ = panel.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}

pub fn show_panel(app: &AppHandle, focus: bool) {
    let Some(panel) = app.get_webview_window(PANEL) else { return };
    let st = app.state::<AppState>();
    position_panel(app);
    let _ = panel.show();
    if focus {
        let _ = panel.set_focus();
    }
    let was_open = st.panel_open.swap(true, Ordering::Relaxed);
    st.ui.lock().outside_since = None;
    let _ = panel.emit("panel-shown", serde_json::json!({ "focus": focus, "reopen": was_open }));
    let _ = app.emit("panel-state", true);
}

pub fn hide_panel(app: &AppHandle) {
    let st = app.state::<AppState>();
    st.pinned.store(false, Ordering::Relaxed);
    if st.panel_open.swap(false, Ordering::Relaxed) {
        if let Some(p) = app.get_webview_window(PANEL) {
            let _ = p.emit("panel-hidden", ());
            let _ = p.hide();
        }
        let _ = app.emit("panel-state", false);
    }
}

pub fn toggle_panel_focused(app: &AppHandle) {
    let st = app.state::<AppState>();
    if st.panel_open.load(Ordering::Relaxed) {
        hide_panel(app);
    } else {
        st.pinned.store(true, Ordering::Relaxed);
        show_panel(app, true);
    }
}

/// A fül fölötti és a panelről lemenő egér figyelése (kb. 16-szor másodpercenként).
pub fn spawn_hover_watcher(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(60));
        let st = app.state::<AppState>();
        let s = st.settings.lock().clone();

        // Húzás vége: 300 ms mozdulatlanság után tapad.
        let snap_due = {
            let mut ui = st.ui.lock();
            match ui.tab_moved_at {
                Some(t) if t.elapsed() >= Duration::from_millis(300) => {
                    ui.tab_moved_at = None;
                    true
                }
                _ => false,
            }
        };
        if snap_due {
            let a = app.clone();
            let _ = app.run_on_main_thread(move || snap_tab(&a));
            continue;
        }
        if st.ui.lock().tab_moved_at.is_some() {
            continue;
        }

        let Ok(c) = app.cursor_position() else { continue };
        let tab_r = app.get_webview_window(TAB).filter(|t| t.is_visible().unwrap_or(false)).and_then(|t| window_rect(&t));
        let panel_open = st.panel_open.load(Ordering::Relaxed);
        let on_tab = tab_r.map(|r| r.contains(c.x, c.y, 1.0)).unwrap_or(false);

        if !panel_open {
            if s.open_mode == "hover" && on_tab {
                let mut ui = st.ui.lock();
                let since = *ui.hover_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= Duration::from_millis(s.open_delay_ms as u64) {
                    ui.hover_since = None;
                    drop(ui);
                    let a = app.clone();
                    let _ = app.run_on_main_thread(move || show_panel(&a, false));
                }
            } else {
                st.ui.lock().hover_since = None;
            }
            continue;
        }

        if st.is_pinned() || s.open_mode == "click" {
            continue;
        }
        let panel_r = app.get_webview_window(PANEL).and_then(|p| window_rect(&p));
        let scale = app.primary_monitor().ok().flatten().map(|m| m.scale_factor()).unwrap_or(1.0);
        // A panelablak árnyék-margóját nem számítjuk bele, de egy kis ráhagyás marad.
        let inside_panel = panel_r
            .map(|r| {
                let m = (PANEL_MARGIN - 6.0) * scale;
                Rect { x: r.x + m, y: r.y + m, w: r.w - 2.0 * m, h: r.h - 2.0 * m }.contains(c.x, c.y, 0.0)
            })
            .unwrap_or(false);
        let near_tab = tab_r.map(|r| r.contains(c.x, c.y, 12.0 * scale)).unwrap_or(false);
        let inside = near_tab || inside_panel;
        let mut ui = st.ui.lock();
        if inside {
            ui.outside_since = None;
        } else {
            let since = *ui.outside_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_millis(s.close_delay_ms as u64) {
                ui.outside_since = None;
                drop(ui);
                let a = app.clone();
                let _ = app.run_on_main_thread(move || hide_panel(&a));
            }
        }
    });
}

pub fn set_panel_height(app: &AppHandle, h: f64) {
    let st = app.state::<AppState>();
    let h = h.clamp(120.0, 900.0);
    let changed = (*st.panel_height.lock() - h).abs() > 0.5;
    *st.panel_height.lock() = h;
    if changed && st.panel_open.load(Ordering::Relaxed) {
        position_panel(app);
    }
}
