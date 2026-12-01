//! Rate-limit bookkeeping for the Discord API, kept apart from the network so it can be tested.
//!
//! Discord groups routes into buckets (`X-RateLimit-Bucket`) and says how many calls are left
//! (`X-RateLimit-Remaining`) and when the bucket refills (`X-RateLimit-Reset-After`). A 429 says how
//! long to wait (`retry_after`) and whether the whole account is limited (`global`).

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// What one answer said about its bucket.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Headers {
    pub bucket: Option<String>,
    pub remaining: Option<u32>,
    pub reset_after: Option<f64>,
}

impl Headers {
    /// Reads the three headers through a lookup function, so tests need no HTTP types.
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Self {
        Headers {
            bucket: get("x-ratelimit-bucket"),
            remaining: get("x-ratelimit-remaining").and_then(|v| v.trim().parse().ok()),
            reset_after: get("x-ratelimit-reset-after").and_then(|v| v.trim().parse().ok()),
        }
    }
}

#[derive(Clone, Debug)]
struct Bucket {
    remaining: u32,
    reset_at: Instant,
}

/// Every bucket seen so far, and the account-wide pause after a global 429.
#[derive(Debug, Default)]
pub struct Limits {
    routes: HashMap<String, String>,
    buckets: HashMap<String, Bucket>,
    global_until: Option<Instant>,
}

fn secs(s: f64) -> Duration {
    Duration::from_secs_f64(s.clamp(0.0, 3600.0))
}

impl Limits {
    fn bucket_of(&self, route: &str) -> String {
        self.routes.get(route).cloned().unwrap_or_else(|| format!("route:{route}"))
    }

    /// How long to wait before calling `route` now.
    pub fn wait(&self, route: &str, now: Instant) -> Duration {
        let global = self.global_until.map(|t| t.saturating_duration_since(now)).unwrap_or_default();
        let bucket = match self.buckets.get(&self.bucket_of(route)) {
            Some(b) if b.remaining == 0 => b.reset_at.saturating_duration_since(now),
            _ => Duration::ZERO,
        };
        global.max(bucket)
    }

    /// Notes what an answer said about the bucket of `route`.
    pub fn record(&mut self, route: &str, h: &Headers, now: Instant) {
        if let Some(b) = &h.bucket {
            self.routes.insert(route.to_string(), b.clone());
        }
        let key = self.bucket_of(route);
        if let (Some(remaining), Some(reset)) = (h.remaining, h.reset_after) {
            self.buckets.insert(key, Bucket { remaining, reset_at: now + secs(reset) });
        }
    }

    /// Notes a 429: the bucket (or the whole account) waits `retry_after` seconds.
    pub fn record_429(&mut self, route: &str, retry_after: f64, global: bool, now: Instant) {
        let until = now + secs(retry_after);
        if global {
            self.global_until = Some(self.global_until.map_or(until, |g| g.max(until)));
        } else {
            let key = self.bucket_of(route);
            self.buckets.insert(key, Bucket { remaining: 0, reset_at: until });
        }
    }
}

/// The route a call belongs to: method and path with the ids that do not pick a bucket
/// (messages, users) replaced, keeping the channel id, which does.
pub fn route_key(method: &str, path: &str) -> String {
    let path = path.split('?').next().unwrap_or(path);
    let parts: Vec<&str> = path.split('/').collect();
    let mut out = Vec::with_capacity(parts.len());
    for (i, p) in parts.iter().enumerate() {
        let prev = if i > 0 { parts[i - 1] } else { "" };
        let is_id = !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
        out.push(if is_id && prev != "channels" && prev != "guilds" { ":id" } else { p });
    }
    format!("{} {}", method.to_ascii_uppercase(), out.join("/"))
}

/// A small random generator for jitter (no extra crate needed).
pub struct Jitter(u64);

impl Jitter {
    pub fn new(seed: u64) -> Self {
        Jitter(seed | 1)
    }

    pub fn seeded() -> Self {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
        Jitter::new(t ^ 0x9e37_79b9_7f4a_7c15)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// A pause between `base` and `base + spread`.
    pub fn pause(&mut self, base: Duration, spread: Duration) -> Duration {
        let spread_ms = spread.as_millis() as u64;
        let extra = if spread_ms == 0 { 0 } else { self.next() % (spread_ms + 1) };
        base + Duration::from_millis(extra)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(bucket: &str, remaining: u32, reset: f64) -> Headers {
        Headers { bucket: Some(bucket.into()), remaining: Some(remaining), reset_after: Some(reset) }
    }

    #[test]
    fn reads_headers() {
        let got = Headers::read(|k| match k {
            "x-ratelimit-bucket" => Some("abc".into()),
            "x-ratelimit-remaining" => Some("3".into()),
            "x-ratelimit-reset-after" => Some("1.250".into()),
            _ => None,
        });
        assert_eq!(got, h("abc", 3, 1.25));
        assert_eq!(Headers::read(|_| None), Headers::default());
    }

    #[test]
    fn waits_only_when_bucket_is_empty() {
        let now = Instant::now();
        let mut l = Limits::default();
        let r = "DELETE /channels/1/messages/:id";
        assert_eq!(l.wait(r, now), Duration::ZERO);
        l.record(r, &h("b1", 2, 5.0), now);
        assert_eq!(l.wait(r, now), Duration::ZERO);
        l.record(r, &h("b1", 0, 2.0), now);
        assert_eq!(l.wait(r, now), Duration::from_secs(2));
        assert_eq!(l.wait(r, now + Duration::from_secs(3)), Duration::ZERO);
    }

    #[test]
    fn routes_sharing_a_bucket_share_the_wait() {
        let now = Instant::now();
        let mut l = Limits::default();
        l.record("A", &h("shared", 0, 4.0), now);
        l.record("B", &Headers { bucket: Some("shared".into()), ..Default::default() }, now);
        assert_eq!(l.wait("B", now), Duration::from_secs(4));
    }

    #[test]
    fn a_429_blocks_the_route_or_everything() {
        let now = Instant::now();
        let mut l = Limits::default();
        l.record_429("A", 1.5, false, now);
        assert_eq!(l.wait("A", now), Duration::from_millis(1500));
        assert_eq!(l.wait("B", now), Duration::ZERO);
        l.record_429("A", 10.0, true, now);
        assert_eq!(l.wait("B", now), Duration::from_secs(10));
        // A shorter global wait never shortens a longer one.
        l.record_429("B", 1.0, true, now);
        assert_eq!(l.wait("C", now), Duration::from_secs(10));
    }

    #[test]
    fn route_keys_keep_the_channel() {
        assert_eq!(route_key("delete", "/channels/123/messages/456"), "DELETE /channels/123/messages/:id");
        assert_eq!(route_key("GET", "/channels/123/messages?before=9&limit=100"), "GET /channels/123/messages");
        assert_eq!(route_key("PUT", "/users/@me/relationships/77"), "PUT /users/@me/relationships/:id");
    }

    #[test]
    fn jitter_stays_in_range() {
        let mut j = Jitter::new(42);
        for _ in 0..500 {
            let p = j.pause(Duration::from_millis(1000), Duration::from_millis(500));
            assert!(p >= Duration::from_millis(1000) && p <= Duration::from_millis(1500));
        }
        assert_eq!(j.pause(Duration::from_secs(1), Duration::ZERO), Duration::from_secs(1));
    }
}
