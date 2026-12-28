//! The finished chart: shapes, a hit index, and a description.

use crate::Theme;

/// A finished chart: positioned shapes, the points a pointer or the keyboard
/// can land on, and the words a screen reader needs.
///
/// Coordinates are whole hundredths of a pixel from the top left, so `150`
/// is 1.5 px. Sizes ([`width`](Scene::width), [`height`](Scene::height),
/// [`font_size`](Scene::font_size)) are whole pixels.
///
/// Draw the [`items`](Scene::items) in order, with [`Theme::paint`] for their
/// colours. A host that handles the pointer finds the nearest point with
/// [`Scene::nearest`]; one that handles the keyboard moves through
/// [`points`](Scene::points) in order. The same points are the rows of a table
/// view, with [`x_label`](Scene::x_label) and [`y_label`](Scene::y_label) as
/// its headings.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Scene {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The font size labels were measured at, in pixels.
    pub font_size: u32,
    /// The font labels were measured in, as a CSS `font-family`.
    pub font_family: String,
    /// The colours that [`Item::fill`] and [`Item::stroke`] stand for.
    pub theme: Theme,
    /// The plot area: inside the axes, where the marks are.
    pub plot: Rect,
    /// The shapes, in paint order.
    pub items: Vec<Item>,
    /// Every drawn data point, in reading order: left to right, or top to
    /// bottom when the chart is [`horizontal`](Scene::horizontal).
    pub points: Vec<Datum>,
    /// Whether the chart reads down instead of across, as horizontal bars do.
    pub horizontal: bool,
    /// Series names by [`Datum::series`]. Empty for an unnamed lone series.
    pub series: Vec<String>,
    /// What names the chart: its [`alt`](crate::Chart::alt), or else its title.
    pub title: String,
    /// What the chart shows, in a few sentences.
    pub summary: String,
    /// The heading of the x values in a table: the x axis's name, or what it
    /// holds, such as "Date".
    pub x_label: String,
    /// The heading of the y values in a table: the y axis's name, or what it
    /// holds, such as "Value".
    pub y_label: String,
    /// How many data points could not be drawn: not finite, at or below zero
    /// on a log axis, or not one of the categories. The summary says so too.
    pub skipped: usize,
}

/// A shape, and how to paint it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Item {
    /// Space-separated CSS classes, such as `tl-line tl-series-0 squat`.
    pub class: String,
    /// What to draw.
    pub shape: Shape,
    /// The colour inside, if it is filled.
    pub fill: Option<Paint>,
    /// The colour of its line or outline, if it has one. Text is drawn over
    /// its outline.
    pub stroke: Option<Paint>,
    /// The width of the stroke, in hundredths of a pixel.
    pub stroke_width: i32,
    /// Whether the stroke is dashed: 4 pixels on, 4 off.
    pub dashed: bool,
    /// How solid the item is, in percent: at its top, and at its bottom. It
    /// fades evenly between the two.
    pub opacity: [u8; 2],
    /// Whether it fades from left to right, instead of from top to bottom.
    pub sideways: bool,
}

/// What an [`Item`] is painted with. A [`Theme`] says which colour that is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Paint {
    /// [`Theme::ink`].
    Ink,
    /// [`Theme::muted`].
    Muted,
    /// [`Theme::grid`].
    Grid,
    /// [`Theme::surface`].
    Surface,
    /// The colour of a series, by its index in [`Scene::series`]. See
    /// [`Theme::series`].
    Series(usize),
    /// A calendar's shade, from 0 for an empty day. See [`Theme::levels`].
    Level(usize),
    /// A CSS colour a mark was given.
    Color(String),
}

impl Theme {
    /// The CSS colour a [`Paint`] stands for.
    #[must_use]
    pub fn paint<'a>(&'a self, paint: &'a Paint) -> &'a str {
        let nth = |colours: &'a [String], i: usize| {
            (colours.get(i % colours.len().max(1))).map_or(self.ink.as_str(), String::as_str)
        };
        match paint {
            Paint::Ink => &self.ink,
            Paint::Muted => &self.muted,
            Paint::Grid => &self.grid,
            Paint::Surface => &self.surface,
            Paint::Series(i) => nth(&self.series, *i),
            Paint::Level(i) => nth(&self.levels, *i),
            Paint::Color(colour) => colour,
        }
    }
}

/// Something to draw. Coordinates are hundredths of a pixel.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shape {
    /// An open polyline through the points, with round ends and corners:
    /// lines, rules, grid and axes. A smooth curve is many short steps.
    Line(Vec<[i32; 2]>),
    /// A closed polygon: areas and marker symbols.
    Polygon(Vec<[i32; 2]>),
    /// A rectangle: bars, calendar days and legend swatches.
    #[non_exhaustive]
    Rect {
        /// Where it is.
        rect: Rect,
        /// The radius of each corner, clockwise from the top left.
        radii: [i32; 4],
    },
    /// A circle: round markers.
    #[non_exhaustive]
    Circle {
        /// Centre x.
        x: i32,
        /// Centre y.
        y: i32,
        /// Radius.
        r: i32,
    },
    /// A label, with `y` on its baseline.
    #[non_exhaustive]
    Text {
        /// Where the text is anchored.
        x: i32,
        /// The baseline.
        y: i32,
        /// Which part of the text sits at `x`.
        anchor: Anchor,
        /// The font size, in pixels.
        size: u32,
        /// Whether it is set in a semibold weight.
        bold: bool,
        /// The words.
        text: String,
    },
}

