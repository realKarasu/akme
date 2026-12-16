//! Long jobs: friend list changes, and finding then deleting one's own messages in a channel.
//! They run on Tauri's async runtime, keep going when the page closes, and send their progress
//! to the pages as "discord-job" events. One friends job and one messages job at a time.

use super::filter::{Cursor, Filter, Msg};
use super::http::{Api, ApiError, SLOWDOWNS};
use super::limits::Jitter;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobStatus {
    /// friends or messages.
    pub slot: String,
    /// relations, scan or delete.
    pub kind: String,
    /// running, paused, done, stopped or failed.
    pub state: String,
    pub channel: Option<String>,
    pub label: String,
    /// Items to do, when known.
    pub total: u32,
    pub done: u32,
    pub failed: u32,
    /// Own messages found so far (scan) or system messages skipped.
    pub found: u32,
    pub skipped: u32,
    /// Messages looked at while scanning.
    pub seen: u32,
    pub eta_secs: Option<u64>,
    pub error: Option<String>,
    /// Waiting because Discord asked to slow down.
    pub slowed: bool,
}

#[derive(Default)]
struct Job {
    status: JobStatus,
    pause: bool,
    stop: bool,
    /// Message ids found by the last scan, for the delete that follows.
    found: Vec<String>,
    /// Friend and server changes still to make; more can be added while the job runs.
    queue: VecDeque<RelationTask>,
    /// The queue ran out: changes sent now start a new job.
    closed: bool,
}

static JOBS: OnceLock<Mutex<HashMap<String, Job>>> = OnceLock::new();

fn jobs() -> MutexGuard<'static, HashMap<String, Job>> {
    JOBS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

pub fn statuses() -> Vec<JobStatus> {
    jobs().values().map(|j| j.status.clone()).collect()
}

fn running(slot: &str) -> bool {
    jobs().get(slot).is_some_and(|j| matches!(j.status.state.as_str(), "running" | "paused"))
}

fn emit(app: &AppHandle, slot: &str) {
    let status = jobs().get(slot).map(|j| j.status.clone());
    if let Some(s) = status {
        let _ = app.emit("discord-job", s);
    }
}

fn edit(app: &AppHandle, slot: &str, f: impl FnOnce(&mut JobStatus)) {
    if let Some(j) = jobs().get_mut(slot) {
        f(&mut j.status);
    }
    emit(app, slot);
}

/// Pause, resume or stop a job.
pub fn control(app: &AppHandle, slot: &str, action: &str) {
    if let Some(j) = jobs().get_mut(slot) {
        match action {
            "pause" => j.pause = true,
            "resume" => j.pause = false,
            _ => j.stop = true,
        }
    }
    emit(app, slot);
}

/// Stops every job (sign out).
pub fn stop_all() {
    for j in jobs().values_mut() {
        j.stop = true;
    }
}

