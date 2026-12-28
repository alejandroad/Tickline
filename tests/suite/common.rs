//! What the tests share: questions to ask a scene, exact text metrics, and
//! seeded random numbers.

use tickline::{
    Anchor, Axis, Bar, Chart, Dot, Item, Line, Rect, Rule, Scene, Shape, Symbol, TextMetrics, Time,
};

/// A font where every character is 0.6 em wide, so tests know each label's
/// exact width.
#[derive(Clone, Copy, Debug)]
pub struct Mono(pub u32);

impl TextMetrics for Mono {
    fn width(&self, text: &str) -> f64 {
        length(text) * 0.6 * f64::from(self.0)
    }

    fn size(&self) -> u32 {
        self.0
    }
}

/// How many characters a text has.
#[allow(clippy::cast_precision_loss)]
fn length(text: &str) -> f64 {
    text.chars().count() as f64
}

/// The Monday of a week of 2026, from 0.
pub fn week(n: u32) -> Time {
    Time::ymd(2026, 1, 5 + n * 7)
}

/// Scene units as pixels.
pub fn px(units: i32) -> f64 {
    f64::from(units) / 100.0
}

/// Whether an item has a class, which may be one of several.
pub fn has(item: &Item, class: &str) -> bool {
    item.class.split(' ').any(|c| c == class)
}

/// The items with a class, in paint order.
pub fn items<'a>(scene: &'a Scene, class: &str) -> Vec<&'a Item> {
    scene.items.iter().filter(|i| has(i, class)).collect()
}

/// The words of every label with a class.
pub fn texts<'a>(scene: &'a Scene, class: &str) -> Vec<&'a str> {
    (items(scene, class).into_iter())
        .filter_map(|i| match &i.shape {
            Shape::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The rectangles with a class.
pub fn rects(scene: &Scene, class: &str) -> Vec<Rect> {
    (items(scene, class).into_iter())
        .filter_map(|i| match i.shape {
            Shape::Rect { rect, .. } => Some(rect),
            _ => None,
        })
        .collect()
}

/// Every coordinate and extent of a scene's shapes.
pub fn coordinates(scene: &Scene) -> Vec<i32> {
    let of = |item: &Item| match &item.shape {
        Shape::Line(points) | Shape::Polygon(points) => points.concat(),
        Shape::Rect { rect: r, .. } => vec![r.x, r.y, r.w, r.h],
        Shape::Circle { x, y, r, .. } => vec![*x, *y, *r],
        Shape::Text { x, y, .. } => vec![*x, *y],
        other => panic!("a new shape: {other:?}"),
    };
    scene.items.iter().flat_map(of).collect()
}

/// Which corners of each rectangle with a class are round, clockwise from
/// the top left.
pub fn rounded(scene: &Scene, class: &str) -> Vec<[bool; 4]> {
    (items(scene, class).iter())
        .map(|item| match item.shape {
            Shape::Rect { radii, .. } => radii.map(|r| r > 0),
            ref other => panic!("{other:?} is not a rectangle"),
        })
        .collect()
}

/// The corners of a line or a polygon.
pub fn corners(item: &Item) -> &[[i32; 2]] {
    match &item.shape {
        Shape::Line(points) | Shape::Polygon(points) => points,
        other => panic!("{other:?} has no corners"),
    }
}

/// The corners of every line with a class.
pub fn lines<'a>(scene: &'a Scene, class: &str) -> Vec<&'a [[i32; 2]]> {
    (items(scene, class).into_iter())
        .filter(|i| matches!(i.shape, Shape::Line(_)))
        .map(corners)
        .collect()
}

/// A label's words, and the box they fill in pixels.
#[derive(Clone, Debug)]
pub struct Label {
    pub class: String,
    pub text: String,
    /// The left, top, right and bottom.
    pub bounds: [f64; 4],
}

impl Label {
    pub fn middle(&self) -> [f64; 2] {
        let [left, top, right, bottom] = self.bounds;
        [left.midpoint(right), top.midpoint(bottom)]
    }

    /// How far two labels run into each other, in pixels: the lesser of
    /// across and down.
    pub fn overlap(&self, other: &Label) -> f64 {
        overlap(self.bounds, other.bounds)
    }
}

/// How far two boxes run into each other: the lesser of across and down.
pub fn overlap(a: [f64; 4], b: [f64; 4]) -> f64 {
    let along = |i: usize| a[i + 2].min(b[i + 2]) - a[i].max(b[i]);
    along(0).min(along(1)).max(0.0)
}

/// Every label with one of the classes, as large as [`Mono`] sets it. A box
/// is as tall as a digit: from the baseline up to 0.7 em.
pub fn labels(scene: &Scene, classes: &[&str]) -> Vec<Label> {
    (scene.items.iter())
        .filter(|i| classes.iter().any(|c| has(i, c)))
        .filter_map(|i| match &i.shape {
            Shape::Text {
                x,
                y,
                anchor,
                size,
                text,
                ..
            } => {
                let size = f64::from(*size);
                let (x, y, width) = (px(*x), px(*y), length(text) * 0.6 * size);
                let left = match anchor {
                    Anchor::Start => x,
                    Anchor::Middle => x - width / 2.0,
                    _ => x - width,
                };
                Some(Label {
                    class: i.class.clone(),
                    text: text.clone(),
                    bounds: [left, y - 0.7 * size, left + width, y],
                })
            }
            _ => None,
        })
        .collect()
}

/// A rectangle's left, top, right and bottom, in pixels.
pub fn bounds(r: Rect) -> [f64; 4] {
    [px(r.x), px(r.y), px(r.x + r.w), px(r.y + r.h)]
}

