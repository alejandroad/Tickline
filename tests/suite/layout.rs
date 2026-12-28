//! Every label stays on the chart and clear of the others, at any size.

use std::collections::BTreeMap;

use tickline::{Axis, Bar, Chart, Dot, Line, Rule, Scene, Shape, Time};

use crate::common::{
    Label, Mono, Rng, bounds, every_kind, has, items, labels, mono, overlap, px, rects, texts, week,
};

const TEXT: [&str; 6] = [
    "tl-title",
    "tl-legend",
    "tl-label",
    "tl-tick",
    "tl-value",
    "tl-empty",
];

/// What is wrong with the labels of a scene, one line for each.
fn faults(scene: &Scene) -> Vec<String> {
    let labels = labels(scene, &TEXT);
    let (width, height) = (f64::from(scene.width), f64::from(scene.height));
    let mut out = Vec::new();
    for (i, label) in labels.iter().enumerate() {
        let [left, top, right, bottom] = label.bounds;
        let beyond = (-left).max(-top).max(right - width).max(bottom - height);
        if beyond > 1.0 {
            out.push(format!("{} leaves the canvas by {beyond:.1}", name(label)));
        }
        for other in &labels[i + 1..] {
            let by = label.overlap(other);
            if by > 1.0 {
                out.push(format!("{} on {} by {by:.1}", name(label), name(other)));
            }
        }
    }
    // A name or a value written on a bar cannot be read.
    for label in labels.iter().filter(|l| l.class != "tl-empty") {
        for bar in rects(scene, "tl-bar") {
            let by = overlap(label.bounds, bounds(bar));
            if by > 1.0 {
                out.push(format!("{} on a bar by {by:.1}", name(label)));
            }
        }
    }
    out
}

fn name(label: &Label) -> String {
    format!("{} {:?}", label.class, label.text)
}

/// Fails with the faults of all the charts that have some, by kind.
fn assert_clean(faults: &BTreeMap<String, Vec<String>>) {
    let mut report = String::new();
    for (kind, found) in faults {
        report += &format!("\n{kind}: {} charts, such as {}", found.len(), found[0]);
    }
    assert!(faults.is_empty(), "{report}");
}

/// Charts whose labels are as long as they come.
fn long_labels() -> Vec<(&'static str, Chart)> {
    let weekdays = [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ];
    let long = "Everything I lifted this year, by week and by muscle";
    let many = |i: usize| (f64::from(u32::try_from(i).unwrap()) * 1.7).sin() * 12_345.6;
    vec![
        (
            "long categories",
            Chart::new()
                .title(long)
                .y(Axis::new().label(long).unit("kilograms"))
                .mark(Bar::new(weekdays.iter().zip((0..7).map(many))).values()),
        ),
        (
            "long names lying down",
            Chart::new()
                .x(Axis::new().label(long).unit("kilograms"))
                .mark(Bar::new((0..7).map(many).zip(weekdays)).values()),
        ),
        (
            "many series",
            Chart::new()
                .title(long)
                .y(Axis::new().label("Estimated one-rep max"))
                .mark(Line::new([(0, 1), (1, 2)]).name("Romanian deadlift"))
                .mark(Line::new([(0, 2), (1, 3)]).name("Bulgarian split squat"))
                .mark(Line::new([(0, 3), (1, 4)]).name("Overhead press"))
                .mark(Dot::new([(0, 4), (1, 5)]).name("Weighted pull-up"))
                .mark(Dot::new([(0, 5), (1, 6)]).name("Row")),
        ),
        (
            "many rules",
            Chart::new()
                .mark(Line::new([(0, 0), (100, 100)]))
                .mark(Rule::y(98).name("World record"))
                .mark(Rule::y(99).name("National record"))
                .mark(Rule::y(100).name("Club record"))
                .mark(Rule::y(0).name("Nothing"))
                .mark(Rule::x(97).name("Competition"))
                .mark(Rule::x(99).name("Holiday"))
                .mark(Rule::x(1).name("First day at the gym")),
        ),
        (
            "values and rules",
            Chart::new()
                .mark(Bar::new([("Mon", 20), ("Tue", 100), ("Wed", -100)]).values())
                .mark(Rule::x("Tue").name("Today"))
                .mark(Rule::y(100).name("Goal")),
        ),
        (
            "grouped values",
            Chart::new()
                .mark(
                    Bar::new([("Mon", 1234.5), ("Tue", 999.5)])
                        .name("a")
                        .values(),
                )
                .mark(Bar::new([("Mon", 1233.5), ("Tue", 9.5)]).name("b").values())
                .mark(
                    Bar::new([("Mon", -5.5), ("Tue", 4321.0)])
                        .name("c")
                        .values(),
                ),
        ),
        (
            "years of days",
            Chart::calendar((0..1500).map(|d| (Time::ymd(2022, 3, 28 + d), d % 9)))
                .title(long)
                .y(Axis::new().unit("sets")),
        ),
    ]
}

