//! Floating bubble on Android: a small padlock above other apps, a tap on it brings Perecix Safe
//! forward with the entries put on the tab. The commands are handled by the Kotlin side (`BubblePlugin`),
//! the interface calls them directly (`plugin:gs-bubble|show` etc.). It has no effect on desktops.

use tauri::plugin::{Builder, TauriPlugin};
use tauri::Runtime;

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("gs-bubble")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            _api.register_android_plugin("hu.gyorgyreti.georgesafe.bubble", "BubblePlugin")?;
            Ok(())
        })
        .build()
}
