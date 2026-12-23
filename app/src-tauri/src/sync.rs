//! Google-szinkron: a titkosított széffájl a Drive rejtett alkalmazásmappájában
//! (`drive.appdata`). Bejelentkezés: OAuth asztali kliens, PKCE, visszahívás a 127.0.0.1-re.
//! A Google csak titkosított adatot lát; az összefésülés a gépen, visszafejtés után történik.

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
/// A program régi neve, és az is marad: ezen a néven van elmentve a Google-bejelentkezés.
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
    /// A legutóbb látott (letöltött vagy feltöltött) távoli tartalom md5-je
    seen_md5: Option<String>,
    burst: usize,
    /// Minden helyi módosítás növeli; a legutóbb feltöltött értéket a synced_gen őrzi.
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

fn refresh_token() -> Option<String> {
    keyring_entry().ok()?.get_password().ok()
}

fn http() -> reqwest::Client {
    reqwest::Client::builder().timeout(Duration::from_secs(30)).user_agent("PerecixSafe/0.7").build().expect("HTTP-kliens")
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
// Bejelentkezés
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

pub async fn login(app: AppHandle) -> Result<String, String> {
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

    let resp = http()
        .post(TOKEN_URL)
        .form(&[
            ("code", code.as_str()),
            ("client_id", c.client_id.as_str()),
            ("client_secret", c.client_secret.as_str()),
            ("redirect_uri", redirect.as_str()),
            ("grant_type", "authorization_code"),
            ("code_verifier", verifier.as_str()),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;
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
        // Csak a saját (helyes state-tel érkező) válaszunkat fogadjuk el; minden mást figyelmen kívül hagyunk.
        if state.as_deref() != Some(expected_state) || (code.is_none() && err.is_none()) {
            let _ = sock.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
            continue;
        }
        let ok = err.is_none();
        let msg = if ok { tr!("Sikeres bejelentkezés. Bezárhatod ezt a lapot, és visszatérhetsz a Perecix Safe-be.", "You are signed in. You can close this page and return to Perecix Safe.") } else { tr!("A bejelentkezés nem sikerült. Zárd be ezt a lapot, és próbáld újra a Perecix Safe-ben.", "The sign-in failed. Close this page and try again in Perecix Safe.") };
        let body = format!("<!doctype html><meta charset=utf-8><title>Perecix Safe</title><body style=\"font-family:system-ui;padding:48px;color:#141414\"><h2>Perecix Safe</h2><p>{msg}</p></body>");
        let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
        let _ = sock.write_all(resp.as_bytes()).await;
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
// Drive-műveletek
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
    let rt = refresh_token().ok_or(tr!("A Google-bejelentkezés lejárt vagy hiányzik: jelentkezz be újra.", "The Google sign-in has expired or is missing. Sign in again."))?;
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
        // A korábban ismert fájl időközben véglegesen törlődött: újat hozunk létre.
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
                // Több gyors módosítás egy feltöltésbe.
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

/// Egy szinkronlépés. Igazat ad, ha bármi változott (helyben vagy a Drive-on).
async fn run_once(app: &AppHandle) -> Result<bool, String> {
    let st = app.state::<AppState>();
    if st.sync.status().state == "rekey" && st.is_unlocked() {
        // Az új mesterjelszóra várunk; addig nem írunk felül semmit.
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
        // Zárolt állapotban csak egy új gépre töltjük le a széfet.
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
        // Csak a feltöltött pillanatkép állapotáig számít szinkronizáltnak.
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

/// Ütközés feloldása: a Drive-on lévő széf megtartása (a helyi biztonsági mentésbe kerül).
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
            std::fs::copy(&st.vault_path, st.data_dir.join(format!("vault-helyi-{ts}.gsafe")))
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

/// Ütközés feloldása: a helyi széf felülírja a Drive-on lévőt (annak másolata helyben megmarad).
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

/// Egy másik gépen megváltozott a mesterjelszó: a Drive-on lévő széf megnyitása az új
/// jelszóval, a helyi (még fel nem töltött) változások átvétele, majd mentés és feltöltés.
pub async fn adopt_new_password(app: AppHandle, new_password: String) -> Result<(), String> {
    let st = app.state::<AppState>();
    let token = access_token(&app).await?;
    let r = find_remote(&token).await?.ok_or(tr!("A Drive-on nincs széf.", "There is no vault on Drive."))?;
    let bytes = download(&token, &r.id).await?;
    let current = {
        let g = st.vault.lock();
        let v = g.as_ref().ok_or(tr!("A széf zárolva van.", "The vault is locked."))?;
        // A helyi tartalom pillanatképe a lassú kulcsszármaztatás idejére (zár nélkül).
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
        // A köztes időben készült helyi módosítások se vesszenek el.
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
