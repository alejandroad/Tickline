//! The chart builder.

use crate::mark::{Geom, Mark};
use crate::text::{Approx, TextMetrics};
use crate::{IntoPoint, Line, Scale, Scene, calendar, plot};

/// A chart: marks that share an x and a y scale, at a size.
///
/// Build one by value, top to bottom, then ask for its [`scene`](Chart::scene)
/// or [`to_svg`](Chart::to_svg). Everything has a default that looks right:
/// 640 × 320 pixels, nice ticks, a zero baseline only under bars, and a time
/// axis when x holds [`Time`](crate::Time)s.
///
/// ```
/// use tickline::{Bar, Chart, Scale, Time};
///
/// let weekly = [
///     (Time::ymd(2026, 1, 5), 12_400.0),
///     (Time::ymd(2026, 1, 12), 13_150.0),
///     (Time::ymd(2026, 1, 19), 9_800.0),
/// ];
/// let svg = Chart::new()
///     .size(480, 200)
///     .title("Weekly volume")
///     .y(Scale::linear().label("Volume (kg)"))
///     .mark(Bar::new(weekly))
///     .to_svg();
/// assert!(svg.contains("<title>Weekly volume</title>"));
/// ```
///
/// A chart never fails on its data. Points it cannot draw are left out and
/// counted in [`Scene::skipped`], and an empty chart draws its frame and
/// "No data".
#[derive(Clone, Debug)]
#[must_use = "a chart does nothing until you call .scene() or .to_svg()"]
pub struct Chart {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) title: String,
    pub(crate) x: Option<Scale>,
    pub(crate) y: Option<Scale>,
    pub(crate) axes: bool,
    pub(crate) calendar: bool,
    pub(crate) marks: Vec<Mark>,
}

impl Default for Chart {
    fn default() -> Self {
        Self {
            width: 640,
            height: 320,
            title: String::new(),
            x: None,
            y: None,
            axes: true,
            calendar: false,
            marks: Vec::new(),
        }
    }
}

impl Chart {
    /// An empty chart, 640 × 320 pixels.
    pub fn new() -> Self {
        Self::default()
    }

    /// A sparkline: a small step line, 120 × 32 pixels, with no axes.
    ///
    /// ```
    /// use tickline::Chart;
    ///
    /// let svg = Chart::sparkline([100.0, 102.5, 102.5, 107.5].into_iter().enumerate()).to_svg();
    /// # assert!(svg.contains("tl-line"));
    /// ```
    pub fn sparkline<I>(data: I) -> Self
    where
        I: IntoIterator,
        I::Item: IntoPoint,
    {
        Self::new()
            .size(120, 32)
            .axes(false)
            .mark(Line::new(data).step())
    }

    /// A calendar: one cell per day, in columns of Monday weeks, shaded by
    /// each day's value. Values on the same day add up.
    ///
    /// The calendar runs from the first day to the last day of its data,
    /// including any [`Dot`](crate::Dot) marks you add, which mark their days
    /// with a symbol. Other marks are left out. The y scale's
    /// [`label`](Scale::label) and [`format`](Scale::format) describe the
    /// values. Cells carry a class from `tl-level-0` (nothing) to
    /// `tl-level-4` (the busiest days).
    ///
    /// ```
    /// use tickline::{Chart, Dot, Scale, Symbol, Time};
    ///
    /// let sets = [(Time::ymd(2026, 1, 5), 18), (Time::ymd(2026, 1, 7), 22)];
    /// let runs = [(Time::ymd(2026, 1, 6), 5.2)];
    /// let scene = Chart::calendar(sets)
    ///     .y(Scale::linear().label("Sets"))
    ///     .mark(Dot::new(runs).symbol(Symbol::Triangle).name("Run"))
    ///     .scene();
    ///
    /// // Three days, and one run.
    /// assert_eq!(scene.points.len(), 4);
    /// assert_eq!(scene.label(&scene.points[1]), "Tue 6 Jan 2026: 0");
    /// assert_eq!(scene.label(&scene.points[2]), "Run, Tue 6 Jan 2026: 5.2");
    /// ```
    pub fn calendar<I>(days: I) -> Self
    where
        I: IntoIterator,
        I::Item: IntoPoint,
    {
        Self {
            height: 110,
            calendar: true,
            ..Self::default()
        }
        .mark(Mark::new(Geom::Cell, days))
    }

    /// The size in pixels.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// The chart's title, for screen readers and the SVG `<title>`.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// The x scale.
    pub fn x(mut self, scale: Scale) -> Self {
        self.x = Some(scale);
        self
    }

    /// The y scale.
    pub fn y(mut self, scale: Scale) -> Self {
        self.y = Some(scale);
        self
    }

    /// Whether to draw axes, tick labels and grid lines. On unless you say.
    pub fn axes(mut self, axes: bool) -> Self {
        self.axes = axes;
        self
    }

    /// Adds a layer: a [`Line`], [`Dot`](crate::Dot), [`Bar`](crate::Bar) or
    /// [`Rule`](crate::Rule). Layers paint in the order they are added.
    pub fn mark(mut self, mark: impl Into<Mark>) -> Self {
        self.marks.push(mark.into());
        self
    }

    /// Lays the chart out, measuring labels with the default metrics.
    #[must_use]
    pub fn scene(&self) -> Scene {
        self.scene_with(&Approx)
    }

    /// Lays the chart out, measuring labels with your [`TextMetrics`].
    #[must_use]
    pub fn scene_with(&self, metrics: &dyn TextMetrics) -> Scene {
        if self.calendar {
            calendar::build(self, metrics)
        } else {
            plot::build(self, metrics)
        }
    }

    /// Lays the chart out and writes it as an SVG document. Needs the `svg`
    /// feature, which is on by default.
    #[cfg(feature = "svg")]
    #[must_use]
    pub fn to_svg(&self) -> String {
        self.scene().to_svg()
    }

    /// Lays the chart out and writes it as JSON. Needs the `json` feature,
    /// which is on by default.
    #[cfg(feature = "json")]
    #[must_use]
    pub fn to_json(&self) -> String {
        self.scene().to_json()
    }
}
