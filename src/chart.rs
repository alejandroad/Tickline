//! The chart builder.

use crate::mark::{Geom, Mark};
use crate::text::{Approx, TextMetrics};
use crate::{Axis, IntoPoint, Line, Scene, Theme, Value, calendar, plot};

/// A chart: marks that share an x and a y axis, at a size.
///
/// Build one by value, top to bottom, then ask for its [`scene`](Chart::scene)
/// or [`to_svg`](Chart::to_svg). Everything has a default that looks right:
/// 640 × 320 pixels, axes that fit the data, a palette, and a legend when
/// there are several series to tell apart.
///
/// ```
/// use tickline::{Axis, Bar, Chart, Time};
///
/// let weekly = [
///     (Time::ymd(2026, 1, 5), 12_400),
///     (Time::ymd(2026, 1, 12), 13_150),
///     (Time::ymd(2026, 1, 19), 9_800),
/// ];
/// let svg = Chart::new()
///     .title("Weekly volume")
///     .y(Axis::new().label("Volume").unit("kg"))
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
#[allow(clippy::struct_excessive_bools)]
pub struct Chart {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) title: String,
    pub(crate) alt: String,
    pub(crate) x: Axis,
    pub(crate) y: Axis,
    pub(crate) axes: bool,
    pub(crate) legend: bool,
    pub(crate) stacked: bool,
    pub(crate) calendar: bool,
    pub(crate) theme: Theme,
    pub(crate) marks: Vec<Mark>,
}

impl Default for Chart {
    fn default() -> Self {
        Self {
            width: 640,
            height: 320,
            title: String::new(),
            alt: String::new(),
            x: Axis::new(),
            y: Axis::new(),
            axes: true,
            legend: true,
            stacked: false,
            calendar: false,
            theme: Theme::light(),
            marks: Vec::new(),
        }
    }
}

impl Chart {
    /// An empty chart, 640 × 320 pixels.
    pub fn new() -> Self {
        Self::default()
    }

    /// A sparkline: a small line, 120 × 32 pixels, with no axes, from plain
    /// values in order.
    ///
    /// ```
    /// use tickline::Chart;
    ///
    /// let svg = Chart::sparkline([100.0, 102.5, 102.5, 107.5]).to_svg();
    /// # assert!(svg.contains("tl-line"));
    /// ```
    pub fn sparkline<I>(values: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<Value>,
    {
        let points = values.into_iter().map(Into::into).enumerate();
        Self::new()
            .size(120, 32)
            .axes(false)
            .mark(Line::new(points).area().end())
    }

    /// A calendar: one cell per day, in columns of Monday weeks, shaded by
    /// each day's value. Values on the same day add up.
    ///
    /// The calendar runs from the first day to the last day of its data,
    /// including any [`Dot`](crate::Dot) marks you add, which mark their days
    /// with a symbol. It draws no other marks: their points count in
    /// [`Scene::skipped`]. The y axis's label, unit and format describe the
    /// values. Days more than about five years (1,830 days) before the last are
    /// left out.
    ///
    /// The cells are square, so a long calendar needs less height than a short
    /// one. The scene is only as high as they need, up to the chart's height.
    ///
    /// ```
    /// use tickline::{Axis, Chart, Dot, Symbol, Time};
    ///
    /// let sets = [(Time::ymd(2026, 1, 5), 18), (Time::ymd(2026, 1, 7), 22)];
    /// let runs = [(Time::ymd(2026, 1, 6), 5.2)];
    /// let scene = Chart::calendar(sets)
    ///     .y(Axis::new().label("Sets"))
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
            height: 168,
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

    /// The chart's title. It is drawn at the top, and names the chart for
    /// screen readers.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Names the chart for screen readers, in place of the title, and draws
    /// nothing. For a chart whose title is a heading on the page around it.
    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.alt = alt.into();
        self
    }

    /// The x axis.
    pub fn x(mut self, axis: Axis) -> Self {
        self.x = axis;
        self
    }

    /// The y axis.
    pub fn y(mut self, axis: Axis) -> Self {
        self.y = axis;
        self
    }

    /// Whether to draw the axes: the grid, the labels, and the names of axes
    /// and rules. On unless you say. The title and the legend stay.
    pub fn axes(mut self, axes: bool) -> Self {
        self.axes = axes;
        self
    }

    /// Whether to draw a legend when several series have names. On unless you
    /// say.
    pub fn legend(mut self, legend: bool) -> Self {
        self.legend = legend;
        self
    }

    /// Stacks the bars of several series, so each slot shows its total.
    /// Values below zero stack downwards. Only bars stack for now; a later
    /// version may stack lines with an [`area`](Line::area) too.
    pub fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }

    /// The colours to draw in. [`Theme::light`] unless you say.
    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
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

    /// Lays the chart out and writes it as an SVG document.
    #[must_use]
    pub fn to_svg(&self) -> String {
        self.scene().to_svg()
    }

    /// Lays the chart out and writes it as JSON.
    #[must_use]
    pub fn to_json(&self) -> String {
        self.scene().to_json()
    }

    /// What names the chart: its alternative, or else its title.
    pub(crate) fn heading(&self) -> String {
        if self.alt.is_empty() {
            self.title.clone()
        } else {
            self.alt.clone()
        }
    }
}
