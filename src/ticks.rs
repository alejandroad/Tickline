//! Tick positions and labels: nice numbers, logs and calendar time.

use crate::time::{DAY, HOUR, Time, month_name, weekday};

/// Step multiples, most preferred first (Talbot, Lin and Hanrahan).
const Q: [f64; 6] = [1.0, 5.0, 2.0, 2.5, 4.0, 3.0];
/// Weights for simplicity, coverage, density and legibility.
const W: [f64; 4] = [0.25, 0.2, 0.5, 0.05];

/// About `m` nice ticks for `lo..=hi`, from Talbot, Lin and Hanrahan's
/// extension of Wilkinson's algorithm (IEEE `InfoVis` 2010). Loose ticks
/// cover the whole range, so an axis fitted to them ends on a tick. Empty
/// unless `lo < hi` and both are finite.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn nice(lo: f64, hi: f64, m: usize, loose: bool) -> Vec<f64> {
    if !(lo.is_finite() && hi.is_finite() && lo < hi) {
        return Vec::new();
    }
    // Search at a magnitude near one, so extreme domains neither overflow nor underflow.
    let unit = 10f64.powf(lo.abs().max(hi.abs()).log10().floor().clamp(-300.0, 300.0));
    let Some(best) = extended(lo / unit, hi / unit, m.max(2) as f64, loose) else {
        return Vec::new();
    };
    (0..best.count)
        .map(|i| clean((best.start + i as f64 * best.j) * (best.step / best.j) * unit))
        .filter(|t| t.is_finite())
        .collect()
}

/// A tick without floating-point noise, so 0.30000000000000004 is 0.3 for
/// every formatter, and -0 is 0.
fn clean(v: f64) -> f64 {
    format!("{v:.11e}").parse::<f64>().map_or(v, |v| v + 0.0)
}

struct Best {
    start: f64,
    j: f64,
    step: f64,
    count: usize,
}

/// The search itself, as in R's `labeling::extended`, with legibility left at
/// one and every loop bounded. Names follow the paper.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names
)]
fn extended(dmin: f64, dmax: f64, m: f64, loose: bool) -> Option<Best> {
    let range = dmax - dmin;
    let slack = range * 1e-9;
    let last = (Q.len() - 1) as f64;
    let mut best = None;
    let mut best_score = -2.0;
    let mut j = 1.0;
    'search: while j <= 10.0 {
        for (i, &q) in Q.iter().enumerate() {
            let sm = 2.0 - i as f64 / last - j;
            if W[0] * sm + W[1] + W[2] + W[3] < best_score {
                break 'search;
            }
            let mut k = 2.0;
            while k <= 50.0 {
                let dm = if k >= m {
                    2.0 - (k - 1.0) / (m - 1.0)
                } else {
                    1.0
                };
                if W[0] * sm + W[1] + W[2] * dm + W[3] < best_score {
                    break;
                }
                let mut z = (range / (k + 1.0) / j / q).log10().ceil();
                for _ in 0..64 {
                    let step = j * q * 10f64.powf(z);
                    let cm = coverage_max(dmin, dmax, step * (k - 1.0));
                    if W[0] * sm + W[1] * cm + W[2] * dm + W[3] < best_score {
                        break;
                    }
                    let min_start = (dmax / step).floor() * j - (k - 1.0) * j;
                    let max_start = (dmin / step).ceil() * j;
                    let mut start = min_start;
                    while start <= max_start {
                        let lmin = start * (step / j);
                        let lmax = lmin + step * (k - 1.0);
                        let s = simplicity(i as f64 / last, j, lmin, lmax, step);
                        let c = coverage(dmin, dmax, lmin, lmax);
                        let g = density(k, m, dmin, dmax, lmin, lmax);
                        let score = W[0] * s + W[1] * c + W[2] * g + W[3];
                        let covers = lmin <= dmin + slack && lmax >= dmax - slack;
                        if score > best_score && (covers || !loose) {
                            best_score = score;
                            best = Some(Best {
                                start,
                                j,
                                step,
                                count: k as usize,
                            });
                        }
                        start += 1.0;
                    }
                    z += 1.0;
                }
                k += 1.0;
            }
        }
        j += 1.0;
    }
    best
}

fn simplicity(rank: f64, j: f64, lmin: f64, lmax: f64, step: f64) -> f64 {
    let rem = lmin.rem_euclid(step);
    let zero = (rem < 1e-10 || step - rem < 1e-10) && lmin <= 0.0 && lmax >= 0.0;
    1.0 - rank - j + if zero { 1.0 } else { 0.0 }
}

fn coverage(dmin: f64, dmax: f64, lmin: f64, lmax: f64) -> f64 {
    let r = 0.1 * (dmax - dmin);
    1.0 - ((dmax - lmax).powi(2) + (dmin - lmin).powi(2)) / (2.0 * r * r)
}

fn coverage_max(dmin: f64, dmax: f64, span: f64) -> f64 {
    let range = dmax - dmin;
    if span > range {
        let half = (span - range) / 2.0;
        1.0 - half * half / (0.1 * range).powi(2)
    } else {
        1.0
    }
}

