//! Auto Clicker controller: schedules clicks against monotonic deadlines, applies
//! optional timing jitter and repeat limits, and keeps the UI updated without flooding IPC.

use crate::plat;
use crate::settings::{AutoclickSettings, ClickLocation, ClickTrigger};
use rsa::rand_core::{OsRng, RngCore};
use serde::Serialize;
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const STATUS_EVENT: &str = "autoclick-status";
const REPORT_EVERY: Duration = Duration::from_millis(200);

/// Live state of the Auto Clicker, pushed to the window and returned by `autoclick_status`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoclickStatus {
    /// Currently clicking (or waiting through a UI start countdown).
    pub active: bool,
    /// Started by holding the bound key down.
    pub held: bool,
    /// Milliseconds remaining before clicking begins when started with a delay from the page.
    pub countdown_ms: u32,
    /// Clicks delivered in the current run (or the last finished run).
    pub clicks: u64,
    /// Measured clicks per second over the current run.
    pub cps: f64,
}

#[derive(Default)]
struct Inner {
    active: bool,
    held: bool,
    generation: u64,
    delay_until: Option<Instant>,
    started_at: Option<Instant>,
    clicks: u64,
    settings: AutoclickSettings,
    app: Option<AppHandle>,
    shut_down: bool,
}

struct Control {
    state: Mutex<Inner>,
    wake: Condvar,
}

static CONTROL: OnceLock<Control> = OnceLock::new();

fn control() -> &'static Control {
    CONTROL.get_or_init(|| {
        let ctrl = Control { state: Mutex::new(Inner::default()), wake: Condvar::new() };
        let _ = std::thread::Builder::new().name("akme-autoclick".into()).spawn(worker);
        ctrl
    })
}

fn lock(c: &Control) -> std::sync::MutexGuard<'_, Inner> {
    c.state.lock().unwrap_or_else(|e| e.into_inner())
}

fn snapshot(s: &Inner) -> AutoclickStatus {
    let now = Instant::now();
    let countdown_ms = s
        .delay_until
        .and_then(|until| until.checked_duration_since(now))
        .map(|d| u32::try_from(d.as_millis()).unwrap_or(u32::MAX))
        .unwrap_or(0);
    let cps = match s.started_at {
        Some(t) if s.active && countdown_ms == 0 && s.clicks > 0 => {
            let secs = now.saturating_duration_since(t).as_secs_f64();
            if secs >= 0.15 {
                (s.clicks as f64 / secs * 10.0).round() / 10.0
            } else {
                expected_cps(s.settings.interval_ms)
            }
        }
        _ => 0.0,
    };
    AutoclickStatus { active: s.active, held: s.held, countdown_ms, clicks: s.clicks, cps }
}

fn emit_status(app: &Option<AppHandle>, status: &AutoclickStatus) {
    if let Some(app) = app {
        let _ = app.emit(STATUS_EVENT, status);
    }
}

/// Connects the controller to the app handle and initial settings at startup.
pub fn init(app: AppHandle, settings: AutoclickSettings) {
    let c = control();
    let mut s = lock(c);
    s.app = Some(app);
    s.settings = settings.clamped();
}

/// Updates the live click parameters without interrupting an active run.
pub fn sync_settings(settings: AutoclickSettings) {
    let c = control();
    let mut s = lock(c);
    s.settings = settings.clamped();
    c.wake.notify_all();
}

/// Current status for the Auto Clicker page.
pub fn status() -> AutoclickStatus {
    let c = control();
    let s = lock(c);
    snapshot(&s)
}

