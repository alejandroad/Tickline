//! What each mark draws.

use tickline::{Axis, Bar, Chart, Dot, Line, Paint, Rect, Rule, Scene, Shape, Symbol, Time};

use crate::common::{
    Rng, corners, inside, items, labels, lines, mono, px, rects, rounded, texts, week, words,
    x_ticks, y_ticks,
};

/// The corners of a bar that are round when it ends there.
const TOP: [bool; 4] = [true, true, false, false];
const BOTTOM: [bool; 4] = [false, false, true, true];
const RIGHT: [bool; 4] = [false, true, true, false];
const LEFT: [bool; 4] = [true, false, false, true];
const SQUARE: [bool; 4] = [false; 4];

const DAYS: [&str; 5] = ["Mon", "Tue", "Wed", "Thu", "Fri"];

/// Where zero is on the y axis, by its line.
fn zero(scene: &Scene) -> i32 {
    lines(scene, "tl-axis")[0][0][1]
}

/// The bars of a series, from left to right or top to bottom.
fn bars(scene: &Scene, series: usize) -> Vec<Rect> {
    let class = format!("tl-series-{series}");
    let mut bars: Vec<Rect> = (items(scene, &class).into_iter())
        .filter(|i| i.class.starts_with("tl-bar"))
        .map(|i| match i.shape {
            Shape::Rect { rect, .. } => rect,
            ref other => panic!("a bar is a rectangle, not {other:?}"),
        })
        .collect();
    bars.sort_by_key(|r| if scene.horizontal { r.y } else { r.x });
    bars
}

#[test]
fn bars_side_by_side_never_overlap_and_follow_their_series() {
    for series in 1..=6_usize {
        for slots in 1..=5 {
            let mut standing = Chart::new();
            let mut lying = Chart::new();
            for s in 0..series {
                let data = DAYS[..slots].iter().zip(3 + s..);
                lying = lying.mark(Bar::new(data.clone().map(|(d, v)| (v, *d))));
                standing = standing.mark(Bar::new(data));
            }
            for chart in [standing, lying] {
                let scene = mono(&chart);
                // Slot by slot, and in each slot series by series.
                let all: Vec<Vec<Rect>> = (0..series).map(|s| bars(&scene, s)).collect();
                let mut order = Vec::new();
                for slot in 0..slots {
                    order.extend(all.iter().map(|bars| bars[slot]));
                }
                let ends = |r: &Rect| match scene.horizontal {
                    true => (r.y, r.y + r.h),
                    false => (r.x, r.x + r.w),
                };
                for pair in order.windows(2) {
                    assert!(ends(&pair[0]).1 <= ends(&pair[1]).0, "{pair:?}");
                }
                let thick = |r: &Rect| ends(r).1 - ends(r).0;
                let same = order
                    .iter()
                    .all(|r| (thick(r) - thick(&order[0])).abs() <= 1);
                assert!(same && thick(&order[0]) > 500, "{order:?}");
            }
        }
    }
}

#[test]
fn a_group_of_bars_is_centred_on_its_label() {
    for series in 1..=4 {
        let mut chart = Chart::new();
        for _ in 0..series {
            chart = chart.mark(Bar::new([("Mon", 3), ("Tue", 5), ("Wed", 4)]));
        }
        let scene = mono(&chart);
        for (slot, tick) in x_ticks(&scene).iter().enumerate() {
            let first = bars(&scene, 0)[slot];
            let last = bars(&scene, series - 1)[slot];
            let middle = px(first.x).midpoint(px(last.x + last.w));
            assert!((middle - tick.middle()[0]).abs() < 0.1, "{series} {tick:?}");
        }
    }
}

#[test]
fn bars_start_at_zero_even_when_every_value_is_far_from_it() {
    let scene = mono(&Chart::new().mark(Bar::new([("Mon", 100), ("Tue", 105)])));
    assert_eq!(y_ticks(&scene)[0].text, "0");
    for bar in bars(&scene, 0) {
        assert!((bar.y + bar.h - zero(&scene)).abs() <= 50, "{bar:?}");
    }
    // The heights are in proportion, which is the point of starting at zero.
    let [low, high] = bars(&scene, 0)[..] else {
        panic!("two bars")
    };
    assert!((f64::from(high.h) / f64::from(low.h) - 1.05).abs() < 0.001);
}

#[test]
fn bars_grow_up_and_down_from_one_zero_line() {
    let scene = mono(&Chart::new().mark(Bar::new([("Mon", -30), ("Tue", 45)])));
    let [down, up] = bars(&scene, 0)[..] else {
        panic!("two bars")
    };
    assert_eq!(down.y, up.y + up.h, "they share an edge");
    assert!((down.y - zero(&scene)).abs() <= 50);
    assert_eq!(rounded(&scene, "tl-bar"), [BOTTOM, TOP]);
}

#[test]
fn lying_bars_grow_both_ways_from_one_zero_line() {
    let scene = mono(&Chart::new().mark(Bar::new([(-30, "Bench"), (45, "Squat")])));
    let [left, right] = bars(&scene, 0)[..] else {
        panic!("two bars")
    };
    assert_eq!(left.x + left.w, right.x, "they share an edge");
    assert_eq!(rounded(&scene, "tl-bar"), [LEFT, RIGHT]);
}

