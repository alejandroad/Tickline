//! An axis resolved over the data onto pixels: its domain, ticks and labels.

use crate::Axis;
use crate::format::Detail;
use crate::ticks::{self, Unit};
use crate::time::{DAY, Time};

/// How an axis places its values, decided by the data and the [`Axis`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Linear,
    Log,
    Time,
    Band,
}

/// Why a value is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Check {
    Keep,
    /// Not finite, or not one of the categories.
    Bad,
    /// At or below zero on a log axis.
    NonPositive,
}

/// What an axis holds, before it has a place on screen.
pub(crate) struct Plan<'a> {
    pub(crate) axis: &'a Axis,
    pub(crate) kind: Kind,
    /// The categories of a band axis, in order.
    pub(crate) names: Vec<String>,
    /// The ends that the chart fixes.
    pub(crate) fixed: [Option<f64>; 2],
}

impl Plan<'_> {
    /// Whether a value can be placed at all.
    pub(crate) fn check(&self, v: f64) -> Check {
        match self.kind {
            _ if !v.is_finite() => Check::Bad,
            Kind::Band if slot(v, self.names.len()).is_none() => Check::Bad,
            Kind::Log if v <= 0.0 => Check::NonPositive,
            _ => Check::Keep,
        }
    }

    /// Whether a value lies between the ends the chart fixes, if it does.
    pub(crate) fn inside(&self, v: f64) -> bool {
        let [lo, hi] = self.fixed;
        lo.is_none_or(|lo| v >= lo) && hi.is_none_or(|hi| v <= hi)
    }

    pub(crate) fn is_band(&self) -> bool {
        self.kind == Kind::Band
    }
}

/// The slot a value names, if it is a whole number in range.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn slot(v: f64, len: usize) -> Option<usize> {
    (v >= 0.0 && v.fract() == 0.0 && v < len as f64).then_some(v as usize)
}

/// What a scale is fitted to.
pub(crate) struct Fit {
    /// The lowest and highest value drawn.
    pub(crate) extent: Option<[f64; 2]>,
    /// Whether every value is a whole number, or midnight, so ticks should be
    /// too.
    pub(crate) whole: bool,
    /// Whether to widen the domain to the outer ticks.
    pub(crate) loose: bool,
    /// The most intervals between ticks.
    pub(crate) most: usize,
}

pub(crate) struct Scale<'a> {
    axis: &'a Axis,
    pub(crate) kind: Kind,
    names: Vec<String>,
    /// The domain, after the axis's transform (log10 on a log axis).
    t0: f64,
    t1: f64,
    /// Pixel positions of the domain's start and end.
    r0: f64,
    r1: f64,
    pub(crate) ticks: Vec<(f64, String)>,
    /// Whether times need the time of day, not only the date.
    clock: bool,
    detail: Detail,
}