/// Starts or stops clicking from the UI, with an optional countdown in milliseconds.
pub fn set_active(on: bool, delay_ms: u32) -> AutoclickStatus {
    let c = control();
    let mut s = lock(c);
    if s.shut_down {
        return snapshot(&s);
    }
    s.generation = s.generation.wrapping_add(1);
    if on {
        s.active = true;
        s.held = false;
        s.clicks = 0;
        if delay_ms > 0 {
            let until = Instant::now() + Duration::from_millis(u64::from(delay_ms.min(10_000)));
            s.delay_until = Some(until);
            s.started_at = Some(until);
        } else {
            s.delay_until = None;
            s.started_at = Some(Instant::now());
        }
    } else {
        s.active = false;
        s.held = false;
        s.delay_until = None;
        s.started_at = None;
    }
    let out = snapshot(&s);
    let app = s.app.clone();
    c.wake.notify_all();
    drop(s);
    emit_status(&app, &out);
    out
}

/// Handles the bound key going down: toggles in Toggle mode, starts in Hold mode.
pub fn handle_key_down() {
    let c = control();
    let mut s = lock(c);
    if s.shut_down {
        return;
    }
    match s.settings.trigger {
        ClickTrigger::Toggle => {
            let next = !s.active;
            drop(s);
            let _ = set_active(next, 0);
        }
        ClickTrigger::Hold => {
            if s.active && s.held {
                return;
            }
            s.generation = s.generation.wrapping_add(1);
            s.active = true;
            s.held = true;
            s.clicks = 0;
            s.delay_until = None;
            s.started_at = Some(Instant::now());
            let out = snapshot(&s);
            let app = s.app.clone();
            c.wake.notify_all();
            drop(s);
            emit_status(&app, &out);
        }
    }
}

/// Handles the bound key coming up: stops an active Hold run.
pub fn handle_key_up() {
    let c = control();
    let mut s = lock(c);
    if s.active && s.held && s.settings.trigger == ClickTrigger::Hold {
        s.generation = s.generation.wrapping_add(1);
        s.active = false;
        s.held = false;
        s.delay_until = None;
        s.started_at = None;
        let out = snapshot(&s);
        let app = s.app.clone();
        c.wake.notify_all();
        drop(s);
        emit_status(&app, &out);
    }
}

/// Emergency stop (Esc while Toggle mode is clicking, or app shutdown).
pub fn stop_if_toggled() {
    let c = control();
    let is_toggled = {
        let s = lock(c);
        s.active && !s.held
    };
    if is_toggled {
        let _ = set_active(false, 0);
    }
}

/// Stops permanently on application exit or panic.
pub fn shutdown() {
    let Some(c) = CONTROL.get() else { return };
    if let Ok(mut s) = c.state.try_lock() {
        s.shut_down = true;
        s.active = false;
        s.held = false;
        s.delay_until = None;
        c.wake.notify_all();
    }
}

/// Nominal clicks per second for a base interval in milliseconds.
pub fn expected_cps(interval_ms: u32) -> f64 {
    let ms = interval_ms.max(1) as f64;
    (1000.0 / ms * 10.0).round() / 10.0
}

/// Computes the cycle period in milliseconds from `interval_ms`, symmetric `jitter_ms`,
/// and a 32-bit random sample. Always at least 1 ms.
pub fn cycle_period_ms(interval_ms: u32, jitter_ms: u32, sample: u32) -> u64 {
    let base = i64::from(interval_ms.clamp(1, 60_000));
    let jitter = i64::from(jitter_ms.min(5_000));
    if jitter == 0 {
        return base as u64;
    }
    let span = jitter.saturating_mul(2).saturating_add(1) as u64;
    let offset = (u64::from(sample) % span) as i64 - jitter;
    base.saturating_add(offset).max(1) as u64
}

/// Effective button-down hold duration so it never swallows the whole cycle.
pub fn effective_hold_ms(hold_ms: u32, period_ms: u64) -> u64 {
    let cap = (period_ms / 2).max(1);
    u64::from(hold_ms.clamp(1, 250)).min(cap)
}

