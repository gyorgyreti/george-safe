//! Google sync: the encrypted vault file in Drive's hidden app folder
//! (`drive.appdata`). Sign-in: OAuth desktop client, PKCE, callback to 127.0.0.1.
//! Google sees only encrypted data; the merge happens on the computer, after decryption.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use parking_lot::Mutex;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Notify;

use crate::state::AppState;

const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const FILES: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
const SCOPE_DRIVE: &str = "https://www.googleapis.com/auth/drive.appdata";
const REMOTE_NAME: &str = "vault.gsafe";
/// The app's old name, and it stays so: the Google sign-in is saved under this name.
const KEYRING_SERVICE: &str = "George Safe";
const KEYRING_USER: &str = "google-refresh-token";
const IDLE_INTERVAL: Duration = Duration::from_secs(10);
const BURST: &[u64] = &[1, 1, 1, 1, 2, 2, 3, 3, 5, 8];

#[derive(Clone, Debug, Default, Serialize)]
pub struct SyncStatus {
    pub client_configured: bool,
    pub signed_in: bool,
    pub email: String,
    /// off | idle | syncing | error | conflict | rekey
    pub state: String,
    pub last_sync: i64,
    pub error: String,
    pub remote_exists: bool,
}

#[derive(Default)]
struct Inner {
    access: Option<(String, Instant)>,
    file_id: Option<String>,
    /// md5 of the remote content last seen (downloaded or uploaded)
    seen_md5: Option<String>,
    burst: usize,
    /// Every local change increases it; synced_gen holds the value last uploaded.
    dirty_gen: u64,
    synced_gen: u64,
}

#[derive(Default)]
pub struct SyncHandle {
    notify: Notify,
    status: Mutex<SyncStatus>,
    inner: Mutex<Inner>,
}

impl SyncHandle {
    pub fn local_changed(&self) {
        self.inner.lock().dirty_gen += 1;
        self.notify.notify_one();
    }
    pub fn kick(&self) {
        self.notify.notify_one();
    }
    pub fn status(&self) -> SyncStatus {
        self.status.lock().clone()
    }
    fn reset_remote(&self) {
        let mut i = self.inner.lock();
        i.file_id = None;
        i.seen_md5 = None;
        i.access = None;
    }
}

#[derive(Clone, Deserialize)]
struct ClientInner {
    client_id: String,
    #[serde(default)]
    client_secret: String,
}

#[derive(Deserialize)]
struct ClientFile {
    installed: Option<ClientInner>,
    web: Option<ClientInner>,
}

fn parse_client(raw: &str) -> Option<ClientInner> {
    let f: ClientFile = serde_json::from_str(raw).ok()?;
    f.installed.or(f.web).filter(|c| !c.client_id.is_empty())
}

fn client(app: &AppHandle) -> Option<ClientInner> {
    if let Some(raw) = option_env!("GOOGLE_CLIENT_JSON") {
        if let Some(c) = parse_client(raw) {
            return Some(c);
        }
    }
    let st = app.state::<AppState>();
    std::fs::read_to_string(st.data_dir.join("google_client.json")).ok().and_then(|r| parse_client(&r))
}

pub fn install_client_file(app: &AppHandle, raw: &str) -> Result<(), String> {
    parse_client(raw).ok_or(tr!("Ez nem Google OAuth-kliensfájl (client_id hiányzik).", "This is not a Google OAuth client file (client_id is missing)."))?;
    let st = app.state::<AppState>();
    crate::store::write_atomic(&st.data_dir.join("google_client.json"), raw.as_bytes(), false).map_err(|e| e.to_string())?;
    refresh_status(app);
    Ok(())
}

fn keyring_entry() -> Result<crate::keystore::Entry, String> {
    crate::keystore::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|e| e.to_string())
}

fn refresh_token() -> Result<Option<zeroize::Zeroizing<String>>, String> {
    crate::keystore::read(&keyring_entry()?)
}

fn http() -> reqwest::Client {
    reqwest::Client::builder().timeout(Duration::from_secs(30)).user_agent("PerecixSafe/0.7").build().expect("HTTP client")
}

fn set_status(app: &AppHandle, f: impl FnOnce(&mut SyncStatus)) {
    let st = app.state::<AppState>();
    let snapshot = {
        let mut s = st.sync.status.lock();
        f(&mut s);
        s.clone()
    };
    let _ = app.emit("sync-status", snapshot);
}

