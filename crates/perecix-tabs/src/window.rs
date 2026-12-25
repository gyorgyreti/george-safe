//! The tab and the panel that opens from it, as in Perecix Safe: moving the pointer over the tab opens the panel, moving
//! away closes it, a click opens or closes it, and the tab can be dragged to any edge of any screen.
//!
//! The app gives three pages (`Part`), says where the tab is kept in its settings (`Host`), and calls the functions here
//! from its commands. The pages get the events `tab` (`Look`) and `tab-panel` (whether it is open).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Monitor, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::screen::{self, area, find, monitor_at, put, rect, zoom};
use crate::{Rect, Settled, Shared, Wish, EDGES, LONG, SHORT};

pub const TAB: &str = "tab";
pub const PANEL: &str = "tab-panel";
/// The strip along the edge the tab is being dragged to.
pub const STRIP: &str = "tab-strip";

/// Room for the shadow around the panel's card, in points.
pub const MARGIN: f64 = 10.0;
const STRIP_THICK: f64 = 6.0;
/// The panel closes this long after the pointer has left it.
const CLOSE: Duration = Duration::from_millis(100);

/// The tab in the app's settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    pub visible: bool,
    /// left | right | top | bottom
    pub edge: String,
    /// The name of the screen; empty: the main one.
    pub monitor: String,
    pub ratio: f64,
    /// When the user put it there, in milliseconds since 1970.
    pub moved: u64,
}

impl Default for Spot {
    fn default() -> Self {
        Self { visible: true, edge: "right".into(), monitor: String::new(), ratio: 0.25, moved: 0 }
    }
}

impl Spot {
    pub fn sanitized(mut self) -> Self {
        if !EDGES.contains(&self.edge.as_str()) {
            self.edge = "right".into();
        }
        self.ratio = if self.ratio.is_finite() { self.ratio.clamp(0.0, 1.0) } else { 0.25 };
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Tab,
    Panel,
    Strip,
}

pub trait Host: Send + Sync + 'static {
    fn spot(&self, app: &AppHandle) -> Spot;
    /// Saves where it has been dragged.
    fn keep(&self, app: &AppHandle, spot: Spot);
    fn page(&self, part: Part) -> WebviewUrl;
    /// What a screen reader calls the window.
    fn title(&self, app: &AppHandle, part: Part) -> String;
    fn width(&self) -> f64;
    /// Once for every window, after it is made.
    fn made(&self, _window: &WebviewWindow) {}
    /// Something is going on over the whole screen: moving the pointer to the tab does not open it.
    fn busy(&self, _app: &AppHandle) -> bool {
        false
    }
    /// The panel is about to be seen; the keyboard is still where it was.
    fn opening(&self, _app: &AppHandle) {}
}

#[derive(Clone, Debug, Serialize)]
pub struct Look {
    pub edge: String,
    pub dragging: bool,
}

#[derive(Default)]
struct Ui {
    /// Where it would be if it was let go now.
    drag: Option<Spot>,
    hover: Option<Instant>,
    outside: Option<Instant>,
    /// Closed by a click: moving the pointer does not open it until it has left the tab.
    rest: bool,
}

struct Tab {
    host: Box<dyn Host>,
    shared: Shared,
    app: &'static str,
    rank: u8,
    ui: Mutex<Ui>,
    open: AtomicBool,
    height: Mutex<f64>,
    others: Mutex<Vec<Wish>>,
    settled: Mutex<Settled>,
}

fn tab(app: &AppHandle) -> Option<tauri::State<'_, Tab>> {
    app.try_state::<Tab>()
}

/// For tests: a pointer (and whether its button is down) in the place of the real one.
#[cfg(feature = "pointer")]
pub static POINTER: Mutex<Option<(f64, f64, bool)>> = Mutex::new(None);

fn cursor(app: &AppHandle) -> Option<(f64, f64)> {
    #[cfg(feature = "pointer")]
    if let Some((x, y, _)) = *POINTER.lock() {
        return Some((x, y));
    }
    screen::cursor(app)
}

impl Tab {
    fn wish(&self, s: &Spot, m: &Monitor) -> Wish {
        screen::wish(self.app, self.rank, m, &s.edge, s.ratio, s.moved)
    }
}