/// Every chart above, at a size and a font size.
fn sweep(sizes: &[(u32, u32)], fault: impl Fn(&str) -> bool) {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for &(width, height) in sizes {
        for font in [9, 12, 16] {
            for (kind, chart) in every_kind().into_iter().chain(long_labels()) {
                let scene = chart.size(width, height).scene_with(&Mono(font));
                for fault in faults(&scene).into_iter().filter(|f| fault(f)) {
                    let at = format!("{width}x{height} at {font} px: {fault}");
                    found.entry(kind.to_string()).or_default().push(at);
                }
            }
        }
    }
    assert_clean(&found);
}

#[test]
fn labels_are_clear_of_each_other_from_160_by_90_up() {
    sweep(
        &[
            (160, 90),
            (200, 200),
            (240, 120),
            (320, 160),
            (375, 240),
            (640, 320),
            (800, 120),
            (1200, 600),
        ],
        |_| true,
    );
}

/// Some charts are too small for their labels. Then a label is cut or left
/// out, and never drawn over the edge.
#[test]
fn no_label_leaves_a_chart_of_any_size() {
    sweep(
        &[
            (0, 0),
            (1, 1),
            (16, 16),
            (40, 20),
            (60, 40),
            (100, 60),
            (120, 32),
            (90, 160),
            (20, 400),
            (400, 20),
        ],
        |fault| fault.contains("leaves the canvas"),
    );
}

#[test]
fn a_plot_lies_inside_its_chart() {
    for (width, height) in [(120, 60), (160, 90), (640, 320), (1200, 600)] {
        for (kind, chart) in every_kind() {
            let scene = mono(&chart.size(width, height));
            let [left, top, right, bottom] = bounds(scene.plot);
            assert!(left >= 0.0 && top >= 0.0, "{kind}");
            assert!(right > left && right <= f64::from(width), "{kind}");
            assert!(bottom > top && bottom <= f64::from(height), "{kind}");
        }
    }
}

#[test]
fn random_bars_keep_their_values_and_ticks_apart() {
    let mut rng = Rng(2024);
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for round in 0..600 {
        let size = 10f64.powf(rng.unit() * 6.0 - 1.0);
        let names = ["Squat", "Bench press", "Row", "Pull-up", "Snatch", "Run"];
        let shown = 1 + rng.below(6) as usize;
        let mut value = || ((rng.unit() - 0.3) * size * 10.0).round() / 10.0;
        let data: Vec<(&str, f64)> = names[..shown].iter().map(|n| (*n, value())).collect();
        let lying = data.iter().map(|&(n, v)| (v, n));
        let (width, height) = (200 + rng.below(700), 120 + rng.below(400));
        let chart = Chart::new().size(width, height);
        let (kind, chart) = match round % 4 {
            0 => ("standing", chart.mark(Bar::new(&data).values())),
            1 => ("lying", chart.mark(Bar::new(lying).values())),
            2 => (
                "reversed",
                (chart.y(Axis::new().reverse())).mark(Bar::new(&data).values()),
            ),
            _ => (
                "pairs",
                (chart.mark(Bar::new(&data).name("a").values())).mark(
                    Bar::new(data.iter().map(|(n, v)| (*n, -v)))
                        .name("b")
                        .values(),
                ),
            ),
        };
        for fault in faults(&mono(&chart)) {
            let at = format!("{width}x{height}: {fault} for {data:?}");
            found.entry(kind.to_string()).or_default().push(at);
        }
    }
    assert_clean(&found);
}

#[test]
fn values_show_for_every_bar_or_for_none() {
    let mut counts = Vec::new();
    for width in (100..900).step_by(20) {
        let data = (0..12).map(|i| (week(i), 1_000 + i * 111));
        let scene = mono(&Chart::new().size(width, 200).mark(Bar::new(data).values()));
        counts.push(texts(&scene, "tl-value").len());
    }
    assert!(counts.iter().all(|n| *n == 0 || *n == 12), "{counts:?}");
    assert_eq!((counts[0], counts[counts.len() - 1]), (0, 12));
}