/// A rectangle with its top left at `(x, y)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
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
#[non_exhaustive]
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
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Datum {
    /// Position on screen, in hundredths of a pixel.
    pub x: i32,
    /// Position on screen, in hundredths of a pixel.
    pub y: i32,
    /// Its series: an index into [`Scene::series`].
    pub series: usize,
    /// Its place in the data its mark was given, from 0. A calendar's day,
    /// which can add up several, counts days from the first.
    pub row: usize,
    /// Its x value as the x axis writes it.
    pub x_text: String,
    /// Its y value as the y axis writes it.
    pub y_text: String,
}

impl Scene {
    /// The point a pointer at `(x, y)` snaps to: the nearest across, and of
    /// those, the nearest up or down; the top one where several meet. The
    /// other way round when the chart is [`horizontal`](Scene::horizontal).
    /// `None` when there are no points. The pointer is in hundredths of a
    /// pixel, as everything in the scene is.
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
        let (to, off) = if self.horizontal { (y, x) } else { (x, y) };
        let (to, off) = (i64::from(to), i64::from(off));
        let main = |d: &Datum| i64::from(if self.horizontal { d.y } else { d.x });
        let cross = |d: &Datum| i64::from(if self.horizontal { d.x } else { d.y });

        let after = self.points.partition_point(|d| main(d) < to);
        let gap = |d: &Datum| (main(d) - to).abs();
        let best = [after.checked_sub(1), Some(after)]
            .into_iter()
            .flatten()
            .filter_map(|i| self.points.get(i))
            .map(gap)
            .min()?;
        let start = self.points.partition_point(|d| main(d) < to - best);
        let end = self.points.partition_point(|d| main(d) <= to + best);
        self.points[start..end]
            .iter()
            .rev()
            .filter(|d| gap(d) == best)
            .min_by_key(|d| (cross(d) - off).abs())
    }

    /// The words for a point, for its accessible label: "Squat, 5 Jan 2026:
    /// 140", or "5 Jan 2026: 140" when its series has no name.
    #[must_use]
    pub fn label(&self, point: &Datum) -> String {
        let (at, value) = if self.horizontal {
            (&point.y_text, &point.x_text)
        } else {
            (&point.x_text, &point.y_text)
        };
        match self.series.get(point.series).filter(|n| !n.is_empty()) {
            Some(name) => format!("{name}, {at}: {value}"),
            None => format!("{at}: {value}"),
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
    fn new(class: impl Into<String>, shape: Shape) -> Self {
        Self {
            class: class.into(),
            shape,
            fill: None,
            stroke: None,
            stroke_width: 0,
            dashed: false,
            opacity: [100; 2],
            sideways: false,
        }
    }

    pub(crate) fn filled(class: impl Into<String>, shape: Shape, fill: Paint) -> Self {
        Self {
            fill: Some(fill),
            ..Self::new(class, shape)
        }
    }

    /// A line `width` pixels wide.
    pub(crate) fn line(
        class: impl Into<String>,
        points: Vec<[i32; 2]>,
        stroke: Paint,
        width: f64,
    ) -> Self {
        Self::new(class, Shape::Line(points)).outlined(stroke, width)
    }

    pub(crate) fn outlined(mut self, stroke: Paint, width: f64) -> Self {
        self.stroke = Some(stroke);
        self.stroke_width = units(width);
        self
    }

    pub(crate) fn dashed(mut self) -> Self {
        self.dashed = true;
        self
    }

    pub(crate) fn opacity(mut self, opacity: u8) -> Self {
        self.opacity = [opacity; 2];
        self
    }

    pub(crate) fn fade(mut self, opacity: [u8; 2], sideways: bool) -> Self {
        self.opacity = opacity;
        self.sideways = sideways;
        self
    }
}

/// How the words of a chart are set.
#[derive(Clone, Copy)]
pub(crate) struct Type {
    pub(crate) class: &'static str,
    pub(crate) size: u32,
    pub(crate) bold: bool,
}

impl Type {
    pub(crate) fn plain(class: &'static str, size: u32) -> Self {
        Self {
            class,
            size,
            bold: false,
        }
    }

    pub(crate) fn at(
        self,
        x: f64,
        y: f64,
        anchor: Anchor,
        text: impl Into<String>,
        fill: Paint,
    ) -> Item {
        let shape = Shape::Text {
            x: units(x),
            y: units(y),
            anchor,
            size: self.size,
            bold: self.bold,
            text: text.into(),
        };
        Item::filled(self.class, shape, fill)
    }
}

/// The classes of a mark's shapes: its kind, its series, and its own.
pub(crate) fn class(kind: &str, series: Option<usize>, own: &str) -> String {
    let mut class = format!("tl-{kind}");
    if let Some(i) = series {
        class.push_str(" tl-series-");
        class.push_str(&i.to_string());
    }
    if !own.is_empty() {
        class.push(' ');
        class.push_str(own);
    }
    class
}