/// The tick labels of the y axis: those left of the plot.
pub fn y_ticks(scene: &Scene) -> Vec<Label> {
    let mut ticks = labels(scene, &["tl-tick"]);
    ticks.retain(|t| t.middle()[1] < px(scene.plot.y + scene.plot.h) + 1.0);
    ticks
}

/// The tick labels of the x axis: those under the plot.
pub fn x_ticks(scene: &Scene) -> Vec<Label> {
    let mut ticks = labels(scene, &["tl-tick"]);
    ticks.retain(|t| t.middle()[1] >= px(scene.plot.y + scene.plot.h) + 1.0);
    ticks
}

pub fn words(labels: &[Label]) -> Vec<&str> {
    labels.iter().map(|l| l.text.as_str()).collect()
}

/// Whether a point lies in the plot area.
pub fn inside(scene: &Scene, [x, y]: [i32; 2]) -> bool {
    let p = scene.plot;
    (p.x - 1..=p.x + p.w + 1).contains(&x) && (p.y - 1..=p.y + p.h + 1).contains(&y)
}

/// A chart's scene, with labels measured exactly.
pub fn mono(chart: &Chart) -> Scene {
    chart.scene_with(&Mono(12))
}

/// A small xorshift generator. It stands in for a property-testing crate, so
/// Tickline keeps no dependencies, and gives every run the same numbers.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Uniform in `0.0..1.0`.
    #[allow(clippy::cast_precision_loss)]
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform in `0..n`.
    pub fn below(&mut self, n: u32) -> u32 {
        u32::try_from(self.next() % u64::from(n)).unwrap()
    }

    pub fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(u32::try_from(of.len()).unwrap()) as usize]
    }

    pub fn coin(&mut self) -> bool {
        self.below(2) == 0
    }
}

/// One chart of every kind, with everything a chart can carry.
pub fn every_kind() -> Vec<(&'static str, Chart)> {
    let kg = || Axis::new().label("Load").unit("kg");
    let lifts = [("Squat", 142.5), ("Bench", 97.5), ("Deadlift", 180.0)];
    let rise = |start: u32| (0..8).map(move |i| (week(i), start + i * i % 7));
    vec![
        ("empty", Chart::new().title("Nothing yet")),
        (
            "line",
            Chart::new()
                .title("Squat")
                .y(kg())
                .mark(Line::new([(1, 100.0), (2, 105.0), (3, 102.5)]).dots()),
        ),
        (
            "area",
            Chart::new()
                .alt("Weekly volume")
                .y(Axis::new().compact())
                .mark(
                    Line::new((0..9).map(|i| (week(i), 9_000 + i * 700 % 2_900)))
                        .smooth()
                        .area(),
                ),
        ),
        (
            "lines",
            Chart::new()
                .title("Three lifts")
                .y(kg())
                .mark(Line::new(rise(140)).name("Deadlift"))
                .mark(Line::new(rise(110)).name("Squat").smooth())
                .mark(Line::new(rise(80)).name("Bench").step())
                .mark(Rule::y(130).name("Goal"))
                .mark(Rule::x(week(4)).name("Meet")),
        ),
        (
            "scatter",
            Chart::new()
                .x(Axis::new().label("Distance").unit("km"))
                .y(Axis::new().duration())
                .mark(Dot::new([(5.0, 1500), (7.5, 2300), (10.0, 3200)]).name("Easy"))
                .mark(
                    Dot::new([(5.0, 1300), (3.0, 700)])
                        .symbol(Symbol::Diamond)
                        .name("Tempo"),
                ),
        ),
        (
            "bars",
            Chart::new()
                .title("Best lifts")
                .y(kg())
                .mark(Bar::new(lifts).values()),
        ),
        (
            "grouped bars",
            Chart::new()
                .title("Best lifts")
                .mark(Bar::new(lifts).name("2025").values())
                .mark(
                    Bar::new(lifts.map(|(n, v)| (n, v + 7.5)))
                        .name("2026")
                        .values(),
                ),
        ),
        (
            "stacked bars",
            Chart::new()
                .stacked()
                .mark(Bar::new(rise(12)).name("Legs"))
                .mark(Bar::new(rise(8)).name("Back"))
                .mark(Bar::new(rise(3)).name("Arms")),
        ),
        (
            "bars above and below",
            Chart::new()
                .title("Change")
                .mark(Bar::new([("Mon", -40), ("Tue", 40), ("Wed", -12)]).values()),
        ),
        (
            "horizontal bars",
            Chart::new().title("Most trained").mark(
                Bar::new([(212, "Back squat"), (86, "Overhead press"), (40, "Row")]).values(),
            ),
        ),
        (
            "horizontal bars above and below",
            Chart::new()
                .x(Axis::new().label("Change"))
                .mark(Bar::new([(-30, "Bench"), (45, "Squat")]).values()),
        ),
        (
            "log and reversed",
            Chart::new()
                .x(Axis::new().label("Distance").unit("m").log())
                .y(Axis::new().label("Pace").duration().reverse())
                .mark(Line::new([(400, 205), (1_609, 236), (42_195, 318)]).smooth()),
        ),
        (
            "calendar",
            Chart::calendar((0..90).map(|d| (Time::ymd(2026, 1, 5 + d), d * 7 % 13)))
                .title("Training")
                .y(Axis::new().label("Sets"))
                .mark(Dot::new([(Time::ymd(2026, 2, 3), 5)]).name("Run")),
        ),
        ("sparkline", Chart::sparkline([100.0, 102.5, 102.5, 107.5])),
    ]
}