pub fn refresh_status(app: &AppHandle) {
    let configured = client(app).is_some();
    let st = app.state::<AppState>();
    let (enabled, email) = {
        let s = st.settings.lock();
        (s.sync_enabled, s.google_email.clone())
    };
    set_status(app, |s| {
        s.client_configured = configured;
        s.signed_in = enabled && !email.is_empty();
        s.email = email;
        if !s.signed_in {
            s.state = "off".into();
        } else if s.state == "off" || s.state.is_empty() {
            s.state = "idle".into();
        }
    });
}

// ---------------------------------------------------------------------------
// Sign-in
// ---------------------------------------------------------------------------

fn random_urlsafe(n: usize) -> String {
    let mut b = vec![0u8; n];
    rand::rngs::OsRng.fill_bytes(&mut b);
    URL_SAFE_NO_PAD.encode(b)
}

#[derive(Deserialize)]
struct TokenResp {
    access_token: String,
    #[serde(default)]
    expires_in: u64,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    scope: String,
    #[serde(default)]
    id_token: Option<String>,
}

fn email_from_id_token(t: &str) -> Option<String> {
    let payload = t.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    v.get("email")?.as_str().map(String::from)
}

/// The code is good for one try, so only a request that never got out is sent again: right after the browser, Android
/// may still keep the app off the network for a moment.
async fn send_code(form: &[(&str, &str)]) -> Result<reqwest::Response, reqwest::Error> {
    let until = Instant::now() + Duration::from_secs(if cfg!(mobile) { 60 } else { 0 });
    loop {
        match http().post(TOKEN_URL).form(form).send().await {
            Err(e) if e.is_connect() && Instant::now() < until => tokio::time::sleep(Duration::from_secs(1)).await,
            r => return r,
        }
    }
}

/// An Android link that opens the app; if the browser does not follow it by itself, it goes on to `fallback`.
fn return_link(scheme: &str, fallback: Option<&str>) -> String {
    let fallback = fallback.map(|f| format!("S.browser_fallback_url={};", url::form_urlencoded::byte_serialize(f.as_bytes()).collect::<String>())).unwrap_or_default();
    format!("intent://signed-in#Intent;scheme={scheme};{fallback}end")
}

fn html(body: &str) -> String {
    format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

/// Shows the page with the button back to the app, if the browser did not go back to it by itself.
async fn serve_page(listener: tokio::net::TcpListener, page: String) {
    let _ = tokio::time::timeout(Duration::from_secs(120), async {
        while let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = vec![0u8; 8192];
            if let Ok(Ok(_)) = tokio::time::timeout(Duration::from_secs(5), sock.read(&mut buf)).await {
                let _ = sock.write_all(page.as_bytes()).await;
                let _ = sock.shutdown().await;
            }
        }
    })
    .await;
}

/// The scheme of the link that brings the app forward from the browser (`ReturnActivity` in the plugin's manifest); on
/// desktops the window is in sight anyway.
const RETURN_SCHEME: Option<&str> = if cfg!(target_os = "android") { Some("perecix-safe") } else { None };

/// Android would freeze the app behind the browser: a short service keeps it awake during the sign-in.
fn signing_in(_app: &AppHandle, _on: bool) {
    #[cfg(target_os = "android")]
    tauri_plugin_gs_bubble::signing_in(_app, _on, tr!("Google-bejelentkezés folyamatban", "Signing in with Google"));
}

pub async fn login(app: AppHandle) -> Result<String, String> {
    /// A sign-in left behind and started again: the last one to end lets the app sleep.
    static OPEN: AtomicUsize = AtomicUsize::new(0);
    OPEN.fetch_add(1, Ordering::SeqCst);
    signing_in(&app, true);
    let result = sign_in(app.clone()).await;
    if OPEN.fetch_sub(1, Ordering::SeqCst) == 1 {
        signing_in(&app, false);
    }
    result
}

