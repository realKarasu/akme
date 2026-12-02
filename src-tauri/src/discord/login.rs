//! Signing in without pasting a token: a QR code scanned with the Discord app on a phone, or
//! Discord's own sign-in page in a private window. Either way the token goes straight to
//! Credential Manager and never reaches the page.

use super::account::{self, Profile};
use super::http::{clean_token, user_agent, Api, ApiError};
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use reqwest::Method;
use rsa::pkcs8::EncodePublicKey;
use rsa::{Oaep, RsaPrivateKey};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, http::HeaderValue, Message};

/// The gateway behind "Log in with QR code" on discord.com.
const GATEWAY: &str = "wss://remote-auth-gateway.discord.gg/?v=2";
const WINDOW: &str = "discord-login";
/// The sign-in window hands the token over by asking to open this address, which is never loaded.
const TOKEN_HOST: &str = "akme-token.invalid";
const EVENT: &str = "discord-login";
const FAIL: &str = "The QR sign-in did not go through. Show a new code and try again.";
const NET: &str = "Akmē could not reach Discord. Check your connection.";

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginEvent {
    /// qr or web.
    pub method: &'static str,
    /// qr: starting, ready, scanned, done, cancelled, expired, failed. web: done, closed, failed.
    pub state: &'static str,
    /// The QR code as an SVG picture.
    pub qr: Option<String>,
    /// Who scanned the code.
    pub user: Option<String>,
    pub avatar_url: Option<String>,
    pub profile: Option<Profile>,
    pub error: Option<String>,
}

fn event(method: &'static str, state: &'static str) -> LoginEvent {
    LoginEvent { method, state, ..Default::default() }
}

fn emit(app: &AppHandle, e: LoginEvent) {
    let _ = app.emit(EVENT, e);
}

// ---------------- QR code ----------------

/// Bumped by every start and stop: a QR run that sees another number stops quietly.
static QR_RUN: AtomicU64 = AtomicU64::new(0);

fn live(run: u64) -> bool {
    QR_RUN.load(Ordering::SeqCst) == run
}

pub fn qr_stop() {
    QR_RUN.fetch_add(1, Ordering::SeqCst);
}

pub fn qr_start(app: AppHandle) {
    let run = QR_RUN.fetch_add(1, Ordering::SeqCst) + 1;
    tauri::async_runtime::spawn(async move {
        emit(&app, event("qr", "starting"));
        let out = qr_flow(&app, run).await;
        if !live(run) {
            return;
        }
        match out {
            Ok(e) => emit(&app, e),
            Err(error) => emit(&app, LoginEvent { error: Some(error), ..event("qr", "failed") }),
        }
    });
}

fn decrypt(key: &RsaPrivateKey, b64: Option<&str>) -> Result<Vec<u8>, String> {
    let raw = STANDARD.decode(b64.unwrap_or_default()).map_err(|_| FAIL.to_string())?;
    key.decrypt(Oaep::new::<Sha256>(), &raw).map_err(|_| FAIL.to_string())
}

/// What the gateway wants back for a nonce: its SHA-256 in URL-safe base64.
fn proof(nonce: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(nonce))
}

/// The scanned account, sent as `id:discriminator:avatar:username`.
fn scanned_user(payload: &str) -> (String, Option<String>) {
    let mut parts = payload.splitn(4, ':');
    let id = parts.next().unwrap_or_default();
    let _discriminator = parts.next();
    let avatar = parts.next().unwrap_or_default();
    let username = parts.next().unwrap_or_default().to_string();
    let avatar = if avatar.is_empty() || avatar == "0" { Value::Null } else { json!(avatar) };
    (username, account::avatar_url(&json!({ "id": id, "avatar": avatar })))
}

fn qr_svg(text: &str) -> Result<String, String> {
    use qrcode::render::svg;
    let code = qrcode::QrCode::new(text.as_bytes()).map_err(|_| FAIL.to_string())?;
    Ok(code
        .render::<svg::Color>()
        .min_dimensions(200, 200)
        .quiet_zone(true)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build())
}

async fn exchange(key: &RsaPrivateKey, ticket: &str) -> Result<String, String> {
    let api = Api::anonymous().await;
    let v = api.call(Method::POST, "/users/@me/remote-auth/login", Some(&json!({ "ticket": ticket }))).await.map_err(|e| match e {
        ApiError::Captcha => "Discord wants a captcha for this sign-in. Use Sign in on discord.com instead.".to_string(),
        ApiError::Net | ApiError::Busy => e.text(),
        _ => FAIL.to_string(),
    })?;
    let token = decrypt(key, v.get("encrypted_token").and_then(Value::as_str))?;
    clean_token(&String::from_utf8_lossy(&token))
}

