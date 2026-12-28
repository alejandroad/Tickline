//! Tick positions: nice numbers, clocks, logs and calendar time.

use crate::format::clean;
use crate::time::{DAY, MINUTE, SECOND, Time, month_name, weekday};

/// Nice ticks for `lo..=hi`: steps of 1, 2 or 5 times a power of ten, the
/// smallest of at least `least` that makes at most `most` intervals. Loose
/// ticks cover the whole range, so an axis fitted to them ends on a tick.
/// Empty unless `lo < hi` and both are finite.
pub(crate) fn nice(lo: f64, hi: f64, most: usize, loose: bool, least: f64) -> Vec<f64> {
    if !(lo.is_finite() && hi.is_finite() && lo < hi) {
        return Vec::new();
    }
    // Work at a magnitude near one, so extreme domains neither overflow nor underflow.
    let unit = 10f64.powf(lo.abs().max(hi.abs()).log10().floor().clamp(-300.0, 300.0));
    let (lo, hi, least) = (lo / unit, hi / unit, least / unit * (1.0 - 1e-9));
    let first = ((hi - lo) / count(most)).log10().floor();
    // A range far narrower than a whole step still needs one that spans it.
    let powers = (0..=20u8).map(|k| 10f64.powf(first + f64::from(k)));
    let steps = powers
        .flat_map(|p| [p, 2.0 * p, 5.0 * p])
        .filter(|step| *step >= least);
    let mut ticks = multiples(lo, hi, most, loose, steps);
    for t in &mut ticks {
        *t = clean(*t * unit);
    }
    ticks.retain(|t| t.is_finite());
    ticks
}

/// Ticks for `lo..=hi` seconds, on the steps a clock has: 1, 2, 5, 10, 15 and
/// 30 seconds, then minutes, then hours.
pub(crate) fn seconds(lo: f64, hi: f64, most: usize, loose: bool) -> Vec<f64> {
    const SMALL: [f64; 6] = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0];
    const HOUR: f64 = 3600.0;
    if hi - lo < count(most) {
        return nice(lo, hi, most, loose, 1.0);
    }
    if hi - lo > 24.0 * HOUR * count(most) {
        let hours = nice(lo / HOUR, hi / HOUR, most, loose, 1.0);
        let ticks = hours.into_iter().map(|h| h * HOUR);
        return ticks.filter(|t| t.is_finite()).collect();
    }
    let steps = (SMALL.into_iter().chain(SMALL.map(|m| m * 60.0)))
        .chain([1.0, 2.0, 3.0, 6.0, 12.0, 24.0].map(|h| h * HOUR));
    multiples(lo, hi, most, loose, steps)
}

/// The multiples of the first step that makes at most `most` intervals.
fn multiples(
    lo: f64,
    hi: f64,
    most: usize,
    loose: bool,
    mut steps: impl Iterator<Item = f64>,
) -> Vec<f64> {
    let ends = |step: f64| {
        // Forgives rounding, so a range that ends on a tick does not gain one.
        let (lo, hi) = (lo / step, hi / step);
        if loose {
            ((lo + 1e-9).floor(), (hi - 1e-9).ceil())
        } else {
            ((lo - 1e-9).ceil(), (hi + 1e-9).floor())
        }
    };
    let mut finer = None;
    let step = steps.find(|s| {
        let (a, b) = ends(*s);
        let fits = b - a <= count(most);
        if !fits {
            finer = Some(*s);
        }
        fits
    });
    let Some(mut step) = step else {
        return Vec::new();
    };
    // One label alone says little: the step before has two or more.
    if let (true, Some(finer)) = (ends(step).1 - ends(step).0 < 1.0, finer) {
        step = finer;
    }
    let (a, b) = ends(step);
    std::iter::successors(Some(a), |i| Some(i + 1.0))
        .take_while(|i| *i <= b)
        .map(|i| i * step)
        .collect()
}

