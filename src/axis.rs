//! A scale resolved over the data onto pixels: its domain, ticks and labels.

use crate::Time;
use crate::scale::{Format, Kind, Scale, band_index};
use crate::ticks::{self, Unit, number};
use crate::time::DAY;

pub(crate) struct Axis {
    kind: Kind,
    /// The domain, after the scale's transform (log10 for a log scale).
    t0: f64,
    t1: f64,
    /// Pixel positions of the domain's start and end.
    pub(crate) r0: f64,
    pub(crate) r1: f64,
    pub(crate) ticks: Vec<(f64, String)>,
    format: Option<Format>,
    /// Whether values need a time of day, not only a date.
    hours: bool,
}

impl Axis {
    /// Resolves `scale` over the data's `extent` onto pixels `range`, with
    /// about `count` ticks.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn new(
        scale: &Scale,
        extent: Option<[f64; 2]>,
        range: [f64; 2],
        count: usize,
    ) -> Self {
        let mut hours = false;
        let (domain, ticks) = match &scale.kind {
            Kind::Band(labels) => {
                let ticks = labels.iter().enumerate().filter(|(_, l)| !l.is_empty());
                let domain = [-0.5, labels.len().max(1) as f64 - 0.5];
                (domain, ticks.map(|(i, l)| (i as f64, l.clone())).collect())
            }
            kind => {
                let (domain, values, unit) = continuous(kind, scale.domain, extent, count);
                hours = unit == Unit::Hour;
                let label = |v: f64| match (&scale.format, kind) {
                    (Some(format), _) => format.call(v),
                    (None, Kind::Time) => ticks::time_label(v, unit),
                    (None, _) => number(v),
                };
                (domain, values.into_iter().map(|v| (v, label(v))).collect())
            }
        };
        let [r0, r1] = if scale.reverse {
            [range[1], range[0]]
        } else {
            range
        };
        let log = scale.is_log();
        let t = |v: f64| if log { v.log10() } else { v };
        Self {
            kind: scale.kind.clone(),
            t0: t(domain[0]),
            t1: t(domain[1]),
            r0,
            r1,
            ticks,
            format: scale.format.clone(),
            hours,
        }
    }

    /// The pixel position of a value.
    pub(crate) fn pos(&self, v: f64) -> f64 {
        let t = if self.kind == Kind::Log { v.log10() } else { v };
        // Halved, so the widest finite domains cannot overflow.
        let span = self.t1 * 0.5 - self.t0 * 0.5;
        let f = if span == 0.0 {
            0.5
        } else {
            (t * 0.5 - self.t0 * 0.5) / span
        };
        self.r0 + f * (self.r1 - self.r0)
    }

    /// A value as words: for point labels, the table and the summary.
    pub(crate) fn text(&self, v: f64) -> String {
        if let Some(format) = &self.format {
            return format.call(v);
        }
        match &self.kind {
            Kind::Time if self.hours => {
                let t = Time::from_f64(v);
                let (h, m) = t.clock();
                format!("{} {h:02}:{m:02}", t.day_label())
            }
            Kind::Time => Time::from_f64(v).day_label(),
            Kind::Band(labels) => band_index(v, labels.len())
                .and_then(|i| labels.get(i))
                .filter(|l| !l.is_empty())
                .map_or_else(|| number(v), Clone::clone),
            Kind::Linear | Kind::Log => number(v),
        }
    }

    /// The width of one band in pixels, on a band scale.
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn band(&self) -> Option<f64> {
        match &self.kind {
            Kind::Band(labels) => Some((self.r1 - self.r0).abs() / labels.len().max(1) as f64),
            _ => None,
        }
    }

    pub(crate) fn is_log(&self) -> bool {
        self.kind == Kind::Log
    }

    /// The pixel span of the axis, low end first.
    pub(crate) fn span(&self) -> [f64; 2] {
        [self.r0.min(self.r1), self.r0.max(self.r1)]
    }
}

/// The domain and tick values of a continuous scale.
fn continuous(
    kind: &Kind,
    fixed: Option<[f64; 2]>,
    extent: Option<[f64; 2]>,
    count: usize,
) -> ([f64; 2], Vec<f64>, Unit) {
    #[allow(clippy::cast_precision_loss)]
    let fallback = match kind {
        Kind::Log => [1.0, 10.0],
        Kind::Time => [0.0, DAY as f64],
        _ => [0.0, 1.0],
    };
    let fixed = fixed.filter(|d| *kind != Kind::Log || d[0] > 0.0);
    let Some(extent) = extent else {
        return (fixed.unwrap_or(fallback), Vec::new(), Unit::Day);
    };
    let [lo, hi] = fixed.unwrap_or(extent);
    if hi - lo <= lo.abs().max(hi.abs()) * 1e-9 {
        // One value, or all values equal: pad around it, with one tick at it.
        return (pad(kind, lo), vec![lo], Unit::Day);
    }
    match kind {
        Kind::Log => ([lo, hi], ticks::log(lo, hi, count), Unit::Day),
        Kind::Time => {
            let (values, unit) = ticks::time(lo, hi, count);
            ([lo, hi], values, unit)
        }
        _ => {
            let values = ticks::nice(lo, hi, count, fixed.is_none());
            if fixed.is_some() {
                let slack = (hi - lo) * 1e-9;
                let inside = values
                    .into_iter()
                    .filter(|v| *v >= lo - slack && *v <= hi + slack);
                ([lo, hi], inside.collect(), Unit::Day)
            } else {
                // Widen to the outer ticks, so the axis ends on round numbers.
                let start = values.first().map_or(lo, |t| t.min(lo));
                let end = values.last().map_or(hi, |t| t.max(hi));
                ([start, end], values, Unit::Day)
            }
        }
    }
}

/// A domain around a single value.
#[allow(clippy::cast_precision_loss)]
fn pad(kind: &Kind, v: f64) -> [f64; 2] {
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
            extents
                .iter()
                .step_by(k)
                .zip(extents.iter().step_by(k).skip(1))
                .all(|(a, b)| clear(*a, *b))
        })
        .unwrap_or(extents.len().max(1))
}
