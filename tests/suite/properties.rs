//! What holds for any data in any configuration, checked on many seeded
//! random charts.

use tickline::{Axis, Bar, Chart, Dot, Line, Rule, Scene, Shape, Symbol, Theme, Time, Value};

use crate::common::{Rng, bounds, coordinates, px};
use crate::parse::{json, xml};

/// A value of any magnitude and sign, sometimes not finite.
fn wild(rng: &mut Rng) -> f64 {
    let extremes = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::MAX,
        f64::MIN,
        f64::MIN_POSITIVE,
        0.0,
        -0.0,
    ];
    if rng.below(12) == 0 {
        return *rng.pick(&extremes);
    }
    let magnitude = 10f64.powf(rng.unit() * 40.0 - 20.0);
    if rng.below(3) == 0 {
        -magnitude
    } else {
        magnitude
    }
}

/// A value of any type, as data of mixed types converts to.
fn any_value(rng: &mut Rng) -> Value {
    match rng.below(8) {
        0 => Value::Missing,
        1 => Value::from(*rng.pick(&["Squat", "Bench", "", "ベンチ"])),
        2 => Value::from(Time::ymd(
            1990 + i32::try_from(rng.below(60)).unwrap(),
            1,
            1,
        )),
        3 => Value::from(Time::from_unix_ms(i64::MAX - i64::from(rng.below(9)), 0)),
        4 => Value::from(rng.below(10)),
        _ => Value::from(wild(rng)),
    }
}

fn any_axis(rng: &mut Rng) -> Axis {
    let mut axis = Axis::new();
    let options: [fn(Axis) -> Axis; 14] = [
        |a| a.label("Load"),
        |a| a.unit("kg"),
        |a| a.prefix("$"),
        Axis::percent,
        Axis::compact,
        Axis::duration,
        |a| a.format(|v| format!("<{v}>")),
        |a| a.format_time(|t| format!("w{}", t.weekday())),
        Axis::log,
        Axis::reverse,
        |a| a.domain(-3.0..=1e6),
        |a| a.domain(Time::ymd(2000, 1, 1)..),
        |a| a.categories(["Bench", "Row"]),
        |a| a.width(80),
    ];
    for option in options {
        if rng.below(6) == 0 {
            axis = option(axis);
        }
    }
    axis
}

fn any_chart(rng: &mut Rng, values: fn(&mut Rng) -> Value) -> (Chart, usize) {
    let mut given = 0;
    let mut data = |rng: &mut Rng| -> Vec<(Value, Value)> {
        let n = rng.below(40);
        given += n as usize;
        (0..n).map(|_| (values(rng), values(rng))).collect()
    };
    let mut chart = if rng.below(5) == 0 {
        Chart::calendar(data(rng))
    } else {
        Chart::new()
    };
    for _ in 0..rng.below(5) {
        let points = data(rng);
        chart = match rng.below(5) {
            0 => {
                let mut line = Line::new(points);
                for part in [Line::smooth, Line::step, Line::area, Line::dots] {
                    if rng.coin() {
                        line = part(line);
                    }
                }
                chart.mark(line.name("a"))
            }
            1 => chart.mark(Dot::new(points).symbol(Symbol::Diamond).radius(wild(rng))),
            2 => chart.mark(Bar::new(points).name("b").values()),
            3 => chart.mark(Bar::new(points).name("c").color("red")),
            _ => {
                let (x, y) = (Rule::x(values(rng)), Rule::y(values(rng)));
                chart.mark(x.name("at")).mark(y.name("over"))
            }
        };
    }
    if rng.coin() {
        chart = chart.stacked();
    }
    if rng.coin() {
        chart = chart.title("Squat");
    }
    let theme = [Theme::light(), Theme::dark(), Theme::css()];
    chart = chart
        .size(rng.below(900), rng.below(900))
        .x(any_axis(rng))
        .y(any_axis(rng))
        .axes(rng.below(4) > 0)
        .legend(rng.below(4) > 0)
        .theme(rng.pick(&theme).clone());
    (chart, given)
}

/// Coordinates far off the canvas would overflow in a renderer.
#[track_caller]
fn assert_sound(scene: &Scene, given: usize, round: usize) {
    for v in coordinates(scene) {
        assert!(v.abs() <= 1_000_000_000, "round {round}: {v}");
    }
    let [left, top, right, bottom] = bounds(scene.plot);
    assert!(
        left <= right && top <= bottom,
        "round {round}: {:?}",
        scene.plot
    );
    for item in &scene.items {
        if let Shape::Rect { rect, .. } = item.shape {
            assert!(rect.w >= 0 && rect.h >= 0, "round {round}: {item:?}");
        }
        if let Shape::Circle { r, .. } = item.shape {
            assert!(r >= 0, "round {round}: {item:?}");
        }
    }
    for p in &scene.points {
        assert!(p.series < scene.series.len(), "round {round}: {p:?}");
        assert!(p.row < given.max(2000), "round {round}: {p:?}");
        let (x, y) = (px(p.x), px(p.y));
        let within = x >= left - 0.02 && x <= right + 0.02 && y >= top - 0.02 && y <= bottom + 0.02;
        assert!(within, "round {round}: {p:?} is not in {:?}", scene.plot);
    }
    let (svg, text) = (scene.to_svg(), scene.to_json());
    for out in [&svg, &text] {
        assert!(
            !out.contains("NaN") && !out.contains("inf"),
            "round {round}: {out:.2000}"
        );
    }
    xml(&svg).unwrap_or_else(|e| panic!("round {round}: {e} in {svg}"));
    json(&text).unwrap_or_else(|e| panic!("round {round}: {e} in {text}"));
}