impl<'a> Scale<'a> {
    /// Fits the scale and writes its ticks. It has no place on screen until
    /// [`onto`](Scale::onto). `stops` are where bars stand, in order.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn new(plan: Plan<'a>, fit: &Fit, stops: &[f64]) -> Self {
        let Plan {
            axis,
            kind,
            names,
            fixed,
        } = plan;
        let mut clock = false;
        let mut detail = Detail::default();
        let (domain, ticks) = if kind == Kind::Band {
            let ticks = names
                .iter()
                .enumerate()
                .map(|(i, name)| (i as f64, name.clone()));
            let ticks = ticks.filter(|(_, name)| !name.is_empty()).collect();
            ([-0.5, names.len().max(1) as f64 - 0.5], ticks)
        } else {
            let (domain, values, unit) = continuous(axis, kind, fixed, fit, stops);
            clock = matches!(unit, Unit::Minute | Unit::Second);
            detail = axis.style.detail(&values);
            let labels = match (kind, &axis.time, &axis.number) {
                (Kind::Time, Some(format), _) => {
                    (values.iter().map(|v| format.call(Time::from_f64(*v)))).collect()
                }
                (Kind::Time, ..) => values.iter().map(|v| ticks::time_label(*v, unit)).collect(),
                (_, _, Some(_)) => values.iter().map(|v| axis.write(*v, detail)).collect(),
                _ => axis.style.ticks(&values, kind == Kind::Log),
            };
            (domain, values.into_iter().zip(labels).collect())
        };
        let t = |v: f64| if kind == Kind::Log { v.log10() } else { v };
        Self {
            axis,
            kind,
            names,
            t0: t(domain[0]),
            t1: t(domain[1]),
            r0: 0.0,
            r1: 1.0,
            ticks,
            clock,
            detail,
        }
    }

    /// Places the domain between two pixels, the other way round if the axis
    /// is reversed.
    pub(crate) fn onto(mut self, start: f64, end: f64) -> Self {
        (self.r0, self.r1) = if self.axis.reverse {
            (end, start)
        } else {
            (start, end)
        };
        self
    }

    /// The pixel position of a value.
    pub(crate) fn pos(&self, v: f64) -> f64 {
        let t = if self.kind == Kind::Log { log10(v) } else { v };
        // Halved, so the widest finite domains cannot overflow.
        let span = self.t1 * 0.5 - self.t0 * 0.5;
        let f = if span == 0.0 {
            0.5
        } else {
            (t * 0.5 - self.t0 * 0.5) / span
        };
        self.r0 + f * (self.r1 - self.r0)
    }

    /// The pixel position of zero, if zero lies strictly inside the domain or
    /// at one end of it.
    pub(crate) fn zero(&self) -> Option<f64> {
        let linear = self.kind == Kind::Linear;
        (linear && self.t0 <= 0.0 && self.t1 >= 0.0).then(|| self.pos(0.0))
    }

    /// The pixel position of the domain's start: where bars stand on a log
    /// axis, or on one whose fixed ends leave zero out.
    pub(crate) fn start(&self) -> f64 {
        // A domain below zero hangs its bars from the end nearest zero.
        if self.kind == Kind::Linear && self.t1 < 0.0 {
            self.r1
        } else {
            self.r0
        }
    }

    /// A value as words: for point labels, the table and the summary.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(crate) fn text(&self, v: f64) -> String {
        match self.kind {
            Kind::Band => (slot(v, self.names.len()))
                .map(|i| self.names[i].clone())
                .unwrap_or_default(),
            Kind::Time => {
                let time = Time::from_f64(v);
                match &self.axis.time {
                    Some(format) => format.call(time),
                    None if self.clock => {
                        format!("{} {}", time.day_label(), time.clock_label())
                    }
                    None => time.day_label(),
                }
            }
            Kind::Linear | Kind::Log => self.axis.write(v, self.detail),
        }
    }

    /// A value at the end of its bar: as short as the axis's labels.
    pub(crate) fn short(&self, v: f64) -> String {
        if self.axis.style.compact && self.axis.number.is_none() {
            self.axis.style.ticks(&[v], false).remove(0)
        } else {
            self.text(v)
        }
    }

    /// The first and last pixel of the domain.
    pub(crate) fn ends(&self) -> [f64; 2] {
        [self.r0.min(self.r1), self.r0.max(self.r1)]
    }

    /// Whether a value is on the chart, and not past the ends it fixes.
    pub(crate) fn shows(&self, v: f64) -> bool {
        let ([first, last], at) = (self.ends(), self.pos(v));
        at >= first - 0.01 && at <= last + 0.01
    }

    /// The width of one slot in pixels, on a band axis.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn band(&self) -> Option<f64> {
        (self.kind == Kind::Band)
            .then(|| (self.r1 - self.r0).abs() / self.names.len().max(1) as f64)
    }
}

/// Kept apart, or the compiler works it out for every point of a linear axis.
#[inline(never)]
fn log10(v: f64) -> f64 {
    v.log10()
}

