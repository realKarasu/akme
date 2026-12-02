//! What duty each fan should run at, from its settings and the temperatures. No hardware here:
//! the controller in mod.rs reads the sensors, calls `decide` and writes the result.

use crate::settings::{CurvePoint, FanFailure, FanMode, FanProfile};

/// The processor fan never runs slower than this unless the user forces it.
pub const CPU_FLOOR: f32 = 20.0;
/// Case and graphics fans never run slower than this unless 0 % is allowed.
pub const OTHER_FLOOR: f32 = 10.0;

/// What to do with one fan this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Decision {
    /// Give the fan back to the motherboard or the driver.
    Auto,
    /// Drive the fan at this duty, in percent.
    Set(f32),
}

/// What the controller remembers of one fan between ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FanState {
    /// The temperature the curve last used, after hysteresis.
    pub temp: Option<f32>,
    /// The duty last written.
    pub duty: Option<f32>,
    /// The temperature sources stopped answering on the last tick.
    pub failed: bool,
}

/// Duty of a curve at a temperature: flat before the first point and after the last one,
/// a straight line between two points.
pub fn interpolate(points: &[CurvePoint], temp: f32) -> f32 {
    let mut pts: Vec<CurvePoint> = points.iter().copied().filter(|p| p.temp.is_finite() && p.percent.is_finite()).collect();
    pts.sort_by(|a, b| a.temp.total_cmp(&b.temp));
    let (Some(first), Some(last)) = (pts.first(), pts.last()) else {
        return 100.0;
    };
    if temp <= first.temp {
        return first.percent.clamp(0.0, 100.0);
    }
    if temp >= last.temp {
        return last.percent.clamp(0.0, 100.0);
    }
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if temp >= a.temp && temp <= b.temp {
            let span = b.temp - a.temp;
            if span <= f32::EPSILON {
                return b.percent.clamp(0.0, 100.0);
            }
            return (a.percent + (b.percent - a.percent) * (temp - a.temp) / span).clamp(0.0, 100.0);
        }
    }
    last.percent.clamp(0.0, 100.0)
}

/// The temperature the curve follows: a rise is taken at once, a fall only once it is
/// larger than the hysteresis, so the fan does not hunt around one point.
pub fn with_hysteresis(last: Option<f32>, temp: f32, hysteresis: f32) -> f32 {
    match last {
        Some(l) if temp < l && l - temp < hysteresis.max(0.0) => l,
        _ => temp,
    }
}

/// Moves at most `step` percent from `from` toward `to`.
pub fn step_toward(from: Option<f32>, to: f32, step: f32) -> f32 {
    match from {
        Some(f) if step > 0.0 => {
            if to > f {
                (f + step).min(to)
            } else {
                (f - step).max(to)
            }
        }
        _ => to,
    }
}

/// The lowest duty this fan may run at.
pub fn floor(profile: &FanProfile) -> f32 {
    if profile.cpu_fan {
        if profile.force_zero {
            0.0
        } else {
            CPU_FLOOR
        }
    } else if profile.allow_zero {
        0.0
    } else {
        OTHER_FLOOR
    }
}

/// A duty kept between the fan's floor and 100 %.
pub fn bounded(profile: &FanProfile, percent: f32) -> f32 {
    let p = if percent.is_finite() { percent } else { 100.0 };
    p.clamp(floor(profile), 100.0)
}

/// The hottest of the sources, or None when there is none or any of them failed.
pub fn hottest(readings: &[Option<f32>]) -> Option<f32> {
    if readings.is_empty() {
        return None;
    }
    readings.iter().try_fold(f32::MIN, |acc, r| r.filter(|t| t.is_finite()).map(|t| acc.max(t)))
}