async fn sign_in(app: AppHandle) -> Result<String, String> {
    let c = client(&app).ok_or(tr!("Nincs beállítva Google-kliens (google_client.json).", "No Google client is set up (google_client.json)."))?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://127.0.0.1:{port}");
    let verifier = random_urlsafe(48);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state = random_urlsafe(18);
    let mut url = url::Url::parse(AUTH_URL).unwrap();
    url.query_pairs_mut()
        .append_pair("client_id", &c.client_id)
        .append_pair("redirect_uri", &redirect)
        .append_pair("response_type", "code")
        .append_pair("scope", &format!("openid email {SCOPE_DRIVE}"))
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", &state)
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent");
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(url.as_str(), None::<&str>).map_err(|e| trf!("A böngésző nem nyitható meg: {e}", "Can't open the browser: {e}"))?;

    let code = tokio::time::timeout(Duration::from_secs(300), wait_for_code(listener, &state))
        .await
        .map_err(|_| tr!("Lejárt az idő: a Google-bejelentkezés 5 percen belül nem fejeződött be.", "Timed out: the Google sign-in was not finished within 5 minutes.").to_string())??;

    let form = [
        ("code", code.as_str()),
        ("client_id", c.client_id.as_str()),
        ("client_secret", c.client_secret.as_str()),
        ("redirect_uri", redirect.as_str()),
        ("grant_type", "authorization_code"),
        ("code_verifier", verifier.as_str()),
    ];
    let resp = send_code(&form).await.map_err(|e| trf!("Nincs kapcsolat a Google-lel: {e}", "Can't reach Google: {e}"))?;
    if !resp.status().is_success() {
        return Err(trf!("A Google elutasította a bejelentkezést ({}).", "Google rejected the sign-in ({}).", resp.status()));
    }
    let tok: TokenResp = resp.json().await.map_err(|e| e.to_string())?;
    if !tok.scope.split_whitespace().any(|s| s == SCOPE_DRIVE) {
        return Err(tr!("A Google Drive-hozzáférést is engedélyezni kell a bejelentkezéskor.", "You also need to allow access to Google Drive when signing in.").into());
    }
    let refresh = tok.refresh_token.clone().ok_or(tr!("A Google nem adott tartós hozzáférést; próbáld újra.", "Google did not grant lasting access. Try again."))?;
    let email = tok.id_token.as_deref().and_then(email_from_id_token).unwrap_or_default();
    keyring_entry()?.set_password(&refresh).map_err(|e| trf!("A bejelentkezés nem menthető a rendszer kulcstárába: {e}", "Can't save the sign-in to the system keychain: {e}"))?;

    let st = app.state::<AppState>();
    let prev_email = {
        let mut s = st.settings.lock();
        let prev = s.google_email.clone();
        s.google_email = email.clone();
        s.sync_enabled = true;
        prev
    };
    st.save_settings();
    if prev_email != email {
        st.sync.reset_remote();
    }
    st.sync.inner.lock().access = Some((tok.access_token, Instant::now() + Duration::from_secs(tok.expires_in.saturating_sub(60))));
    refresh_status(&app);
    st.sync.kick();
    Ok(email)
}

