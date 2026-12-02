//! The one door to Discord: every call goes to discord.com over HTTPS, waits for its rate-limit
//! bucket, retries 429s after the time Discord gives, and turns refusals into plain sentences.
//! The token is only ever put in the Authorization header of these calls.

use super::limits::{route_key, Headers, Limits};
use base64::Engine as _;
use reqwest::{Client, Method};
use serde_json::Value;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const BASE: &str = "https://discord.com/api/v9";
/// Chrome 157 on Windows 10/11, the stable Chrome of November 2026.
const CHROME: &str = "157.0.0.0";
/// Used when the build number cannot be read from the web app page.
const FALLBACK_BUILD: u64 = 480_000;
const TRIES: u32 = 6;

static LIMITS: OnceLock<Mutex<Limits>> = OnceLock::new();
static CLIENT: OnceLock<Client> = OnceLock::new();
static BUILD: OnceLock<u64> = OnceLock::new();
/// How many 429s Discord sent since Akmē started; jobs slow down when it grows.
pub static SLOWDOWNS: AtomicU32 = AtomicU32::new(0);

fn limits() -> std::sync::MutexGuard<'static, Limits> {
    LIMITS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

pub fn user_agent() -> String {
    format!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{CHROME} Safari/537.36")
}

fn client() -> Result<&'static Client, ApiError> {
    if let Some(c) = CLIENT.get() {
        return Ok(c);
    }
    // reqwest is built without a crypto provider here; the updater installs the same one.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let c = Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(30))
        .user_agent(user_agent())
        .build()
        .map_err(|_| ApiError::Net)?;
    Ok(CLIENT.get_or_init(|| c))
}

/// The web client's build number, read once from discord.com/app (no token sent).
async fn build_number() -> u64 {
    if let Some(b) = BUILD.get() {
        return *b;
    }
    let mut found = None;
    if let Ok(c) = client() {
        if let Ok(res) = c.get("https://discord.com/app").send().await {
            if let Ok(page) = res.text().await {
                found = find_build(&page);
            }
        }
    }
    *BUILD.get_or_init(|| found.unwrap_or(FALLBACK_BUILD))
}

/// Finds `build_number`, `buildNumber` or `BUILD_NUMBER` followed by a number in a page.
pub fn find_build(page: &str) -> Option<u64> {
    for key in ["build_number", "buildNumber", "BUILD_NUMBER"] {
        let mut from = 0;
        while let Some(i) = page[from..].find(key) {
            let rest = &page[from + i + key.len()..];
            let digits: String = rest.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
            let gap = rest.find(|c: char| c.is_ascii_digit()).unwrap_or(usize::MAX);
            if gap <= 4 {
                if let Ok(n) = digits.parse::<u64>() {
                    if (100_000..10_000_000).contains(&n) {
                        return Some(n);
                    }
                }
            }
            from += i + key.len();
        }
    }
    None
}

/// The X-Super-Properties header the web client sends: base64 of what browser it runs in.
pub fn super_properties(build: u64) -> String {
    let props = serde_json::json!({
        "os": "Windows",
        "browser": "Chrome",
        "device": "",
        "system_locale": "en-US",
        "has_client_mods": false,
        "browser_user_agent": user_agent(),
        "browser_version": CHROME,
        "os_version": "10",
        "referrer": "",
        "referring_domain": "",
        "referrer_current": "",
        "referring_domain_current": "",
        "release_channel": "stable",
        "client_build_number": build,
        "client_event_source": null,
    });
    base64::engine::general_purpose::STANDARD.encode(props.to_string())
}

#[derive(Debug, PartialEq)]
pub enum ApiError {
    NoToken,
    BadToken,
    Captcha,
    Password,
    Verify,
    Forbidden,
    NotFound,
    /// The message is a system message Discord will not delete.
    System,
    /// Already deleted, or never there.
    Gone,
    Busy,
    Net,
    Other(u16, String),
}

impl ApiError {
    pub fn text(&self) -> String {
        match self {
            ApiError::NoToken => "Sign in on the Account tab first.".into(),
            ApiError::BadToken => {
                "Discord did not accept this token. It may have changed when you signed out or changed your password.".into()
            }
            ApiError::Captcha => {
                "Discord wants a captcha for this change. Akmē cannot solve one, so make this change in the Discord app.".into()
            }
            ApiError::Password => "Discord wants your password for this change. Make it in the Discord app instead.".into(),
            ApiError::Verify => "Discord wants you to verify your account (email or phone) first. Open the Discord app.".into(),
            ApiError::Forbidden => "Discord says you are not allowed to do this here.".into(),
            ApiError::NotFound => "Discord could not find this. Check the id.".into(),
            ApiError::System => "This is a system message, which cannot be deleted.".into(),
            ApiError::Gone => "Already gone.".into(),
            ApiError::Busy => "Discord kept asking Akmē to slow down. Try again later.".into(),
            ApiError::Net => "Akmē could not reach Discord. Check your connection.".into(),
            ApiError::Other(code, msg) if msg.is_empty() => format!("Discord refused (error {code})."),
            ApiError::Other(code, msg) => format!("Discord refused (error {code}): {msg}"),
        }
    }
}

impl From<ApiError> for String {
    fn from(e: ApiError) -> String {
        e.text()
    }
}