#[test]
fn bars_that_are_all_zero_leave_an_axis_and_their_points() {
    let scene = mono(&Chart::new().mark(Bar::new([("Mon", 0), ("Tue", 0)])));
    assert!(bars(&scene, 0).is_empty());
    assert_eq!(words(&y_ticks(&scene)), ["0", "1"]);
    assert_eq!(scene.points.len(), 2);
    let bottom = scene.plot.y + scene.plot.h;
    assert!(scene.points.iter().all(|p| p.y == bottom));
}

#[test]
fn stacked_bars_stand_on_each_other_and_add_up() {
    let parts = [[3, 5], [4, 0], [2, 6]];
    let mut chart = Chart::new().stacked();
    for part in parts {
        chart = chart.mark(Bar::new(["Mon", "Tue"].into_iter().zip(part)));
    }
    let scene = mono(&chart);
    let monday: Vec<Rect> = (0..3).map(|s| bars(&scene, s)[0]).collect();
    for pair in monday.windows(2) {
        assert_eq!((pair[0].x, pair[0].w), (pair[1].x, pair[1].w), "one column");
        let gap = pair[0].y - (pair[1].y + pair[1].h);
        assert!((0..=200).contains(&gap), "a hair of space, not {gap}");
    }
    assert_eq!(bars(&scene, 1).len(), 1, "nothing to draw for a zero");

    // The top of the last part is the total, on the same axis as the ticks.
    let ticks = y_ticks(&scene);
    let (low, high) = (&ticks[0], &ticks[ticks.len() - 1]);
    let value = |label: &str| label.parse::<f64>().unwrap();
    let per_unit = (low.middle()[1] - high.middle()[1]) / (value(&high.text) - value(&low.text));
    let total = (low.middle()[1] - px(monday[2].y)) / per_unit;
    assert!((total - 9.0).abs() < 0.05, "{total}");
    let tuesday = (low.middle()[1] - px(bars(&scene, 2)[1].y)) / per_unit;
    assert!((tuesday - 11.0).abs() < 0.05, "{tuesday}");

    // A point says its own part, not the total so far.
    let mut said: Vec<(usize, &str)> = (scene.points.iter())
        .filter(|p| p.x_text == "Mon")
        .map(|p| (p.series, p.y_text.as_str()))
        .collect();
    said.sort_unstable();
    assert_eq!(said, [(0, "3"), (1, "4"), (2, "2")]);
}

#[test]
fn values_below_zero_stack_downwards() {
    let chart = Chart::new()
        .stacked()
        .mark(Bar::new([("Mon", 3)]))
        .mark(Bar::new([("Mon", -2)]))
        .mark(Bar::new([("Mon", 4)]))
        .mark(Bar::new([("Mon", -5)]));
    let scene = mono(&chart);
    let part = |s: usize| bars(&scene, s)[0];
    let axis = zero(&scene);
    assert!(
        (part(0).y + part(0).h - axis).abs() <= 50,
        "3 stands on zero"
    );
    assert!((part(1).y - axis).abs() <= 50, "-2 hangs from zero");
    assert!(part(2).y + part(2).h <= part(0).y, "4 is on top of 3");
    assert!(part(3).y >= part(1).y + part(1).h, "-5 is under -2");
}

#[test]
fn only_the_outer_ends_of_a_stack_are_round() {
    let mut chart = Chart::new().stacked();
    for v in [3, -2, 4, -5] {
        chart = chart.mark(Bar::new([("Mon", v)]));
    }
    let scene = mono(&chart);
    assert_eq!(rounded(&scene, "tl-bar"), [SQUARE, SQUARE, TOP, BOTTOM]);
}

#[test]
fn the_top_of_a_stack_is_round_in_every_slot() {
    // Tuesday has no second part, so its first is the top.
    let scene = Chart::new()
        .stacked()
        .mark(Bar::new([("Mon", 3), ("Tue", 5)]))
        .mark(Bar::new([("Mon", 4)]))
        .scene();
    assert_eq!(rounded(&scene, "tl-bar"), [SQUARE, TOP, TOP]);
}

#[test]
fn bars_lie_down_when_their_names_are_on_y() {
    let data = [(212, "Back squat"), (86, "Press"), (140, "Row")];
    let scene = mono(&Chart::new().mark(Bar::new(data)));
    assert!(scene.horizontal);
    // The first name is at the top, as in a list.
    assert_eq!(words(&y_ticks(&scene)), ["Back squat", "Press", "Row"]);
    let order: Vec<usize> = scene.points.iter().map(|p| p.row).collect();
    assert_eq!(order, [0, 1, 2], "points read from the top down");
    assert_eq!(scene.label(&scene.points[0]), "Back squat: 212");

    let bars = bars(&scene, 0);
    assert!(bars.iter().all(|b| b.x == bars[0].x), "all from one line");
    let ratio = f64::from(bars[0].w) / f64::from(bars[1].w);
    assert!((ratio - 212.0 / 86.0).abs() < 0.01);
    assert_eq!(rounded(&scene, "tl-bar"), [RIGHT; 3], "round at the value");

    for line in lines(&scene, "tl-grid") {
        assert_eq!(line[0][0], line[1][0], "grid lines stand up");
    }
    let standing = Chart::new().mark(Bar::new([("Squat", 3)])).scene();
    assert!(!standing.horizontal);
}

