#![cfg_attr(mobile, allow(dead_code, unused_mut))]
//! The Perecix Safe desktop app.

#[macro_use]
extern crate vault_core;

mod biometric;
mod bridge;
#[cfg_attr(mobile, path = "mobile/clipboard.rs")]
mod clipboard;
mod commands;
#[cfg_attr(mobile, path = "mobile/idle.rs")]
mod idle;
mod keystore;
mod lang;
#[cfg(target_os = "android")]
#[path = "mobile/panel.rs"]
mod panel;
#[cfg_attr(mobile, path = "mobile/resume.rs")]
mod resume;
mod settings;
mod state;
mod store;
mod sync;
#[cfg_attr(mobile, path = "mobile/updater.rs")]
mod updater;
#[cfg_attr(mobile, path = "mobile/windows.rs")]
mod windows;

use std::time::{Duration, Instant};

#[cfg(desktop)]
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
#[cfg(desktop)]
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use state::AppState;

/// The name of the data folder. The app's old name, and it stays so: the users' vault is here.
/// (The bridge uses it too: crates/george-safe-bridge.)
const DATA_DIR: &str = "George Safe";

/// Automatic start. The entry keeps its old name, so the user's earlier choice stays valid after
/// the update (on Windows the Run key, on macOS the name of the LaunchAgents file).
#[cfg(desktop)]
fn autostart() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    let b = tauri_plugin_autostart::Builder::new().app_name("George Safe").arg("--autostart");
    #[cfg(target_os = "macos")]
    let b = b.macos_launcher(tauri_plugin_autostart::MacosLauncher::LaunchAgent);
    b.build()
}

#[cfg(desktop)]
fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, "open", tr!("Szerkesztő megnyitása", "Open editor"), true, None::<&str>)?;
    let panel = MenuItem::with_id(app, "panel", tr!("Panel megnyitása", "Open panel"), true, None::<&str>)?;
    let lock = MenuItem::with_id(app, "lock", tr!("Zárolás", "Lock"), true, None::<&str>)?;
    let tab = MenuItem::with_id(app, "tab", tr!("Fül megjelenítése vagy elrejtése", "Show or hide the tab"), true, None::<&str>)?;
    let locate = MenuItem::with_id(app, "locate", tr!("Hol a fül?", "Where is the tab?"), true, None::<&str>)?;
    let reset = MenuItem::with_id(app, "reset", tr!("Fül helyének visszaállítása", "Reset tab position"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", tr!("Kilépés", "Quit"), true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    Menu::with_items(app, &[&open, &panel, &lock, &sep, &locate, &tab, &reset, &sep2, &quit])
}

/// After a change of language: the tray menu and the window titles in the new language; the windows and the extension are told.
pub fn language_changed(app: &AppHandle) {
    #[cfg(desktop)]
    {
        if let (Some(tray), Ok(menu)) = (app.tray_by_id("main"), tray_menu(app)) {
            let _ = tray.set_menu(Some(menu));
        }
        if let Some(t) = app.get_webview_window(windows::TAB) {
            let _ = t.set_title(windows::tab_title());
        }
    }
    bridge::language_changed();
    let _ = app.emit("language-changed", ());
}

#[cfg(desktop)]
fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = tray_menu(app)?;
    TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().cloned().expect("app icon"))
        .tooltip("Perecix Safe")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" => windows::open_editor(app, None),
            "panel" => windows::toggle_panel_focused(app),
            "lock" => state::lock(app),
            "tab" => {
                let st = app.state::<AppState>();
                let visible = {
                    let mut s = st.settings.lock();
                    s.tab_visible = !s.tab_visible;
                    s.tab_visible
                };
                st.save_settings();
                if let Some(t) = app.get_webview_window(windows::TAB) {
                    let _ = if visible { t.show() } else { t.hide() };
                }
                if !visible {
                    windows::hide_panel(app);
                }
                let _ = app.emit("settings-changed", ());
            }
            "reset" => windows::reset_tab(app),
            "locate" => {
                windows::locate_tab(app);
                let _ = app.emit("settings-changed", ());
            }
            "quit" => {
                state::lock(app);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                windows::open_editor(tray.app_handle(), None);
            }
        })
        .build(app)?;
    Ok(())
}

