//! Which messages to delete, and where the history walk is: pure logic, tested without Discord.

use serde::Deserialize;

/// Milliseconds from 1970 to the first second of 2015, where Discord ids start counting.
pub const DISCORD_EPOCH: u64 = 1_420_070_400_000;
/// Messages per history page (the most Discord gives).
pub const PAGE: usize = 100;

/// When a message was sent, in milliseconds since 1970, read from its id.
pub fn snowflake_ms(id: u64) -> u64 {
    (id >> 22) + DISCORD_EPOCH
}

/// The smallest id of a message sent at `ms`: a cursor for "before this time".
pub fn snowflake_from_ms(ms: u64) -> u64 {
    ms.saturating_sub(DISCORD_EPOCH) << 22
}

#[derive(Clone, Debug, Deserialize)]
pub struct Author {
    pub id: String,
}

/// The parts of a message the walk needs.
#[derive(Clone, Debug, Deserialize)]
pub struct Msg {
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: u32,
    pub author: Author,
}

impl Msg {
    pub fn num(&self) -> u64 {
        self.id.parse().unwrap_or(0)
    }
}

/// Message types Discord refuses to delete: people added or removed, calls, channel name and
/// icon changes, follow and discovery notices, and thread starter copies.
pub fn deletable_type(kind: u32) -> bool {
    !matches!(kind, 1..=5 | 14 | 15 | 21)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Delete,
    Skip,
    /// Older than the "after" date: nothing further back matters.
    Stop,
}

/// Own messages only, optionally between two times (milliseconds since 1970).
#[derive(Clone, Debug)]
pub struct Filter {
    pub me: String,
    pub after_ms: Option<u64>,
    pub before_ms: Option<u64>,
}

impl Filter {
    pub fn judge(&self, m: &Msg) -> Verdict {
        let at = snowflake_ms(m.num());
        if self.after_ms.is_some_and(|a| at < a) {
            return Verdict::Stop;
        }
        if self.before_ms.is_some_and(|b| at >= b) {
            return Verdict::Skip;
        }
        if m.author.id != self.me || !deletable_type(m.kind) {
            return Verdict::Skip;
        }
        Verdict::Delete
    }