#[test]
fn a_lying_chart_finds_the_nearest_point_down_first() {
    let chart = Chart::new()
        .mark(Bar::new([(200, "Squat"), (100, "Row")]).name("Last year"))
        .mark(Bar::new([(210, "Squat"), (10, "Row")]).name("This year"));
    let scene = chart.scene();
    let row = scene.points.iter().find(|p| p.y_text == "Row").unwrap();
    // Far to the right of the short bar, level with it.
    let found = scene.nearest(scene.plot.x + scene.plot.w, row.y).unwrap();
    assert_eq!(found, row);
}

#[test]
fn nearest_looks_across_first_and_then_up_and_down() {
    let scene = Chart::new()
        .mark(Line::new([(0, 10), (10, 20)]).name("Squat"))
        .mark(Line::new([(0, 30), (10, 40)]).name("Bench"))
        .scene();
    let (left, right) = (scene.plot.x, scene.plot.x + scene.plot.w);
    let (top, bottom) = (scene.plot.y, scene.plot.y + scene.plot.h);
    let at = |x, y| scene.label(scene.nearest(x, y).unwrap());
    assert_eq!(at(right, top), "Bench, 10: 40");
    assert_eq!(at(right, bottom), "Squat, 10: 20");
    assert_eq!(at(left, top), "Bench, 0: 30");
    assert_eq!(at(i32::MIN, i32::MAX), "Squat, 0: 10", "even from outside");
    let middle = (scene.points[0].x + scene.points[2].x) / 2;
    assert_eq!(at(middle - 100, bottom), "Squat, 0: 10");
    assert_eq!(at(middle + 100, bottom), "Squat, 10: 20");
}

#[test]
fn a_bar_never_hides_its_neighbour() {
    // Weekends: a day apart, then six.
    for n in 3..12 {
        let days = [3, 4, 10, 11, 17, 18, 24, 25, 31, 32, 38];
        let data = days[..n].iter().map(|d| (Time::ymd(2026, 1, *d), 5));
        let scene = Chart::new().mark(Bar::new(data)).scene();
        for pair in bars(&scene, 0).windows(2) {
            assert!(pair[0].x + pair[0].w < pair[1].x, "{n} bars");
        }
    }
    // Every step of a log axis is as long as the one before.
    let powers = (0..10).map(|i| (1 << i, 5));
    let scene = Chart::new()
        .x(Axis::new().log())
        .mark(Bar::new(powers))
        .scene();
    let powers = bars(&scene, 0);
    assert!(powers.windows(2).all(|p| p[0].x + p[0].w < p[1].x));
    assert!(powers.iter().all(|b| b.w == powers[0].w && b.w > 2_000));
}

#[test]
fn one_close_pair_of_dates_does_not_make_hairlines_of_every_bar() {
    let days = (0..52).map(|i| (week(i), 5));
    let twice = (Time::ymd(2026, 1, 6), 5);
    let scene = Chart::new().mark(Bar::new(days.chain([twice]))).scene();
    assert!(bars(&scene, 0)[5].w >= 400, "wide enough to see");
}

#[test]
fn bars_on_dates_stay_inside_the_plot() {
    for n in 1..30 {
        let scene = Chart::new()
            .mark(Bar::new((0..n).map(|i| (week(i), 5))))
            .scene();
        let bars = bars(&scene, 0);
        assert_eq!(bars.len(), n as usize);
        assert!(bars[0].x >= scene.plot.x, "{n} bars");
        let last = bars[bars.len() - 1];
        assert!(last.x + last.w <= scene.plot.x + scene.plot.w, "{n} bars");
        for pair in bars.windows(2) {
            assert!(pair[0].x + pair[0].w < pair[1].x, "{n} bars");
            assert!((pair[0].w - bars[0].w).abs() <= 1, "{n} bars");
        }
    }
}

/// The y of a path at an x, between its corners.
fn height(path: &[[i32; 2]], x: i32) -> f64 {
    let after = path.partition_point(|p| p[0] < x).clamp(1, path.len() - 1);
    let (a, b) = (path[after - 1], path[after]);
    let along = f64::from(x - a[0]) / f64::from((b[0] - a[0]).max(1));
    f64::from(a[1]) + along * f64::from(b[1] - a[1])
}

#[test]
fn a_smooth_line_passes_through_its_points_and_never_overshoots() {
    let mut rng = Rng(3);
    for _ in 0..150 {
        let mut x = 0.0;
        let data: Vec<(f64, f64)> = (0..3 + rng.below(12))
            .map(|_| {
                x += 0.05 + rng.unit() * 3.0;
                // Steep climbs, flats and turns.
                (
                    x,
                    [0.0, 1.0, 5.0, 5.0, 100.0][rng.below(5) as usize] + rng.unit(),
                )
            })
            .collect();
        let scene = Chart::new().mark(Line::new(&data).smooth()).scene();
        let path = lines(&scene, "tl-line")[0];
        assert!(path.len() > data.len(), "it is a curve");
        for p in &scene.points {
            assert!((height(path, p.x) - f64::from(p.y)).abs() <= 2.0, "{p:?}");
        }
        for pair in scene.points.windows(2) {
            let (top, bottom) = (pair[0].y.min(pair[1].y), pair[0].y.max(pair[1].y));
            let between = path.iter().filter(|c| c[0] > pair[0].x && c[0] < pair[1].x);
            for corner in between {
                let within = (top - 1..=bottom + 1).contains(&corner[1]);
                assert!(within, "{corner:?} between {pair:?}");
            }
        }
    }
}