async fn wait_for_code(listener: tokio::net::TcpListener, expected_state: &str) -> Result<String, String> {
    let here = listener.local_addr().map_err(|e| e.to_string())?;
    loop {
        let (mut sock, _) = listener.accept().await.map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 8192];
        let n = match tokio::time::timeout(Duration::from_secs(5), sock.read(&mut buf)).await {
            Ok(Ok(n)) => n,
            _ => continue,
        };
        let req = String::from_utf8_lossy(&buf[..n]).to_string();
        let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
        let url = url::Url::parse(&format!("http://127.0.0.1{path}")).ok();
        let q = |k: &str| url.as_ref().and_then(|u| u.query_pairs().find(|(a, _)| a == k).map(|(_, v)| v.to_string()));
        let (code, state, err) = (q("code"), q("state"), q("error"));
        // We accept only our own answer (coming with the right state); everything else is ignored.
        if state.as_deref() != Some(expected_state) || (code.is_none() && err.is_none()) {
            let _ = sock.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
            continue;
        }
        let ok = err.is_none();
        let msg = if ok { tr!("Sikeres bejelentkezés. Bezárhatod ezt a lapot, és visszatérhetsz a Perecix Safe-be.", "You are signed in. You can close this page and return to Perecix Safe.") } else { tr!("A bejelentkezés nem sikerült. Zárd be ezt a lapot, és próbáld újra a Perecix Safe-ben.", "The sign-in failed. Close this page and try again in Perecix Safe.") };
        let button = RETURN_SCHEME.map(|s| format!("<p style=\"margin-top:28px\"><a href=\"{}\" style=\"display:inline-block;padding:12px 20px;border-radius:12px;background:#1fa971;color:#fff;text-decoration:none\">{}</a></p>", return_link(s, None), tr!("Vissza a Perecix Safe-be", "Back to Perecix Safe"))).unwrap_or_default();
        let body = format!("<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>Perecix Safe</title><body style=\"font-family:system-ui;padding:48px;color:#141414\"><h2>Perecix Safe</h2><p>{msg}</p>{button}</body>");
        let page = html(&body);
        if let Some(scheme) = RETURN_SCHEME {
            let link = return_link(scheme, Some(&format!("http://{here}/signed-in")));
            let _ = sock.write_all(format!("HTTP/1.1 302 Found\r\nLocation: {link}\r\nCache-Control: no-store\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await;
            let _ = sock.shutdown().await;
            tauri::async_runtime::spawn(serve_page(listener, page));
        } else {
            let _ = sock.write_all(page.as_bytes()).await;
            let _ = sock.shutdown().await;
        }
        if let Some(e) = err {
            return Err(trf!("A Google-bejelentkezés megszakadt: {e}", "The Google sign-in was interrupted: {e}"));
        }
        return code.ok_or_else(|| tr!("Hiányzó engedélykód.", "The authorization code is missing.").to_string());
    }
}

pub fn logout(app: &AppHandle) {
    if let Ok(e) = keyring_entry() {
        let _ = e.delete_credential();
    }
    let st = app.state::<AppState>();
    {
        let mut s = st.settings.lock();
        s.sync_enabled = false;
        s.google_email.clear();
    }
    st.save_settings();
    st.sync.reset_remote();
    set_status(app, |s| {
        s.state = "off".into();
        s.error.clear();
        s.remote_exists = false;
    });
    refresh_status(app);
}

// ---------------------------------------------------------------------------
// Drive operations
// ---------------------------------------------------------------------------

struct Remote {
    id: String,
    md5: String,
}

async fn access_token(app: &AppHandle) -> Result<String, String> {
    let st = app.state::<AppState>();
    if let Some((t, exp)) = st.sync.inner.lock().access.clone() {
        if Instant::now() < exp {
            return Ok(t);
        }
    }
    let c = client(app).ok_or(tr!("Nincs beállítva Google-kliens.", "No Google client is set up."))?;
    let rt = refresh_token()?.ok_or(tr!("A Google-bejelentkezés lejárt vagy hiányzik: jelentkezz be újra.", "The Google sign-in has expired or is missing. Sign in again."))?;
    let resp = http()
        .post(TOKEN_URL)
        .form(&[("client_id", c.client_id.as_str()), ("client_secret", c.client_secret.as_str()), ("refresh_token", rt.as_str()), ("grant_type", "refresh_token")])
        .send()
        .await
        .map_err(|e| trf!("Nincs kapcsolat a Google-lel: {e}", "Can't reach Google: {e}"))?;
    if resp.status().as_u16() == 400 || resp.status().as_u16() == 401 {
        return Err(tr!("A Google-bejelentkezés lejárt vagy visszavonták: jelentkezz be újra.", "The Google sign-in has expired or was revoked. Sign in again.").into());
    }
    if !resp.status().is_success() {
        return Err(trf!("A Google tokenszolgáltatás hibát adott ({}).", "The Google token service returned an error ({}).", resp.status()));
    }
    let tok: TokenResp = resp.json().await.map_err(|e| e.to_string())?;
    st.sync.inner.lock().access = Some((tok.access_token.clone(), Instant::now() + Duration::from_secs(tok.expires_in.saturating_sub(60))));
    Ok(tok.access_token)
}

async fn find_remote(token: &str) -> Result<Option<Remote>, String> {
    let resp = http()
        .get(FILES)
        .bearer_auth(token)
        .query(&[("spaces", "appDataFolder"), ("q", &format!("name='{REMOTE_NAME}' and trashed=false")), ("fields", "files(id,md5Checksum,modifiedTime)"), ("orderBy", "modifiedTime desc")])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(trf!("Drive-lista hiba ({}).", "Drive listing error ({}).", resp.status()));
    }
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    Ok(v["files"].as_array().and_then(|a| a.first()).map(|f| Remote {
        id: f["id"].as_str().unwrap_or_default().to_string(),
        md5: f["md5Checksum"].as_str().unwrap_or_default().to_string(),
    }))
}