    /// Goes through one page: the ids to delete, the system messages of ours that were skipped,
    /// and whether the walk can stop.
    pub fn sort_page(&self, page: &[Msg]) -> PageResult {
        let mut out = PageResult::default();
        for m in page {
            match self.judge(m) {
                Verdict::Delete => out.delete.push(m.id.clone()),
                Verdict::Skip if m.author.id == self.me && !deletable_type(m.kind) => out.system += 1,
                Verdict::Skip => {}
                Verdict::Stop => out.stop = true,
            }
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageResult {
    pub delete: Vec<String>,
    pub system: u32,
    pub stop: bool,
}

/// Where the walk through a channel's history stands, newest to oldest.
#[derive(Clone, Debug, PartialEq)]
pub struct Cursor {
    pub before: Option<u64>,
    pub done: bool,
}

impl Cursor {
    /// Starts at the newest message, or right at the "before" date when there is one.
    pub fn start(f: &Filter) -> Self {
        Cursor { before: f.before_ms.map(snowflake_from_ms), done: false }
    }

    /// The query string for the next page.
    pub fn query(&self) -> String {
        match self.before {
            Some(b) => format!("?before={b}&limit={PAGE}"),
            None => format!("?limit={PAGE}"),
        }
    }

    /// Moves past a page. A short or empty page is the start of the channel.
    pub fn advance(&mut self, page: &[Msg], stop: bool) {
        match page.iter().map(Msg::num).filter(|&n| n > 0).min() {
            Some(oldest) if !stop && page.len() >= PAGE => self.before = Some(oldest),
            Some(oldest) => {
                self.before = Some(oldest);
                self.done = true;
            }
            None => self.done = true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "10";

    fn msg(id: u64, author: &str, kind: u32) -> Msg {
        Msg { id: id.to_string(), kind, author: Author { id: author.into() } }
    }

    fn at(ms: u64) -> u64 {
        snowflake_from_ms(ms)
    }

    fn mine() -> Filter {
        Filter { me: ME.into(), after_ms: None, before_ms: None }
    }

    #[test]
    fn snowflake_round_trip() {
        let ms = 1_700_000_000_000;
        assert_eq!(snowflake_ms(snowflake_from_ms(ms)), ms);
        // A known id from Discord's docs: 175928847299117063 is 2016-04-30 11:18:25.796 UTC.
        assert_eq!(snowflake_ms(175_928_847_299_117_063), 1_462_015_105_796);
        assert_eq!(snowflake_from_ms(0), 0);
    }

    #[test]
    fn only_own_deletable_messages() {
        let f = mine();
        assert_eq!(f.judge(&msg(at(1_600_000_000_000), ME, 0)), Verdict::Delete);
        assert_eq!(f.judge(&msg(at(1_600_000_000_000), ME, 19)), Verdict::Delete);
        assert_eq!(f.judge(&msg(at(1_600_000_000_000), "11", 0)), Verdict::Skip);
        assert_eq!(f.judge(&msg(at(1_600_000_000_000), ME, 3)), Verdict::Skip);
        assert!(deletable_type(0) && deletable_type(6) && deletable_type(20));
        assert!(!deletable_type(1) && !deletable_type(21) && !deletable_type(14));
    }

    #[test]
    fn dates_bound_the_walk() {
        let f = Filter { me: ME.into(), after_ms: Some(1_500_000_000_000), before_ms: Some(1_600_000_000_000) };
        assert_eq!(f.judge(&msg(at(1_550_000_000_000), ME, 0)), Verdict::Delete);
        assert_eq!(f.judge(&msg(at(1_650_000_000_000), ME, 0)), Verdict::Skip);
        assert_eq!(f.judge(&msg(at(1_400_000_000_000) + 5, ME, 0)), Verdict::Stop);
    }

    #[test]
    fn sorts_a_page() {
        let f = Filter { me: ME.into(), after_ms: Some(1_500_000_000_000), before_ms: None };
        let page = vec![
            msg(at(1_560_000_000_000), ME, 0),
            msg(at(1_550_000_000_000), "11", 0),
            msg(at(1_540_000_000_000), ME, 3),
            msg(at(1_530_000_000_000), ME, 19),
            msg(at(1_400_000_000_000), ME, 0),
        ];
        let r = f.sort_page(&page);
        assert_eq!(r.delete, vec![page[0].id.clone(), page[3].id.clone()]);
        assert_eq!(r.system, 1);
        assert!(r.stop);
    }

    #[test]
    fn cursor_walks_back() {
        let mut c = Cursor::start(&mine());
        assert_eq!(c.query(), "?limit=100");
        let full: Vec<Msg> = (0..100).map(|i| msg(1000 - i, ME, 0)).collect();
        c.advance(&full, false);
        assert_eq!(c, Cursor { before: Some(901), done: false });
        assert_eq!(c.query(), "?before=901&limit=100");
        c.advance(&[msg(50, ME, 0), msg(40, ME, 0)], false);
        assert!(c.done);
        let mut empty = Cursor::start(&mine());
        empty.advance(&[], false);
        assert!(empty.done);
    }

    #[test]
    fn cursor_starts_at_the_before_date_and_stops_early() {
        let f = Filter { me: ME.into(), after_ms: None, before_ms: Some(1_600_000_000_000) };
        let mut c = Cursor::start(&f);
        assert_eq!(c.before, Some(at(1_600_000_000_000)));
        let full: Vec<Msg> = (0..100).map(|i| msg(1000 - i, ME, 0)).collect();
        c.advance(&full, true);
        assert!(c.done);
    }

    #[test]
    fn reads_discord_json() {
        let m: Msg = serde_json::from_str(r#"{"id":"123","type":0,"content":"hi","author":{"id":"10","username":"x"}}"#).unwrap();
        assert_eq!((m.num(), m.kind, m.author.id.as_str()), (123, 0, "10"));
    }
}