#[test]
fn a_smooth_line_has_no_corners() {
    let data = [(0, 0), (1, 5), (2, 6), (3, 20), (4, 18), (5, 3)];
    let scene = Chart::new().mark(Line::new(data).smooth()).scene();
    let path = lines(&scene, "tl-line")[0];
    let angle = |a: [i32; 2], b: [i32; 2]| px(b[1] - a[1]).atan2(px(b[0] - a[0]));
    for w in path.windows(3) {
        let turn = (angle(w[1], w[2]) - angle(w[0], w[1])).abs().to_degrees();
        assert!(turn < 15.0, "{turn} degrees at {:?}", w[1]);
    }
}

#[test]
fn a_step_goes_across_and_then_up_or_down() {
    let scene = Chart::new()
        .mark(Line::new([(0, 1), (1, 3), (2, 2)]).step())
        .scene();
    let [a, b, c] = [0, 1, 2].map(|i| [scene.points[i].x, scene.points[i].y]);
    let path = lines(&scene, "tl-line")[0];
    assert_eq!(path, [a, [b[0], a[1]], b, [c[0], b[1]], c]);
}

#[test]
fn an_area_closes_on_zero_and_fades_away_from_its_line() {
    let scene = Chart::new()
        .mark(Line::new([(0, 4), (1, 9)]).area())
        .scene();
    let area = items(&scene, "tl-area")[0];
    let (first, last) = (&scene.points[0], &scene.points[1]);
    let base = scene.plot.y + scene.plot.h;
    assert_eq!(
        corners(area),
        [
            [first.x, first.y],
            [last.x, last.y],
            [last.x, base],
            [first.x, base]
        ]
    );
    assert!(area.opacity[0] > area.opacity[1], "strongest by the line");

    let below = Chart::new()
        .mark(Line::new([(0, -4), (1, -9)]).area())
        .scene();
    let area = items(&below, "tl-area")[0];
    assert!(corners(area)[2..].iter().all(|c| c[1] == below.plot.y));
    assert!(
        area.opacity[1] > area.opacity[0],
        "the line is at the bottom"
    );

    let across = Chart::new()
        .mark(Line::new([(0, -4), (1, 9)]).area())
        .scene();
    let [above, below] = items(&across, "tl-area")[..] else {
        panic!("one area on each side of zero");
    };
    assert!(above.opacity[0] > above.opacity[1], "both fade to zero");
    assert!(below.opacity[1] > below.opacity[0], "both fade to zero");
    let zero = items(&across, "tl-axis")[0];
    let Shape::Line(zero) = &zero.shape else {
        panic!("a line")
    };
    let near = |c: &[i32; 2]| (c[1] - zero[0][1]).abs() <= 60;
    assert!(corners(above).iter().all(|c| c[1] <= zero[0][1] + 60));
    assert!(corners(below).iter().all(|c| c[1] >= zero[0][1] - 60));
    assert!(corners(above).iter().any(near) && corners(below).iter().any(near));
}

#[test]
fn an_area_puts_zero_on_the_axis_but_a_sparkline_shows_only_the_change() {
    let data = [(0, 100), (1, 104), (2, 102)];
    let area = mono(&Chart::new().mark(Line::new(data).area()));
    assert_eq!(y_ticks(&area)[0].text, "0");
    let line = mono(&Chart::new().mark(Line::new(data)));
    assert_eq!(y_ticks(&line)[0].text, "100");

    let spark = Chart::sparkline([100, 104, 102]).scene();
    let ys: Vec<i32> = spark.points.iter().map(|p| p.y).collect();
    let (top, bottom) = (spark.plot.y, spark.plot.y + spark.plot.h);
    assert_eq!((ys[0], ys[1]), (bottom, top), "it uses all of its height");
}

#[test]
fn a_sparkline_is_a_small_line_with_a_dot_at_its_end() {
    let scene = Chart::sparkline([3, 5, 4]).scene();
    assert_eq!((scene.width, scene.height), (120, 32));
    assert!(scene.items.iter().all(|i| i.class.starts_with("tl-line")
        || i.class.starts_with("tl-area")
        || i.class.starts_with("tl-dot")));
    assert_eq!(items(&scene, "tl-area").len(), 1);
    let [dot] = items(&scene, "tl-dot")[..] else {
        panic!("one dot")
    };
    let Shape::Circle { x, y, r, .. } = dot.shape else {
        panic!("{:?}", dot.shape)
    };
    let last = &scene.points[2];
    assert_eq!((x, y), (last.x, last.y));
    assert!(x + r <= 12_000, "and it is not cut off");
    assert_eq!(scene.points.len(), 3);
    assert_eq!(scene.points[0].x_text, "0");
}

#[test]
fn dots_show_on_a_line_only_when_they_fit() {
    let dots = |n: u32| {
        let data = (0..n).map(|i| (i, i % 7));
        let scene = Chart::new().mark(Line::new(data).dots()).scene();
        items(&scene, "tl-dot").len()
    };
    assert_eq!(dots(20), 20);
    assert_eq!(dots(200), 0);
    let plain = Chart::new().mark(Line::new([(0, 1), (1, 2)])).scene();
    assert!(items(&plain, "tl-dot").is_empty(), "only when asked for");
}

/// The width and height of a shape, in pixels.
fn extent(shape: &Shape) -> [f64; 2] {
    match shape {
        Shape::Circle { r, .. } => [px(2 * r); 2],
        Shape::Polygon(points) => [0, 1].map(|axis| {
            let along = points.iter().map(|p| p[axis]);
            px(along.clone().max().unwrap() - along.min().unwrap())
        }),
        other => panic!("not a marker: {other:?}"),
    }
}