/// The duty of one fan for this tick. `temp` is the hottest source, None when a source failed.
pub fn decide(profile: &FanProfile, temp: Option<f32>, state: &mut FanState) -> Decision {
    match profile.mode {
        FanMode::Auto => {
            *state = FanState::default();
            Decision::Auto
        }
        FanMode::Fixed => {
            state.failed = false;
            let d = bounded(profile, profile.fixed);
            state.duty = Some(d);
            Decision::Set(d)
        }
        FanMode::Curve => {
            let Some(t) = temp else {
                state.failed = true;
                state.temp = None;
                return match profile.on_failure {
                    FanFailure::Full => {
                        state.duty = Some(100.0);
                        Decision::Set(100.0)
                    }
                    FanFailure::Auto => {
                        state.duty = None;
                        Decision::Auto
                    }
                };
            };
            state.failed = false;
            let t = with_hysteresis(state.temp, t, profile.hysteresis);
            state.temp = Some(t);
            let target = bounded(profile, interpolate(&profile.points, t));
            let d = bounded(profile, step_toward(state.duty, target, profile.step));
            state.duty = Some(d);
            Decision::Set(d)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pts(list: &[(f32, f32)]) -> Vec<CurvePoint> {
        list.iter().map(|&(temp, percent)| CurvePoint { temp, percent }).collect()
    }

    fn curve(list: &[(f32, f32)]) -> FanProfile {
        FanProfile { mode: FanMode::Curve, points: pts(list), hysteresis: 3.0, step: 100.0, ..FanProfile::default() }
    }

    #[test]
    fn curve_is_flat_outside_and_linear_inside() {
        let p = pts(&[(60.0, 60.0), (40.0, 30.0), (80.0, 100.0)]);
        assert_eq!(interpolate(&p, 20.0), 30.0);
        assert_eq!(interpolate(&p, 40.0), 30.0);
        assert_eq!(interpolate(&p, 50.0), 45.0);
        assert_eq!(interpolate(&p, 70.0), 80.0);
        assert_eq!(interpolate(&p, 95.0), 100.0);
    }

    #[test]
    fn an_empty_curve_runs_at_full_speed() {
        assert_eq!(interpolate(&[], 50.0), 100.0);
        assert_eq!(interpolate(&pts(&[(f32::NAN, 10.0)]), 50.0), 100.0);
    }

    #[test]
    fn two_points_at_the_same_temperature_do_not_divide_by_zero() {
        let p = pts(&[(30.0, 20.0), (50.0, 40.0), (50.0, 80.0), (70.0, 100.0)]);
        let v = interpolate(&p, 50.0);
        assert!(v.is_finite());
    }

    #[test]
    fn hysteresis_follows_rises_and_holds_small_falls() {
        assert_eq!(with_hysteresis(None, 50.0, 3.0), 50.0);
        assert_eq!(with_hysteresis(Some(50.0), 55.0, 3.0), 55.0);
        assert_eq!(with_hysteresis(Some(55.0), 53.0, 3.0), 55.0);
        assert_eq!(with_hysteresis(Some(55.0), 52.0, 3.0), 52.0);
        assert_eq!(with_hysteresis(Some(55.0), 54.0, 0.0), 54.0);
    }

    #[test]
    fn duty_changes_by_at_most_one_step() {
        assert_eq!(step_toward(Some(30.0), 80.0, 5.0), 35.0);
        assert_eq!(step_toward(Some(80.0), 30.0, 5.0), 75.0);
        assert_eq!(step_toward(Some(32.0), 30.0, 5.0), 30.0);
        assert_eq!(step_toward(None, 30.0, 5.0), 30.0);
        assert_eq!(step_toward(Some(30.0), 80.0, 0.0), 80.0);
    }

    #[test]
    fn floors_keep_fans_turning() {
        let mut p = curve(&[(30.0, 0.0), (80.0, 100.0)]);
        p.cpu_fan = true;
        p.allow_zero = true;
        assert_eq!(floor(&p), CPU_FLOOR, "0 % allowed does not reach the processor fan");
        assert_eq!(bounded(&p, 0.0), 20.0);
        p.force_zero = true;
        assert_eq!(floor(&p), 0.0);
        let mut case = curve(&[(30.0, 0.0)]);
        assert_eq!(bounded(&case, 0.0), OTHER_FLOOR);
        case.allow_zero = true;
        assert_eq!(bounded(&case, 0.0), 0.0);
        assert_eq!(bounded(&case, 140.0), 100.0);
        assert_eq!(bounded(&case, f32::NAN), 100.0);
    }

    #[test]
    fn the_hottest_source_counts_and_one_failure_fails_all() {
        assert_eq!(hottest(&[Some(40.0), Some(65.0), Some(50.0)]), Some(65.0));
        assert_eq!(hottest(&[Some(40.0), None]), None);
        assert_eq!(hottest(&[]), None);
        assert_eq!(hottest(&[Some(f32::NAN)]), None);
    }

    #[test]
    fn a_failed_sensor_goes_to_full_speed_or_to_auto() {
        let mut p = curve(&[(30.0, 30.0), (80.0, 100.0)]);
        p.step = 5.0;
        let mut s = FanState { duty: Some(30.0), temp: Some(40.0), failed: false };
        assert_eq!(decide(&p, None, &mut s), Decision::Set(100.0), "the fail-safe ignores the step limit");
        assert!(s.failed);
        p.on_failure = FanFailure::Auto;
        assert_eq!(decide(&p, None, &mut s), Decision::Auto);
        assert_eq!(s.duty, None);
    }

    #[test]
    fn decide_runs_the_curve_with_hysteresis_and_step() {
        let mut p = curve(&[(40.0, 30.0), (80.0, 70.0)]);
        p.step = 5.0;
        let mut s = FanState::default();
        assert_eq!(decide(&p, Some(40.0), &mut s), Decision::Set(30.0));
        assert_eq!(decide(&p, Some(60.0), &mut s), Decision::Set(35.0));
        assert_eq!(decide(&p, Some(60.0), &mut s), Decision::Set(40.0));
        // A 2 degree fall stays under the 3 degree hysteresis: the target does not move.
        for _ in 0..4 {
            decide(&p, Some(58.0), &mut s);
        }
        assert_eq!(s.duty, Some(50.0));
        assert_eq!(s.temp, Some(60.0));
    }

    #[test]
    fn fixed_and_auto_modes() {
        let mut p = FanProfile { mode: FanMode::Fixed, fixed: 5.0, ..FanProfile::default() };
        let mut s = FanState::default();
        assert_eq!(decide(&p, None, &mut s), Decision::Set(OTHER_FLOOR), "fixed mode needs no sensor");
        p.mode = FanMode::Auto;
        assert_eq!(decide(&p, Some(90.0), &mut s), Decision::Auto);
        assert_eq!(s, FanState::default());
    }
}
