//! Axes: how values are placed, named and written.

use std::fmt;
use std::ops::{Bound, RangeBounds};
use std::sync::Arc;

use crate::format::{Detail, Style, clean};
use crate::value::number;
use crate::{Time, Value};

/// How a chart's x or y values are placed, named and written.
///
/// An axis takes its type from the data: numbers get a number line, times a
/// calendar, and names a slot each. So most charts need no axis at all, and
/// the rest set only what differs.
///
/// ```
/// use tickline::{Axis, Chart, Line};
///
/// // Pace by distance: a log x, and lower (faster) is higher on the chart.
/// let chart = Chart::new()
///     .x(Axis::new().label("Distance").unit("m").log())
///     .y(Axis::new().label("Pace per km").duration().reverse())
///     .mark(Line::new([(400, 210), (1609, 245), (5000, 270), (21_097, 300)]));
/// let scene = chart.scene();
/// assert_eq!(scene.label(&scene.points[1]), "1,609 m: 4:05");
/// ```
///
/// # How numbers are written
///
/// The labels of one axis always match: the same number of decimals, the same
/// unit, and digits of equal width. [`unit`](Axis::unit),
/// [`prefix`](Axis::prefix), [`percent`](Axis::percent),
/// [`compact`](Axis::compact) and [`duration`](Axis::duration) cover the usual
/// styles, and [`format`](Axis::format) covers everything else. They are for
/// numbers: times are written as dates, or by your
/// [`format_time`](Axis::format_time), and categories by their names.
///
/// A single value keeps up to three decimals of its own, and is rounded if it
/// has more: 102.125 stays, and an average of 168.017647 reads "168.02".
#[derive(Clone, Debug, Default)]
#[must_use]
pub struct Axis {
    pub(crate) label: String,
    pub(crate) style: Style,
    pub(crate) log: bool,
    pub(crate) reverse: bool,
    /// The ends that are fixed, and whether they are times.
    pub(crate) domain: [Option<f64>; 2],
    pub(crate) dated: bool,
    pub(crate) categories: Vec<String>,
    pub(crate) width: u32,
    pub(crate) number: Option<Format<f64>>,
    pub(crate) time: Option<Format<Time>>,
}