/// Makes the windows and starts watching the pointer. `dir`: the folder shared with the other apps (`crate::folder`).
/// `name` and `rank`: see `Wish`.
pub fn start(app: &AppHandle, dir: PathBuf, name: &'static str, rank: u8, host: impl Host) -> tauri::Result<()> {
    let make = |label: &str, part: Part, w: f64, h: f64| -> tauri::Result<WebviewWindow> {
        let w = WebviewWindowBuilder::new(app, label, host.page(part))
            .title(host.title(app, part))
            .inner_size(w, h)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .maximizable(false)
            .minimizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .accept_first_mouse(true)
            .visible_on_all_workspaces(true)
            .visible(false)
            .build()?;
        host.made(&w);
        Ok(w)
    };
    make(TAB, Part::Tab, SHORT, LONG)?;
    make(PANEL, Part::Panel, host.width() + 2.0 * MARGIN, 300.0)?;
    make(STRIP, Part::Strip, STRIP_THICK, 100.0)?;
    let shared = Shared::open(dir, name);
    let others = Mutex::new(shared.others());
    app.manage(Tab { host: Box::new(host), shared, app: name, rank, ui: Mutex::default(), open: AtomicBool::new(false), height: Mutex::new(300.0), others, settled: Mutex::default() });
    apply(app);
    let a = app.clone();
    std::thread::spawn(move || watch(&a));
    Ok(())
}

/// The keyboard stays with the program in which the user is typing. (On Windows Tauri would take it away.)
fn show(w: &WebviewWindow) {
    #[cfg(windows)]
    if let Ok(h) = w.hwnd() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};
        unsafe { ShowWindow(h.0 as _, SW_SHOWNOACTIVATE) };
    }
    #[cfg(not(windows))]
    let _ = w.show();
}

fn hide(w: &WebviewWindow) {
    let _ = w.hide();
    // Tauri does not know about a window shown by `show`.
    #[cfg(windows)]
    if let Ok(h) = w.hwnd() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
        unsafe { ShowWindow(h.0 as _, SW_HIDE) };
    }
}

/// Something is asked of the others or told to them through the shared folder.
pub fn shared<T>(app: &AppHandle, f: impl FnOnce(&Shared) -> T) -> Option<T> {
    tab(app).map(|t| f(&t.shared))
}

/// The settings have changed: shows, hides or moves the tab, and renames the windows if the language is another.
pub fn apply(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(t) = tab(&a) else { return };
        for (label, part) in [(TAB, Part::Tab), (PANEL, Part::Panel), (STRIP, Part::Strip)] {
            if let Some(w) = a.get_webview_window(label) {
                let _ = w.set_title(&t.host.title(&a, part));
            }
        }
        place(&a);
        let Some(w) = a.get_webview_window(TAB) else { return };
        if t.host.spot(&a).visible {
            show(&w);
        } else {
            hide(&w);
            hide_panel(&a);
        }
    });
}

/// Puts the tab where it belongs. On the main thread.
fn place(app: &AppHandle) {
    let (Some(t), Some(w)) = (tab(app), app.get_webview_window(TAB)) else { return };
    if t.ui.lock().drag.is_some() {
        return;
    }
    let spot = t.host.spot(app);
    let Some(m) = find(app, &spot.monitor) else { return };
    let wish = t.wish(&spot, &m);
    let (wish, r) = t.settled.lock().settle(&wish, &t.others.lock());
    t.shared.publish(spot.visible.then_some(&wish));
    put(&w, &r, zoom(&m));
    let _ = app.emit("tab", look(app));
    if t.open.load(Ordering::Relaxed) {
        place_panel(app);
    }
}

pub fn look(app: &AppHandle) -> Look {
    tab(app).map_or(Look { edge: "right".into(), dragging: false }, |t| {
        let drag = t.ui.lock().drag.clone();
        Look { dragging: drag.is_some(), edge: drag.unwrap_or_else(|| t.host.spot(app)).edge }
    })
}

// ---- Dragging

pub fn drag_start(app: &AppHandle) {
    let Some(t) = tab(app) else { return };
    hide_panel(app);
    *t.others.lock() = t.shared.others();
    let spot = t.host.spot(app);
    t.ui.lock().drag.get_or_insert(spot);
    let _ = app.emit("tab", look(app));
}

