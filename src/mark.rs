//! Marks: the layers a chart draws its data with.

use crate::scene::{Shape, pt, units};
use crate::value::points;
use crate::{IntoPoint, Value};

/// A layer of a chart: a [`Line`], [`Dot`], [`Bar`] or [`Rule`], ready for
/// [`Chart::mark`](crate::Chart::mark).
#[derive(Clone, Debug)]
pub struct Mark {
    pub(crate) geom: Geom,
    pub(crate) points: Vec<[f64; 2]>,
    pub(crate) time: bool,
    pub(crate) name: Option<String>,
    pub(crate) role: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Geom {
    Line {
        step: bool,
    },
    Dot {
        symbol: Symbol,
        radius: f64,
    },
    Bar,
    Rule {
        vertical: bool,
        at: f64,
    },
    /// A calendar's days; only [`Chart::calendar`](crate::Chart::calendar) makes them.
    Cell,
}

impl Mark {
    pub(crate) fn new<I>(geom: Geom, data: I) -> Self
    where
        I: IntoIterator,
        I::Item: IntoPoint,
    {
        let (points, time) = points(data);
        Self {
            geom,
            points,
            time,
            name: None,
            role: None,
        }
    }

    /// Whether the mark draws data points, as opposed to a rule.
    pub(crate) fn is_data(&self) -> bool {
        !matches!(self.geom, Geom::Rule { .. })
    }
}

/// The methods every mark shares.
macro_rules! common {
    ($mark:ident) => {
        impl $mark {
            /// Names the series. The name starts each point's label and the
            /// table's series column, and appears in the summary.
            pub fn name(mut self, name: impl Into<String>) -> Self {
                self.0.name = Some(name.into());
                self
            }

            /// Adds CSS classes to the mark's shapes, such as `medal-gold`.
            /// Tickline puts no colours in a scene; your stylesheet does.
            pub fn role(mut self, role: impl Into<String>) -> Self {
                self.0.role = Some(role.into());
                self
            }
        }

        impl From<$mark> for Mark {
            fn from(mark: $mark) -> Mark {
                mark.0
            }
        }
    };
}

/// A line through the points, in x order.
///
/// A line with more points than its width can show keeps the first, lowest,
/// highest and last point of each pixel column, so it looks the same and
/// stays small.
///
/// ```
/// use tickline::{Chart, Line};
///
/// let chart = Chart::new().mark(Line::new([(1, 3.0), (2, 5.0), (3, 4.0)]).step());
/// # let _ = chart.scene();
/// ```
#[derive(Clone, Debug)]
#[must_use]
pub struct Line(Mark);

impl Line {
    /// A line through `data`: `(x, y)` tuples or `[x, y]` arrays.
    pub fn new<I>(data: I) -> Self
    where
        I: IntoIterator,
        I::Item: IntoPoint,
    {
        Self(Mark::new(Geom::Line { step: false }, data))
    }

    /// Steps from point to point: across, then up or down. For values that
    /// hold until they change, such as a best result.
    pub fn step(mut self) -> Self {
        self.0.geom = Geom::Line { step: true };
        self
    }
}

common!(Line);

/// A marker at each point.
///
/// Markers differ by shape as well as colour, so a chart never relies on
/// colour alone.
///
/// ```
/// use tickline::{Chart, Dot, Symbol};
///
/// let records = Dot::new([(3, 140.0)]).symbol(Symbol::Shield).name("Record").role("medal-gold");
/// # let _ = Chart::new().mark(records).scene();
/// ```
#[derive(Clone, Debug)]
#[must_use]
pub struct Dot(Mark);

impl Dot {
    /// A marker at each point of `data`.
    pub fn new<I>(data: I) -> Self
    where
        I: IntoIterator,
        I::Item: IntoPoint,
    {
        Self(Mark::new(
            Geom::Dot {
                symbol: Symbol::Circle,
                radius: 4.0,
            },
            data,
        ))
    }

    /// The marker's shape. A circle unless you say.
    pub fn symbol(mut self, symbol: Symbol) -> Self {
        if let Geom::Dot { radius, .. } = self.0.geom {
            self.0.geom = Geom::Dot { symbol, radius };
        }
        self
    }