async fn download(token: &str, id: &str) -> Result<Vec<u8>, String> {
    let resp = http().get(format!("{FILES}/{id}")).bearer_auth(token).query(&[("alt", "media")]).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(trf!("Letöltési hiba ({}).", "Download error ({}).", resp.status()));
    }
    Ok(resp.bytes().await.map_err(|e| e.to_string())?.to_vec())
}

async fn upload(token: &str, existing: Option<&str>, bytes: Vec<u8>) -> Result<Remote, String> {
    match upload_once(token, existing, bytes.clone()).await {
        // The file known earlier has been permanently deleted meanwhile: we create a new one.
        Err(e) if existing.is_some() && e.contains("(404") => upload_once(token, None, bytes).await,
        r => r,
    }
}

async fn upload_once(token: &str, existing: Option<&str>, bytes: Vec<u8>) -> Result<Remote, String> {
    let resp = match existing {
        Some(id) => http()
            .patch(format!("{UPLOAD}/{id}"))
            .bearer_auth(token)
            .query(&[("uploadType", "media"), ("fields", "id,md5Checksum")])
            .header("Content-Type", "application/octet-stream")
            .body(bytes)
            .send()
            .await
            .map_err(|e| e.to_string())?,
        None => {
            let boundary = format!("gsafe{}", random_urlsafe(12).replace(['-', '_'], "x"));
            let meta = serde_json::json!({ "name": REMOTE_NAME, "parents": ["appDataFolder"] }).to_string();
            let mut body = Vec::new();
            body.extend_from_slice(format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes());
            body.extend_from_slice(&bytes);
            body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
            http()
                .post(UPLOAD)
                .bearer_auth(token)
                .query(&[("uploadType", "multipart"), ("fields", "id,md5Checksum")])
                .header("Content-Type", format!("multipart/related; boundary={boundary}"))
                .body(body)
                .send()
                .await
                .map_err(|e| e.to_string())?
        }
    };
    if !resp.status().is_success() {
        return Err(trf!("Feltöltési hiba ({}).", "Upload error ({}).", resp.status()));
    }
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    Ok(Remote { id: v["id"].as_str().unwrap_or_default().to_string(), md5: v["md5Checksum"].as_str().unwrap_or_default().to_string() })
}

// ---------------------------------------------------------------------------
// A szinkronciklus
// ---------------------------------------------------------------------------

pub fn spawn(app: AppHandle) {
    refresh_status(&app);
    tauri::async_runtime::spawn(async move {
        loop {
            let wait = {
                let st = app.state::<AppState>();
                let i = st.sync.inner.lock();
                if i.burst < BURST.len() {
                    Duration::from_secs(BURST[i.burst])
                } else {
                    IDLE_INTERVAL
                }
            };
            let notified = {
                let st = app.state::<AppState>();
                let fut = st.sync.notify.notified();
                tokio::select! {
                    _ = fut => true,
                    _ = tokio::time::sleep(wait) => false,
                }
            };
            if notified {
                // Several quick changes into one upload.
                tokio::time::sleep(Duration::from_millis(900)).await;
            }
            let enabled = app.state::<AppState>().settings.lock().sync_enabled;
            if !enabled || client(&app).is_none() {
                continue;
            }
            let res = run_once(&app).await;
            let st = app.state::<AppState>();
            match res {
                Ok(changed) => {
                    let mut i = st.sync.inner.lock();
                    if changed {
                        i.burst = 0;
                    } else if i.burst < BURST.len() {
                        i.burst += 1;
                    }
                }
                Err(e) => {
                    st.sync.inner.lock().burst = BURST.len();
                    let conflict = e.starts_with("CONFLICT:");
                    let msg = e.trim_start_matches("CONFLICT:").to_string();
                    set_status(&app, |s| {
                        s.state = if conflict { "conflict".into() } else { "error".into() };
                        s.error = msg;
                    });
                }
            }
        }
    });
}