#[test]
fn values_are_written_only_when_asked_for() {
    let bars = || Bar::new([("Mon", 3), ("Tue", 5)]);
    let plain = Chart::new().mark(bars()).scene();
    assert!(items(&plain, "tl-value").is_empty());
    let scene = Chart::new().mark(bars().values()).scene();
    assert_eq!(texts(&scene, "tl-value"), ["3", "5"]);
    let stacked = Chart::new().stacked().mark(bars().values()).scene();
    assert!(items(&stacked, "tl-value").is_empty());
}

#[test]
fn a_value_is_at_the_end_of_its_bar() {
    let data = [("Mon", 30), ("Tue", -20)];
    let near = 2.0..8.0;
    let find = |scene: &Scene| {
        let values = labels(scene, &["tl-value"]);
        let find = |text: &str| values.iter().find(|l| l.text == text).unwrap().clone();
        (find("30"), find("\u{2212}20"))
    };

    let up = mono(&Chart::new().mark(Bar::new(data).values()));
    let [above, below] = rects(&up, "tl-bar")[..] else {
        panic!("two bars")
    };
    let (high, low) = find(&up);
    assert!((high.middle()[0] - px(above.x + above.w / 2)).abs() < 0.1);
    assert!(near.contains(&(px(above.y) - high.bounds[3])), "{high:?}");
    assert!(
        near.contains(&(low.bounds[1] - px(below.y + below.h))),
        "{low:?}"
    );

    let lying = data.map(|(name, v)| (v, name));
    let flat = mono(&Chart::new().mark(Bar::new(lying).values()));
    let mut bars = rects(&flat, "tl-bar");
    bars.sort_by_key(|r| r.y);
    let (right, left) = (bars[0], bars[1]);
    let (high, low) = find(&flat);
    assert!((high.middle()[1] - px(right.y + right.h / 2)).abs() < 0.1);
    assert!(
        near.contains(&(high.bounds[0] - px(right.x + right.w))),
        "{high:?}"
    );
    assert!(near.contains(&(px(left.x) - low.bounds[2])), "{low:?}");
}

#[test]
fn the_names_of_rules_stand_outside_the_plot() {
    let line = Line::new([(0, 0), (100, 100)]);
    let chart = (Chart::new().mark(line))
        .mark(Rule::y(50).name("Goal"))
        .mark(Rule::x(50).name("Meet"));
    let scene = mono(&chart);
    let names = labels(&scene, &["tl-label"]);
    let [_, top, right, _] = bounds(scene.plot);
    let find = |text: &str| names.iter().find(|n| n.text == text).unwrap();
    assert!(find("Goal").bounds[0] > right, "beside its line");
    assert!(find("Meet").bounds[3] < top, "over its line");
    let rule = |i: usize| match &items(&scene, "tl-rule")[i].shape {
        Shape::Line(ends) => [px(ends[0][0]), px(ends[0][1])],
        other => panic!("{other:?}"),
    };
    assert!((find("Goal").middle()[1] - rule(0)[1]).abs() < 0.5);
    assert!((find("Meet").middle()[0] - rule(1)[0]).abs() < 0.5);
}

#[test]
fn rules_close_together_keep_their_names_in_order() {
    let mut chart = Chart::new().mark(Line::new([(0, 0), (100, 100)]));
    for (at, name) in [(99, "c"), (97, "a"), (98, "b")] {
        chart = chart
            .mark(Rule::x(at).name(name))
            .mark(Rule::y(at).name(name));
    }
    let scene = mono(&chart);
    let mut names = labels(&scene, &["tl-label"]);
    let beside = names.split_off(names.partition_point(|n| n.bounds[3] < px(scene.plot.y)));
    assert_eq!((names.len(), beside.len()), (3, 3));
    names.sort_by(|a, b| a.bounds[0].total_cmp(&b.bounds[0]));
    let over: Vec<&str> = names.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(over, ["a", "b", "c"], "left to right");
    let mut beside = beside;
    beside.sort_by(|a, b| b.bounds[1].total_cmp(&a.bounds[1]));
    let up: Vec<&str> = beside.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(up, ["a", "b", "c"], "bottom to top");
}

#[test]
fn a_legend_that_fits_beside_the_axis_name_takes_one_row() {
    let mut rng = Rng(5);
    for _ in 0..500 {
        let mut chart = Chart::new().size(300 + rng.below(900), 200);
        chart = chart.y(Axis::new().label("Load (kg)"));
        for i in 0..2 + rng.below(4) {
            let name = "abcdefghijklmnop"[..1 + rng.below(12) as usize].to_uppercase();
            chart = chart.mark(Line::new([(0, i), (1, 2)]).name(format!("{i}{name}")));
        }
        let scene = chart.scene();
        let rows: Vec<i32> = (items(&scene, "tl-legend").iter())
            .filter_map(|i| match i.shape {
                Shape::Text { y, .. } => Some(y),
                _ => None,
            })
            .collect();
        let name = match items(&scene, "tl-label")[0].shape {
            Shape::Text { y, .. } => y,
            _ => unreachable!("a name is a text"),
        };
        if rows[0] == name {
            assert!(rows.iter().all(|y| *y == name), "{rows:?}");
        }
    }
}

