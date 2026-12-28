//! Numbers as people write them, in one style per axis.

/// A true minus sign: as wide as a plus, and read aloud as "minus".
const MINUS: char = '\u{2212}';

/// How a scale writes its numbers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Style {
    pub(crate) prefix: String,
    pub(crate) unit: String,
    pub(crate) percent: bool,
    pub(crate) compact: bool,
    /// Seconds as a clock: 5:30, or 1:05:30.
    pub(crate) clock: bool,
}

/// How exactly to write the values of an axis, so they match its ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Detail {
    /// The decimals of a value that has more than three.
    places: usize,
    /// Whether to write 1,000 with its separator, as beside 10,000.
    grouped: bool,
}

impl Style {
    /// One value, for a point's label, the table and the summary. It is never
    /// compact, and keeps its own decimals: all of up to three, and fewer of
    /// more, so an average reads 168.02 and not 168.017647059.
    pub(crate) fn value(&self, v: f64, detail: Detail) -> String {
        let v = self.scaled(v);
        if self.clock {
            return self.wrap(v, &clock(v, v.abs() >= 3599.5));
        }
        let a = v.abs();
        if a != 0.0 && !(1e-4..1e15).contains(&a) {
            let (mantissa, exp) = parts(a);
            return self.wrap(v, &exponent(mantissa, exp, tidy(mantissa, 3)));
        }
        let body = plain(a, tidy(a, detail.places));
        let grouped = a >= 1e4 || detail.grouped;
        self.wrap(v, &if grouped { group(&body) } else { body })
    }

    /// An axis's tick labels. They match: the same decimals, as few as write
    /// every tick exactly, and the same notation. On a log axis `each` label
    /// keeps its own decimals, since its ticks span magnitudes.
    pub(crate) fn ticks(&self, ticks: &[f64], each: bool) -> Vec<String> {
        let mut t: Vec<f64> = ticks.iter().map(|v| self.scaled(*v)).collect();
        if self.clock {
            let hours = t.iter().any(|v| v.abs() >= 3599.5);
            return t.iter().map(|v| self.wrap(*v, &clock(*v, hours))).collect();
        }
        if let (true, [only]) = (self.compact, t.as_mut_slice()) {
            // A lone tick sits on the value itself: round it before its suffix is chosen.
            *only = format!("{only:.2e}").parse().unwrap_or(*only);
        }
        let top = t.iter().fold(0.0, |a: f64, v| a.max(v.abs()));
        let low = (t.iter().map(|v| v.abs()).filter(|a| *a > 0.0)).fold(f64::INFINITY, f64::min);
        let own = |a: f64| match t.len() {
            1 => tidy(a, neat(a)),
            _ => decimals(a),
        };
        let most = |of: &dyn Fn(f64) -> usize| t.iter().map(|v| of(v.abs())).max().unwrap_or(0);

        if top >= 1e15 || (top > 0.0 && top < 1e-4) || (each && low < 1e-4) {
            let shared = most(&|a| if a == 0.0 { 0 } else { own(parts(a).0) });
            let label = |v: &f64| {
                if *v == 0.0 {
                    return self.wrap(0.0, "0");
                }
                let (mantissa, exp) = parts(v.abs());
                let places = if each { decimals(mantissa) } else { shared };
                self.wrap(*v, &exponent(mantissa, exp, places))
            };
            return t.iter().map(label).collect();
        }
        let axis = self.suffix(top);
        let shared = most(&|a| own(a / axis.0));
        let label = |v: &f64| {
            let (unit, suffix) = if each { self.suffix(v.abs()) } else { axis };
            if *v == 0.0 && unit > 1.0 {
                return self.wrap(0.0, "0");
            }
            let a = clean(v.abs() / unit);
            let mut body = plain(a, if each { decimals(a) } else { shared });
            if top >= 1e4 {
                body = group(&body);
            }
            self.wrap(*v, &(body + suffix))
        };
        t.iter().map(label).collect()
    }

