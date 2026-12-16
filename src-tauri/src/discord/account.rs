//! The account, friends and conversations as the pages show them, and the single edits.

use super::http::{Api, ApiError};
use reqwest::Method;
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub username: String,
    pub global_name: Option<String>,
    pub avatar_url: Option<String>,
    pub bio: Option<String>,
    /// online, idle, dnd or invisible, when Discord says.
    pub status: Option<String>,
    pub custom_text: Option<String>,
    pub custom_emoji: Option<String>,
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).filter(|t| !t.is_empty()).map(String::from)
}

/// The picture of a user on Discord's image server (no token needed to load it).
pub fn avatar_url(user: &Value) -> Option<String> {
    let id = s(user, "id")?;
    let hash = s(user, "avatar")?;
    let ext = if hash.starts_with("a_") { "gif" } else { "png" };
    Some(format!("https://cdn.discordapp.com/avatars/{id}/{hash}.{ext}?size=128"))
}

pub async fn profile(api: &Api) -> Result<Profile, ApiError> {
    let me = api.get("/users/@me").await?;
    // The presence lives in the user settings; an account without them still shows.
    let settings = api.get("/users/@me/settings").await.unwrap_or(Value::Null);
    let custom = settings.get("custom_status").cloned().unwrap_or(Value::Null);
    Ok(Profile {
        id: s(&me, "id").unwrap_or_default(),
        username: s(&me, "username").unwrap_or_default(),
        global_name: s(&me, "global_name"),
        avatar_url: avatar_url(&me),
        bio: s(&me, "bio"),
        status: s(&settings, "status"),
        custom_text: s(&custom, "text"),
        custom_emoji: s(&custom, "emoji_name"),
    })
}

pub async fn my_id(api: &Api) -> Result<String, ApiError> {
    let me = api.get("/users/@me").await?;
    s(&me, "id").ok_or(ApiError::BadToken)
}

pub const PRESENCES: [&str; 4] = ["online", "idle", "dnd", "invisible"];

pub async fn set_presence(api: &Api, status: &str, text: &str, emoji: &str) -> Result<(), ApiError> {
    if !PRESENCES.contains(&status) {
        return Err(ApiError::Other(400, "Unknown status".into()));
    }
    let text: String = text.trim().chars().take(128).collect();
    let emoji = emoji.trim();
    let custom = if text.is_empty() && emoji.is_empty() {
        Value::Null
    } else {
        json!({ "text": if text.is_empty() { Value::Null } else { json!(text) }, "emoji_name": if emoji.is_empty() { Value::Null } else { json!(emoji) } })
    };
    api.call(Method::PATCH, "/users/@me/settings", Some(&json!({ "status": status, "custom_status": custom }))).await.map(|_| ())
}

pub async fn set_name(api: &Api, name: &str) -> Result<(), ApiError> {
    let name = name.trim();
    let value = if name.is_empty() { Value::Null } else { json!(name.chars().take(32).collect::<String>()) };
    api.call(Method::PATCH, "/users/@me", Some(&json!({ "global_name": value }))).await.map(|_| ())
}

pub async fn set_bio(api: &Api, bio: &str) -> Result<(), ApiError> {
    let bio: String = bio.trim().chars().take(190).collect();
    api.call(Method::PATCH, "/users/@me/profile", Some(&json!({ "bio": bio }))).await.map(|_| ())
}

/// Checks a picture sent by the page: a PNG, JPEG, GIF or WebP data URI under 8 MB.
pub fn check_avatar(data: &str) -> Result<(), String> {
    let ok = ["png", "jpeg", "gif", "webp"].iter().any(|t| data.starts_with(&format!("data:image/{t};base64,")));
    if !ok {
        return Err("Pick a PNG, JPEG, GIF or WebP picture.".into());
    }
    if data.len() > 11_000_000 {
        return Err("This picture is too big. Discord takes up to 8 MB.".into());
    }
    Ok(())
}

pub async fn set_avatar(api: &Api, data: &str) -> Result<(), ApiError> {
    api.call(Method::PATCH, "/users/@me", Some(&json!({ "avatar": data }))).await.map(|_| ())
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Relation {
    pub id: String,
    /// friend, blocked, incoming or outgoing.
    pub kind: &'static str,
    pub username: String,
    pub global_name: Option<String>,
    pub nickname: Option<String>,
    pub avatar_url: Option<String>,
}

pub fn relation_kind(t: u64) -> Option<&'static str> {
    match t {
        1 => Some("friend"),
        2 => Some("blocked"),
        3 => Some("incoming"),
        4 => Some("outgoing"),
        _ => None,
    }
}

pub fn parse_relations(v: &Value) -> Vec<Relation> {
    let mut out: Vec<Relation> = v
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .filter_map(|r| {
            let kind = relation_kind(r.get("type")?.as_u64()?)?;
            let user = r.get("user").cloned().unwrap_or(Value::Null);
            Some(Relation {
                id: s(r, "id").or_else(|| s(&user, "id"))?,
                kind,
                username: s(&user, "username").unwrap_or_default(),
                global_name: s(&user, "global_name"),
                nickname: s(r, "nickname"),
                avatar_url: avatar_url(&user),
            })
        })
        .collect();
    out.sort_by_key(|r| r.username.to_lowercase());
    out
}