/// One step of syncing. Returns true if anything changed (locally or on Drive).
async fn run_once(app: &AppHandle) -> Result<bool, String> {
    let st = app.state::<AppState>();
    if st.sync.status().state == "rekey" && st.is_unlocked() {
        // Waiting for the new master password; until then we overwrite nothing.
        return Ok(false);
    }
    set_status(app, |s| s.state = "syncing".into());
    let token = access_token(app).await?;
    let remote = find_remote(&token).await?;
    let mut changed = false;
    let seen = st.sync.inner.lock().seen_md5.clone();
    let remote_changed = remote.as_ref().map(|r| Some(&r.md5) != seen.as_ref()).unwrap_or(false);
    st.sync.inner.lock().file_id = remote.as_ref().map(|r| r.id.clone());

    if !st.is_unlocked() {
        // When locked, we download the vault only onto a new computer.
        if let Some(r) = &remote {
            let bytes = download(&token, &r.id).await?;
            vault_core::read_header(&bytes).map_err(|e| e.to_string())?;
            let wrote = {
                let _w = st.file_lock.lock();
                if !st.vault_path.exists() {
                    crate::store::write_atomic(&st.vault_path, &bytes, false).map_err(|e| e.to_string())?;
                    true
                } else {
                    false
                }
            };
            if wrote {
                st.sync.inner.lock().seen_md5 = Some(r.md5.clone());
                let _ = app.emit("vault-available", ());
                changed = true;
            }
        }
        finish(app, remote.is_some());
        return Ok(changed);
    }

    let (dirty_gen, synced_gen) = {
        let i = st.sync.inner.lock();
        (i.dirty_gen, i.synced_gen)
    };
    let mut need_upload = dirty_gen != synced_gen || remote.is_none();
    if let Some(r) = &remote {
        if remote_changed {
            let bytes = download(&token, &r.id).await?;
            let outcome = {
                let mut g = st.vault.lock();
                let Some(v) = g.as_mut() else { return Ok(false) };
                match v.merge_from(&bytes) {
                    Ok(o) => o,
                    Err(vault_core::Error::DifferentVault) => {
                        return Err(tr!("CONFLICT:A Google-fiókodban egy másik Perecix Safe széf van. Válaszd ki a Beállítások › Szinkron oldalon, melyiket tartod meg.", "CONFLICT:Your Google account holds a different Perecix Safe vault. Choose which one to keep on the Settings › Sync page.").into());
                    }
                    Err(vault_core::Error::KeyRotated) => {
                        drop(g);
                        set_status(app, |s| {
                            s.state = "rekey".into();
                            s.error = tr!("A mesterjelszó egy másik gépen megváltozott. Add meg az újat a szinkron folytatásához.", "The master password was changed on another computer. Enter the new one to continue syncing.").into();
                        });
                        return Ok(false);
                    }
                    Err(e) => return Err(trf!("A Drive-on lévő széf nem nyitható meg: {e}", "Can't open the vault on Drive: {e}")),
                }
            };
            st.sync.inner.lock().seen_md5 = Some(r.md5.clone());
            if outcome.remote_outdated {
                need_upload = true;
            }
            if outcome.local_changed {
                write_local(app)?;
                changed = true;
            }
        }
    }

    if need_upload {
        let gen = st.sync.inner.lock().dirty_gen;
        let bytes = {
            let g = st.vault.lock();
            let Some(v) = g.as_ref() else { return Ok(changed) };
            v.to_bytes().map_err(|e| e.to_string())?
        };
        let id = st.sync.inner.lock().file_id.clone();
        let up = upload(&token, id.as_deref(), bytes).await?;
        let mut i = st.sync.inner.lock();
        i.file_id = Some(up.id);
        i.seen_md5 = Some(up.md5);
        // It counts as synced only up to the state of the snapshot uploaded.
        i.synced_gen = gen.max(i.synced_gen);
        changed = true;
    }
    finish(app, true);
    Ok(changed)
}

fn finish(app: &AppHandle, remote_exists: bool) {
    set_status(app, |s| {
        s.state = "idle".into();
        s.error.clear();
        s.last_sync = vault_core::now_ms();
        s.remote_exists = remote_exists;
    });
}

fn write_local(app: &AppHandle) -> Result<(), String> {
    crate::state::write_vault_file(app)?;
    crate::state::write_locked_names(app);
    let _ = app.emit("vault-changed", ());
    Ok(())
}

fn mark_synced(app: &AppHandle, id: String, md5: String) {
    let st = app.state::<AppState>();
    let mut i = st.sync.inner.lock();
    i.file_id = Some(id);
    i.seen_md5 = Some(md5);
    i.synced_gen = i.dirty_gen;
}