/// At least two intervals, as a float.
#[allow(clippy::cast_precision_loss)]
fn count(most: usize) -> f64 {
    most.max(2) as f64
}

/// Ticks for a log scale over `lo..=hi` (both above zero): 1, 2 and 5 times
/// powers of ten, then 1 and 3 times, then powers of ten alone, then every few
/// of those. A range too narrow for two of the first has linear ticks.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub(crate) fn log(lo: f64, hi: f64, m: usize) -> Vec<f64> {
    let e0 = lo.log10().floor().clamp(-330.0, 310.0) as i32;
    let e1 = hi.log10().ceil().clamp(-330.0, 310.0) as i32;
    let decades = |times: &[f64], every: i32| -> Vec<f64> {
        (e0..=e1)
            .filter(|e| e.rem_euclid(every) == 0)
            .flat_map(|e| times.iter().map(move |k| clean(k * 10f64.powi(e))))
            .filter(|v| *v >= lo * (1.0 - 1e-9) && *v <= hi * (1.0 + 1e-9))
            .collect()
    };
    let mut ticks = decades(&[1.0, 2.0, 5.0], 1);
    if ticks.len() < 2 {
        ticks = nice(lo, hi, m, false, 0.0);
        ticks.retain(|v| *v > 0.0);
        return ticks;
    }
    let every = i32::try_from(decades(&[1.0], 1).len().div_ceil(m.max(1))).unwrap_or(i32::MAX);
    for (times, every) in [(&[1.0, 3.0][..], 1), (&[1.0], 1), (&[1.0], every.max(1))] {
        if ticks.len() <= m {
            break;
        }
        let fewer = decades(times, every);
        if fewer.len() < 2 {
            // A few too many beat one alone: the axis thins them to fit.
            break;
        }
        ticks = fewer;
    }
    ticks
}

/// What a time tick marks, which decides its label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Second,
    Minute,
    Day,
    Month,
    Year,
}

#[derive(Clone, Copy)]
enum Every {
    Seconds(i64),
    Minutes(i64),
    Days(i64),
    Weeks(i64),
    Months(i64),
    Years(i64),
}

impl Every {
    #[allow(clippy::cast_precision_loss)]
    fn approx_ms(self) -> f64 {
        match self {
            Every::Seconds(n) => (n * SECOND) as f64,
            Every::Minutes(n) => (n * MINUTE) as f64,
            Every::Days(n) => (n * DAY) as f64,
            Every::Weeks(n) => (7 * n * DAY) as f64,
            Every::Months(n) => n as f64 * 30.44 * DAY as f64,
            Every::Years(n) => n as f64 * 365.25 * DAY as f64,
        }
    }

    /// Every step from `lo` to `hi`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn along(self, lo: f64, hi: f64) -> Vec<f64> {
        let (lo, hi) = (lo.ceil() as i64, hi.floor() as i64);
        let months = |n: i64| {
            let first = month_index(lo).div_euclid(n) * n;
            let first = if month_start(first) < lo {
                first + n
            } else {
                first
            };
            (month_start(first), first)
        };
        let (mut t, mut month) = match self {
            Every::Seconds(n) => (ceil_to(lo, n * SECOND), 0),
            Every::Minutes(n) => (ceil_to(lo, n * MINUTE), 0),
            Every::Days(n) => (ceil_to(lo, n * DAY), 0),
            Every::Weeks(_) => {
                let day = ceil_to(lo, DAY).div_euclid(DAY);
                ((day + (7 - weekday(day)) % 7).saturating_mul(DAY), 0)
            }
            Every::Months(n) => months(n),
            Every::Years(n) => months(12 * n),
        };
        let mut ticks = Vec::new();
        while t <= hi && ticks.len() < 1000 {
            ticks.push(t as f64);
            let next = match self {
                Every::Seconds(n) => t.saturating_add(n * SECOND),
                Every::Minutes(n) => t.saturating_add(n * MINUTE),
                Every::Days(n) => t.saturating_add(n * DAY),
                Every::Weeks(n) => t.saturating_add(7 * n * DAY),
                Every::Months(n) | Every::Years(n) => {
                    month += if let Every::Years(_) = self {
                        12 * n
                    } else {
                        n
                    };
                    month_start(month)
                }
            };
            if next <= t {
                break;
            }
            t = next;
        }
        ticks
    }
}