    /// How exactly to write the values of an axis with these ticks: with two
    /// decimals more than the ticks have.
    pub(crate) fn detail(&self, ticks: &[f64]) -> Detail {
        let scaled = || ticks.iter().map(|v| self.scaled(*v).abs());
        Detail {
            places: match ticks {
                [_, _, ..] => scaled().map(decimals).max().unwrap_or(0) + 2,
                _ => scaled().map(neat).max().unwrap_or(0),
            },
            grouped: scaled().any(|v| v >= 1e4),
        }
    }

    fn scaled(&self, v: f64) -> f64 {
        let v = if self.percent { v * 100.0 } else { v };
        clean(v.clamp(f64::MIN, f64::MAX))
    }

    fn suffix(&self, a: f64) -> (f64, &'static str) {
        [(1e12, "T"), (1e9, "B"), (1e6, "M"), (1e3, "k")]
            .into_iter()
            .find(|(unit, _)| self.compact && a >= *unit)
            .unwrap_or((1.0, ""))
    }

    /// The sign, prefix and unit around a number. A value that is written as
    /// zero has no sign.
    fn wrap(&self, v: f64, body: &str) -> String {
        let mut out = String::with_capacity(body.len() + self.prefix.len() + self.unit.len() + 5);
        if v < 0.0 && body.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
            out.push(MINUS);
        }
        out.push_str(&self.prefix);
        out.push_str(body);
        if self.percent {
            out.push('%');
        }
        if !self.unit.is_empty() {
            if !self.unit.starts_with(['%', '°']) {
                out.push(' ');
            }
            out.push_str(&self.unit);
        }
        out
    }
}

/// A value to twelve significant digits, so 0.30000000000000004 is 0.3 for
/// every formatter, and -0 is 0.
pub(crate) fn clean(v: f64) -> f64 {
    // Whole numbers this small are exact already, and most data is.
    if v.fract() == 0.0 && v.abs() < 1e11 {
        return v + 0.0;
    }
    format!("{v:.11e}").parse::<f64>().map_or(v, |v| v + 0.0)
}

/// The fewest decimals that write `v` to twelve significant digits.
fn decimals(v: f64) -> usize {
    if v.fract() == 0.0 {
        return 0;
    }
    let s = format!("{v:.11e}");
    let (mantissa, exp) = s.split_once('e').unwrap_or((&s, "0"));
    let digits = mantissa.trim_end_matches('0').split_once('.');
    let digits = digits.map_or(0, |(_, fraction)| fraction.len());
    let exp: isize = exp.parse().unwrap_or(0);
    digits.saturating_add_signed(-exp).min(300)
}

/// The decimals to write `v` with: its own if it has up to three, or those
/// left of `places` once it is rounded.
fn tidy(v: f64, places: usize) -> usize {
    match decimals(v) {
        own @ 0..=3 => own,
        own if own <= places => own,
        _ => decimals(plain(v, places).parse().unwrap_or(v)),
    }
}

/// The decimals that give `v` four significant digits.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn neat(v: f64) -> usize {
    if v == 0.0 {
        return 0;
    }
    (3.0 - v.abs().log10().floor()).clamp(0.0, 300.0) as usize
}

/// A value above zero as a mantissa from 1 up to 10, and a power of ten.
fn parts(v: f64) -> (f64, i32) {
    let s = format!("{v:.11e}");
    let (mantissa, exp) = s.split_once('e').unwrap_or((&s, "0"));
    (mantissa.parse().unwrap_or(v), exp.parse().unwrap_or(0))
}

fn plain(a: f64, decimals: usize) -> String {
    format!("{a:.decimals$}")
}

fn exponent(mantissa: f64, exp: i32, decimals: usize) -> String {
    let sign = if exp < 0 { "\u{2212}" } else { "" };
    format!("{mantissa:.decimals$}e{sign}{}", exp.unsigned_abs())
}