/// Waits while paused. False means stop.
async fn gate(app: &AppHandle, slot: &str) -> bool {
    loop {
        let (pause, stop, state) =
            jobs().get(slot).map(|j| (j.pause, j.stop, j.status.state.clone())).unwrap_or((false, true, String::new()));
        if stop {
            return false;
        }
        if !pause {
            if state == "paused" {
                edit(app, slot, |s| s.state = "running".into());
            }
            return true;
        }
        if state != "paused" {
            edit(app, slot, |s| s.state = "paused".into());
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

/// Sleeps in small steps so stop and pause answer quickly.
async fn rest(app: &AppHandle, slot: &str, d: Duration) -> bool {
    let end = Instant::now() + d;
    while Instant::now() < end {
        if !gate(app, slot).await {
            return false;
        }
        tokio::time::sleep((end - Instant::now()).min(Duration::from_millis(250))).await;
    }
    true
}

/// The pause between two changes. Slow on purpose: speed is what gets accounts flagged.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Pace {
    Careful,
    Normal,
}

/// Base and random extra between deletions or friend changes.
pub fn pace_of(pace: Pace, friends: bool) -> (Duration, Duration) {
    let ms = Duration::from_millis;
    match (pace, friends) {
        (Pace::Careful, true) => (ms(3000), ms(1500)),
        (Pace::Normal, true) => (ms(1500), ms(1000)),
        (Pace::Careful, false) => (ms(1500), ms(750)),
        (Pace::Normal, false) => (ms(1000), ms(500)),
    }
}

/// Remaining time from how long each item took so far.
pub fn eta(left: u32, done: u32, elapsed: Duration, fallback: Duration) -> u64 {
    let each = if done > 0 { elapsed / done } else { fallback };
    (each * left).as_secs()
}

/// Paces a job, slowing down for good after every 429 Discord sends during it.
struct Pacer {
    base: Duration,
    spread: Duration,
    jitter: Jitter,
    seen_slowdowns: u32,
}

impl Pacer {
    fn new((base, spread): (Duration, Duration)) -> Self {
        Pacer { base, spread, jitter: Jitter::seeded(), seen_slowdowns: SLOWDOWNS.load(Ordering::Relaxed) }
    }

    /// The next pause, and whether Discord asked to slow down since the last one.
    fn next(&mut self) -> (Duration, bool) {
        let now = SLOWDOWNS.load(Ordering::Relaxed);
        let slowed = now != self.seen_slowdowns;
        if slowed {
            self.seen_slowdowns = now;
            self.base = (self.base * 3 / 2).min(Duration::from_secs(6));
        }
        (self.jitter.pause(self.base, self.spread), slowed)
    }
}

fn begin(slot: &str, status: JobStatus) -> Result<(), String> {
    let mut all = jobs();
    if all.get(slot).is_some_and(|j| matches!(j.status.state.as_str(), "running" | "paused")) {
        return Err("A job is already running here. Stop it first.".into());
    }
    let found = all.remove(slot).map(|j| j.found).unwrap_or_default();
    all.insert(slot.into(), Job { status, found, ..Default::default() });
    Ok(())
}

fn finish(app: &AppHandle, slot: &str, outcome: Result<bool, ApiError>) {
    edit(app, slot, |s| {
        s.eta_secs = None;
        s.slowed = false;
        match outcome {
            Ok(true) => s.state = "done".into(),
            Ok(false) => s.state = "stopped".into(),
            Err(e) => {
                s.state = "failed".into();
                s.error = Some(e.text());
            }
        }
    });
}

#[derive(Clone, Debug, Deserialize)]
pub struct RelationTask {
    pub id: String,
    /// remove (unfriend, cancel, decline or unblock), accept, or leave (a server, id is the server's).
    pub action: String,
}

fn changes(n: u32) -> String {
    if n == 1 { "1 change".into() } else { format!("{n} changes") }
}

/// Starts the friends job, or adds the tasks to the end of the one running, so friends and
/// servers can go in one go.
pub fn start_relations(app: AppHandle, api: Api, tasks: Vec<RelationTask>, pace: Pace) -> Result<(), String> {
    if tasks.is_empty()
        || tasks.iter().any(|t| t.id.is_empty() || !t.id.chars().all(|c| c.is_ascii_digit()) || !["remove", "accept", "leave"].contains(&t.action.as_str()))
    {
        return Err("Nothing valid to change.".into());
    }
    let n = tasks.len() as u32;
    {
        let mut all = jobs();
        if let Some(j) = all.get_mut("friends").filter(|j| matches!(j.status.state.as_str(), "running" | "paused") && !j.closed) {
            j.queue.extend(tasks);
            j.status.total += n;
            j.status.label = changes(j.status.total);
            drop(all);
            emit(&app, "friends");
            return Ok(());
        }
    }
    let status = JobStatus {
        slot: "friends".into(),
        kind: "relations".into(),
        state: "running".into(),
        label: changes(n),
        total: n,
        ..Default::default()
    };
    begin("friends", status)?;
    if let Some(j) = jobs().get_mut("friends") {
        j.queue = tasks.into();
    }
    emit(&app, "friends");
    tauri::async_runtime::spawn(async move {
        let outcome = run_relations(&app, &api, pace).await;
        finish(&app, "friends", outcome);
    });
    Ok(())
}

/// The next queued change, and how many are left after it. Closes the queue when it is empty.
fn next_task() -> Option<(RelationTask, u32)> {
    let mut all = jobs();
    let j = all.get_mut("friends")?;
    let t = j.queue.pop_front();
    j.closed = t.is_none();
    t.map(|t| (t, j.queue.len() as u32))
}

async fn run_relations(app: &AppHandle, api: &Api, pace: Pace) -> Result<bool, ApiError> {
    let mut pacer = Pacer::new(pace_of(pace, true));
    let started = Instant::now();
    let mut i = 0;
    while let Some((t, left)) = next_task() {
        i += 1;
        if i > 1 {
            let (wait, slowed) = pacer.next();
            edit(app, "friends", |s| s.slowed = slowed);
            if !rest(app, "friends", wait).await {
                return Ok(false);
            }
        } else if !gate(app, "friends").await {
            return Ok(false);
        }
        let path = format!("/users/@me/relationships/{}", t.id);
        let result = match t.action.as_str() {
            "accept" => api.call(Method::PUT, &path, Some(&json!({}))).await,
            "leave" => api.call(Method::DELETE, &format!("/users/@me/guilds/{}", t.id), Some(&json!({ "lurking": false }))).await,
            _ => api.call(Method::DELETE, &path, None).await,
        };
        match result {
            Ok(_) | Err(ApiError::Gone) | Err(ApiError::NotFound) => edit(app, "friends", |s| s.done += 1),
            Err(e @ (ApiError::BadToken | ApiError::Captcha | ApiError::Verify | ApiError::Busy | ApiError::Net)) => return Err(e),
            Err(_) => edit(app, "friends", |s| s.failed += 1),
        }
        let fallback = pace_of(pace, true).0;
        edit(app, "friends", |s| s.eta_secs = Some(eta(left, s.done + s.failed, started.elapsed(), fallback)));
    }
    Ok(true)
}

/// Finds every message of ours in `channel` (between the dates), without deleting anything.
pub fn start_scan(
    app: AppHandle,
    api: Api,
    me: String,
    channel: String,
    label: String,
    after_ms: Option<u64>,
    before_ms: Option<u64>,
) -> Result<(), String> {
    let status = JobStatus {
        slot: "messages".into(),
        kind: "scan".into(),
        state: "running".into(),
        channel: Some(channel.clone()),
        label,
        ..Default::default()
    };
    begin("messages", status)?;
    if let Some(j) = jobs().get_mut("messages") {
        j.found.clear();
    }
    emit(&app, "messages");
    let filter = Filter { me, after_ms, before_ms };
    tauri::async_runtime::spawn(async move {
        let outcome = run_scan(&app, &api, &channel, &filter).await;
        finish(&app, "messages", outcome);
    });
    Ok(())
}

async fn run_scan(app: &AppHandle, api: &Api, channel: &str, filter: &Filter) -> Result<bool, ApiError> {
    let mut cursor = Cursor::start(filter);
    let mut pacer = Pacer::new((Duration::from_millis(700), Duration::from_millis(500)));
    let mut first = true;
    while !cursor.done {
        if !first {
            let (wait, slowed) = pacer.next();
            edit(app, "messages", |s| s.slowed = slowed);
            if !rest(app, "messages", wait).await {
                return Ok(false);
            }
        } else if !gate(app, "messages").await {
            return Ok(false);
        }
        first = false;
        let v = api.get(&format!("/channels/{channel}/messages{}", cursor.query())).await?;
        let page: Vec<Msg> = serde_json::from_value(v).map_err(|_| ApiError::Other(200, "Unexpected answer".into()))?;
        let sorted = filter.sort_page(&page);
        cursor.advance(&page, sorted.stop);
        let new = sorted.delete.len() as u32;
        if let Some(j) = jobs().get_mut("messages") {
            j.found.extend(sorted.delete);
            j.status.found += new;
            j.status.skipped += sorted.system;
            j.status.seen += page.len() as u32;
        }
        emit(app, "messages");
    }
    Ok(true)
}

/// Deletes what the last scan of this channel found.
pub fn start_delete(app: AppHandle, api: Api, channel: String, pace: Pace) -> Result<(), String> {
    if running("messages") {
        return Err("A job is already running here. Stop it first.".into());
    }
    let (ids, label) = {
        let all = jobs();
        let j = all.get("messages").ok_or("Count the messages first.")?;
        if j.status.kind != "scan" || j.status.state != "done" || j.status.channel.as_deref() != Some(&channel) {
            return Err("Count the messages of this conversation first.".to_string());
        }
        (j.found.clone(), j.status.label.clone())
    };
    if ids.is_empty() {
        return Err("There is nothing of yours to delete here.".into());
    }
    let status = JobStatus {
        slot: "messages".into(),
        kind: "delete".into(),
        state: "running".into(),
        channel: Some(channel.clone()),
        label,
        total: ids.len() as u32,
        ..Default::default()
    };
    begin("messages", status)?;
    emit(&app, "messages");
    tauri::async_runtime::spawn(async move {
        let outcome = run_delete(&app, &api, &channel, &ids, pace).await;
        finish(&app, "messages", outcome);
    });
    Ok(())
}

async fn run_delete(app: &AppHandle, api: &Api, channel: &str, ids: &[String], pace: Pace) -> Result<bool, ApiError> {
    let mut pacer = Pacer::new(pace_of(pace, false));
    let started = Instant::now();
    for (i, id) in ids.iter().enumerate() {
        if i > 0 {
            let (wait, slowed) = pacer.next();
            edit(app, "messages", |s| s.slowed = slowed);
            if !rest(app, "messages", wait).await {
                return Ok(false);
            }
        } else if !gate(app, "messages").await {
            return Ok(false);
        }
        match api.call(Method::DELETE, &format!("/channels/{channel}/messages/{id}"), None).await {
            Ok(_) | Err(ApiError::Gone) => edit(app, "messages", |s| s.done += 1),
            Err(ApiError::System) => edit(app, "messages", |s| s.skipped += 1),
            Err(e @ (ApiError::BadToken | ApiError::Captcha | ApiError::Verify | ApiError::Busy | ApiError::Net)) => return Err(e),
            Err(_) => edit(app, "messages", |s| s.failed += 1),
        }
        let left = (ids.len() - i - 1) as u32;
        let fallback = pace_of(pace, false).0;
        edit(app, "messages", |s| s.eta_secs = Some(eta(left, s.done + s.failed + s.skipped, started.elapsed(), fallback)));
    }
    // What is left to find is nothing: a second delete needs a new count.
    if let Some(j) = jobs().get_mut("messages") {
        j.found.clear();
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paces_are_slow_and_friends_slower() {
        for p in [Pace::Careful, Pace::Normal] {
            let (m, _) = pace_of(p, false);
            let (f, _) = pace_of(p, true);
            assert!(m >= Duration::from_millis(1000));
            assert!(f >= m);
        }
        assert_eq!(serde_json::from_str::<Pace>("\"careful\"").unwrap(), Pace::Careful);
    }

    #[test]
    fn eta_uses_the_measured_speed() {
        assert_eq!(eta(10, 0, Duration::ZERO, Duration::from_secs(2)), 20);
        assert_eq!(eta(10, 5, Duration::from_secs(5), Duration::from_secs(2)), 10);
        assert_eq!(eta(0, 5, Duration::from_secs(5), Duration::from_secs(2)), 0);
    }
}