/// Calendar ticks for `lo..=hi` in local milliseconds: about `m` of them, on
/// whole seconds, minutes, hours, days, Monday weeks, months or years, but no
/// finer than a day if `daily`.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub(crate) fn time(lo: f64, hi: f64, m: usize, daily: bool) -> (Vec<f64>, Unit) {
    use Every::{Days, Minutes, Months, Seconds, Weeks, Years};
    let m = m.max(1) as f64;
    let span = hi - lo;
    let steps: Vec<Every> = ([1, 5, 15, 30].map(Seconds).into_iter())
        // Then minutes, up to twelve hours.
        .chain([1, 5, 15, 30, 60, 180, 360, 720].map(Minutes))
        .filter(|_| !daily)
        .chain([Days(1), Days(2), Weeks(1), Weeks(2)])
        .chain([Months(1), Months(2), Months(3), Months(6)])
        // Then years in steps of 1, 2, 5, 10, 20, 50...
        .chain((0..30u32).map(|i| Years([1, 2, 5][i as usize % 3] * 10i64.pow(i / 3))))
        .collect();
    let fits = |e: &Every| span / e.approx_ms() <= m;
    let mut i = steps.iter().position(fits).unwrap_or(steps.len() - 1);
    // One label alone says little: take finer steps until there are two.
    while i > 0 && steps[i].along(lo, hi).len() < 2 {
        i -= 1;
    }
    let unit = match steps[i] {
        Seconds(_) => Unit::Second,
        Minutes(_) => Unit::Minute,
        Days(_) | Weeks(_) => Unit::Day,
        Months(_) => Unit::Month,
        Years(_) => Unit::Year,
    };
    (steps[i].along(lo, hi), unit)
}

/// The smallest multiple of `step` at or after `v`.
fn ceil_to(v: i64, step: i64) -> i64 {
    let floor = v.div_euclid(step).saturating_mul(step);
    if floor < v {
        floor.saturating_add(step)
    } else {
        floor
    }
}

/// The month a local time falls in, counted as `year * 12 + month - 1`.
#[allow(clippy::cast_precision_loss)]
fn month_index(t: i64) -> i64 {
    let (y, m, _) = Time::from_f64(t as f64).date();
    i64::from(y) * 12 + i64::from(m) - 1
}

/// Local milliseconds at the start of month `i`, counted as `year * 12 + month - 1`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn month_start(i: i64) -> i64 {
    let year = i
        .div_euclid(12)
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    Time::ymd(year, i.rem_euclid(12) as u32 + 1, 1).ms()
}