fn drag_follow(app: &AppHandle, x: f64, y: f64) {
    let (Some(t), Some(w)) = (tab(app), app.get_webview_window(TAB)) else { return };
    let Some(mut spot) = t.ui.lock().drag.clone() else { return };
    let Some(m) = monitor_at(app, x, y).or_else(|| find(app, "")) else { return };
    let mut wish = t.wish(&spot, &m);
    let r = crate::drag(&mut wish, &t.others.lock(), (x, y), zoom(&m));
    let turned = spot.edge != wish.edge || Some(&spot.monitor) != m.name() || !app.get_webview_window(STRIP).is_some_and(|s| s.is_visible().unwrap_or(false));
    (spot.edge, spot.ratio, spot.monitor) = (wish.edge, wish.ratio, m.name().cloned().unwrap_or_default());
    {
        let mut ui = t.ui.lock();
        // It may have been let go meanwhile.
        if ui.drag.is_none() {
            return;
        }
        ui.drag = Some(spot);
    }
    put(&w, &r, zoom(&m));
    if turned {
        let _ = app.emit("tab", look(app));
        strip(app, &m, &wish.area, &look(app).edge);
    }
}

fn strip(app: &AppHandle, m: &Monitor, &[x, y, w, h]: &[f64; 4], edge: &str) {
    let Some(s) = app.get_webview_window(STRIP) else { return };
    let thick = STRIP_THICK * zoom(m);
    let r = match edge {
        "left" => Rect { x, y, w: thick, h },
        "top" => Rect { x, y, w, h: thick },
        "bottom" => Rect { x, y: y + h - thick, w, h: thick },
        _ => Rect { x: x + w - thick, y, w: thick, h },
    };
    put(&s, &r, zoom(m));
    if !s.is_visible().unwrap_or(false) {
        show(&s);
        // Some systems let clicks through a window only when it is shown.
        let _ = s.set_ignore_cursor_events(true);
        if let Some(t) = app.get_webview_window(TAB) {
            let _ = t.set_always_on_top(true);
        }
    }
}

pub fn drag_end(app: &AppHandle) {
    let Some(t) = tab(app) else { return };
    let spot = {
        let mut ui = t.ui.lock();
        let Some(spot) = ui.drag.take() else { return };
        ui.rest = true;
        ui.hover = None;
        spot
    };
    if let Some(s) = app.get_webview_window(STRIP) {
        hide(&s);
    }
    let moved = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    t.host.keep(app, Spot { moved, ..spot });
    place(app);
}

// ---- The panel

fn place_panel(app: &AppHandle) {
    let (Some(t), Some(w), Some(p)) = (tab(app), app.get_webview_window(TAB), app.get_webview_window(PANEL)) else { return };
    let Some(r) = rect(&w) else { return };
    let Some(m) = monitor_at(app, r.x + r.w / 2.0, r.y + r.h / 2.0).or_else(|| find(app, "")) else { return };
    let (k, [ax, ay, aw, ah]) = (zoom(&m), area(&m));
    let (w, h) = ((t.host.width() + 2.0 * MARGIN) * k, ((*t.height.lock() + 2.0 * MARGIN) * k).min(ah));
    // Right beside the tab, but not over it: a click on the tab has to reach the tab.
    let (x, y) = match look(app).edge.as_str() {
        "left" => (r.x + r.w, r.y + r.h / 2.0 - h * 0.3),
        "top" => (r.x + r.w / 2.0 - w / 2.0, r.y + r.h),
        "bottom" => (r.x + r.w / 2.0 - w / 2.0, r.y - h),
        _ => (r.x - w, r.y + r.h / 2.0 - h * 0.3),
    };
    // Only the shadow may hang over the screen.
    let e = MARGIN * k;
    let (x, y) = (x.min(ax + aw - w + e).max(ax - e), y.min(ay + ah - h + e).max(ay - e));
    put(&p, &Rect { x, y, w, h }, k);
}

/// The page tells how tall its card is.
pub fn panel_height(app: &AppHandle, h: f64) {
    let Some(t) = tab(app) else { return };
    let h = if h.is_finite() { h.clamp(40.0, 900.0) } else { 300.0 };
    if (std::mem::replace(&mut *t.height.lock(), h) - h).abs() > 0.5 && t.open.load(Ordering::Relaxed) {
        place_panel(app);
    }
}

fn show_panel(app: &AppHandle, focus: bool) {
    let (Some(t), Some(p)) = (tab(app), app.get_webview_window(PANEL)) else { return };
    t.host.opening(app);
    place_panel(app);
    if focus {
        let _ = p.show();
        let _ = p.set_focus();
    } else {
        show(&p);
    }
    t.open.store(true, Ordering::Relaxed);
    t.ui.lock().outside = None;
    let _ = app.emit("tab-panel", true);
}

