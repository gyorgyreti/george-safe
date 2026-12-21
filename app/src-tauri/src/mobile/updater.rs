//! Androidon a frissítés az új APK telepítésével történik (egyelőre kézzel).
use serde::Serialize;
use tauri::AppHandle;

#[derive(Default)]
pub struct UpdateState;

#[derive(Clone, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: String,
}

pub async fn check(_app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    Ok(None)
}
pub fn pending(_app: &AppHandle) -> Option<UpdateInfo> {
    None
}
pub async fn install(_app: AppHandle) -> Result<(), String> {
    Err("Androidon az új verzió APK-ként telepíthető.".into())
}
pub fn spawn(_app: AppHandle) {}