fn worker() {
    let c = control();
    let mut last_report = Instant::now();
    loop {
        let (gen, cfg, clicks_done, app) = {
            let mut s = lock(c);
            while !s.active && !s.shut_down {
                s = c.wake.wait(s).unwrap_or_else(|e| e.into_inner());
            }
            if s.shut_down {
                return;
            }
            if let Some(until) = s.delay_until {
                let now = Instant::now();
                if until > now {
                    let wait = (until - now).min(Duration::from_millis(100));
                    let status = snapshot(&s);
                    let app = s.app.clone();
                    let (guard, _) = c.wake.wait_timeout(s, wait).unwrap_or_else(|e| e.into_inner());
                    drop(guard);
                    emit_status(&app, &status);
                    continue;
                }
                s.delay_until = None;
                s.started_at = Some(now);
                let status = snapshot(&s);
                emit_status(&s.app, &status);
            }
            if s.settings.limit > 0 && s.clicks >= u64::from(s.settings.limit) {
                s.active = false;
                s.held = false;
                s.started_at = None;
                let status = snapshot(&s);
                let app = s.app.clone();
                drop(s);
                emit_status(&app, &status);
                continue;
            }
            (s.generation, s.settings.clone(), s.clicks, s.app.clone())
        };

        if cfg.skip_akme && plat::window::akme_in_front() {
            let s = lock(c);
            if s.active && s.generation == gen {
                let _ = c.wake.wait_timeout(s, Duration::from_millis(40));
            }
            continue;
        }

        let cycle_start = Instant::now();
        let period_ms = cycle_period_ms(cfg.interval_ms, cfg.jitter_ms, OsRng.next_u32());
        let hold_ms = effective_hold_ms(cfg.hold_ms, period_ms);
        let target = match cfg.location {
            ClickLocation::Cursor => None,
            ClickLocation::Fixed => Some((cfg.x, cfg.y)),
        };

        plat::autoclick::click(cfg.button, cfg.action, Duration::from_millis(hold_ms), target);

        let should_report = {
            let mut s = lock(c);
            if s.active && s.generation == gen {
                s.clicks = clicks_done.saturating_add(1);
                if s.settings.limit > 0 && s.clicks >= u64::from(s.settings.limit) {
                    s.active = false;
                    s.held = false;
                    s.started_at = None;
                    let out = snapshot(&s);
                    drop(s);
                    emit_status(&app, &out);
                    continue;
                }
                let now = Instant::now();
                if now.saturating_duration_since(last_report) >= REPORT_EVERY {
                    last_report = now;
                    Some(snapshot(&s))
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some(status) = should_report {
            emit_status(&app, &status);
        }

        let deadline = cycle_start + Duration::from_millis(period_ms);
        let mut s = lock(c);
        while s.active && s.generation == gen && !s.shut_down {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let (guard, _) = c.wake.wait_timeout(s, deadline - now).unwrap_or_else(|e| e.into_inner());
            s = guard;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_period_applies_symmetric_jitter_and_clamps_to_at_least_one_ms() {
        assert_eq!(cycle_period_ms(100, 0, 12345), 100);
        assert_eq!(cycle_period_ms(0, 0, 0), 1);
        assert_eq!(cycle_period_ms(100, 20, 0), 80);
        assert_eq!(cycle_period_ms(100, 20, 20), 100);
        assert_eq!(cycle_period_ms(100, 20, 40), 120);
        assert_eq!(cycle_period_ms(5, 50, 0), 1);
    }

    #[test]
    fn hold_duration_never_exceeds_half_the_cycle_period() {
        assert_eq!(effective_hold_ms(12, 100), 12);
        assert_eq!(effective_hold_ms(40, 20), 10);
        assert_eq!(effective_hold_ms(12, 1), 1);
        assert_eq!(effective_hold_ms(0, 100), 1);
    }

    #[test]
    fn expected_cps_rounds_to_tenths() {
        assert_eq!(expected_cps(100), 10.0);
        assert_eq!(expected_cps(50), 20.0);
        assert_eq!(expected_cps(80), 12.5);
    }
}