/// A time tick's label: "14:00", "5 Jan", "Jan", or the year at a year's start.
pub(crate) fn time_label(t: f64, unit: Unit) -> String {
    let time = Time::from_f64(t);
    let (year, month, day) = time.date();
    match unit {
        Unit::Second | Unit::Minute if time.clock() != (0, 0, 0) || unit == Unit::Second => {
            time.clock_label()
        }
        Unit::Second | Unit::Minute | Unit::Day => format!("{day} {}", month_name(month)),
        Unit::Month if month != 1 => month_name(month).to_string(),
        Unit::Month | Unit::Year => year.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(ticks: &[f64]) -> Vec<String> {
        crate::format::Style::default().ticks(ticks, false)
    }

    #[test]
    fn ticks_step_by_one_two_or_five() {
        assert_eq!(
            labels(&nice(0.0, 100.0, 5, false, 0.0)),
            ["0", "20", "40", "60", "80", "100"]
        );
        assert_eq!(
            labels(&nice(0.0, 1.0, 5, false, 0.0)),
            ["0.0", "0.2", "0.4", "0.6", "0.8", "1.0"]
        );
        assert_eq!(
            labels(&nice(97.5, 142.5, 5, false, 0.0)),
            ["100", "110", "120", "130", "140"]
        );
        assert_eq!(
            labels(&nice(1.0, 10.0, 5, false, 0.0)),
            ["2", "4", "6", "8", "10"]
        );
    }

    #[test]
    fn loose_ticks_cover_the_range() {
        assert_eq!(
            labels(&nice(78.4, 82.2, 5, true, 0.0)),
            ["78", "79", "80", "81", "82", "83"]
        );
        assert_eq!(
            labels(&nice(120.0, 137.5, 5, true, 0.0)),
            ["120", "125", "130", "135", "140"]
        );
        assert_eq!(
            labels(&nice(0.0, 15_240.0, 5, true, 0.0)),
            ["0", "5,000", "10,000", "15,000", "20,000"]
        );
        // A range that ends on a tick gains no empty step.
        assert_eq!(labels(&nice(0.0, 6.0, 5, true, 0.0)), ["0", "2", "4", "6"]);
        assert_eq!(
            labels(&nice(0.1 + 0.2, 0.6, 5, true, 0.0)),
            ["0.3", "0.4", "0.5", "0.6"]
        );
    }

    #[test]
    fn whole_data_gets_whole_ticks() {
        assert_eq!(labels(&nice(0.0, 2.0, 5, true, 1.0)), ["0", "1", "2"]);
        assert_eq!(
            labels(&nice(2021.0, 2023.0, 5, false, 1.0)),
            ["2021", "2022", "2023"]
        );
        assert_eq!(nice(0.0, 1.0, 5, true, 1.0), [0.0, 1.0]);
    }

    #[test]
    fn ticks_never_crowd_or_run_out() {
        for most in 2..=10 {
            for i in 1..400 {
                let (lo, hi) = (-f64::from(i % 17) * 1.37, f64::from(i) * 0.731);
                let n = nice(lo, hi, most, true, 0.0).len();
                assert!(
                    (2..=most + 1).contains(&n),
                    "{n} ticks of {most} for {lo}..{hi}"
                );
            }
        }
    }

    #[test]
    fn nice_ticks_survive_extremes() {
        assert_eq!(
            labels(&nice(1.0, 1e300, 5, true, 0.0)),
            ["0", "2e299", "4e299", "6e299", "8e299", "10e299"]
                .map(|l| l.replace("10e299", "1e300"))
        );
        assert_eq!(nice(-1e-300, 1e-300, 5, true, 0.0).len(), 5);
        let t = nice(-f64::MAX, f64::MAX, 5, true, 0.0);
        assert!(t.len() >= 2 && t.iter().all(|v| v.is_finite()), "{t:?}");
        assert_eq!(nice(1.0, 1.0, 5, true, 0.0), [0.0; 0]);
        assert_eq!(nice(f64::NAN, 1.0, 5, true, 0.0), [0.0; 0]);
    }

    #[test]
    fn seconds_tick_like_a_clock() {
        assert_eq!(
            seconds(303.0, 341.0, 5, true),
            [300.0, 310.0, 320.0, 330.0, 340.0, 350.0]
        );
        assert_eq!(seconds(0.0, 5000.0, 5, true), [0.0, 1800.0, 3600.0, 5400.0]);
        // A clock shows no fractions, so ticks closer than a second would repeat.
        assert_eq!(seconds(10.0, 12.0, 5, true), [10.0, 11.0, 12.0]);
        // Weeks fall back to nice numbers.
        assert!(seconds(0.0, 1e7, 5, true).len() <= 6);
    }

    #[test]
    fn log_ticks() {
        assert_eq!(
            log(1.0, 1000.0, 10),
            [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0]
        );
        assert_eq!(log(1.0, 50.0, 4), [1.0, 3.0, 10.0, 30.0]);
        assert_eq!(log(1.0, 1e6, 5), [1.0, 100.0, 1e4, 1e6]);
        assert_eq!(
            labels(&log(400.0, 800.0, 5)),
            ["400", "500", "600", "700", "800"]
        );
    }

    fn time_labels(lo: Time, hi: Time, m: usize) -> Vec<String> {
        let (ticks, unit) = time(lo.as_f64(), hi.as_f64(), m, false);
        ticks.iter().map(|t| time_label(*t, unit)).collect()
    }

    #[test]
    fn week_ticks_fall_on_mondays_across_a_year_end() {
        let ticks = time_labels(Time::ymd(2025, 12, 20), Time::ymd(2026, 1, 20), 5);
        assert_eq!(ticks, ["22 Dec", "29 Dec", "5 Jan", "12 Jan", "19 Jan"]);
    }

    #[test]
    fn month_ticks_name_the_year_in_january() {
        let ticks = time_labels(Time::ymd(2025, 10, 15), Time::ymd(2026, 3, 15), 6);
        assert_eq!(ticks, ["Nov", "Dec", "2026", "Feb", "Mar"]);
    }

    #[test]
    fn day_ticks_include_a_leap_day() {
        let ticks = time_labels(Time::ymd(2024, 2, 27), Time::ymd(2024, 3, 2), 7);
        assert_eq!(ticks, ["27 Feb", "28 Feb", "29 Feb", "1 Mar", "2 Mar"]);
    }

    #[test]
    fn minutes_and_seconds_tick_too() {
        let start = Time::from_unix_ms(1_767_607_380_000, 0); // 10:03
        let end = Time::from_unix_ms(1_767_607_380_000 + 20 * 60_000, 0);
        assert_eq!(
            time_labels(start, end, 5),
            ["10:05", "10:10", "10:15", "10:20"]
        );
        let end = Time::from_unix_ms(1_767_607_380_000 + 60_000, 0);
        assert_eq!(
            time_labels(start, end, 5),
            ["10:03", "10:03:15", "10:03:30", "10:03:45", "10:04"]
        );
    }

    #[test]
    fn a_time_axis_has_two_labels_at_least() {
        // No Monday falls in between, or only one does.
        let ticks = time_labels(Time::ymd(2026, 1, 6), Time::ymd(2026, 1, 11), 1);
        assert_eq!(ticks, ["7 Jan", "9 Jan", "11 Jan"]);
        for days in 1..800 {
            for m in 1..8 {
                let (lo, hi) = (Time::ymd(2026, 1, 6), Time::ymd(2026, 1, 6 + days));
                let (ticks, unit) = time(lo.as_f64(), hi.as_f64(), m, true);
                assert!(ticks.len() >= 2, "{days} days, {m} intervals");
                assert!(!matches!(unit, Unit::Second | Unit::Minute));
            }
        }
    }

    #[test]
    fn a_log_axis_has_two_labels_at_least() {
        assert_eq!(log(512.5, 326_447.8, 2), [1e3, 1e4, 1e5]);
        assert_eq!(log(1.5, 60.0, 2), [3.0, 10.0, 30.0]);
    }

    #[test]
    fn clock_ticks_never_split_a_second_or_an_hour() {
        assert_eq!(seconds(300.0, 303.0, 7, true), [300.0, 301.0, 302.0, 303.0]);
        let days = seconds(0.0, 1e6, 5, true);
        assert!(days.iter().all(|t| t % 3600.0 == 0.0), "{days:?}");
    }

    #[test]
    fn year_ticks_over_centuries() {
        let ticks = time_labels(Time::ymd(1900, 6, 1), Time::ymd(2100, 6, 1), 5);
        assert_eq!(ticks, ["1950", "2000", "2050", "2100"]);
    }
}
