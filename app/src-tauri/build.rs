fn main() {
    // A Google OAuth-kliens a GOOGLE_CLIENT_JSON környezeti változóból épül be (GitHub-titok).
    println!("cargo:rerun-if-env-changed=GOOGLE_CLIENT_JSON");
    tauri_build::build()
}
