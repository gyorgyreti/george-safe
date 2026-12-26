//! Handles the tab, the panel and the editor window: placing, snapping to the edge, opening and closing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use perecix_tabs::screen::{area, cursor, find, monitor_at, put, rect, zoom};
use perecix_tabs::seat::{Seat, Spot};
use perecix_tabs::{Rect, LONG as TAB_LONG, SHORT as TAB_SHORT};
use tauri::{AppHandle, Emitter, Manager, Monitor, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use crate::state::AppState;

pub const TAB: &str = "tab";
pub const PANEL: &str = "panel";
pub const EDITOR: &str = "editor";
pub const HINT: &str = "hint";

/// The marker strip along the edge where the tab is ("Where is the tab?")
const HINT_THICK: f64 = 6.0;
/// The room left for the shadow at the edge of the panel window (logical px)
pub const PANEL_MARGIN: f64 = 10.0;

pub fn tab_title() -> &'static str {
    tr!("Perecix Safe fül", "Perecix Safe tab")
}

pub fn create_tab_and_panel(app: &AppHandle) -> tauri::Result<()> {
    let folder = perecix_tabs::folder().unwrap_or_else(|| app.state::<AppState>().data_dir.join("tabs"));
    // Beside the tabs of the other Perecix apps. They learn only the place of ours.
    app.manage(Seat::new(folder, "safe", 0));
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
        // On a Mac the first press would only wake the window: the tab could be dragged only after a click.
        .accept_first_mouse(true)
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
        .accept_first_mouse(true)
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

/// Where the tab is by the settings.
fn spot(app: &AppHandle) -> Spot {
    let st = app.state::<AppState>();
    let s = st.settings.lock();
    Spot { visible: s.tab_visible, edge: s.tab_edge.clone(), monitor: s.tab_monitor.clone(), ratio: s.tab_ratio, moved: s.tab_moved }
}

/// Places the tab by the saved edge and ratio, beside the other apps' tabs.
pub fn place_tab(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let (Some(tab), Some(seat)) = (a.get_webview_window(TAB), a.try_state::<Seat>()) else { return };
        if seat.held().is_some() {
            return;
        }
        let s = spot(&a);
        seat.place(&a, &tab, &s);
        let _ = tab.emit("tab-edge", s.edge);
        if a.state::<AppState>().panel_open.load(Ordering::Relaxed) {
            position_panel(&a);
        }
    });
}

/// The marker strip along the whole target edge.
fn place_hint(app: &AppHandle, m: &Monitor, edge: &str) {
    let Some(h) = app.get_webview_window(HINT) else { return };
    let ([x, y, w, hh], t) = (area(m), HINT_THICK * zoom(m));
    let r = match edge {
        "left" => Rect { x, y, w: t, h: hh },
        "top" => Rect { x, y, w, h: t },
        "bottom" => Rect { x, y: y + hh - t, w, h: t },
        _ => Rect { x: x + w - t, y, w: t, h: hh },
    };
    put(&h, &r, zoom(m));
    let _ = h.show();
    // The marker strip lets clicks through (set after showing it, because some systems allow it only then).
    let _ = h.set_ignore_cursor_events(true);
    let _ = h.emit("hint-edge", edge.to_string());
}

pub fn start_drag(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let (Some(tab), Some(seat)) = (a.get_webview_window(TAB), a.try_state::<Seat>()) else { return };
        hide_panel(&a);
        seat.grab(&a, &tab, &spot(&a));
        a.state::<AppState>().ui.lock().drag_started = Some(Instant::now());
        let _ = a.emit("tab-dragging", true);
    });
}

pub fn end_drag(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(new) = a.try_state::<Seat>().and_then(|s| s.release()) else { return };
        let st = a.state::<AppState>();
        {
            let mut ui = st.ui.lock();
            ui.drag_started = None;
            ui.suppress_hover = true;
            ui.hover_since = None;
        }
        {
            let mut s = st.settings.lock();
            (s.tab_edge, s.tab_monitor, s.tab_ratio, s.tab_moved) = (new.edge, new.monitor, new.ratio, new.moved);
        }
        st.save_settings();
        place_tab(&a);
        let _ = a.emit("tab-dragging", false);
        let _ = a.emit("settings-changed", ());
    });
}