    /// The marker's radius in pixels. 4 unless you say.
    pub fn radius(mut self, radius: f64) -> Self {
        if let Geom::Dot { symbol, .. } = self.0.geom {
            let radius = if radius.is_finite() {
                radius.clamp(0.0, 100.0)
            } else {
                4.0
            };
            self.0.geom = Geom::Dot { symbol, radius };
        }
        self
    }
}

common!(Dot);

/// A bar from zero to each point's y.
///
/// Bars sit in their band on a [band scale](crate::Scale::band), and
/// otherwise take most of the space to their nearest neighbour. Including a
/// bar puts zero in the y domain.
///
/// ```
/// use tickline::{Bar, Chart, Time};
///
/// let weekly = [(Time::ymd(2026, 1, 5), 12_400), (Time::ymd(2026, 1, 12), 13_150)];
/// # let _ = Chart::new().mark(Bar::new(weekly)).scene();
/// ```
#[derive(Clone, Debug)]
#[must_use]
pub struct Bar(Mark);

impl Bar {
    /// A bar for each point of `data`.
    pub fn new<I>(data: I) -> Self
    where
        I: IntoIterator,
        I::Item: IntoPoint,
    {
        Self(Mark::new(Geom::Bar, data))
    }
}

common!(Bar);

/// A reference line across the plot, such as a target.
///
/// ```
/// use tickline::{Chart, Line, Rule};
///
/// let chart = Chart::new()
///     .mark(Line::new([(1, 90.0), (2, 96.0)]))
///     .mark(Rule::y(100).name("Goal"));
/// # let _ = chart.scene();
/// ```
#[derive(Clone, Debug)]
#[must_use]
pub struct Rule(Mark);

impl Rule {
    /// A vertical line at `x`.
    pub fn x<V: Value>(x: V) -> Self {
        Self::at(true, x.to_f64(), V::TIME)
    }

    /// A horizontal line at `y`.
    pub fn y<V: Value>(y: V) -> Self {
        Self::at(false, y.to_f64(), false)
    }

    fn at(vertical: bool, at: f64, time: bool) -> Self {
        let geom = Geom::Rule { vertical, at };
        Self(Mark {
            geom,
            points: Vec::new(),
            time,
            name: None,
            role: None,
        })
    }
}

common!(Rule);

/// The shape of a [`Dot`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Symbol {
    /// A circle.
    #[default]
    Circle,
    /// A square.
    Square,
    /// A square on its corner.
    Diamond,
    /// A triangle, point up.
    Triangle,
    /// A hexagon, point up.
    Hexagon,
    /// A shield: flat top, pointed bottom.
    Shield,
}

impl Symbol {
    /// The symbol centred on `c`, `r` pixels in radius.
    pub(crate) fn shape(self, c: [f64; 2], r: f64) -> Shape {
        const SQUARE: [[f64; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        const DIAMOND: [[f64; 2]; 4] = [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]];
        const TRIANGLE: [[f64; 2]; 3] = [[0.0, -1.0], [0.866, 0.5], [-0.866, 0.5]];
        const HEXAGON: [[f64; 2]; 6] = [
            [0.0, -1.0],
            [0.866, -0.5],
            [0.866, 0.5],
            [0.0, 1.0],
            [-0.866, 0.5],
            [-0.866, -0.5],
        ];
        const SHIELD: [[f64; 2]; 5] = [
            [-0.9, -1.0],
            [0.9, -1.0],
            [0.9, 0.15],
            [0.0, 1.05],
            [-0.9, 0.15],
        ];
        let polygon = |unit: &[[f64; 2]], scale: f64| {
            Shape::Polygon(
                unit.iter()
                    .map(|p| pt(c[0] + p[0] * scale, c[1] + p[1] * scale))
                    .collect(),
            )
        };
        // Sizes are chosen so every symbol looks about as big as the circle.
        match self {
            Symbol::Circle => Shape::Circle {
                x: units(c[0]),
                y: units(c[1]),
                r: units(r),
            },
            Symbol::Square => polygon(&SQUARE, r * 0.89),
            Symbol::Diamond => polygon(&DIAMOND, r * 1.25),
            Symbol::Triangle => polygon(&TRIANGLE, r * 1.35),
            Symbol::Hexagon => polygon(&HEXAGON, r * 1.1),
            Symbol::Shield => polygon(&SHIELD, r * 1.1),
        }
    }
}
