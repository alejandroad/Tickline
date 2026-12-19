//! The finished chart: shapes, a hit index, and a description.

use std::fmt::Write;

/// A finished chart: positioned shapes, the points a pointer or the keyboard
/// can land on, and the words a screen reader needs.
///
/// Coordinates are whole hundredths of a pixel from the top left, so `150`
/// is 1.5 px. Sizes ([`width`](Scene::width), [`height`](Scene::height),
/// [`font_size`](Scene::font_size)) are whole pixels.
///
/// Draw the [`items`](Scene::items) in order. A host that handles the pointer
/// finds the nearest point with [`Scene::nearest`]; one that handles the
/// keyboard moves through [`points`](Scene::points) in order. The same points
/// are the rows of a table view, with [`x_label`](Scene::x_label) and
/// [`y_label`](Scene::y_label) as its headings.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Scene {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The font size labels were measured at, in pixels.
    pub font_size: u32,
    /// The plot area: inside the axes, where the marks are.
    pub plot: Rect,
    /// The shapes, in paint order.
    pub items: Vec<Item>,
    /// Every drawn data point, sorted by x and then y.
    pub points: Vec<Datum>,
    /// Series names by [`Datum::series`]. Empty for an unnamed lone series.
    pub series: Vec<String>,
    /// The chart's title, if it was given one.
    pub title: String,
    /// What the chart shows, in a few sentences.
    pub summary: String,
    /// The x axis's name: the heading of the table's first value column.
    pub x_label: String,
    /// The y axis's name: the heading of the table's second value column.
    pub y_label: String,
    /// How many data points could not be drawn: not finite, at or below zero
    /// on a log scale, or not a band's index.
    pub skipped: usize,
}

/// A shape and the CSS classes that style it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Item {
    /// Space-separated CSS classes, such as `tl-line tl-series-0 squat`.
    pub class: String,
    /// What to draw.
    pub shape: Shape,
}

/// Something to draw. Coordinates are hundredths of a pixel.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shape {
    /// An open polyline through the points: lines, rules, grid and axes.
    Line(Vec<[i32; 2]>),
    /// A closed, filled polygon: marker symbols.
    Polygon(Vec<[i32; 2]>),
    /// A filled rectangle: bars and calendar days.
    Rect(Rect),
    /// A filled circle: round markers.
    Circle {
        /// Centre x.
        x: i32,
        /// Centre y.
        y: i32,
        /// Radius.
        r: i32,
    },
    /// A label, with `y` on its baseline.
    Text {
        /// Where the text is anchored.
        x: i32,
        /// The baseline.
        y: i32,
        /// Which part of the text sits at `x`.
        anchor: Anchor,
        /// The words.
        text: String,
    },
}

/// A rectangle with its top left at `(x, y)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Rect {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub w: i32,
    /// Height.
    pub h: i32,
}

/// Which part of a label sits at its `x`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Anchor {
    /// The start of the text.
    #[default]
    Start,
    /// The middle of the text.
    Middle,
    /// The end of the text.
    End,
}

/// A drawn data point: where it is, and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Datum {
    /// Position on screen, in hundredths of a pixel.
    pub x: i32,
    /// Position on screen, in hundredths of a pixel.
    pub y: i32,
    /// The index of its mark in the chart, and of its name in
    /// [`Scene::series`].
    pub series: usize,
    /// Its x value as the x axis formats it.
    pub x_text: String,
    /// Its y value as the y axis formats it.
    pub y_text: String,
}

impl Scene {
    /// The point a crosshair at `(x, y)` snaps to: the nearest in x, and of
    /// those, the nearest in y. `None` when there are no points.
    ///
    /// ```
    /// use tickline::{Chart, Line};
    ///
    /// let scene = Chart::new().mark(Line::new([(0, 1.0), (10, 2.0)])).scene();
    /// let left = scene.plot.x;
    /// assert_eq!(scene.nearest(left, 0).unwrap().x_text, "0");
    /// ```
    #[must_use]
    pub fn nearest(&self, x: i32, y: i32) -> Option<&Datum> {
        let after = self.points.partition_point(|d| d.x < x);
        let gap = |d: &Datum| (i64::from(d.x) - i64::from(x)).abs();
        let best = [after.checked_sub(1), Some(after)]
            .into_iter()
            .flatten()
            .filter_map(|i| self.points.get(i))
            .map(gap)
            .min()?;
        let from = self
            .points
            .partition_point(|d| i64::from(d.x) < i64::from(x) - best);
        let to = self
            .points
            .partition_point(|d| i64::from(d.x) <= i64::from(x) + best);
        self.points[from..to]
            .iter()
            .filter(|d| gap(d) == best)
            .min_by_key(|d| (i64::from(d.y) - i64::from(y)).abs())
    }

    /// The words for a point, for its accessible label: "Squat, 5 Jan 2026:
    /// 140", or "5 Jan 2026: 140" when its series has no name.
    #[must_use]
    pub fn label(&self, point: &Datum) -> String {
        match self
            .series
            .get(point.series)
            .filter(|name| !name.is_empty())
        {
            Some(name) => format!("{name}, {}: {}", point.x_text, point.y_text),
            None => format!("{}: {}", point.x_text, point.y_text),
        }
    }
}

/// Pixels to scene units, saturating so extreme data stays well inside `i32`.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn units(px: f64) -> i32 {
    if px.is_nan() {
        0
    } else {
        (px * 100.0).round().clamp(-1e9, 1e9) as i32
    }
}

pub(crate) fn pt(x: f64, y: f64) -> [i32; 2] {
    [units(x), units(y)]
}

/// The rectangle between two corners, in pixels.
pub(crate) fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Rect {
    let (l, r) = (units(x0.min(x1)), units(x0.max(x1)));
    let (t, b) = (units(y0.min(y1)), units(y0.max(y1)));
    Rect {
        x: l,
        y: t,
        w: r - l,
        h: b - t,
    }
}

impl Item {
    pub(crate) fn new(class: impl Into<String>, shape: Shape) -> Self {
        Self {
            class: class.into(),
            shape,
        }
    }

    pub(crate) fn text(
        class: &str,
        x: f64,
        y: f64,
        anchor: Anchor,
        text: impl Into<String>,
    ) -> Self {
        Self::new(
            class,
            Shape::Text {
                x: units(x),
                y: units(y),
                anchor,
                text: text.into(),
            },
        )
    }

    pub(crate) fn line(class: &str, points: &[[f64; 2]]) -> Self {
        Self::new(
            class,
            Shape::Line(points.iter().map(|p| pt(p[0], p[1])).collect()),
        )
    }
}

/// The classes of a mark's shapes: its kind, its series, and its role.
pub(crate) fn class(kind: &str, series: Option<usize>, role: Option<&str>) -> String {
    let mut class = format!("tl-{kind}");
    if let Some(i) = series {
        let _ = write!(class, " tl-series-{i}");
    }
    if let Some(role) = role.filter(|r| !r.is_empty()) {
        class.push(' ');
        class.push_str(role);
    }
    class
}