impl Axis {
    /// An axis with nothing set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Names the axis, such as "Volume". The name is drawn, and heads the
    /// axis's column in the table.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Writes a unit after each value: `unit("kg")` gives "102.5 kg". A `%` or
    /// `°` closes up to the number.
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.style.unit = unit.into();
        self
    }

    /// Writes a symbol before each value: `prefix("$")` gives "$12,500".
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.style.prefix = prefix.into();
        self
    }

    /// Writes fractions as percentages: 0.25 is "25%".
    pub fn percent(mut self) -> Self {
        self.style.percent = true;
        self
    }

    /// Shortens large tick labels: "0, 5k, 10k", then M, B and T. Points and
    /// the table keep the full number.
    pub fn compact(mut self) -> Self {
        self.style.compact = true;
        self
    }

    /// Reads numbers as seconds, and writes them as a clock: 330 is "5:30" and
    /// 3930 is "1:05:30". Ticks fall on whole seconds, minutes and hours.
    pub fn duration(mut self) -> Self {
        self.style.clock = true;
        self
    }

    /// Writes numbers your way, in place of the styles above. The function
    /// gets each tick and each value.
    ///
    /// ```
    /// use tickline::{Axis, Chart, Line};
    ///
    /// // Values arrive in hundredths of a kilogram.
    /// let scene = Chart::new()
    ///     .y(Axis::new().format(|v| format!("{:.1} kg", v / 100.0)))
    ///     .mark(Line::new([(1, 10_000), (2, 10_250)]))
    ///     .scene();
    /// assert_eq!(scene.points[1].y_text, "102.5 kg");
    /// ```
    pub fn format(mut self, format: impl Fn(f64) -> String + Send + Sync + 'static) -> Self {
        self.number = Some(Format(Arc::new(format)));
        self
    }

    /// Writes times your way, on a time axis.
    ///
    /// ```
    /// use tickline::{Axis, Chart, Line, Time};
    ///
    /// let day = |t: Time| {
    ///     let (year, month, day) = t.date();
    ///     format!("{year}-{month:02}-{day:02}")
    /// };
    /// let scene = Chart::new()
    ///     .x(Axis::new().format_time(day))
    ///     .mark(Line::new([(Time::ymd(2026, 1, 5), 1), (Time::ymd(2026, 2, 2), 2)]))
    ///     .scene();
    /// assert_eq!(scene.points[0].x_text, "2026-01-05");
    /// ```
    pub fn format_time(mut self, format: impl Fn(Time) -> String + Send + Sync + 'static) -> Self {
        self.time = Some(Format(Arc::new(format)));
        self
    }

    /// Equal distances for equal ratios, for values that span magnitudes.
    /// Values at or below zero are left out and counted in
    /// [`Scene::skipped`](crate::Scene::skipped). Only for numbers: times and
    /// categories ignore it.
    pub fn log(mut self) -> Self {
        self.log = true;
        self
    }

    /// Runs the axis the other way: on y, larger values go down. Use it where
    /// lower is better, such as a pace.
    pub fn reverse(mut self) -> Self {
        self.reverse = true;
        self
    }

    /// Fixes one end of the axis or both, instead of fitting them to the
    /// data. What lies outside is cut off at the edge.
    ///
    /// ```
    /// use tickline::{Axis, Time};
    ///
    /// let from_zero = Axis::new().domain(0..);
    /// let share = Axis::new().percent().domain(0..=1);
    /// let january = Axis::new().domain(Time::ymd(2026, 1, 1)..Time::ymd(2026, 2, 1));
    /// ```
    ///
    /// Give times to a time axis and numbers to a number axis; other ends are
    /// ignored, as are ends at or below zero on a log axis. Both ends are part
    /// of the axis, with `..` as with `..=`.
    pub fn domain<T: Into<Value> + Clone>(mut self, ends: impl RangeBounds<T>) -> Self {
        let ends = [ends.start_bound(), ends.end_bound()].map(|end| match end {
            Bound::Included(v) | Bound::Excluded(v) => v.clone().into(),
            Bound::Unbounded => Value::Missing,
        });
        self.dated = ends.iter().any(|v| matches!(v, Value::Time(_)));
        self.domain = match ends.map(|v| number(&v)) {
            [Some(a), Some(b)] if a > b => [Some(b), Some(a)],
            ends => ends,
        };
        self
    }

    /// Fixes the categories and their order, instead of taking them from the
    /// data as it comes. One with no data keeps its empty slot. A number in
    /// the data then means a place in this list, from 0.
    ///
    /// ```
    /// use tickline::{Axis, Bar, Chart};
    ///
    /// let days = Axis::new().categories(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]);
    /// let chart = Chart::new().x(days).mark(Bar::new([("Fri", 3), ("Mon", 5)]));
    /// # assert_eq!(chart.scene().points[0].x_text, "Mon");
    /// ```
    pub fn categories<I>(mut self, categories: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        self.categories = categories.into_iter().map(Into::into).collect();
        self
    }

    /// The width kept for the y axis's labels, in pixels, unless they need
    /// more. Give charts that sit one above another the same width, and their
    /// plots line up. Most already do: a chart always keeps enough for a label
    /// like "16,000" or "100 kg".
    pub fn width(mut self, pixels: u32) -> Self {
        self.width = pixels;
        self
    }

    /// A number as words.
    pub(crate) fn write(&self, v: f64, detail: Detail) -> String {
        match &self.number {
            Some(format) => format.call(clean(v)),
            None => self.style.value(v, detail),
        }
    }
}

/// A shared label formatter.
pub(crate) struct Format<T>(Arc<dyn Fn(T) -> String + Send + Sync>);

impl<T> Format<T> {
    pub(crate) fn call(&self, v: T) -> String {
        (self.0)(v)
    }
}

impl<T> Clone for Format<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> fmt::Debug for Format<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Format(..)")
    }
}