async fn send(ws: &mut (impl SinkExt<Message> + Unpin), v: Value) -> Result<(), String> {
    ws.send(Message::text(v.to_string())).await.map_err(|_| NET.to_string())
}

async fn qr_flow(app: &AppHandle, run: u64) -> Result<LoginEvent, String> {
    let key = tauri::async_runtime::spawn_blocking(|| RsaPrivateKey::new(&mut rsa::rand_core::OsRng, 2048))
        .await
        .map_err(|_| FAIL.to_string())?
        .map_err(|_| FAIL.to_string())?;
    let public = key.to_public_key().to_public_key_der().map_err(|_| FAIL.to_string())?;

    // The same crypto provider as the rest of Akmē's HTTPS.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut req = GATEWAY.into_client_request().map_err(|_| NET.to_string())?;
    req.headers_mut().insert("Origin", HeaderValue::from_static("https://discord.com"));
    if let Ok(ua) = HeaderValue::from_str(&user_agent()) {
        req.headers_mut().insert("User-Agent", ua);
    }
    let (mut ws, _) = tokio_tungstenite::connect_async(req).await.map_err(|_| NET.to_string())?;

    let mut beat = Duration::from_secs(40);
    let mut next_beat = Instant::now() + beat;
    let mut deadline = Instant::now() + Duration::from_secs(150);
    loop {
        if !live(run) {
            let _ = ws.close(None).await;
            return Ok(event("qr", "cancelled"));
        }
        let now = Instant::now();
        if now >= deadline {
            let _ = ws.close(None).await;
            return Ok(event("qr", "expired"));
        }
        if now >= next_beat {
            send(&mut ws, json!({ "op": "heartbeat" })).await?;
            next_beat = now + beat;
        }
        let msg = match tokio::time::timeout(Duration::from_millis(500), ws.next()).await {
            Err(_) => continue,
            Ok(None) | Ok(Some(Err(_))) => return Ok(event("qr", "expired")),
            Ok(Some(Ok(m))) => m,
        };
        let text = match msg {
            Message::Text(t) => t,
            Message::Close(_) => return Ok(event("qr", "expired")),
            _ => continue,
        };
        let v: Value = serde_json::from_str(text.as_str()).unwrap_or(Value::Null);
        let field = |k: &str| v.get(k).and_then(Value::as_str);
        match field("op").unwrap_or_default() {
            "hello" => {
                if let Some(ms) = v.get("heartbeat_interval").and_then(Value::as_u64) {
                    beat = Duration::from_millis(ms.clamp(5_000, 120_000));
                    next_beat = Instant::now() + beat;
                }
                if let Some(ms) = v.get("timeout_ms").and_then(Value::as_u64) {
                    deadline = Instant::now() + Duration::from_millis(ms.min(600_000));
                }
                send(&mut ws, json!({ "op": "init", "encoded_public_key": STANDARD.encode(public.as_bytes()) })).await?;
            }
            "nonce_proof" => {
                let nonce = decrypt(&key, field("encrypted_nonce"))?;
                send(&mut ws, json!({ "op": "nonce_proof", "proof": proof(&nonce) })).await?;
            }
            "pending_remote_init" => {
                let fingerprint = field("fingerprint").ok_or_else(|| FAIL.to_string())?;
                let qr = qr_svg(&format!("https://discord.com/ra/{fingerprint}"))?;
                if live(run) {
                    emit(app, LoginEvent { qr: Some(qr), ..event("qr", "ready") });
                }
            }
            "pending_ticket" => {
                let payload = decrypt(&key, field("encrypted_user_payload"))?;
                let (user, avatar_url) = scanned_user(&String::from_utf8_lossy(&payload));
                if live(run) {
                    emit(app, LoginEvent { user: Some(user), avatar_url, ..event("qr", "scanned") });
                }
            }
            "pending_login" => {
                let ticket = field("ticket").ok_or_else(|| FAIL.to_string())?.to_string();
                let _ = ws.close(None).await;
                let token = exchange(&key, &ticket).await?;
                let profile = super::keep_token(token).await?;
                return Ok(LoginEvent { profile: Some(profile), ..event("qr", "done") });
            }
            "cancel" => {
                let _ = ws.close(None).await;
                return Ok(event("qr", "cancelled"));
            }
            _ => {}
        }
    }
}

// ---------------- discord.com window ----------------

/// Set once the window has handed over a token or been closed, so only one of the two is told.
static WEB_DONE: AtomicBool = AtomicBool::new(false);