#[test]
fn a_dots_radius_sets_its_size() {
    let size = |radius| {
        let scene = Chart::new().mark(Dot::new([(1, 1)]).radius(radius)).scene();
        extent(&items(&scene, "tl-dot")[0].shape)[0]
    };
    // The ring covers a pixel all round.
    assert!((size(4.0) - 10.0).abs() < 0.01);
    assert!((size(9.0) - 20.0).abs() < 0.01);
    let plain = Chart::new().mark(Dot::new([(1, 1)])).scene();
    let plain = extent(&items(&plain, "tl-dot")[0].shape)[0];
    assert!(
        (plain - 11.0).abs() < 0.01,
        "4.5 unless you say, not {plain}"
    );
    for nonsense in [f64::NAN, f64::INFINITY, -3.0, 0.0, 1e9] {
        assert!((1.0..=202.0).contains(&size(nonsense)), "{nonsense}");
    }
}

#[test]
fn every_symbol_has_a_shape_of_its_own_about_as_big_as_a_circle() {
    let symbols = [
        Symbol::Circle,
        Symbol::Square,
        Symbol::Diamond,
        Symbol::Triangle,
        Symbol::Hexagon,
        Symbol::Shield,
    ];
    let shapes = symbols.map(|symbol| {
        let scene = Chart::new().mark(Dot::new([(1, 1)]).symbol(symbol)).scene();
        items(&scene, "tl-dot")[0].shape.clone()
    });
    for (i, shape) in shapes.iter().enumerate() {
        assert!(!shapes[..i].contains(shape), "{:?}", symbols[i]);
        let [width, height] = extent(shape);
        assert!((8.0..15.0).contains(&width), "{:?}: {width}", symbols[i]);
        assert!((8.0..15.0).contains(&height), "{:?}: {height}", symbols[i]);
    }
    let sides = shapes.each_ref().map(|s| match s {
        Shape::Polygon(points) => points.len(),
        _ => 0,
    });
    assert_eq!(sides, [0, 4, 4, 3, 6, 5]);
    let Shape::Polygon(triangle) = &shapes[3] else {
        unreachable!()
    };
    let top = triangle.iter().min_by_key(|p| p[1]).unwrap();
    let level = triangle.iter().filter(|p| p[1] == top[1]).count();
    assert_eq!(level, 1, "a triangle points up");
}

#[test]
fn a_dot_stands_on_its_point_with_a_ring_of_the_page_around_it() {
    let scene = Chart::new().mark(Dot::new([(0, 1), (1, 2)])).scene();
    for (dot, point) in items(&scene, "tl-dot").into_iter().zip(&scene.points) {
        let Shape::Circle { x, y, .. } = dot.shape else {
            panic!("{:?}", dot.shape)
        };
        assert_eq!((x, y), (point.x, point.y));
        assert_eq!(dot.stroke, Some(Paint::Surface));
        assert_eq!(dot.fill, Some(Paint::Series(0)));
    }
}

#[test]
fn crowded_dots_show_through_each_other() {
    let mut rng = Rng(9);
    let data: Vec<(f64, f64)> = (0..1_000).map(|_| (rng.unit(), rng.unit())).collect();
    let scene = Chart::new().mark(Dot::new(&data)).scene();
    let dots = items(&scene, "tl-dot");
    assert_eq!(dots.len(), 1_000);
    assert!(
        dots.iter()
            .all(|d| d.stroke.is_none() && d.opacity[0] < 100)
    );
}

#[test]
fn a_huge_scatter_is_strongest_where_it_is_densest() {
    // Two clouds of the same size on the page, one with 20 times the points.
    let mut rng = Rng(9);
    let mut cloud = |n: u32, x: f64| -> Vec<(f64, f64)> {
        (0..n).map(|_| (x + rng.unit(), rng.unit())).collect()
    };
    let data = [cloud(40_000, 0.0), cloud(2_000, 2.0)].concat();
    let scene = Chart::new().mark(Dot::new(&data)).scene();
    let middle = scene.plot.x + scene.plot.w / 2;
    let (mut dense, mut sparse) = (Vec::new(), Vec::new());
    for dot in items(&scene, "tl-dot") {
        let Shape::Circle { x, .. } = dot.shape else {
            panic!("{:?}", dot.shape)
        };
        let side = if x < middle { &mut dense } else { &mut sparse };
        side.push(u32::from(dot.opacity[0]));
    }
    let mean = |v: &[u32]| v.iter().sum::<u32>() / u32::try_from(v.len()).unwrap();
    let (dense, sparse) = (mean(&dense), mean(&sparse));
    assert!(dense >= sparse + 20, "{dense}% against {sparse}%");
    assert!(sparse >= 30, "still easy to see");
}