#[test]
fn any_numbers_draw_in_any_configuration() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for round in 0..600 {
        let (chart, given) = any_chart(&mut rng, |rng| wild(rng).into());
        let scene = chart.scene();
        assert_sound(&scene, given, round);
        for _ in 0..5 {
            let at = [(); 2].map(|()| i32::try_from(rng.next() % 200_000).unwrap() - 50_000);
            let near = scene.nearest(at[0], at[1]);
            assert_eq!(near.is_none(), scene.points.is_empty(), "round {round}");
        }
    }
}

#[test]
fn any_mix_of_values_draws_in_any_configuration() {
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    for round in 0..600 {
        let (chart, given) = any_chart(&mut rng, any_value);
        assert_sound(&chart.scene(), given, round);
    }
}

#[test]
fn the_same_chart_is_the_same_picture() {
    let build = || {
        let mut rng = Rng(77);
        (0..40).map(move |_| any_chart(&mut rng, any_value).0)
    };
    for (a, b) in build().zip(build()) {
        assert_eq!(a.to_json(), b.to_json());
        assert_eq!(a.to_svg(), b.to_svg());
        assert_eq!(a.scene(), a.clone().scene());
    }
}

#[test]
fn every_point_is_drawn_or_counted() {
    let mut rng = Rng(5);
    for _ in 0..200 {
        // Distinct positions, so nothing merges.
        let data: Vec<(u32, f64)> = (0..rng.below(60)).map(|i| (i, wild(&mut rng))).collect();
        let good = data.iter().filter(|(_, y)| y.is_finite()).count();
        for chart in [
            Chart::new().mark(Line::new(&data)),
            Chart::new().mark(Dot::new(&data)),
            Chart::new().mark(Bar::new(&data)),
        ] {
            let scene = chart.scene();
            assert_eq!(scene.points.len(), good);
            assert_eq!(scene.skipped, data.len() - good);
        }
    }
}

#[test]
fn positions_keep_the_order_and_the_proportions_of_values() {
    let mut rng = Rng(7);
    for round in 0..200 {
        let scale = 10f64.powf(rng.unit() * 12.0 - 6.0);
        let mut xs: Vec<f64> = (0..20).map(|_| (rng.unit() - 0.3) * scale).collect();
        xs.sort_by(f64::total_cmp);
        let data: Vec<(f64, f64)> = xs.iter().map(|&x| (x, x)).collect();
        let scene = Chart::new().mark(Dot::new(&data)).scene();
        let (first, last) = (&scene.points[0], &scene.points[19]);
        for (p, x) in scene.points.iter().zip(&xs) {
            let share = (x - xs[0]) / (xs[19] - xs[0]);
            let along = f64::from(p.x - first.x) - share * f64::from(last.x - first.x);
            let up = f64::from(first.y - p.y) - share * f64::from(first.y - last.y);
            assert!(
                along.abs() <= 2.0 && up.abs() <= 2.0,
                "round {round}: {p:?}"
            );
        }
    }
}

/// The SVG of a million points must not be a million elements.
#[test]
fn a_scene_stays_small_for_any_number_of_points() {
    let n = 100_000_u32;
    let data = || (0..n).map(|i| (i, f64::from(i * 7919 % 1000) - 300.0));
    let names: Vec<(String, u32)> = (0..20_000).map(|i| (format!("n{i}"), i % 90)).collect();
    for (kind, chart) in [
        ("line", Chart::new().mark(Line::new(data()))),
        ("smooth", Chart::new().mark(Line::new(data()).smooth())),
        ("step", Chart::new().mark(Line::new(data()).step())),
        ("area", Chart::new().mark(Line::new(data()).area().dots())),
        ("dots", Chart::new().mark(Dot::new(data()))),
        ("bars", Chart::new().mark(Bar::new(data()).values())),
        (
            "grouped bars",
            Chart::new()
                .mark(Bar::new(data()).name("a"))
                .mark(Bar::new(data()).name("b")),
        ),
        (
            "stacked bars",
            Chart::new()
                .stacked()
                .mark(Bar::new(data()))
                .mark(Bar::new(data())),
        ),
        ("lying bars", Chart::new().mark(Bar::new(data()).values())),
        ("names", Chart::new().mark(Bar::new(&names).values())),
        (
            "days",
            Chart::calendar((0..n).map(|i| (Time::ymd(1800, 1, 1 + i), 1))),
        ),
        ("sparkline", Chart::sparkline((0..n).map(|i| i % 977))),
    ] {
        let scene = chart.scene();
        let shapes = scene.items.len();
        assert!(shapes < 8_000, "{kind}: {shapes} shapes");
        let numbers = coordinates(&scene).len();
        assert!(numbers < 60_000, "{kind}: {numbers} coordinates");
        assert!(
            scene
                .items
                .iter()
                .all(|i| i.class != "tl-line" || shapes > 0)
        );
    }
}