/// Resolving a conflict: keeps the vault on Drive (the local one goes into a backup).
pub async fn use_remote(app: AppHandle) -> Result<(), String> {
    let st = app.state::<AppState>();
    let token = access_token(&app).await?;
    let r = find_remote(&token).await?.ok_or(tr!("A Drive-on nincs széf.", "There is no vault on Drive."))?;
    let bytes = download(&token, &r.id).await?;
    vault_core::read_header(&bytes).map_err(|e| e.to_string())?;
    crate::state::lock(&app);
    {
        let _w = st.file_lock.lock();
        if st.vault_path.exists() {
            let ts = vault_core::now_ms();
            std::fs::copy(&st.vault_path, st.data_dir.join(format!("vault-local-{ts}.gsafe")))
                .map_err(|e| trf!("A helyi széf biztonsági mentése nem sikerült, ezért nem írtam felül: {e}", "The local vault could not be backed up, so it was not overwritten: {e}"))?;
        }
        crate::store::write_atomic(&st.vault_path, &bytes, false).map_err(|e| e.to_string())?;
    }
    mark_synced(&app, r.id, r.md5);
    set_status(&app, |s| s.error.clear());
    finish(&app, true);
    let _ = app.emit("vault-available", ());
    Ok(())
}

/// Resolving a conflict: the local vault overwrites the one on Drive (a copy of that one is kept locally).
pub async fn use_local(app: AppHandle) -> Result<(), String> {
    let st = app.state::<AppState>();
    let bytes = {
        let g = st.vault.lock();
        g.as_ref().ok_or(tr!("Előbb oldd fel a széfet.", "Unlock the vault first."))?.to_bytes().map_err(|e| e.to_string())?
    };
    let token = access_token(&app).await?;
    let existing = find_remote(&token).await?;
    if let Some(r) = &existing {
        let old = download(&token, &r.id).await?;
        let ts = vault_core::now_ms();
        crate::store::write_atomic(&st.data_dir.join(format!("vault-drive-{ts}.gsafe")), &old, false)
            .map_err(|e| trf!("A Drive-on lévő széf biztonsági mentése nem sikerült, ezért nem írtam felül: {e}", "The vault on Drive could not be backed up, so it was not overwritten: {e}"))?;
    }
    let up = upload(&token, existing.as_ref().map(|r| r.id.as_str()), bytes).await?;
    mark_synced(&app, up.id, up.md5);
    set_status(&app, |s| s.error.clear());
    finish(&app, true);
    Ok(())
}

/// The master password was changed on another computer: opens the vault on Drive with the new
/// password, takes over the local changes (not uploaded yet), then saves and uploads.
pub async fn adopt_new_password(app: AppHandle, new_password: String) -> Result<(), String> {
    let st = app.state::<AppState>();
    let token = access_token(&app).await?;
    let r = find_remote(&token).await?.ok_or(tr!("A Drive-on nincs széf.", "There is no vault on Drive."))?;
    let bytes = download(&token, &r.id).await?;
    let current = {
        let g = st.vault.lock();
        let v = g.as_ref().ok_or(tr!("A széf zárolva van.", "The vault is locked."))?;
        // A snapshot of the local content for the time of the slow key derivation (without a lock).
        v.to_bytes().map_err(|e| e.to_string())?
    };
    let key = st.vault.lock().as_ref().map(|v| v.export_key()).ok_or(tr!("A széf zárolva van.", "The vault is locked."))?;
    let (newv, outcome) = tauri::async_runtime::spawn_blocking(move || {
        let local = vault_core::Vault::open_with_key(&current, &key)?;
        local.adopt_rotated(&bytes, &new_password)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    {
        let mut g = st.vault.lock();
        // Local changes made in the meantime must not get lost either.
        let mut newv = newv;
        if let Some(old) = g.as_ref() {
            let (merged, _) = vault_core::merge::merge(&old.data, &newv.data);
            newv.data = merged;
        }
        crate::commands::quick_password_used(&app, &newv);
        *g = Some(newv);
    }
    write_local(&app)?;
    st.sync.inner.lock().seen_md5 = Some(r.md5.clone());
    if outcome.remote_outdated {
        st.sync.local_changed();
    }
    set_status(&app, |s| {
        s.state = "idle".into();
        s.error.clear();
    });
    st.sync.kick();
    Ok(())
}