#[test]
fn a_rule_crosses_the_plot_at_its_value() {
    let chart = Chart::new()
        .mark(Line::new([(0, 10), (10, 30)]))
        .mark(Rule::y(20).name("Goal"))
        .mark(Rule::x(5));
    let scene = mono(&chart);
    let plot = scene.plot;
    let (right, bottom) = (plot.x + plot.w, plot.y + plot.h);
    let [level, upright] = items(&scene, "tl-rule")[..] else {
        panic!("two rules")
    };
    let middle = |i: usize| {
        let (a, b) = (&scene.points[0], &scene.points[1]);
        [(a.x + b.x) / 2, (a.y + b.y) / 2][i]
    };
    assert_eq!(corners(level), [[plot.x, middle(1)], [right, middle(1)]]);
    assert_eq!(corners(upright), [[middle(0), plot.y], [middle(0), bottom]]);
    assert!(level.dashed && upright.dashed);
    assert_eq!(level.stroke, Some(Paint::Ink));
    assert_eq!(
        words(&labels(&scene, &["tl-label"])),
        ["Goal"],
        "only names"
    );
    assert_eq!(scene.points.len(), 2, "a rule is not data");
}

#[test]
fn a_rule_is_always_on_the_axis() {
    let line = || Line::new([(0, 10), (10, 30)]);
    let scene = Chart::new()
        .mark(line())
        .mark(Rule::y(95))
        .mark(Rule::x(25))
        .scene();
    for rule in lines(&scene, "tl-rule") {
        assert!(rule.iter().all(|end| inside(&scene, *end)), "{rule:?}");
    }
    let last = scene.points.iter().map(|p| p.x).max().unwrap();
    assert!(last < scene.plot.x + scene.plot.w / 2, "x reaches 25");
}

#[test]
fn a_rule_can_be_a_date_or_a_name() {
    let days = Line::new([(week(0), 1), (week(4), 2)]);
    let dated = Chart::new()
        .mark(days)
        .mark(Rule::x(week(2)).name("Meet"))
        .scene();
    let at = lines(&dated, "tl-rule")[0][0][0];
    assert_eq!(at, (dated.points[0].x + dated.points[1].x) / 2);
    assert!(dated.summary.ends_with("Meet: 19 Jan 2026."));

    let named = Chart::new()
        .mark(Bar::new([("Mon", 1), ("Tue", 2)]))
        .mark(Rule::x("Tue"))
        .scene();
    assert_eq!(lines(&named, "tl-rule")[0][0][0], named.points[1].x);
}

#[test]
fn a_rule_outside_a_fixed_domain_is_left_out_quietly() {
    let scene = Chart::new()
        .y(Axis::new().domain(0..=50))
        .mark(Line::new([(0, 10), (10, 30)]))
        .mark(Rule::y(95).name("Goal"))
        .scene();
    assert!(items(&scene, "tl-rule").is_empty());
    assert!(items(&scene, "tl-label").is_empty());
    assert_eq!(scene.skipped, 0);
    assert!(!scene.summary.contains("Goal"));
}

fn clipped(line: Line) -> Scene {
    let y = Axis::new().domain(0..=100);
    Chart::new().y(y).mark(line).scene()
}

#[test]
fn a_line_is_cut_at_the_edge_of_a_fixed_domain_not_dropped() {
    let scene = clipped(Line::new([(0, 50), (1, 150), (2, 50)]));
    let [up, down] = lines(&scene, "tl-line")[..] else {
        panic!("a part on each side of the peak")
    };
    let top = scene.plot.y;
    let (left, right) = (scene.points[0].x, scene.points[1].x);
    // It crosses 100 halfway to the peak, and halfway back.
    assert_eq!(
        up,
        [[left, scene.points[0].y], [left + (right - left) / 4, top]]
    );
    assert_eq!(
        down,
        [
            [right - (right - left) / 4, top],
            [right, scene.points[1].y]
        ]
    );
    assert_eq!((scene.points.len(), scene.skipped), (2, 0));
}

#[test]
fn nothing_is_drawn_outside_a_fixed_domain() {
    let mut rng = Rng(12);
    for round in 0..200 {
        let data: Vec<(f64, f64)> = (0..12)
            .map(|_| (rng.unit() * 10.0, rng.unit() * 300.0 - 100.0))
            .collect();
        let line = Line::new(&data);
        let line = match round % 3 {
            0 => line,
            1 => line.smooth(),
            _ => line.step(),
        };
        let chart = Chart::new()
            .x(Axis::new().domain(3..=7))
            .y(Axis::new().domain(0..=100))
            .mark(line.area().dots())
            .mark(Dot::new(&data))
            .mark(Bar::new(&data));
        let scene = chart.scene();
        for item in ["tl-line", "tl-area"].iter().flat_map(|c| items(&scene, c)) {
            if let Shape::Line(corners) | Shape::Polygon(corners) = &item.shape {
                assert!(corners.iter().all(|c| inside(&scene, *c)), "{item:?}");
            }
        }
        for bar in rects(&scene, "tl-bar") {
            assert!(inside(&scene, [bar.x, bar.y]), "{bar:?}");
            assert!(inside(&scene, [bar.x + bar.w, bar.y + bar.h]), "{bar:?}");
        }
        assert!(scene.points.iter().all(|p| inside(&scene, [p.x, p.y])));
        let shown = data.iter().filter(|(x, _)| (3.0..=7.0).contains(x)).count();
        let whole = (data.iter())
            .filter(|(x, y)| (3.0..=7.0).contains(x) && (0.0..=100.0).contains(y))
            .count();
        let of = |series: usize| scene.points.iter().filter(|p| p.series == series).count();
        assert_eq!([of(0), of(1), of(2)], [whole, whole, shown]);
    }
}

