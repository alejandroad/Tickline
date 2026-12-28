//! Marks: the layers a chart draws its data with.

use crate::scene::{Shape, pt, units};
use crate::value::Data;
use crate::{IntoPoint, Value};

/// A layer of a chart: a [`Line`], [`Dot`], [`Bar`] or [`Rule`], ready for
/// [`Chart::mark`](crate::Chart::mark).
#[derive(Clone, Debug)]
pub struct Mark {
    pub(crate) geom: Geom,
    pub(crate) data: Data,
    pub(crate) name: String,
    pub(crate) class: String,
    pub(crate) color: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Geom {
    Line {
        curve: Curve,
        area: bool,
        dots: bool,
        /// A dot on the last point, as sparklines have.
        end: bool,
    },
    Dot {
        symbol: Symbol,
        radius: f64,
    },
    Bar {
        values: bool,
    },
    Rule {
        vertical: bool,
    },
    /// A calendar's days; only [`Chart::calendar`](crate::Chart::calendar) makes them.
    Cell,
}

/// How a line gets from point to point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Curve {
    Straight,
    Step,
    Smooth,
}

impl Mark {
    pub(crate) fn new<I>(geom: Geom, data: I) -> Self
    where
        I: IntoIterator,
        I::Item: IntoPoint,
    {
        Self {
            geom,
            data: Data::new(data),
            name: String::new(),
            class: String::new(),
            color: None,
        }
    }

    pub(crate) fn is_rule(&self) -> bool {
        matches!(self.geom, Geom::Rule { .. })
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
            /// Names the mark. A rule's name is written at its end. Other marks
            /// with the same name are one series: they share a colour, an entry
            /// in the legend and their points' names. One without a name is a
            /// series of its own.
            pub fn name(mut self, name: impl Into<String>) -> Self {
                self.0.name = name.into();
                self
            }

            /// Draws the mark in this CSS colour, such as `#ff5fa2`, instead
            /// of its series' colour from the [`Theme`](crate::Theme), or a
            /// rule's [`ink`](crate::Theme::ink).
            pub fn color(mut self, color: impl Into<String>) -> Self {
                self.0.color = Some(color.into());
                self
            }

            /// Adds CSS classes to the mark's shapes, for your stylesheet.
            pub fn class(mut self, class: impl AsRef<str>) -> Self {
                if !self.0.class.is_empty() {
                    self.0.class.push(' ');
                }
                self.0.class.push_str(class.as_ref());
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
/// The line breaks where a value is missing: `None`, NaN or an infinity. With
/// more points than its width can show, it keeps the first, lowest, highest
/// and last of each pixel column, so it looks the same and stays small.
///
/// ```
/// use tickline::{Chart, Line};
///
/// let chart = Chart::new().mark(Line::new([(1, 3), (2, 5), (3, 4)]).smooth().area().dots());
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
        let geom = Geom::Line {
            curve: Curve::Straight,
            area: false,
            dots: false,
            end: false,
        };
        Self(Mark::new(geom, data))
    }

    /// Curves the line through every point. It never rises above or dips
    /// below the two points it joins, so it shows no value the data lacks.
    pub fn smooth(mut self) -> Self {
        self.set(|curve, _, _, _| *curve = Curve::Smooth);
        self
    }

    /// Steps from point to point: across, then up or down. For values that
    /// hold until they change, such as a best result.
    pub fn step(mut self) -> Self {
        self.set(|curve, _, _, _| *curve = Curve::Step);
        self
    }

    /// Fills the space under the line with its colour, fading out downwards.
    pub fn area(mut self) -> Self {
        self.set(|_, area, _, _| *area = true);
        self
    }

    /// Marks each point with a dot, unless there are too many to tell apart.
    pub fn dots(mut self) -> Self {
        self.set(|_, _, dots, _| *dots = true);
        self
    }

    pub(crate) fn end(mut self) -> Self {
        self.set(|_, _, _, end| *end = true);
        self
    }

    fn set(&mut self, change: impl FnOnce(&mut Curve, &mut bool, &mut bool, &mut bool)) {
        if let Geom::Line {
            curve,
            area,
            dots,
            end,
        } = &mut self.0.geom
        {
            change(curve, area, dots, end);
        }
    }
}

common!(Line);

/// A marker at each point.
///
/// Give each series its own [`symbol`](Dot::symbol), so the chart does not rely
/// on colour alone.
///
/// ```
/// use tickline::{Chart, Dot, Symbol};
///
/// let records = Dot::new([(3, 140.0)]).symbol(Symbol::Shield).name("Record");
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
                radius: 4.5,
            },
            data,
        ))
    }

    /// The marker's shape. A circle unless you say.
    pub fn symbol(mut self, symbol: Symbol) -> Self {
        if let Geom::Dot { symbol: old, .. } = &mut self.0.geom {
            *old = symbol;
        }
        self
    }

    /// The marker's radius in pixels. 4.5 unless you say.
    pub fn radius(mut self, radius: f64) -> Self {
        if let Geom::Dot { radius: old, .. } = &mut self.0.geom {
            if radius.is_finite() {
                *old = radius.clamp(0.5, 100.0);
            }
        }
        self
    }
}

common!(Dot);

/// A bar from zero to each point's value.
///
/// Zero is on the axis unless you fix its ends or make it logarithmic, so a
/// bar's length means its value. Bars stand up, unless their categories are on
/// y: then they lie down, which suits long names and long lists. Several series
/// share each slot side by side, or on top of each other with
/// [`Chart::stacked`](crate::Chart::stacked). Two bars of one series in the
/// same slot cover each other: add their values up first.
///
/// ```
/// use tickline::{Bar, Chart};
///
/// let standing = Chart::new().mark(Bar::new([("Squat", 140), ("Bench", 95)]));
/// let lying = Chart::new().mark(Bar::new([(140, "Back squat"), (95, "Bench press")]).values());
/// # let _ = (standing.scene(), lying.scene());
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
        Self(Mark::new(Geom::Bar { values: false }, data))
    }

    /// Writes each bar's value at its end, when there is room for them all.
    /// Bars that are [stacked](crate::Chart::stacked) do not show theirs.
    pub fn values(mut self) -> Self {
        self.0.geom = Geom::Bar { values: true };
        self
    }
}

common!(Bar);

/// A dashed line across the plot, such as a goal. Its name is written on it.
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
    /// A vertical line at `x`: a number, a time or a category.
    pub fn x(x: impl Into<Value>) -> Self {
        Self(Mark::new(Geom::Rule { vertical: true }, [(x.into(), 0)]))
    }

    /// A horizontal line at `y`: a number, a time or a category.
    pub fn y(y: impl Into<Value>) -> Self {
        Self(Mark::new(Geom::Rule { vertical: false }, [(0, y.into())]))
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
