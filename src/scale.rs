//! Scales: how an axis turns values into positions, and what it is called.

use std::fmt;
use std::sync::Arc;

use crate::Value;

/// How an axis maps values to positions, and what it is called.
///
/// A chart's x scale defaults to [`time`](Scale::time) when its marks hold
/// [`Time`](crate::Time) values and to [`linear`](Scale::linear) otherwise;
/// the y scale defaults to linear. Set one to change the type, or to give the
/// axis a name for the description and table.
///
/// ```
/// use tickline::{Chart, Line, Scale};
///
/// // Pace by distance: a log x, and lower (faster) is higher on the chart.
/// let chart = Chart::new()
///     .x(Scale::log().label("Distance (m)"))
///     .y(Scale::linear().label("Pace (s/km)").reverse())
///     .mark(Line::new([(400, 210.0), (1609, 245.0), (5000, 270.0), (21097, 300.0)]));
/// # let _ = chart.scene();
/// ```
#[derive(Clone, Debug)]
#[must_use]
pub struct Scale {
    pub(crate) kind: Kind,
    pub(crate) label: Option<String>,
    pub(crate) reverse: bool,
    pub(crate) domain: Option<[f64; 2]>,
    pub(crate) format: Option<Format>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    Linear,
    Log,
    Time,
    Band(Vec<String>),
}

/// Why a value is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Check {
    Keep,
    /// Outside the domain the chart was given: left out quietly.
    Outside,
    /// Not finite, or not one of a band's indices.
    Bad,
    /// At or below zero on a log scale.
    NonPositive,
}

impl Scale {
    fn of(kind: Kind) -> Self {
        Self {
            kind,
            label: None,
            reverse: false,
            domain: None,
            format: None,
        }
    }

    /// Equal distances for equal differences, with nice ticks.
    pub fn linear() -> Self {
        Self::of(Kind::Linear)
    }

    /// Equal distances for equal ratios, with ticks at 1, 2 and 5 times
    /// powers of ten. Values at or below zero are left out and counted in
    /// [`Scene::skipped`](crate::Scene::skipped).
    pub fn log() -> Self {
        Self::of(Kind::Log)
    }

    /// Local calendar time, from [`Time`](crate::Time) values, with ticks on
    /// hours, days, Monday weeks, months or years.
    pub fn time() -> Self {
        Self::of(Kind::Time)
    }

    /// Named slots of equal width, such as categories. Data gives a slot's
    /// index: 0 for the first label. Values that are not an index are left
    /// out and counted in [`Scene::skipped`](crate::Scene::skipped).
    ///
    /// ```
    /// use tickline::{Bar, Chart, Scale};
    ///
    /// let chart = Chart::new()
    ///     .x(Scale::band(["Squat", "Bench", "Deadlift"]))
    ///     .mark(Bar::new([(0, 140.0), (1, 95.0), (2, 180.0)]));
    /// # let _ = chart.scene();
    /// ```
    pub fn band<I>(labels: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        Self::of(Kind::Band(labels.into_iter().map(Into::into).collect()))
    }

    /// Names the axis: the heading of its column in the table, and its name
    /// in the description. Tickline does not draw it; a chart's heading
    /// belongs to the page around it.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Runs the axis the other way: on y, larger values go down. Use it where
    /// lower is better, such as a pace.
    pub fn reverse(mut self) -> Self {
        self.reverse = true;
        self
    }

    /// Fixes the domain instead of fitting it to the data. Data outside it is
    /// left out of the drawing. Ignored by band scales, and by log scales
    /// unless both ends are above zero.
    pub fn domain(mut self, start: impl Value, end: impl Value) -> Self {
        let (a, b) = (start.to_f64(), end.to_f64());
        self.domain = (a.is_finite() && b.is_finite()).then(|| [a.min(b), a.max(b)]);
        self
    }

    /// Formats the axis's tick labels and its values in point labels and the
    /// table. On a time scale the formatter gets [`Time::to_f64`] values:
    /// turn them back with [`Time::from_f64`].
    ///
    /// [`Time::to_f64`]: crate::Value::to_f64
    /// [`Time::from_f64`]: crate::Time::from_f64
    ///
    /// ```
    /// use tickline::Scale;
    ///
    /// // Values arrive in hundredths of a kilogram.
    /// let load = Scale::linear().format(|v| format!("{} kg", v / 100.0));
    /// ```
    pub fn format(mut self, format: impl Fn(f64) -> String + Send + Sync + 'static) -> Self {
        self.format = Some(Format(Arc::new(format)));
        self
    }

    pub(crate) fn is_log(&self) -> bool {
        self.kind == Kind::Log
    }

    pub(crate) fn is_band(&self) -> bool {
        matches!(self.kind, Kind::Band(_))
    }

    /// Whether a value can be drawn on this scale.
    pub(crate) fn check(&self, v: f64) -> Check {
        if !v.is_finite() {
            return Check::Bad;
        }
        match &self.kind {
            Kind::Band(labels) if band_index(v, labels.len()).is_none() => return Check::Bad,
            Kind::Band(_) => return Check::Keep,
            Kind::Log if v <= 0.0 => return Check::NonPositive,
            _ => {}
        }
        match self.domain {
            Some([a, b]) if v < a || v > b => Check::Outside,
            _ => Check::Keep,
        }
    }
}

/// The slot a band value names, if it names one.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub(crate) fn band_index(v: f64, len: usize) -> Option<usize> {
    let i = v.round();
    (i >= 0.0 && i < len as f64).then_some(i as usize)
}

/// A shared label formatter.
#[derive(Clone)]
pub(crate) struct Format(Arc<dyn Fn(f64) -> String + Send + Sync>);

impl Format {
    pub(crate) fn call(&self, v: f64) -> String {
        (self.0)(v)
    }
}

impl fmt::Debug for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Format(..)")
    }
}