#[test]
fn a_legend_too_wide_for_the_chart_wraps() {
    let mut chart = Chart::new().size(220, 300);
    for name in ["Deadlift", "Squat", "Bench press", "Overhead press"] {
        chart = chart.mark(Line::new([(0, 1), (1, 2)]).name(name));
    }
    let scene = mono(&chart);
    let mut rows: Vec<f64> = (labels(&scene, &["tl-legend"]).iter())
        .map(|l| l.bounds[3])
        .collect();
    assert_eq!(rows.len(), 4);
    rows.dedup();
    assert!(rows.len() > 1);
    assert_eq!(faults(&scene), [""; 0]);
    assert!(
        px(scene.plot.y) > rows[rows.len() - 1],
        "the plot moves down"
    );
}

#[test]
fn a_swatch_stands_before_its_name() {
    let mut chart = Chart::new();
    for name in ["Deadlift", "Squat"] {
        chart = chart.mark(Bar::new([("Mon", 1), ("Tue", 2)]).name(name));
    }
    let scene = mono(&chart);
    let names = labels(&scene, &["tl-legend"]);
    for (swatch, name) in rects(&scene, "tl-swatch").into_iter().zip(&names) {
        let [_, top, right, bottom] = bounds(swatch);
        assert!((1.0..12.0).contains(&(name.bounds[0] - right)));
        assert!((top.midpoint(bottom) - name.middle()[1]).abs() < 1.5);
    }
    let swatches = scene.items.iter().filter(|i| has(i, "tl-swatch")).count();
    assert_eq!(swatches, names.len());
}

#[test]
fn names_of_rules_never_cover_each_other() {
    let mut rng = Rng(3);
    let names = ["Goal", "World record", "Meet", "First day at the gym", "PR"];
    for round in 0..500 {
        let mut chart = Chart::new()
            .size(300 + rng.below(600), 180 + rng.below(300))
            .mark(Line::new([(0, 0), (100, 100)]));
        for _ in 0..rng.below(4) {
            chart = chart.mark(Rule::x(rng.below(101)).name(*rng.pick(&names)));
        }
        for _ in 0..rng.below(4) {
            chart = chart.mark(Rule::y(rng.below(101)).name(*rng.pick(&names)));
        }
        let found = faults(&mono(&chart));
        assert!(found.is_empty(), "round {round}: {found:?}");
    }
}

#[test]
fn a_very_long_name_of_a_rule_is_cut_to_fit() {
    let long = "The most I have ever lifted in a competition, by a long way";
    let line = Line::new([(0, 0), (100, 100)]);
    for rule in [Rule::x(50), Rule::y(50)] {
        let chart = Chart::new().size(300, 200).mark(line.clone());
        let scene = mono(&chart.mark(rule.name(long)));
        let found = faults(&scene);
        assert!(found.is_empty(), "{found:?}");
        assert!(texts(&scene, "tl-label")[0].ends_with('\u{2026}'));
    }
}

#[test]
fn a_legend_with_no_room_says_how_many_it_leaves_out() {
    let mut chart = Chart::new().size(320, 200);
    for i in 0..30 {
        chart = chart.mark(Line::new([(0, i), (1, i + 1)]).name(format!("Series {i}")));
    }
    let scene = mono(&chart);
    let legend = texts(&scene, "tl-legend");
    let shown = legend.len() - 1;
    assert!((2..30).contains(&shown), "{legend:?}");
    assert_eq!(legend[shown], format!("+{} more", 30 - shown));
    assert!(scene.plot.h > 200 * 100 / 3, "the lines keep their room");
    let found = faults(&scene);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_reversed_axis_keeps_its_last_label_on_the_chart_too() {
    for unit in ["", "kilometres an hour"] {
        for (low, high) in [(0, 10), (7, 100), (95, 1000)] {
            let x = Axis::new().unit(unit).reverse();
            let chart = Chart::new().size(400, 200).x(x);
            let scene = mono(&chart.mark(Line::new([(low, 1), (high, 2)])));
            let found = faults(&scene);
            assert!(found.is_empty(), "{found:?}");
            let rows = [scene.points[0].row, scene.points[1].row];
            assert_eq!(rows, [1, 0], "the highest is on the left");
        }
    }
}
