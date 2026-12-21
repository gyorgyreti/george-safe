const COMMANDS: &[&str] = &["status", "permit", "show", "hide", "back"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).android_path("android").build();
}