pub async fn relations(api: &Api) -> Result<Vec<Relation>, ApiError> {
    Ok(parse_relations(&api.get("/users/@me/relationships").await?))
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Guild {
    pub id: String,
    pub name: String,
    pub icon_url: Option<String>,
    /// Discord does not let the owner leave: the server has to be given away or deleted first.
    pub owner: bool,
    pub members: Option<u64>,
}

pub fn parse_guilds(v: &Value) -> Vec<Guild> {
    let mut out: Vec<Guild> = v
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .filter_map(|g| {
            let id = s(g, "id")?;
            let icon_url = s(g, "icon").map(|h| format!("https://cdn.discordapp.com/icons/{id}/{h}.png?size=128"));
            Some(Guild {
                name: s(g, "name").unwrap_or_else(|| "Unnamed server".into()),
                icon_url,
                owner: g.get("owner").and_then(Value::as_bool).unwrap_or(false),
                members: g.get("approximate_member_count").and_then(Value::as_u64),
                id,
            })
        })
        .collect();
    out.sort_by_key(|g| g.name.to_lowercase());
    out
}

/// One page holds 200 servers, the most an account can join.
pub async fn guilds(api: &Api) -> Result<Vec<Guild>, ApiError> {
    Ok(parse_guilds(&api.get("/users/@me/guilds?with_counts=true").await?))
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    /// dm or group.
    pub kind: &'static str,
    pub name: String,
    pub avatar_url: Option<String>,
    pub last_message_id: Option<String>,
}

fn recipient_names(c: &Value) -> Vec<String> {
    c.get("recipients")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|u| s(u, "global_name").or_else(|| s(u, "username"))).collect())
        .unwrap_or_default()
}

pub fn parse_conversations(v: &Value) -> Vec<Conversation> {
    let mut out: Vec<Conversation> = v
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .filter_map(|c| {
            let kind = match c.get("type")?.as_u64()? {
                1 => "dm",
                3 => "group",
                _ => return None,
            };
            let names = recipient_names(c);
            let name = s(c, "name").unwrap_or_else(|| if names.is_empty() { "Unnamed conversation".into() } else { names.join(", ") });
            let first = c.get("recipients").and_then(|r| r.get(0)).cloned().unwrap_or(Value::Null);
            Some(Conversation {
                id: s(c, "id")?,
                kind,
                name,
                avatar_url: if kind == "dm" { avatar_url(&first) } else { None },
                last_message_id: s(c, "last_message_id"),
            })
        })
        .collect();
    let num = |c: &Conversation| c.last_message_id.as_deref().and_then(|i| i.parse::<u64>().ok()).unwrap_or(0);
    out.sort_by_key(|c| std::cmp::Reverse(num(c)));
    out
}

pub async fn conversations(api: &Api) -> Result<Vec<Conversation>, ApiError> {
    Ok(parse_conversations(&api.get("/users/@me/channels").await?))
}

/// A name for a channel picked by id: its name, or who is in it.
pub async fn channel_name(api: &Api, id: &str) -> Result<String, ApiError> {
    let c = api.get(&format!("/channels/{id}")).await?;
    let names = recipient_names(&c);
    Ok(s(&c, "name").map(|n| if c.get("guild_id").is_some() { format!("#{n}") } else { n }).unwrap_or_else(|| names.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_relationships() {
        let v = json!([
            {"id": "2", "type": 1, "nickname": null, "user": {"id": "2", "username": "zed", "global_name": "Zed", "avatar": "abc"}},
            {"id": "3", "type": 3, "user": {"id": "3", "username": "amy", "avatar": null}},
            {"id": "4", "type": 5, "user": {"id": "4", "username": "implicit"}},
            {"id": "5", "type": 2, "user": {"id": "5", "username": "Bob", "avatar": "a_x"}}
        ]);
        let r = parse_relations(&v);
        assert_eq!(
            r.iter().map(|x| (x.username.as_str(), x.kind)).collect::<Vec<_>>(),
            [("amy", "incoming"), ("Bob", "blocked"), ("zed", "friend")]
        );
        assert_eq!(r[2].avatar_url.as_deref(), Some("https://cdn.discordapp.com/avatars/2/abc.png?size=128"));
        assert!(r[1].avatar_url.as_deref().unwrap().contains(".gif"));
        assert!(parse_relations(&Value::Null).is_empty());
    }

    #[test]
    fn reads_conversations() {
        let v = json!([
            {"id": "10", "type": 1, "last_message_id": "100", "recipients": [{"id": "2", "username": "zed", "avatar": "h"}]},
            {"id": "11", "type": 3, "name": null, "last_message_id": "300", "recipients": [{"username": "a"}, {"username": "b", "global_name": "Bee"}]},
            {"id": "12", "type": 0, "name": "general"}
        ]);
        let c = parse_conversations(&v);
        assert_eq!(c.len(), 2);
        assert_eq!((c[0].id.as_str(), c[0].name.as_str(), c[0].kind), ("11", "a, Bee", "group"));
        assert_eq!((c[1].name.as_str(), c[1].kind), ("zed", "dm"));
        assert!(c[1].avatar_url.is_some());
    }

    #[test]
    fn reads_servers() {
        let v = json!([
            {"id": "7", "name": "zeta", "icon": "ic", "owner": true, "approximate_member_count": 12},
            {"id": "8", "name": "Alpha", "icon": null},
            {"name": "no id"}
        ]);
        let g = parse_guilds(&v);
        assert_eq!(g.iter().map(|x| (x.name.as_str(), x.owner)).collect::<Vec<_>>(), [("Alpha", false), ("zeta", true)]);
        assert_eq!(g[1].icon_url.as_deref(), Some("https://cdn.discordapp.com/icons/7/ic.png?size=128"));
        assert_eq!((g[0].members, g[1].members), (None, Some(12)));
    }

    #[test]
    fn checks_avatars() {
        assert!(check_avatar("data:image/png;base64,AAAA").is_ok());
        assert!(check_avatar("data:image/svg+xml;base64,AAAA").is_err());
        assert!(check_avatar("https://example.com/a.png").is_err());
    }
}