/// Automatic lock (idle time, screen lock, sleep) and clearing the clipboard.
fn spawn_guard(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last_tick = Instant::now();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let st = app.state::<AppState>();
            let gap = last_tick.elapsed();
            last_tick = Instant::now();

            // Clipboard
            let due = st.clip.lock().as_ref().map(|r| r.at.elapsed() >= r.clear_after).unwrap_or(false);
            if due {
                if let Some(rec) = st.clip.lock().take() {
                    if clipboard::clear_if_ours(&rec) {
                        let _ = app.emit("clipboard-cleared", ());
                    }
                }
            }

            if !st.is_unlocked() {
                continue;
            }
            let s = st.settings.lock().clone();
            let mut reason = None;
            // After sleep the clock "jumps": we always lock then.
            if gap > Duration::from_secs(60) {
                reason = Some("sleep");
            }
            if s.lock_on_screen_lock && idle::screen_locked() {
                reason = Some("screen");
            }
            if s.autolock_minutes > 0 {
                let limit = s.autolock_minutes as u64 * 60;
                let app_idle = st.last_activity.lock().elapsed().as_secs();
                let sys_idle = idle::system_idle_secs();
                // If the system tells the idle time, that decides; otherwise our own windows do.
                let idle_for = sys_idle.unwrap_or(app_idle);
                if idle_for >= limit {
                    reason = Some("idle");
                }
            }
            if let Some(r) = reason {
                log::info!("automatic lock: {r}");
                state::lock_as(&app, true);
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            windows::open_editor(app, None);
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(autostart());
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_clipboard_manager::init()).plugin(tauri_plugin_biometric::init()).plugin(tauri_plugin_gs_bubble::init());
    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let data_dir = app.path().data_dir().map(|d| d.join(DATA_DIR)).unwrap_or_else(|_| std::path::PathBuf::from("."));
            std::fs::create_dir_all(&data_dir).ok();
            #[cfg(mobile)]
            {
                keystore::init(data_dir.clone());
                clipboard::init(handle.clone());
                #[cfg(target_os = "android")]
                biometric::init(&handle);
            }
            app.manage(AppState::new(data_dir));
            app.manage(updater::UpdateState::default());

            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            #[cfg(desktop)]
            build_tray(&handle)?;
            windows::create_tab_and_panel(&handle)?;
            windows::spawn_hover_watcher(handle.clone());
            spawn_guard(handle.clone());
            sync::spawn(handle.clone());
            updater::spawn(handle.clone());
            #[cfg(target_os = "android")]
            panel::init(&handle);
            #[cfg(desktop)]
            {
                bridge::listen(&handle);
                bridge::apply(&handle);
            }

            let autostarted = std::env::args().any(|a| a == "--autostart");
            let exists = handle.state::<AppState>().vault_path.exists();
            // Restart after an update: we go on unlocked if the key is still valid.
            if exists && commands::resume_after_update(&handle) {
                windows::open_editor(&handle, None);
            } else if !autostarted || !exists || cfg!(mobile) {
                windows::open_editor(&handle, None);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::create_vault,
            commands::unlock,
            commands::unlock_quick,
            commands::quick_status,
            commands::quick_enable,
            commands::quick_disable,
            commands::unlock_recovery,
            commands::lock,
            commands::locked_names,
            commands::activity,
            commands::list_entries,
            commands::counts,
            commands::get_entry,
            commands::get_entry_for_edit,
            commands::reveal,
            commands::save_entry,
            commands::set_flag,
            commands::entry_action,
            commands::empty_trash,
            commands::set_tab_order,
            commands::copy,
            commands::copy_text,
            commands::totp_code,
            commands::totp_preview,
            commands::open_url,
            commands::generate,
            commands::strength,
            commands::run_audit,
            commands::check_breaches,
            commands::language,
            commands::get_settings,
            commands::set_settings,
            commands::get_shared,
            commands::set_shared,
            commands::reset_tab,
            commands::locate_tab,
            commands::change_password,
            commands::create_recovery_key,
            commands::remove_recovery_key,
            commands::export,
            commands::key_file_pick,
            commands::key_file_save,
            commands::import_pick,
            commands::import_preview,
            commands::import_commit,
            commands::import_cancel,
            commands::open_editor,
            commands::panel_pin,
            commands::panel_toggle_from_tab,
            commands::tab_drag_start,
            commands::tab_drag_end,
            commands::panel_close,
            commands::panel_resize,
            commands::panel_state,
            commands::quit,
            commands::sync_login,
            commands::sync_logout,
            commands::sync_now,
            commands::sync_status,
            commands::sync_resolve,
            commands::install_google_client,
            commands::sync_adopt_password,
            commands::update_check,
            commands::update_pending,
            commands::update_install,
            commands::browser_info,
            commands::browser_unpair,
        ])
        .build(tauri::generate_context!())
        .expect("Perecix Safe did not start")
        .run(|_app, ev| match ev {
            // Closing the windows does not quit: the app goes on running in the tray.
            tauri::RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
            // A click on the Dock icon.
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => windows::open_editor(_app, None),
            // The app was swiped away, but the floating padlock kept it running: the new screen needs a window.
            #[cfg(target_os = "android")]
            tauri::RunEvent::ActivityRequested { activity_id, .. } => windows::attach_editor(_app, activity_id),
            _ => {}
        });
}