pub fn hide_panel(app: &AppHandle) {
    let (Some(t), Some(p)) = (tab(app), app.get_webview_window(PANEL)) else { return };
    if t.open.swap(false, Ordering::Relaxed) {
        hide(&p);
        let _ = app.emit("tab-panel", false);
    }
}

/// A click on the tab.
pub fn toggle(app: &AppHandle) {
    let Some(t) = tab(app) else { return };
    if t.open.load(Ordering::Relaxed) {
        hide_panel(app);
        let mut ui = t.ui.lock();
        ui.rest = true;
        ui.hover = None;
    } else {
        show_panel(app, true);
    }
}

// ---- Watching

fn on_main(app: &AppHandle, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || f(&a));
}

fn watch(app: &AppHandle) {
    let Some(t) = tab(app) else { return };
    let (mut looked, mut screens) = (Instant::now(), Vec::new());
    loop {
        let dragging = t.ui.lock().drag.is_some();
        std::thread::sleep(Duration::from_millis(if dragging { 8 } else { 60 }));
        let Some((x, y)) = cursor(app) else { continue };
        if dragging {
            // Where the system does not tell it, the page reports the release.
            on_main(app, move |a| if pressed() == Some(false) { drag_end(a) } else { drag_follow(a, x, y) });
            continue;
        }
        if !t.host.spot(app).visible {
            continue;
        }
        // The others' tabs and the screens may have changed.
        if looked.elapsed() > Duration::from_millis(400) {
            looked = Instant::now();
            let (now, areas) = (t.shared.others(), app.available_monitors().unwrap_or_default().iter().map(area).collect::<Vec<_>>());
            let others = std::mem::replace(&mut *t.others.lock(), now.clone()) != now;
            if others || areas != screens {
                screens = areas;
                on_main(app, place);
            }
        }
        let Some(r) = app.get_webview_window(TAB).and_then(|w| rect(&w)) else { continue };
        let on_tab = r.contains(x, y, 1.0);
        let mut ui = t.ui.lock();
        if !on_tab {
            ui.rest = false;
        }
        if !t.open.load(Ordering::Relaxed) {
            // Two looks one after the other: just passing over it on the way to a scroll bar opens nothing.
            if on_tab && !ui.rest && pressed() != Some(true) && !t.host.busy(app) {
                if ui.hover.replace(Instant::now()).is_some() {
                    ui.hover = None;
                    on_main(app, |a| show_panel(a, false));
                }
            } else {
                ui.hover = None;
            }
            continue;
        }
        let inside = r.contains(x, y, 6.0) || app.get_webview_window(PANEL).and_then(|p| rect(&p)).is_some_and(|p| p.contains(x, y, 0.0));
        if inside {
            ui.outside = None;
        } else if ui.outside.get_or_insert_with(Instant::now).elapsed() >= CLOSE {
            ui.outside = None;
            on_main(app, hide_panel);
        }
    }
}

/// Whether the main mouse button is down, if the system tells.
fn pressed() -> Option<bool> {
    #[cfg(feature = "pointer")]
    if let Some((_, _, down)) = *POINTER.lock() {
        return Some(down);
    }
    #[cfg(target_os = "macos")]
    {
        #[link(name = "ApplicationServices", kind = "framework")]
        extern "C" {
            fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
        }
        // The state of the whole session, the left button.
        Some(unsafe { CGEventSourceButtonState(0, 0) })
    }
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn GetAsyncKeyState(key: i32) -> i16;
            fn GetSystemMetrics(what: i32) -> i32;
        }
        // With swapped buttons (SM_SWAPBUTTON) the main one is the right.
        Some(unsafe { GetAsyncKeyState(if GetSystemMetrics(23) != 0 { 2 } else { 1 }) } < 0)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_in_the_settings_is_made_right() {
        let s = Spot { edge: "middle".into(), ratio: f64::NAN, ..Spot::default() }.sanitized();
        assert_eq!((s.edge.as_str(), s.ratio, s.visible), ("right", 0.25, true));
        assert_eq!(serde_json::from_str::<Spot>(r#"{"visible":false}"#).unwrap(), Spot { visible: false, ..Spot::default() });
    }
}
