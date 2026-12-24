//! Android has a single window (the editor); the floating padlock and its panel (panel.rs) take over the
//! place of the tab and the panel. These functions give the interface of the desktop `windows` module, without any effect.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const TAB: &str = "tab";
pub const PANEL: &str = "panel";
pub const EDITOR: &str = "editor";
pub const HINT: &str = "hint";

pub fn create_tab_and_panel(_app: &AppHandle) -> tauri::Result<()> {
    Ok(())
}

pub fn open_editor(app: &AppHandle, route: Option<&str>) {
    let url = match route {
        Some(r) => format!("index.html#editor/{r}"),
        None => "index.html#editor".to_string(),
    };
    if let Some(w) = app.get_webview_window(EDITOR) {
        if let Some(r) = route {
            let _ = tauri::Emitter::emit(&w, "navigate", r.to_string());
        }
        return;
    }
    let _ = WebviewWindowBuilder::new(app, EDITOR, WebviewUrl::App(url.into())).build();
}

/// Gives the window to a screen that Android has opened by itself.
#[cfg(target_os = "android")]
pub fn attach_editor(app: &AppHandle, activity_id: i32) {
    if let Err(e) = WebviewWindowBuilder::new(app, EDITOR, WebviewUrl::App("index.html#editor".into())).activity_id(activity_id).build() {
        log::error!("the window can't be opened again: {e}");
    }
}

pub fn place_tab(_app: &AppHandle) {}
pub fn start_drag(_app: &AppHandle) {}
pub fn end_drag(_app: &AppHandle) {}
pub fn apply_capture_protection(_app: &AppHandle) {}
pub fn locate_tab(_app: &AppHandle) -> String {
    tr!("Androidon nincs fül.", "There is no tab on Android.").into()
}
pub fn reset_tab(_app: &AppHandle) {}
pub fn show_panel(_app: &AppHandle, _focus: bool) {}
pub fn hide_panel(_app: &AppHandle) {}
pub fn toggle_from_tab(_app: &AppHandle) {}
pub fn toggle_panel_focused(_app: &AppHandle) {}
pub fn spawn_hover_watcher(_app: AppHandle) {}
pub fn set_panel_height(_app: &AppHandle, _h: f64) {}
