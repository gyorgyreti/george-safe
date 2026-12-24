//! On Android an update means downloading and installing the new APK. The app learns from the GitHub release's
//! latest.json whether there is a newer version; "Download" opens the APK in the browser.
use std::time::Duration;

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

const LATEST: &str = "https://github.com/gyorgyreti/perecix-safe/releases/latest/download/latest.json";

#[derive(Default)]
pub struct UpdateState {
    pending: Mutex<Option<UpdateInfo>>,
}

#[derive(Clone, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: String,
}

fn parse(v: &str) -> Vec<u64> {
    v.trim_start_matches('v').split(['.', '-']).take(3).map(|p| p.parse().unwrap_or(0)).collect()
}

fn newer(remote: &str, current: &str) -> bool {
    parse(remote) > parse(current)
}

pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let current = app.package_info().version.to_string();
    let body: serde_json::Value = reqwest::Client::new()
        .get(LATEST)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| trf!("A frissítés nem ellenőrizhető: {e}", "Can't check for updates: {e}"))?
        .json()
        .await
        .map_err(|e| trf!("A frissítés nem ellenőrizhető: {e}", "Can't check for updates: {e}"))?;
    let version = body.get("version").and_then(|v| v.as_str()).unwrap_or("").trim_start_matches('v').to_string();
    let out = (!version.is_empty() && newer(&version, &current)).then(|| UpdateInfo {
        version,
        current,
        notes: body.get("notes").and_then(|v| v.as_str()).unwrap_or("").to_string(),
    });
    *app.state::<UpdateState>().pending.lock() = out.clone();
    if let Some(i) = &out {
        let _ = app.emit("update-available", i.clone());
    }
    Ok(out)
}

pub fn pending(app: &AppHandle) -> Option<UpdateInfo> {
    app.state::<UpdateState>().pending.lock().clone()
}

/// Opens the new APK in the browser; after the download Android asks whether to install it.
pub async fn install(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let info = match pending(&app) {
        Some(i) => i,
        None => check(&app).await?.ok_or(tr!("Nincs elérhető frissítés.", "No update is available."))?,
    };
    let url = format!(
        "https://github.com/gyorgyreti/perecix-safe/releases/download/v{0}/perecix-safe-{0}.apk",
        info.version
    );
    app.opener().open_url(url, None::<&str>).map_err(|e| trf!("A böngésző nem nyitható meg: {e}", "Can't open the browser: {e}"))
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(15)).await;
        loop {
            if let Err(e) = check(&app).await {
                log::warn!("{e}");
            }
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_compare() {
        assert!(super::newer("0.6.0", "0.5.9"));
        assert!(super::newer("1.0.0", "0.9.9"));
        assert!(!super::newer("0.5.0", "0.5.0"));
        assert!(!super::newer("0.4.9", "0.5.0"));
    }
}