#[test]
fn nothing_shows_just_past_a_fixed_end_of_x() {
    let x = || Axis::new().domain(3..=7);
    let data = [(4.0, 10), (6.0, 20), (7.05, 15)];
    for chart in [
        Chart::new().mark(Bar::new(data)),
        Chart::new().mark(Dot::new(data)),
        Chart::new().mark(Line::new(data).dots()),
    ] {
        let scene = chart.x(x()).scene();
        let shown: Vec<&str> = scene.points.iter().map(|p| p.x_text.as_str()).collect();
        assert_eq!(shown, ["4", "6"]);
        let drawn = items(&scene, "tl-bar").len() + items(&scene, "tl-dot").len();
        assert_eq!(drawn, 2);
    }
}

#[test]
fn a_bar_cut_off_by_a_fixed_domain_has_a_square_end() {
    let days = [
        Time::ymd(2026, 1, 5),
        Time::ymd(2026, 1, 6),
        Time::ymd(2026, 1, 7),
    ];
    // First and last on the axis too, where it once vanished.
    for tall in 0..3 {
        let data = [0, 1, 2].map(|i| (days[i], if i == tall { 150 } else { 60 }));
        let y = Axis::new().domain(0..=100);
        let scene = Chart::new().y(y).mark(Bar::new(data)).scene();
        let bars = bars(&scene, 0);
        assert_eq!(bars.len(), 3);
        for (i, bar) in bars.iter().enumerate() {
            assert_eq!(bar.y == scene.plot.y, i == tall);
        }
        let round = [0, 1, 2].map(|i| if i == tall { SQUARE } else { TOP });
        assert_eq!(rounded(&scene, "tl-bar"), round, "a cut end is square");
        assert_eq!((scene.points.len(), scene.skipped), (3, 0));
        assert_eq!(scene.points[tall].y_text, "150", "it still says its value");
    }
}

#[test]
fn y_fits_what_shows_between_fixed_ends_of_x() {
    let data = [(0, 1000), (1, 3), (2, 5), (3, 4), (4, -1000)];
    let chart = Chart::new()
        .x(Axis::new().domain(1..=3))
        .mark(Line::new(data));
    let scene = mono(&chart);
    let ticks = y_ticks(&scene);
    assert_eq!(ticks[0].text, "3");
    assert_eq!(ticks[ticks.len() - 1].text, "5");
}

#[test]
fn bars_hang_from_the_top_of_a_reversed_axis() {
    let y = Axis::new().reverse();
    let scene = Chart::new()
        .y(y)
        .mark(Bar::new([("Mon", 3), ("Tue", 5)]))
        .scene();
    let bars = bars(&scene, 0);
    assert!(bars.iter().all(|b| b.y == scene.plot.y));
    assert!(bars[1].h > bars[0].h);
    assert_eq!(rounded(&scene, "tl-bar"), [BOTTOM; 2]);
}

#[test]
fn bars_stand_on_the_nearest_end_when_zero_is_off_the_axis() {
    let chart = |low, high, v| {
        let y = Axis::new().domain(low..=high);
        Chart::new().y(y).mark(Bar::new([("Mon", v)])).scene()
    };
    let above = chart(50, 100, 80);
    let bar = bars(&above, 0)[0];
    assert_eq!(bar.y + bar.h, above.plot.y + above.plot.h);
    let below = chart(-100, -50, -80);
    assert_eq!(bars(&below, 0)[0].y, below.plot.y);
}

#[test]
fn bars_on_a_log_axis_stand_on_the_power_of_ten_below() {
    let data = [("a", 10), ("b", 100), ("c", 1000)];
    let log = || Axis::new().log();
    let scene = mono(&Chart::new().y(log()).mark(Bar::new(data)));
    assert_eq!(words(&y_ticks(&scene))[0], "1");
    let heights: Vec<i32> = bars(&scene, 0).iter().map(|b| b.h).collect();
    let third = scene.plot.h / 3;
    let near = |(i, h): (i32, &i32)| (h - third * i).abs() <= 3;
    assert!((1..).zip(&heights).all(near), "{heights:?} of {third}");

    let between = Bar::new([("a", 50), ("b", 500), ("c", 5000)]);
    let scene = mono(&Chart::new().y(log()).mark(between));
    assert_eq!(
        words(&y_ticks(&scene))[0],
        "10",
        "not 1: 50 would look tall"
    );

    let lying = Bar::new(data.map(|(n, v)| (v, n)));
    let scene = Chart::new().x(log()).mark(lying).scene();
    assert_eq!(bars(&scene, 0).len(), 3);

    let stacked = Chart::new().stacked().y(log());
    let scene = mono(&stacked.mark(Bar::new(data)).mark(Bar::new(data)));
    let top = bars(&scene, 1)[2];
    assert_eq!(top.y, scene.plot.y, "the largest total reaches the top");
}

#[test]
fn a_long_line_keeps_its_peaks() {
    let mut data: Vec<(u32, f64)> = (0..100_000).map(|i| (i, 10.0)).collect();
    data[43_210].1 = 500.0;
    data[76_543].1 = -300.0;
    for line in [
        Line::new(&data),
        Line::new(&data).smooth(),
        Line::new(&data).step(),
    ] {
        let scene = Chart::new().mark(line).scene();
        let said: Vec<&str> = scene.points.iter().map(|p| p.y_text.as_str()).collect();
        assert!(said.contains(&"500") && said.contains(&"\u{2212}300"));
        let path = lines(&scene, "tl-line")[0];
        for row in [43_210, 76_543] {
            let peak = scene.points.iter().find(|p| p.row == row).unwrap();
            assert!(path.contains(&[peak.x, peak.y]), "row {row}");
        }
    }
}

