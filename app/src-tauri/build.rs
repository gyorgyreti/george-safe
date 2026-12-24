fn main() {
    // The Google OAuth client is built in from the GOOGLE_CLIENT_JSON environment variable (a GitHub secret).
    println!("cargo:rerun-if-env-changed=GOOGLE_CLIENT_JSON");
    tauri_build::build()
}
