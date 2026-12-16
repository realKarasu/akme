//! Discord: the user's own account, friends and messages, through their own token, pasted or
//! obtained by signing in (QR code or discord.com, see login.rs).
//!
//! The token is kept in Windows Credential Manager, read here when a call needs it, sent only
//! to discord.com and never handed back to the page. Everything else is plain HTTPS and builds
//! on every system; the pages only appear on Windows.

mod account;
mod filter;
mod http;
mod jobs;
mod limits;
mod login;

#[cfg(not(windows))]
use crate::unix::credential;
#[cfg(windows)]
use crate::win::credential;

use account::{Conversation, Guild, Profile, Relation};
use http::{clean_token, Api, ApiError};
use jobs::{JobStatus, Pace, RelationTask};
use tauri::AppHandle;

const TARGET: &str = "Akme/Discord";

async fn api() -> Result<Api, String> {
    let token = credential::read(TARGET).ok_or_else(|| ApiError::NoToken.text())?;
    Ok(Api::new(token).await)
}

/// A refused token is dropped, so the page goes back to signing in.
fn check(e: ApiError) -> String {
    if e == ApiError::BadToken {
        jobs::stop_all();
        credential::delete(TARGET);
    }
    e.text()
}

fn digits(id: &str) -> Result<String, String> {
    let id = id.trim();
    if id.is_empty() || id.len() > 25 || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err(
            "A channel id is a number. In Discord, turn on Developer Mode, then right-click the channel and Copy Channel ID.".into()
        );
    }
    Ok(id.to_string())
}

/// Checks a token with Discord, then keeps it. Nothing is saved when Discord refuses it.
async fn keep_token(token: String) -> Result<Profile, String> {
    let api = Api::new(token.clone()).await;
    let profile = account::profile(&api).await.map_err(|e| e.text())?;
    jobs::stop_all();
    credential::write(TARGET, &token)?;
    Ok(profile)
}

#[tauri::command]
pub async fn discord_sign_in(token: String) -> Result<Profile, String> {
    keep_token(clean_token(&token)?).await
}

/// Shows a QR code to scan with the Discord app; progress comes as discord-login events.
#[tauri::command]
pub async fn discord_qr_start(app: AppHandle) {
    login::qr_start(app);
}

#[tauri::command]
pub async fn discord_qr_stop() {
    login::qr_stop();
}

/// Opens Discord's own sign-in page in a private window; the result comes as a discord-login event.
#[tauri::command]
pub async fn discord_web_sign_in(app: AppHandle) -> Result<(), String> {
    login::web_start(&app)
}

#[tauri::command]
pub async fn discord_sign_out() {
    jobs::stop_all();
    credential::delete(TARGET);
}

/// The signed-in account, or nothing when no token is kept.
#[tauri::command]
pub async fn discord_profile() -> Result<Option<Profile>, String> {
    if credential::read(TARGET).is_none() {
        return Ok(None);
    }
    let api = api().await?;
    account::profile(&api).await.map(Some).map_err(check)
}

#[tauri::command]
pub async fn discord_set_presence(status: String, text: String, emoji: String) -> Result<Profile, String> {
    let api = api().await?;
    account::set_presence(&api, &status, &text, &emoji).await.map_err(check)?;
    account::profile(&api).await.map_err(check)
}

#[tauri::command]
pub async fn discord_set_name(name: String) -> Result<Profile, String> {
    let api = api().await?;
    account::set_name(&api, &name).await.map_err(check)?;
    account::profile(&api).await.map_err(check)
}

#[tauri::command]
pub async fn discord_set_bio(bio: String) -> Result<Profile, String> {
    let api = api().await?;
    account::set_bio(&api, &bio).await.map_err(check)?;
    account::profile(&api).await.map_err(check)
}

#[tauri::command]
pub async fn discord_set_avatar(data: String) -> Result<Profile, String> {
    account::check_avatar(&data)?;
    let api = api().await?;
    account::set_avatar(&api, &data).await.map_err(check)?;
    account::profile(&api).await.map_err(check)
}

#[tauri::command]
pub async fn discord_relations() -> Result<Vec<Relation>, String> {
    let api = api().await?;
    account::relations(&api).await.map_err(check)
}

#[tauri::command]
pub async fn discord_guilds() -> Result<Vec<Guild>, String> {
    let api = api().await?;
    account::guilds(&api).await.map_err(check)
}

#[tauri::command]
pub async fn discord_relations_start(app: AppHandle, tasks: Vec<RelationTask>, pace: Pace) -> Result<(), String> {
    let api = api().await?;
    jobs::start_relations(app, api, tasks, pace)
}

#[tauri::command]
pub async fn discord_conversations() -> Result<Vec<Conversation>, String> {
    let api = api().await?;
    account::conversations(&api).await.map_err(check)
}

/// Starts counting the user's own messages in a channel. Dates are milliseconds since 1970.
#[tauri::command]
pub async fn discord_scan_start(app: AppHandle, channel: String, after: Option<u64>, before: Option<u64>) -> Result<(), String> {
    let channel = digits(&channel)?;
    if let (Some(a), Some(b)) = (after, before) {
        if a >= b {
            return Err("The start date must come before the end date.".into());
        }
    }
    let api = api().await?;
    let me = account::my_id(&api).await.map_err(check)?;
    let label = account::channel_name(&api, &channel).await.map_err(check)?;
    jobs::start_scan(app, api, me, channel, label, after, before)
}

#[tauri::command]
pub async fn discord_delete_start(app: AppHandle, channel: String, pace: Pace) -> Result<(), String> {
    let channel = digits(&channel)?;
    let api = api().await?;
    jobs::start_delete(app, api, channel, pace)
}

/// pause, resume or stop the friends or messages job.
#[tauri::command]
pub async fn discord_job_control(app: AppHandle, slot: String, action: String) {
    jobs::control(&app, &slot, &action);
}

#[tauri::command]
pub async fn discord_jobs() -> Vec<JobStatus> {
    jobs::statuses()
}