/// Turns a refusal into what it means, from the status and Discord's JSON error.
pub fn classify(status: u16, body: &Value) -> ApiError {
    let code = body.get("code").and_then(Value::as_u64).unwrap_or(0);
    let text = body.to_string();
    if body.get("captcha_key").is_some() || body.get("captcha_sitekey").is_some() {
        return ApiError::Captcha;
    }
    if text.contains("\"password\"") || code == 50018 {
        return ApiError::Password;
    }
    if status == 401 {
        return ApiError::BadToken;
    }
    match code {
        40001 | 40002 => ApiError::Verify,
        10008 => ApiError::Gone,
        50021 => ApiError::System,
        10003 | 10013 => ApiError::NotFound,
        50001 | 50013 => ApiError::Forbidden,
        _ if status == 404 => ApiError::NotFound,
        _ if status == 403 => ApiError::Forbidden,
        _ => {
            let msg: String = body.get("message").and_then(Value::as_str).unwrap_or("").chars().take(200).collect();
            ApiError::Other(status, msg)
        }
    }
}

/// A token is one line of base64 and dots: anything else would end up in a header.
pub fn clean_token(raw: &str) -> Result<String, String> {
    let t = raw.trim().trim_matches('"').trim();
    if t.len() < 20 || t.len() > 200 || !t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
        return Err("This does not look like a Discord token. Paste it again, without spaces or quotes.".into());
    }
    Ok(t.to_string())
}

/// A signed-in connection to Discord.
pub struct Api {
    token: String,
    props: String,
}

impl Api {
    pub async fn new(token: String) -> Self {
        let props = super_properties(build_number().await);
        Api { token, props }
    }

    /// A connection without a token, for the one call that hands a token out (the QR sign-in).
    pub async fn anonymous() -> Self {
        Api::new(String::new()).await
    }

    /// Calls `path` (below /api/v9) and gives back Discord's JSON.
    pub async fn call(&self, method: Method, path: &str, body: Option<&Value>) -> Result<Value, ApiError> {
        let c = client()?;
        let route = route_key(method.as_str(), path);
        for _ in 0..TRIES {
            let wait = limits().wait(&route, Instant::now());
            if !wait.is_zero() {
                tokio::time::sleep(wait).await;
            }
            let mut req = c.request(method.clone(), format!("{BASE}{path}"));
            if !self.token.is_empty() {
                req = req.header("Authorization", &self.token);
            }
            req = req
                .header("X-Super-Properties", &self.props)
                .header("X-Discord-Locale", "en-US")
                .header("Accept-Language", "en-US,en;q=0.9")
                .header("Origin", "https://discord.com")
                .header("Referer", "https://discord.com/channels/@me");
            if let Some(b) = body {
                req = req.json(b);
            }
            let res = req.send().await.map_err(|_| ApiError::Net)?;
            let status = res.status().as_u16();
            let head = |k: &str| res.headers().get(k).and_then(|v| v.to_str().ok()).map(String::from);
            let h = Headers::read(head);
            let retry_header = head("retry-after").and_then(|v| v.parse::<f64>().ok());
            let global_header = head("x-ratelimit-global").is_some_and(|v| v == "true");
            limits().record(&route, &h, Instant::now());
            let text = res.text().await.unwrap_or_default();
            let json: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            if status == 429 {
                SLOWDOWNS.fetch_add(1, Ordering::Relaxed);
                let after = json.get("retry_after").and_then(Value::as_f64).or(retry_header).unwrap_or(5.0);
                let global = json.get("global").and_then(Value::as_bool).unwrap_or(false) || global_header;
                // A little more than asked, never less.
                limits().record_429(&route, after + 0.25, global, Instant::now());
                continue;
            }
            if (200..300).contains(&status) {
                return Ok(json);
            }
            return Err(classify(status, &json));
        }
        Err(ApiError::Busy)
    }

    pub async fn get(&self, path: &str) -> Result<Value, ApiError> {
        self.call(Method::GET, path, None).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn classifies_refusals() {
        assert_eq!(classify(401, &json!({"message": "401: Unauthorized", "code": 0})), ApiError::BadToken);
        assert_eq!(classify(400, &json!({"captcha_key": ["captcha-required"], "captcha_sitekey": "x"})), ApiError::Captcha);
        assert_eq!(classify(400, &json!({"code": 50035, "errors": {"password": {"_errors": []}}})), ApiError::Password);
        assert_eq!(classify(404, &json!({"code": 10008})), ApiError::Gone);
        assert_eq!(classify(403, &json!({"code": 50021})), ApiError::System);
        assert_eq!(classify(403, &json!({"code": 50001})), ApiError::Forbidden);
        assert_eq!(classify(404, &json!({"code": 10003})), ApiError::NotFound);
        assert_eq!(classify(403, &json!({"code": 40002})), ApiError::Verify);
        assert_eq!(
            classify(400, &json!({"code": 50035, "message": "Invalid Form Body"})),
            ApiError::Other(400, "Invalid Form Body".into())
        );
    }

    #[test]
    fn cleans_tokens() {
        let t = "abcDEF123456789012345.Gh_-xy.zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz";
        assert_eq!(clean_token(&format!("  \"{t}\" \n")).unwrap(), t);
        assert!(clean_token("short").is_err());
        assert!(clean_token("abcDEF1234567890123456\r\nX-Evil: 1").is_err());
        assert!(clean_token("Bot abcDEF123456789012345678").is_err());
    }

    #[test]
    fn finds_the_build_number() {
        assert_eq!(find_build(r#"window.GLOBAL_ENV={"BUILD_NUMBER":"471234"}"#), Some(471_234));
        assert_eq!(find_build("buildNumber:512345,"), Some(512_345));
        assert_eq!(find_build("build_number is not 12"), None);
        assert_eq!(find_build("nothing here"), None);
    }

    #[test]
    fn super_properties_are_base64_json() {
        let raw = base64::engine::general_purpose::STANDARD.decode(super_properties(123_456)).unwrap();
        let v: Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(v["client_build_number"], 123_456);
        assert_eq!(v["os"], "Windows");
        assert!(v["browser_user_agent"].as_str().unwrap().contains("Chrome/157"));
    }
}
