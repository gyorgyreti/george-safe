//! Lebegő buborék Androidon: egy kis lakat más alkalmazások fölött, koppintásra előhozza a
//! Perecix Safe-et a fülre tett bejegyzésekkel. A parancsokat a Kotlin oldal (`BubblePlugin`) kezeli,
//! a felület közvetlenül hívja őket (`plugin:gs-bubble|show` stb.). Asztali gépen hatástalan.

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
