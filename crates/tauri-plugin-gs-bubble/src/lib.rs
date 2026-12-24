//! Floating padlock on Android: a tap on it opens a small panel above the app in use with the entries put on the tab
//! (its Rust side is app/src-tauri/src/mobile/panel.rs). The commands are handled by the Kotlin side (`BubblePlugin`),
//! the interface calls them directly (`plugin:gs-bubble|show` etc.). It has no effect on desktops.

#[cfg(target_os = "android")]
use tauri::plugin::PluginHandle;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::Runtime;

#[cfg(target_os = "android")]
struct Kotlin<R: Runtime>(PluginHandle<R>);

/// While the user signs in to Google in the browser, the app has to stay awake in the background.
#[cfg(target_os = "android")]
pub fn signing_in<R: Runtime>(app: &tauri::AppHandle<R>, on: bool, text: &str) {
    use tauri::Manager;
    let _ = app.state::<Kotlin<R>>().0.run_mobile_plugin::<serde_json::Value>("signingIn", serde_json::json!({ "on": on, "text": text }));
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("gs-bubble")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            tauri::Manager::manage(_app, Kotlin(_api.register_android_plugin("hu.gyorgyreti.georgesafe.bubble", "BubblePlugin")?));
            Ok(())
        })
        .build()
}