#[test]
fn marks_paint_in_the_order_they_are_added_over_the_grid() {
    let data = [(0, 1), (1, 2)];
    let scene = Chart::new()
        .mark(Bar::new(data).class("first"))
        .mark(Line::new(data).class("second"))
        .mark(Dot::new(data).class("third"))
        .scene();
    let place = |class: &str| {
        scene
            .items
            .iter()
            .position(|i| i.class.contains(class))
            .unwrap()
    };
    let last = |class: &str| {
        scene
            .items
            .iter()
            .rposition(|i| i.class.contains(class))
            .unwrap()
    };
    assert!(last("tl-grid") < place("first"));
    assert!(last("first") < place("second"));
    assert!(last("second") < place("third"));
}

#[test]
fn a_mark_can_change_after_it_is_made() {
    let data = [(0, 1), (1, 3), (2, 2)];
    let line = Line::new(data);
    let straight = Chart::new().mark(line.clone()).scene();
    let curved = Chart::new().mark(line.clone().step().smooth()).scene();
    assert_eq!(
        curved,
        Chart::new().mark(line.smooth()).scene(),
        "the last one wins"
    );
    assert_ne!(curved, straight);
}

/// Twice the area a ring goes round, with a sign for its direction.
fn twice_area(ring: &[[i32; 2]]) -> i64 {
    (ring.iter().zip(ring.iter().cycle().skip(1)))
        .map(|(a, b)| i64::from(a[0]) * i64::from(b[1]) - i64::from(b[0]) * i64::from(a[1]))
        .sum()
}

#[test]
fn an_area_is_cut_cleanly_at_the_edges_of_a_fixed_axis() {
    let chart = Chart::new()
        .x(Axis::new().domain(1..=9))
        .y(Axis::new().domain(0..=10));
    let scene = chart
        .mark(Line::new([(0, 5), (4, 5), (4, 20), (6, 20), (6, 5), (10, 5)]).area())
        .scene();
    let [area] = items(&scene, "tl-area")[..] else {
        panic!("one area")
    };
    // As wide as the axis: all of the height for 2 of its 8, and half for 6.
    let ring = corners(area);
    let across = || ring.iter().map(|p| p[0]);
    let wide = across().max().unwrap() - across().min().unwrap();
    let whole = i64::from(wide) * i64::from(scene.plot.h);
    let covered = twice_area(ring).abs() / 2;
    assert!(
        (covered * 8 - whole * 5).abs() < whole / 50,
        "{covered} of {whole}"
    );
}

#[test]
fn a_spike_at_one_place_is_kept() {
    let data = [(0, 5), (1, 5), (1, 9), (1, 3), (2, 3)];
    let scene = Chart::new().mark(Line::new(data)).scene();
    let top = scene.points.iter().map(|p| p.y).min().unwrap();
    let path = lines(&scene, "tl-line")[0];
    assert_eq!(path.iter().map(|p| p[1]).min(), Some(top), "9 is drawn");
}

#[test]
fn symbols_are_even_and_about_as_large_as_each_other() {
    for symbol in [
        Symbol::Square,
        Symbol::Diamond,
        Symbol::Triangle,
        Symbol::Hexagon,
        Symbol::Shield,
    ] {
        let dot = Dot::new([(1, 1)]).symbol(symbol).radius(10.0);
        let scene = Chart::new().mark(dot).scene();
        let ring = corners(items(&scene, "tl-dot")[0]);
        let middle = scene.points[0].x;
        for p in ring {
            let mirrored = |q: &[i32; 2]| (q[0] + p[0] - 2 * middle).abs() <= 1 && q[1] == p[1];
            assert!(ring.iter().any(mirrored), "{symbol:?}: {ring:?}");
        }
        // A disc of this radius with its ring covers 380 square pixels.
        let covered = twice_area(ring).abs() / 2 / 10_000;
        assert!((250..=480).contains(&covered), "{symbol:?}: {covered}");
    }
}

#[test]
fn a_date_label_sits_under_a_bar_it_names() {
    // The fifth of each month: no round date, so no tick of its own.
    let fifth = |i: i32| Time::ymd(2024, 1 + u32::try_from(i).unwrap(), 5);
    for n in [3, 12, 30, 60] {
        let data = (0..n).map(|i| (fifth(i), 5));
        let scene = mono(&Chart::new().mark(Bar::new(data)));
        let ticks = x_ticks(&scene);
        assert!(ticks.len() >= 2, "{n} bars: {:?}", words(&ticks));
        for tick in &ticks {
            let under = |b: &Rect| (px(b.x) + px(b.w) / 2.0 - tick.middle()[0]).abs() < 0.1;
            let found = bars(&scene, 0).iter().any(under);
            assert!(found, "{n} bars: {} is under none", tick.text);
        }
    }
}

#[test]
fn a_bar_says_its_value_in_your_format_even_when_compact() {
    let axis = |a: Axis| Chart::new().y(a.compact());
    let bar = || Bar::new([("Mon", 12_000)]).values();
    let value = |chart: Chart| texts(&chart.mark(bar()).scene(), "tl-value").join(" ");
    assert_eq!(value(axis(Axis::new())), "12k");
    let own = Axis::new().format(|v| format!("<{v}>"));
    assert_eq!(value(axis(own)), "<12000>");
}