/// "12500.5" as "12,500.5".
fn group(number: &str) -> String {
    let whole = number.find('.').unwrap_or(number.len());
    let mut out = String::with_capacity(number.len() + whole / 3);
    for (i, c) in number.char_indices() {
        if i > 0 && i < whole && (whole - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Whole seconds as "5:30", or "1:05:30" with `hours`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn clock(v: f64, hours: bool) -> String {
    let s = v.abs().round() as u64;
    if hours {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axis(style: &Style, ticks: &[f64]) -> String {
        style.ticks(ticks, false).join(" | ")
    }

    fn unit(unit: &str) -> Style {
        Style {
            unit: unit.into(),
            ..Style::default()
        }
    }

    fn compact() -> Style {
        Style {
            compact: true,
            ..Style::default()
        }
    }

    fn percent() -> Style {
        Style {
            percent: true,
            ..Style::default()
        }
    }

    fn seconds() -> Style {
        Style {
            clock: true,
            ..Style::default()
        }
    }

    #[test]
    fn every_tick_on_an_axis_has_the_same_decimals() {
        let plain = Style::default();
        for (ticks, expected) in [
            (vec![97.5, 100.0, 102.5], "97.5 | 100.0 | 102.5"),
            (vec![100.0, 105.0, 110.0], "100 | 105 | 110"),
            (vec![0.0, 0.2, 0.4, 1.0], "0.0 | 0.2 | 0.4 | 1.0"),
            (vec![0.1, 0.2, 0.1 + 0.2], "0.1 | 0.2 | 0.3"),
            (vec![-0.5, -0.0, 0.5], "\u{2212}0.5 | 0.0 | 0.5"),
            (vec![1.0001, 1.00012, 1.0002], "1.00010 | 1.00012 | 1.00020"),
            (vec![0.0, 5e-5, 2e-4], "0.00000 | 0.00005 | 0.00020"),
        ] {
            assert_eq!(axis(&plain, &ticks), expected);
        }
    }

    #[test]
    fn separators_come_with_five_digits_so_years_stay_years() {
        let plain = Style::default();
        assert_eq!(
            axis(&plain, &[2020.0, 2022.0, 2024.0]),
            "2020 | 2022 | 2024"
        );
        assert_eq!(axis(&plain, &[0.0, 4000.0, 8000.0]), "0 | 4000 | 8000");
        assert_eq!(axis(&plain, &[0.0, 8000.0, 16_000.0]), "0 | 8,000 | 16,000");
        assert_eq!(
            axis(&plain, &[0.0, 1_500_000.0, 3_000_000.0]),
            "0 | 1,500,000 | 3,000,000"
        );
    }

    #[test]
    fn notation_never_mixes() {
        let plain = Style::default();
        assert_eq!(
            axis(&plain, &[0.0, 5e14, 1e15, 1.5e15]),
            "0 | 5.0e14 | 1.0e15 | 1.5e15"
        );
        assert_eq!(axis(&plain, &[0.0, 5e20, 1e21]), "0 | 5e20 | 1e21");
        assert_eq!(
            axis(&plain, &[0.0, 1e-5, 2e-5]),
            "0 | 1e\u{2212}5 | 2e\u{2212}5"
        );
    }

    #[test]
    fn log_ticks_keep_their_own_decimals() {
        let plain = Style::default();
        assert_eq!(
            plain.ticks(&[0.01, 0.1, 1.0, 10.0], true),
            ["0.01", "0.1", "1", "10"]
        );
        assert_eq!(
            plain.ticks(&[1e-6, 1e-4, 1e-2, 1.0], true),
            ["1e\u{2212}6", "1e\u{2212}4", "1e\u{2212}2", "1e0"]
        );
        assert_eq!(
            compact().ticks(&[1.0, 1e3, 1e6, 1e9, 1e12], true),
            ["1", "1k", "1M", "1B", "1T"]
        );
    }

    #[test]
    fn compact_ticks_share_one_suffix() {
        for (ticks, expected) in [
            (vec![0.0, 500.0, 1000.0, 2500.0], "0 | 0.5k | 1.0k | 2.5k"),
            (vec![0.0, 500e3, 1e6], "0 | 0.5M | 1.0M"),
            (vec![0.0, 200.0, 800.0], "0 | 200 | 800"),
            (vec![-2000.0, 0.0, 1000.0], "\u{2212}2k | 0 | 1k"),
            (vec![999_999.7], "1M"),
            (vec![999.6], "1k"),
            (vec![0.0, 5e20, 1e21], "0 | 5e20 | 1e21"),
        ] {
            assert_eq!(axis(&compact(), &ticks), expected);
        }
    }

    #[test]
    fn units_prefixes_and_percent() {
        assert_eq!(axis(&unit("kg"), &[97.5, 100.0]), "97.5 kg | 100.0 kg");
        assert_eq!(axis(&unit("°C"), &[20.0, 25.0]), "20°C | 25°C");
        assert_eq!(axis(&percent(), &[0.0, 0.25, 1.0]), "0% | 25% | 100%");
        assert_eq!(axis(&percent(), &[0.07, 0.075]), "7.0% | 7.5%");
        let dollars = Style {
            prefix: "$".into(),
            ..Style::default()
        };
        assert_eq!(axis(&dollars, &[-20_000.0, 0.0]), "\u{2212}$20,000 | $0");
    }

    #[test]
    fn durations_read_as_a_clock() {
        for (ticks, expected) in [
            (vec![300.0, 315.0, 330.0], "5:00 | 5:15 | 5:30"),
            (vec![0.0, 2400.0, 4800.0], "0:00:00 | 0:40:00 | 1:20:00"),
            (vec![59.6], "1:00"),
            (vec![3599.6], "1:00:00"),
            (vec![-0.2], "0:00"),
            (vec![-90.0], "\u{2212}1:30"),
        ] {
            assert_eq!(axis(&seconds(), &ticks), expected);
        }
        assert_eq!(seconds().value(330.0, Detail::default()), "5:30");
        assert_eq!(seconds().value(3930.0, Detail::default()), "1:05:30");
    }

    #[test]
    fn a_value_keeps_three_decimals_of_its_own_and_rounds_more() {
        let plain = Style::default();
        let two = Detail {
            places: 2,
            grouped: false,
        };
        for (v, expected) in [
            (0.1 + 0.2, "0.3"),
            (102.5, "102.5"),
            (-0.0, "0"),
            (12_437.5, "12,437.5"),
            (2026.0, "2026"),
            (-1234.0, "\u{2212}1234"),
            (1e21, "1e21"),
            (2.5e-301, "2.5e\u{2212}301"),
            (102.125, "102.125"),
            (1.0 / 3.0, "0.33"),
            (168.017_647, "168.02"),
            (f64::from(102.4_f32), "102.4"),
            (f64::MAX, "1.798e308"),
        ] {
            assert_eq!(plain.value(v, two), expected);
        }
        assert_eq!(compact().value(12_437.0, two), "12,437", "never compact");
        assert_eq!(percent().value(0.285, two), "28.5%");
        assert_eq!(unit("kg").value(102.5, two), "102.5 kg");
    }

    #[test]
    fn values_match_the_ticks() {
        let plain = Style::default();
        assert_eq!(plain.detail(&[100.0, 105.0]).places, 2);
        assert_eq!(plain.detail(&[0.001, 0.0015]).places, 6);
        assert_eq!(percent().detail(&[0.0, 0.5]).places, 2);
        assert_eq!(
            plain.detail(&[1.0 / 3.0]).places,
            4,
            "four digits of a lone one"
        );
        assert_eq!(axis(&plain, &[1.0 / 3.0]), "0.3333");
        // "1,000 m" beside "10,000 m", but "1000 m" beside "2000 m".
        assert_eq!(plain.value(1000.0, plain.detail(&[0.0, 1e4])), "1,000");
        assert_eq!(plain.value(1000.0, plain.detail(&[0.0, 2e3])), "1000");
    }
}