fn density(k: f64, m: f64, dmin: f64, dmax: f64, lmin: f64, lmax: f64) -> f64 {
    let r = (k - 1.0) / (lmax - lmin);
    let rt = (m - 1.0) / (lmax.max(dmax) - dmin.min(lmin));
    2.0 - (r / rt).max(rt / r)
}

/// Ticks for a log scale over `lo..=hi` (both above zero): 1, 2 and 5 times
/// powers of ten, then powers of ten alone, then every few decades, then
/// linear ticks when the range is too narrow to hold two.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub(crate) fn log(lo: f64, hi: f64, m: usize) -> Vec<f64> {
    let e0 = lo.log10().floor().clamp(-330.0, 310.0) as i32;
    let e1 = hi.log10().ceil().clamp(-330.0, 310.0) as i32;
    let within = |v: &f64| *v >= lo * (1.0 - 1e-9) && *v <= hi * (1.0 + 1e-9);
    let decades = |mults: &'static [f64]| -> Vec<f64> {
        (e0..=e1)
            .flat_map(|e| mults.iter().map(move |k| clean(k * 10f64.powi(e))))
            .filter(within)
            .collect()
    };
    let fine = decades(&[1.0, 2.0, 5.0]);
    if fine.len() < 2 {
        return nice(lo, hi, m, false)
            .into_iter()
            .filter(|v| *v > 0.0)
            .collect();
    }
    if fine.len() <= m {
        return fine;
    }
    let tens = decades(&[1.0]);
    if tens.len() <= m {
        return tens;
    }
    let every = i32::try_from(tens.len().div_ceil(m.max(1))).unwrap_or(i32::MAX);
    (e0..=e1)
        .filter(|e| e.rem_euclid(every) == 0)
        .map(|e| clean(10f64.powi(e)))
        .filter(within)
        .collect()
}

/// What a time tick marks, which decides its label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Hour,
    Day,
    Month,
    Year,
}

#[derive(Clone, Copy)]
enum Every {
    Hours(i64),
    Days(i64),
    Weeks(i64),
    Months(i64),
    Years(i64),
}

impl Every {
    #[allow(clippy::cast_precision_loss)]
    fn approx_ms(self) -> f64 {
        match self {
            Every::Hours(n) => (n * HOUR) as f64,
            Every::Days(n) => (n * DAY) as f64,
            Every::Weeks(n) => (7 * n * DAY) as f64,
            Every::Months(n) => n as f64 * 30.44 * DAY as f64,
            Every::Years(n) => n as f64 * 365.25 * DAY as f64,
        }
    }
}

/// Calendar ticks for `lo..=hi` in local milliseconds: about `m` of them, on
/// whole hours, days, Monday weeks, months or years.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub(crate) fn time(lo: f64, hi: f64, m: usize) -> (Vec<f64>, Unit) {
    use Every::{Days, Hours, Months, Weeks, Years};
    let m = m.max(1) as f64;
    let span = hi - lo;
    let fits = |e: &Every| span / e.approx_ms() <= m;
    let calendar = [
        Hours(1),
        Hours(3),
        Hours(6),
        Hours(12),
        Days(1),
        Days(2),
        Weeks(1),
        Weeks(2),
    ];
    let every = calendar
        .into_iter()
        .chain([Months(1), Months(3), Months(6)])
        // Then years in steps of 1, 2, 5, 10, 20, 50...
        .chain((0..30u32).map(|i| Years([1, 2, 5][i as usize % 3] * 10i64.pow(i / 3))))
        .find(fits)
        .unwrap_or(Years(1_000_000_000));

    let (lo, hi) = (lo.ceil() as i64, hi.floor() as i64);
    let mut t = match every {
        Hours(n) => ceil_to(lo, n * HOUR),
        Days(n) => ceil_to(lo, n * DAY),
        Weeks(_) => {
            let day = ceil_to(lo, DAY).div_euclid(DAY);
            (day + (7 - weekday(day)) % 7).saturating_mul(DAY)
        }
        Months(n) | Years(n) => {
            let months = if let Years(_) = every { 12 * n } else { n };
            let i = month_index(lo).div_euclid(months) * months;
            (0..3)
                .map(|k| month_start(i + k * months))
                .find(|t| *t >= lo)
                .unwrap_or(i64::MAX)
        }
    };
    let mut ticks = Vec::new();
    while t <= hi && ticks.len() < 1000 {
        ticks.push(t as f64);
        let next = match every {
            Hours(n) => t.saturating_add(n * HOUR),
            Days(n) => t.saturating_add(n * DAY),
            Weeks(n) => t.saturating_add(7 * n * DAY),
            Months(n) => month_start(month_index(t) + n),
            Years(n) => month_start(month_index(t) + 12 * n),
        };
        if next <= t {
            break;
        }
        t = next;
    }
    let unit = match every {
        Hours(_) => Unit::Hour,
        Days(_) | Weeks(_) => Unit::Day,
        Months(_) => Unit::Month,
        Years(_) => Unit::Year,
    };
    (ticks, unit)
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
        Unit::Hour => match time.clock() {
            (0, 0) => format!("{day} {}", month_name(month)),
            (hour, minute) => format!("{hour:02}:{minute:02}"),
        },
        Unit::Day => format!("{day} {}", month_name(month)),
        Unit::Month if month != 1 => month_name(month).to_string(),
        Unit::Month | Unit::Year => year.to_string(),
    }
}