/// Runs in the sign-in window before Discord's own code. It keeps its own handle on
/// localStorage (Discord hides it later) and watches the Authorization header of Discord's
/// calls, then hands the token over by asking to open TOKEN_HOST.
const SCRIPT: &str = r#"(() => {
  if (window.top !== window || location.hostname !== "discord.com") return;
  let sent = false;
  const give = (t) => {
    if (sent || typeof t !== "string") return;
    t = t.trim().replace(/^"|"$/g, "");
    if (!/^[A-Za-z0-9._-]{20,200}$/.test(t)) return;
    sent = true;
    location.assign("https://akme-token.invalid/#" + t);
  };
  let store = null;
  try { store = window.localStorage; } catch (e) {}
  const set = XMLHttpRequest.prototype.setRequestHeader;
  XMLHttpRequest.prototype.setRequestHeader = function (k, v) {
    if (String(k).toLowerCase() === "authorization") give(v);
    return set.apply(this, arguments);
  };
  const go = window.fetch;
  window.fetch = function (input, init) {
    try {
      const h = new Headers((init && init.headers) || (input instanceof Request ? input.headers : undefined));
      give(h.get("authorization"));
    } catch (e) {}
    return go.apply(this, arguments);
  };
  setInterval(() => { try { if (store) give(store.getItem("token")); } catch (e) {} }, 500);
})();"#;

async fn web_finish(app: AppHandle, token: String) {
    let out = match clean_token(&token) {
        Ok(t) => super::keep_token(t).await,
        Err(e) => Err(e),
    };
    match out {
        Ok(profile) => emit(&app, LoginEvent { profile: Some(profile), ..event("web", "done") }),
        Err(error) => emit(&app, LoginEvent { error: Some(error), ..event("web", "failed") }),
    }
    if let Some(w) = app.get_webview_window(WINDOW) {
        let _ = w.close();
    }
}

/// Opens Discord's sign-in page in a private window (nothing is kept once it closes).
pub fn web_start(app: &AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(WINDOW) {
        let _ = w.unminimize();
        let _ = w.set_focus();
        return Ok(());
    }
    WEB_DONE.store(false, Ordering::SeqCst);
    let url = "https://discord.com/login".parse().map_err(|_| NET.to_string())?;
    let handle = app.clone();
    let w = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::External(url))
        .title("Sign in to Discord")
        .inner_size(480.0, 720.0)
        .min_inner_size(380.0, 540.0)
        .center()
        .incognito(true)
        .initialization_script(SCRIPT)
        .on_navigation(move |url| {
            if url.host_str() == Some(TOKEN_HOST) {
                let token = url.fragment().unwrap_or_default().to_string();
                if !WEB_DONE.swap(true, Ordering::SeqCst) {
                    tauri::async_runtime::spawn(web_finish(handle.clone(), token));
                }
                return false;
            }
            matches!(url.scheme(), "https" | "about" | "blob")
        })
        .build()
        .map_err(|_| "Akmē could not open the Discord sign-in window.".to_string())?;
    let app = app.clone();
    w.on_window_event(move |e| {
        if matches!(e, WindowEvent::Destroyed) && !WEB_DONE.swap(true, Ordering::SeqCst) {
            emit(&app, event("web", "closed"));
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsa::RsaPublicKey;

    #[test]
    fn decrypts_what_discord_encrypts() {
        let key = RsaPrivateKey::new(&mut rsa::rand_core::OsRng, 1024).unwrap();
        let public = RsaPublicKey::from(&key);
        let sealed = public.encrypt(&mut rsa::rand_core::OsRng, Oaep::new::<Sha256>(), b"nonce").unwrap();
        assert_eq!(decrypt(&key, Some(&STANDARD.encode(sealed))).unwrap(), b"nonce");
        assert!(decrypt(&key, Some("not base64!")).is_err());
        assert!(decrypt(&key, None).is_err());
    }

    #[test]
    fn proves_nonces() {
        // SHA-256 of "abc", URL-safe and without padding.
        assert_eq!(proof(b"abc"), "ungWv48Bz-pBQUDeXa4iI7ADYaOWF3qctBD_YfIAFa0");
    }

    #[test]
    fn reads_the_scanned_user() {
        let (name, avatar) = scanned_user("42:0:abc:amber.fox");
        assert_eq!(name, "amber.fox");
        assert_eq!(avatar.as_deref(), Some("https://cdn.discordapp.com/avatars/42/abc.png?size=128"));
        assert_eq!(scanned_user("42:0:0:zed"), ("zed".to_string(), None));
        assert_eq!(scanned_user("42:0::zed").1, None);
    }

    #[test]
    fn draws_a_qr_code() {
        let svg = qr_svg("https://discord.com/ra/abc").unwrap();
        assert!(svg.contains("<svg") && svg.contains("#000000"));
    }
}
