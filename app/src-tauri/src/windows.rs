//! Handles the tab, the panel and the editor window: placing, snapping to the edge, opening and closing.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use crate::state::AppState;

pub const TAB: &str = "tab";
pub const PANEL: &str = "panel";
pub const EDITOR: &str = "editor";
pub const HINT: &str = "hint";

const TAB_LONG: f64 = 84.0;
const TAB_SHORT: f64 = 18.0;
// While dragged, the tab is larger and highlighted, and a marker strip is shown on the target edge.
const DRAG_LONG: f64 = 120.0;
const DRAG_SHORT: f64 = 26.0;
const HINT_THICK: f64 = 6.0;
/// The room left for the shadow at the edge of the panel window (logical px)
pub const PANEL_MARGIN: f64 = 10.0;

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

pub fn tab_title() -> &'static str {
    tr!("Perecix Safe fül", "Perecix Safe tab")
}

pub fn create_tab_and_panel(app: &AppHandle) -> tauri::Result<()> {
    let protect = app.state::<AppState>().settings.lock().hide_from_capture;
    let tab = WebviewWindowBuilder::new(app, TAB, WebviewUrl::App("index.html#tab".into()))
        .title(tab_title())
        .inner_size(TAB_SHORT, TAB_LONG)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible_on_all_workspaces(true)
        .content_protected(protect)
        .visible(false)
        .build()?;
    let width = app.state::<AppState>().settings.lock().panel_width as f64;
    let panel = WebviewWindowBuilder::new(app, PANEL, WebviewUrl::App("index.html#panel".into()))
        .title("Perecix Safe")
        .inner_size(width + 2.0 * PANEL_MARGIN, 420.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible_on_all_workspaces(true)
        .content_protected(protect)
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

    let hint = WebviewWindowBuilder::new(app, HINT, WebviewUrl::App("index.html#hint".into()))
        .title("Perecix Safe")
        .inner_size(HINT_THICK, 100.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible_on_all_workspaces(true)
        .visible(false)
        .build()?;
    drop(hint);

    place_tab(app);
    if app.state::<AppState>().settings.lock().tab_visible {
        let _ = tab.show();
    }
    Ok(())
}

pub fn open_editor(app: &AppHandle, route: Option<&str>) {
    if let Some(w) = app.get_webview_window(EDITOR) {
        let was_closed = !w.is_visible().unwrap_or(true) || w.is_minimized().unwrap_or(false);
        let _ = w.unminimize();
        let _ = w.show();
        to_front(&w);
        if was_closed {
            let _ = w.emit("editor-opened", ());
        }
        if let Some(r) = route {
            let _ = w.emit("navigate", r.to_string());
        }
        return;
    }
    let url = format!("index.html#editor{}", route.map(|r| format!("/{r}")).unwrap_or_default());
    let protect = app.state::<AppState>().settings.lock().hide_from_capture;
    let built = WebviewWindowBuilder::new(app, EDITOR, WebviewUrl::App(url.into()))
        .title("Perecix Safe")
        .inner_size(1180.0, 760.0)
        .min_inner_size(820.0, 560.0)
        .center()
        .content_protected(protect)
        .build();
    if let Ok(w) = built {
        let w2 = w.clone();
        w.on_window_event(move |ev| {
            if let WindowEvent::CloseRequested { api, .. } = ev {
                // The app goes on running in the tray, only the window disappears.
                api.prevent_close();
                let _ = w2.hide();
            }
        });
        to_front(&w);
    }
}

fn to_front(w: &WebviewWindow) {
    let _ = w.set_focus();
    // macOS does not always let the app come forward (e.g. while a password field of another one is being typed into): the
    // window should be on top even then.
    #[cfg(target_os = "macos")]
    {
        let w2 = w.clone();
        let _ = w.run_on_main_thread(move || {
            if let Ok(p) = w2.ns_window() {
                let _: () = unsafe { objc2::msg_send![p as *mut objc2::runtime::AnyObject, orderFrontRegardless] };
            }
        });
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

/// Places the tab by the saved edge and ratio.
pub fn place_tab(app: &AppHandle) {
    let Some(tab) = app.get_webview_window(TAB) else { return };
    let st = app.state::<AppState>();
    let s = st.settings.lock().clone();
    let Some(m) = find_monitor(app, &s.tab_monitor) else { return };
    let scale = m.scale_factor();
    let wa = work_rect(&m);
    let vertical = s.tab_edge == "left" || s.tab_edge == "right";
    let dragging = st.ui.lock().dragging;
    let (long, short) = if dragging { (DRAG_LONG, DRAG_SHORT) } else { (TAB_LONG, TAB_SHORT) };
    let (lw, lh) = if vertical { (short, long) } else { (long, short) };
    let (pw, ph) = (lw * scale, lh * scale);
    let (x, y) = match s.tab_edge.as_str() {
        "left" => (wa.x, wa.y + (wa.h - ph) * s.tab_ratio),
        "top" => (wa.x + (wa.w - pw) * s.tab_ratio, wa.y),
        "bottom" => (wa.x + (wa.w - pw) * s.tab_ratio, wa.y + wa.h - ph),
        _ => (wa.x + wa.w - pw, wa.y + (wa.h - ph) * s.tab_ratio),
    };
    let _ = tab.set_size(LogicalSize::new(lw, lh));
    let _ = tab.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
    let _ = tab.emit("tab-edge", s.tab_edge.clone());
    if dragging {
        place_hint(app, &m, &s.tab_edge);
    } else if st.panel_open.load(Ordering::Relaxed) {
        position_panel(app);
    }
}

/// The marker strip along the whole target edge.
fn place_hint(app: &AppHandle, m: &Monitor, edge: &str) {
    let Some(h) = app.get_webview_window(HINT) else { return };
    let scale = m.scale_factor();
    let wa = work_rect(m);
    let t = HINT_THICK * scale;
    let (x, y, w, hh) = match edge {
        "left" => (wa.x, wa.y, t, wa.h),
        "top" => (wa.x, wa.y, wa.w, t),
        "bottom" => (wa.x, wa.y + wa.h - t, wa.w, t),
        _ => (wa.x + wa.w - t, wa.y, t, wa.h),
    };
    let _ = h.set_size(PhysicalSize::new(w.round() as u32, hh.round() as u32));
    let _ = h.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
    let _ = h.show();
    // The marker strip lets clicks through (set after showing it, because some systems allow it only then).
    let _ = h.set_ignore_cursor_events(true);
    let _ = h.emit("hint-edge", edge.to_string());
}

/// While dragging: the tab always goes where it would snap when let go.
fn drag_follow(app: &AppHandle, cx: f64, cy: f64) {
    let m = app.monitor_from_point(cx, cy).ok().flatten().or_else(|| find_monitor(app, ""));
    let Some(m) = m else { return };
    let wa = work_rect(&m);
    let cx = cx.clamp(wa.x, wa.x + wa.w);
    let cy = cy.clamp(wa.y, wa.y + wa.h);
    let d = [("left", cx - wa.x), ("right", wa.x + wa.w - cx), ("top", cy - wa.y), ("bottom", wa.y + wa.h - cy)];
    let edge = d.iter().min_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).map(|x| x.0).unwrap_or("right");
    let ratio = if edge == "left" || edge == "right" { (cy - wa.y) / wa.h } else { (cx - wa.x) / wa.w };
    let st = app.state::<AppState>();
    let name = m.name().cloned().unwrap_or_default();
    let changed = {
        let mut s = st.settings.lock();
        let ratio = ratio.clamp(0.0, 1.0);
        let changed = s.tab_edge != edge || (s.tab_ratio - ratio).abs() > 0.0005 || s.tab_monitor != name;
        s.tab_edge = edge.to_string();
        s.tab_ratio = ratio;
        s.tab_monitor = name;
        changed
    };
    if changed {
        place_tab(app);
    }
}

pub fn start_drag(app: &AppHandle) {
    let st = app.state::<AppState>();
    hide_panel(app);
    {
        let mut ui = st.ui.lock();
        if ui.dragging {
            return;
        }
        ui.dragging = true;
        ui.drag_started = Some(Instant::now());
    }
    let _ = app.emit("tab-dragging", true);
    place_tab(app);
}

pub fn end_drag(app: &AppHandle) {
    let st = app.state::<AppState>();
    {
        let mut ui = st.ui.lock();
        if !ui.dragging {
            return;
        }
        ui.dragging = false;
        ui.drag_started = None;
        ui.suppress_hover = true;
        ui.hover_since = None;
    }
    if let Some(h) = app.get_webview_window(HINT) {
        let _ = h.hide();
    }
    st.save_settings();
    place_tab(app);
    let _ = app.emit("tab-dragging", false);
    let _ = app.emit("settings-changed", ());
}

/// "Where is the tab?": the tab becomes visible, goes to its place and flashes for a few seconds; the
/// marker strip also appears along the whole target edge. Returns where it is (the interface shows it).
/// Turns the protection against screenshots and sharing on or off on every open window.
pub fn apply_capture_protection(app: &AppHandle) {
    let protect = app.state::<AppState>().settings.lock().hide_from_capture;
    for label in [TAB, PANEL, EDITOR, HINT] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.set_content_protected(protect);
        }
    }
}

pub fn locate_tab(app: &AppHandle) -> String {
    let st = app.state::<AppState>();
    {
        let mut s = st.settings.lock();
        s.tab_visible = true;
    }
    st.save_settings();
    place_tab(app);
    if let Some(t) = app.get_webview_window(TAB) {
        let _ = t.show();
        let _ = t.set_always_on_top(true);
        let _ = t.emit("tab-locate", ());
    }
    let s = st.settings.lock().clone();
    let mons = app.available_monitors().unwrap_or_default();
    let m = find_monitor(app, &s.tab_monitor);
    if let Some(m) = &m {
        place_hint(app, m, &s.tab_edge);
        let app2 = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(3000));
            if !app2.state::<AppState>().ui.lock().dragging {
                if let Some(h) = app2.get_webview_window(HINT) {
                    let _ = h.hide();
                }
            }
        });
    }
    let edge = match s.tab_edge.as_str() {
        "left" => tr!("bal", "left"),
        "top" => tr!("felső", "top"),
        "bottom" => tr!("alsó", "bottom"),
        _ => tr!("jobb", "right"),
    };
    let pos = (s.tab_ratio * 100.0).round();
    let monitor = if mons.len() > 1 {
        let idx = m.as_ref().and_then(|m| mons.iter().position(|x| x.name() == m.name())).map(|i| i + 1).unwrap_or(1);
        let primary = app.primary_monitor().ok().flatten().map(|p| Some(p.name()) == m.as_ref().map(|m| m.name())).unwrap_or(false);
        trf!("a {idx}. monitor{} ", " of monitor {idx}{}", if primary { tr!(" (fő monitor)", " (main monitor)") } else { "" })
    } else {
        String::new()
    };
    trf!("A fül {monitor}{edge} szélén van, a szél {pos}%-ánál; most felvillan.", "The tab is on the {edge} edge{monitor}, {pos}% along it. It is flashing now.")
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
    // The panel window (with its shadow margin) goes next to the tab without a gap but without overlapping,
    // so a click on the tab always lands on the tab.
    let gap = 0.0;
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