/// One step of dragging the tab, or of its gliding to another place.
fn move_tab(app: &AppHandle) {
    let (Some(tab), Some(seat)) = (app.get_webview_window(TAB), app.try_state::<Seat>()) else { return };
    let st = app.state::<AppState>();
    if seat.held().is_none() {
        if seat.tick(&tab) && st.panel_open.load(Ordering::Relaxed) {
            position_panel(app);
        }
        return;
    }
    let released = match crate::idle::mouse_left_down() {
        Some(down) => !down,
        // If the system does not tell it, the interface reports the release; emergency stop: 30 s.
        None => st.ui.lock().drag_started.is_none_or(|t| t.elapsed() > Duration::from_secs(30)),
    };
    if released {
        end_drag(app);
    } else if seat.follow(app, &tab) {
        let _ = tab.emit("tab-edge", seat.held().map(|s| s.edge));
    }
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
    let m = find(app, &s.tab_monitor);
    if let Some(m) = &m {
        place_hint(app, m, &s.tab_edge);
        let app2 = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(3000));
            if let Some(h) = app2.get_webview_window(HINT) {
                let _ = h.hide();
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
        s.tab_moved = vault_core::now_ms() as u64;
        s.tab_visible = true;
    }
    st.save_settings();
    place_tab(app);
    if let Some(t) = app.get_webview_window(TAB) {
        let _ = t.show();
    }
}

/// Where the tab itself is. (While it is dragged its window is larger.)
fn tab_rect(app: &AppHandle, tab: &WebviewWindow) -> Option<Rect> {
    app.try_state::<Seat>().map_or_else(|| rect(tab), |s| s.rect(tab))
}

fn position_panel(app: &AppHandle) {
    let (Some(tab), Some(panel)) = (app.get_webview_window(TAB), app.get_webview_window(PANEL)) else { return };
    let Some(t) = tab_rect(app, &tab) else { return };
    let st = app.state::<AppState>();
    let s = st.settings.lock().clone();
    let m = monitor_at(app, t.x + t.w / 2.0, t.y + t.h / 2.0).or_else(|| find(app, &s.tab_monitor));
    let Some(m) = m else { return };
    let (scale, [x, y, w, h]) = (zoom(&m), area(&m));
    let wa = Rect { x, y, w, h };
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
    put(&panel, &Rect { x, y, w: pw, h: ph }, scale);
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
    // Only one step waits for the main thread at a time: if that is slow, they do not pile up.
    let waits = Arc::new(AtomicBool::new(false));
    std::thread::spawn(move || loop {
        let (st, Some(seat)) = (app.state::<AppState>(), app.try_state::<Seat>()) else { return };
        std::thread::sleep(seat.pause());
        let dragging = seat.held().is_some();
        // Another app's tab may have come, gone or moved, or the screens may be others.
        if seat.look(&app) {
            place_tab(&app);
        }
        if seat.pause() < Duration::from_millis(60) && !waits.swap(true, Ordering::AcqRel) {
            let (a, w) = (app.clone(), waits.clone());
            let _ = app.run_on_main_thread(move || {
                move_tab(&a);
                w.store(false, Ordering::Release);
            });
        }
        if dragging {
            continue;
        }
        let s = st.settings.lock().clone();
        let Some((x, y)) = cursor(&app) else { continue };

        let tab_r = app.get_webview_window(TAB).filter(|t| t.is_visible().unwrap_or(false)).and_then(|t| seat.rect(&t));
        let panel_open = st.panel_open.load(Ordering::Relaxed);
        let on_tab = tab_r.map(|r| r.contains(x, y, 1.0)).unwrap_or(false);
        if !on_tab {
            st.ui.lock().suppress_hover = false;
        }

        if !panel_open {
            let suppressed = st.ui.lock().suppress_hover;
            // Not while another app's tab is dragged over it.
            if s.open_mode == "hover" && on_tab && !suppressed && !seat.busy() && crate::idle::mouse_left_down() != Some(true) {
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
        let panel_r = app.get_webview_window(PANEL).and_then(|p| rect(&p));
        // The whole panel window counts (with the narrow shadow margin), so there is no dead strip between the tab and the panel.
        let inside_panel = panel_r.map(|r| r.contains(x, y, 0.0)).unwrap_or(false);
        let near_tab = tab_r.map(|r| r.contains(x, y, 6.0)).unwrap_or(false);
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