/// The domain and tick values of a number or time axis.
#[allow(clippy::cast_precision_loss)]
fn continuous(
    axis: &Axis,
    kind: Kind,
    fixed: [Option<f64>; 2],
    fit: &Fit,
    stops: &[f64],
) -> ([f64; 2], Vec<f64>, Unit) {
    let [first, last] = fixed;
    let ends = fit.extent.map_or([None; 2], |ends| ends.map(Some));
    let (Some(lo), Some(hi)) = (first.or(ends[0]).or(last), last.or(ends[1]).or(first)) else {
        let empty = match kind {
            Kind::Log => [1.0, 10.0],
            Kind::Time => [0.0, DAY as f64],
            _ => [0.0, 1.0],
        };
        return (empty, Vec::new(), Unit::Day);
    };
    let tiny = match kind {
        Kind::Time => 0.0,
        _ => lo.abs().max(hi.abs()) * 1e-9,
    };
    if hi - lo <= tiny {
        // One value, or none past the fixed end: pad around it.
        let v = first.or(last).unwrap_or(lo);
        let [a, b] = pad(kind, v);
        return ([first.unwrap_or(a), last.unwrap_or(b)], vec![v], Unit::Day);
    }
    let loose = fit.loose && (first.is_none() || last.is_none());
    let (mut ticks, unit) = match kind {
        Kind::Time => ticks::time(lo, hi, fit.most, fit.whole),
        Kind::Log => (ticks::log(lo, hi, fit.most), Unit::Day),
        _ if axis.style.clock => (ticks::seconds(lo, hi, fit.most, loose), Unit::Day),
        _ => {
            // Whole data gets whole ticks: no half sessions, no year 2021.5.
            let step = f64::from(u8::from(fit.whole && !axis.style.percent));
            (ticks::nice(lo, hi, fit.most, loose, step), Unit::Day)
        }
    };
    if kind == Kind::Time && !stops.is_empty() {
        if unit == Unit::Day && fit.whole && stops.len() <= fit.most + 1 {
            // Every bar has its date.
            ticks = stops.to_vec();
        } else {
            // A date sits under a bar, and is that bar's.
            let to_bar = |t: &f64| stops.get(stops.partition_point(|s| s < t)).copied();
            ticks = ticks.iter().filter_map(to_bar).collect();
            ticks.dedup();
        }
    }
    let slack = (hi - lo) * 1e-9;
    ticks.retain(|t| first.is_none_or(|a| *t >= a - slack) && last.is_none_or(|b| *t <= b + slack));
    if !loose || kind != Kind::Linear {
        return ([lo, hi], ticks, unit);
    }
    // Widen the ends that are free to the outer ticks, so the axis ends on
    // round numbers.
    let start = ticks.first().map_or(lo, |t| t.min(lo));
    let end = ticks.last().map_or(hi, |t| t.max(hi));
    ([first.unwrap_or(start), last.unwrap_or(end)], ticks, unit)
}

/// A domain around a single value.
#[allow(clippy::cast_precision_loss)]
fn pad(kind: Kind, v: f64) -> [f64; 2] {
    match kind {
        Kind::Log => [v / 2.0, (v * 2.0).min(f64::MAX)],
        Kind::Time => [v - DAY as f64, v + DAY as f64],
        _ => {
            let p = if v == 0.0 { 1.0 } else { v.abs() * 0.1 };
            [(v - p).max(f64::MIN), (v + p).min(f64::MAX)]
        }
    }
}

/// The smallest `k` such that keeping every `k`-th label leaves no two
/// overlapping, given each label's extent along the axis.
pub(crate) fn thin(extents: &[[f64; 2]], gap: f64) -> usize {
    let clear = |a: [f64; 2], b: [f64; 2]| a[1] + gap <= b[0] || b[1] + gap <= a[0];
    (1..extents.len().max(1))
        .find(|&k| {
            (extents.iter().step_by(k))
                .zip(extents.iter().step_by(k).skip(1))
                .all(|(a, b)| clear(*a, *b))
        })
        .unwrap_or(extents.len().max(1))
}