/// A click on the tab: simply opens or closes.
pub fn toggle_from_tab(app: &AppHandle) {
    let st = app.state::<AppState>();
    if st.panel_open.load(Ordering::Relaxed) {
        hide_panel(app);
        let mut ui = st.ui.lock();
        ui.suppress_hover = true;
        ui.hover_since = None;
    } else {
        show_panel(app, true);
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

/// Watches the mouse over the tab and leaving the panel, and follows the dragging.
pub fn spawn_hover_watcher(app: AppHandle) {
    std::thread::spawn(move || loop {
        let st = app.state::<AppState>();
        let dragging = st.ui.lock().dragging;
        std::thread::sleep(Duration::from_millis(if dragging { 16 } else { 60 }));
        let s = st.settings.lock().clone();
        let Ok(c) = app.cursor_position() else { continue };

        if dragging {
            let released = match crate::idle::mouse_left_down() {
                Some(down) => !down,
                // If the system does not tell it, the interface reports the release; emergency stop: 30 s.
                None => st.ui.lock().drag_started.map(|t| t.elapsed() > Duration::from_secs(30)).unwrap_or(true),
            };
            let a = app.clone();
            if released {
                let _ = app.run_on_main_thread(move || end_drag(&a));
            } else {
                let (x, y) = (c.x, c.y);
                let _ = app.run_on_main_thread(move || drag_follow(&a, x, y));
            }
            continue;
        }

        let tab_r = app.get_webview_window(TAB).filter(|t| t.is_visible().unwrap_or(false)).and_then(|t| window_rect(&t));
        let panel_open = st.panel_open.load(Ordering::Relaxed);
        let on_tab = tab_r.map(|r| r.contains(c.x, c.y, 1.0)).unwrap_or(false);
        if !on_tab {
            st.ui.lock().suppress_hover = false;
        }

        if !panel_open {
            let suppressed = st.ui.lock().suppress_hover;
            if s.open_mode == "hover" && on_tab && !suppressed {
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
        // The whole panel window counts (with the narrow shadow margin), so there is no dead strip between the tab and the panel.
        let inside_panel = panel_r.map(|r| r.contains(c.x, c.y, 0.0)).unwrap_or(false);
        let near_tab = tab_r.map(|r| r.contains(c.x, c.y, 6.0 * scale)).unwrap_or(false);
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