/// A number as people write it: at most twelve significant digits, no
/// trailing zeros, and an exponent only for the very large or small.
pub(crate) fn number(v: f64) -> String {
    let a = v.abs();
    if a == 0.0 || !v.is_finite() {
        return if v.is_nan() {
            "NaN".into()
        } else if v.is_infinite() {
            v.to_string()
        } else {
            "0".into()
        };
    }
    if !(1e-4..1e15).contains(&a) {
        let s = format!("{v:.11e}");
        let (mantissa, exp) = s.split_once('e').unwrap_or((&s, "0"));
        return format!("{}e{exp}", trim(mantissa));
    }
    // Most values are short already: their shortest form is the answer.
    let shortest = v.to_string();
    if shortest.bytes().filter(u8::is_ascii_digit).count() <= 12 {
        return shortest;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let decimals = (11.0 - a.log10().floor()).clamp(0.0, 15.0) as usize;
    let s = trim(&format!("{v:.decimals$}")).to_string();
    if s == "-0" { "0".into() } else { s }
}

fn trim(s: &str) -> &str {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(ticks: &[f64]) -> Vec<String> {
        ticks.iter().map(|t| number(*t)).collect()
    }

    #[test]
    fn nice_ticks_for_common_ranges() {
        // The same as R's labeling::extended.
        assert_eq!(
            labels(&nice(0.0, 100.0, 5, false)),
            ["0", "25", "50", "75", "100"]
        );
        assert_eq!(
            labels(&nice(0.0, 100.0, 6, false)),
            ["0", "20", "40", "60", "80", "100"]
        );
        assert_eq!(
            labels(&nice(0.0, 1.0, 5, false)),
            ["0", "0.25", "0.5", "0.75", "1"]
        );
        assert_eq!(
            labels(&nice(97.5, 142.5, 5, false)),
            ["100", "110", "120", "130", "140"]
        );
        assert_eq!(
            labels(&nice(-35.0, 62.0, 5, false)),
            ["-40", "-20", "0", "20", "40", "60"]
        );
    }

    #[test]
    fn loose_ticks_cover_the_range() {
        assert_eq!(
            labels(&nice(97.5, 142.5, 5, true)),
            ["95", "105", "115", "125", "135", "145"]
        );
        assert_eq!(
            labels(&nice(-35.0, 62.0, 6, true)),
            ["-50", "-25", "0", "25", "50", "75"]
        );
        assert_eq!(
            labels(&nice(0.0, 15_240.0, 6, true)),
            ["0", "4000", "8000", "12000", "16000"]
        );
        assert_eq!(
            labels(&nice(107.5, 150.0, 6, true)),
            ["100", "110", "120", "130", "140", "150"]
        );
    }

    #[test]
    fn nice_ticks_survive_extremes() {
        assert_eq!(
            labels(&nice(1.0, 1e300, 5, false)),
            ["0", "2.5e299", "5e299", "7.5e299", "1e300"]
        );
        assert_eq!(
            labels(&nice(-1e-300, 1e-300, 5, false)),
            ["-1e-300", "-5e-301", "0", "5e-301", "1e-300"]
        );
        let t = nice(-f64::MAX, f64::MAX, 5, true);
        assert!(t.iter().all(|v| v.is_finite()));
        assert_eq!(nice(1.0, 1.0, 5, true), [0.0; 0]);
        assert_eq!(nice(f64::NAN, 1.0, 5, true), [0.0; 0]);
    }

    #[test]
    fn log_ticks() {
        assert_eq!(
            labels(&log(1.0, 1000.0, 10)),
            ["1", "2", "5", "10", "20", "50", "100", "200", "500", "1000"]
        );
        assert_eq!(labels(&log(1.0, 1e6, 5)), ["1", "100", "10000", "1000000"]);
        assert_eq!(
            labels(&log(400.0, 800.0, 5)),
            ["400", "500", "600", "700", "800"]
        );
    }

    #[test]
    fn numbers_read_well() {
        assert_eq!(number(0.1 + 0.2), "0.3");
        assert_eq!(number(102.5), "102.5");
        assert_eq!(number(-0.0), "0");
        assert_eq!(number(1e300), "1e300");
        assert_eq!(number(2.5e-301), "2.5e-301");
        assert_eq!(number(-1234.0), "-1234");
        assert_eq!(number(f64::NAN), "NaN");
    }

    fn time_labels(lo: Time, hi: Time, m: usize) -> Vec<String> {
        let (ticks, unit) = time(lo.as_f64(), hi.as_f64(), m);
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
    fn year_ticks_over_centuries() {
        let ticks = time_labels(Time::ymd(1900, 6, 1), Time::ymd(2100, 6, 1), 5);
        assert_eq!(ticks, ["1950", "2000", "2050", "2100"]);
    }
}
