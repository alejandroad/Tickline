//! The data a chart accepts, and what becomes of each point.

use tickline::{Axis, Bar, Chart, Dot, Line, Rule, Scene, Shape, Time, Value};

use crate::common::{items, lines, mono, texts, week, words, x_ticks, y_ticks};

fn line(line: Line) -> Scene {
    Chart::new().mark(line).scene()
}

#[test]
fn every_shape_of_data_draws_the_same_line() {
    let expected = line(Line::new([(0.0, 3.0), (1.0, 5.0), (2.0, 4.0)]));
    assert_eq!(expected.points.len(), 3);

    let tuples = vec![(0, 3), (1, 5), (2, 4)];
    let arrays = [[0, 3], [1, 5], [2, 4]];
    let values = [3, 5, 4];
    let same = |data: Line, how: &str| assert_eq!(line(data), expected, "{how}");
    same(Line::new(tuples.clone()), "a Vec of tuples");
    same(Line::new(&tuples), "a borrowed Vec");
    same(Line::new(&tuples[..]), "a slice");
    same(Line::new(tuples.iter()), "an iterator of borrowed tuples");
    same(
        Line::new(tuples.iter().map(|(x, y)| (x, y))),
        "tuples of references",
    );
    same(Line::new(arrays), "arrays");
    same(Line::new(arrays.iter()), "borrowed arrays");
    same(
        Line::new(values.iter().enumerate()),
        "borrowed values, numbered",
    );
    same(
        Line::new(values.into_iter().enumerate()),
        "values, numbered",
    );
    same(
        Line::new([(0, 3.0), (1, 5.0), (2, 4.0)]),
        "mixed number types",
    );
    same(
        Line::new(tuples.iter().map(|&(x, y)| (x, Some(y)))),
        "options that are all there",
    );
    same(
        Line::new([(0, 3), (1, 5), (2, 4)].map(|(x, y)| (Value::from(x), Value::from(y)))),
        "values made by hand",
    );
}

#[test]
fn every_number_type_is_data() {
    let expected = line(Line::new([(1.0, 2.0), (3.0, 4.0)]));
    macro_rules! same {
        ($($t:ty)*) => {$(
            let data: [($t, $t); 2] = [(1 as $t, 2 as $t), (3 as $t, 4 as $t)];
            assert_eq!(line(Line::new(data)), expected, stringify!($t));
            let borrowed = data.iter().map(|(x, y)| (x, y));
            assert_eq!(line(Line::new(borrowed)), expected, concat!("&", stringify!($t)));
        )*};
    }
    same!(f64 f32 i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);
}

#[test]
fn an_f32_reads_as_it_was_written() {
    let scene = line(Line::new([(1, 102.4_f32), (2, 0.1)]));
    assert_eq!(scene.points[0].y_text, "102.4");
    assert_eq!(scene.points[1].y_text, "0.1");
}

#[test]
fn names_and_times_are_data_too() {
    let owned = [("Squat".to_string(), 3), ("Bench".to_string(), 5)];
    let expected = Chart::new()
        .mark(Bar::new([("Squat", 3), ("Bench", 5)]))
        .scene();
    assert_eq!(expected.points[0].x_text, "Squat");
    assert_eq!(Chart::new().mark(Bar::new(&owned)).scene(), expected);
    let borrowed = owned.iter().map(|(name, v)| (name, v));
    assert_eq!(Chart::new().mark(Bar::new(borrowed)).scene(), expected);
    let twice = [(&"Squat", 3), (&"Bench", 5)];
    assert_eq!(Chart::new().mark(Bar::new(twice)).scene(), expected);

    let days = [(week(0), 3), (week(1), 5)];
    let expected = line(Line::new(days));
    assert_eq!(expected.points[0].x_text, "5 Jan 2026");
    assert_eq!(line(Line::new(days.iter().map(|(t, v)| (t, v)))), expected);
}

#[test]
fn none_breaks_a_line_and_is_not_an_error() {
    let scene = line(Line::new([
        (0, Some(1)),
        (1, Some(2)),
        (2, None),
        (3, Some(3)),
        (4, Some(1)),
    ]));
    assert_eq!(lines(&scene, "tl-line").len(), 2, "one line on each side");
    assert_eq!(scene.points.len(), 4);
    assert_eq!(scene.skipped, 0);
    assert_eq!(scene.summary, "4 points from 0 to 4; lowest 1, highest 3.");
}

#[test]
fn nan_and_infinities_break_a_line_and_are_counted() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let data = [(0, 1.0), (1, 2.0), (2, bad), (3, 3.0), (4, 1.0)];
        let scene = line(Line::new(data));
        assert_eq!(lines(&scene, "tl-line").len(), 2, "{bad}");
        assert_eq!((scene.points.len(), scene.skipped), (4, 1), "{bad}");
        assert!(scene.summary.ends_with(" 1 point could not be drawn."));
    }
}

#[test]
fn a_point_without_a_place_on_x_is_counted_and_breaks_nothing() {
    let data = [
        (0.0, 1.0),
        (f64::NAN, 9.0),
        (1.0, 2.0),
        (f64::INFINITY, 9.0),
    ];
    let scene = line(Line::new(data));
    assert_eq!(lines(&scene, "tl-line").len(), 1);
    assert_eq!((scene.points.len(), scene.skipped), (2, 2));
}

#[test]
fn a_gap_breaks_the_area_too() {
    let data = [
        (0, Some(1)),
        (1, Some(2)),
        (2, None),
        (3, Some(3)),
        (4, Some(1)),
    ];
    for mark in [
        Line::new(data),
        Line::new(data).smooth(),
        Line::new(data).step(),
    ] {
        let scene = line(mark.area());
        assert_eq!(items(&scene, "tl-area").len(), 2);
    }
}

#[test]
fn a_point_alone_between_gaps_still_shows() {
    let scene = line(Line::new([
        (0, Some(1)),
        (1, Some(2)),
        (2, None),
        (3, Some(3)),
        (4, None),
    ]));
    let drawn = items(&scene, "tl-line");
    assert!(matches!(drawn[0].shape, Shape::Line(_)));
    let Shape::Circle { x, y, .. } = drawn[1].shape else {
        panic!("a dot, not {:?}", drawn[1].shape);
    };
    assert_eq!([x, y], [scene.points[2].x, scene.points[2].y]);
}

#[test]
fn a_missing_dot_or_bar_is_only_absent() {
    let data = [("Mon", Some(3)), ("Tue", None), ("Wed", Some(4))];
    let bars = mono(&Chart::new().mark(Bar::new(data)));
    assert_eq!((items(&bars, "tl-bar").len(), bars.skipped), (2, 0));
    assert_eq!(
        words(&x_ticks(&bars)),
        ["Mon", "Tue", "Wed"],
        "Tuesday keeps its slot"
    );
    let dots = Chart::new().mark(Dot::new(data)).scene();
    assert_eq!((items(&dots, "tl-dot").len(), dots.skipped), (2, 0));
}

#[test]
fn a_rule_that_is_not_set_is_not_drawn_or_counted() {
    let chart = |goal: Option<f64>| {
        let line = Line::new([(0, 10), (1, 12)]);
        Chart::new()
            .mark(line)
            .mark(Rule::y(goal).name("Goal"))
            .scene()
    };
    let without = chart(None);
    assert!(items(&without, "tl-rule").is_empty());
    assert_eq!(without.skipped, 0);
    assert_eq!(
        without.summary,
        "2 points from 0 to 1; lowest 10, highest 12."
    );
    assert_eq!(items(&chart(Some(11.0)), "tl-rule").len(), 1);
}

#[test]
fn every_marks_bad_points_are_counted() {
    let scene = Chart::new()
        .mark(Line::new([(0, Some(f64::NAN)), (1, None), (2, Some(1.0))]))
        .mark(Dot::new([(0, Some(f64::NAN)), (1, Some(2.0)), (2, None)]))
        .mark(Bar::new([(0, f64::INFINITY), (1, 2.0), (2, 1.0)]))
        .scene();
    assert_eq!(scene.skipped, 3);
    assert!(scene.summary.ends_with(" 3 points could not be drawn."));
}

#[test]
fn a_line_runs_in_x_order_whatever_order_the_data_has() {
    let scene = line(Line::new([(3, 1), (1, 2), (2, 3)]));
    let [path] = lines(&scene, "tl-line")[..] else {
        panic!("one line")
    };
    let points: Vec<[i32; 2]> = scene.points.iter().map(|p| [p.x, p.y]).collect();
    assert_eq!(path, points);
    let xs: Vec<&str> = scene.points.iter().map(|p| p.x_text.as_str()).collect();
    assert_eq!(xs, ["1", "2", "3"]);
}

#[test]
fn a_row_is_the_points_place_in_the_data_it_came_from() {
    let data = [
        (5, Some(1.0)),
        (3, None),
        (4, Some(f64::NAN)),
        (1, Some(4.0)),
        (2, Some(2.5)),
        (0, Some(3.0)),
    ];
    let charts = [
        ("line", Chart::new().mark(Line::new(data))),
        ("smooth", Chart::new().mark(Line::new(data).smooth().dots())),
        ("dots", Chart::new().mark(Dot::new(data))),
        ("bars", Chart::new().mark(Bar::new(data))),
        ("stacked", Chart::new().stacked().mark(Bar::new(data))),
    ];
    for (kind, chart) in charts {
        let scene = chart.scene();
        let rows: Vec<usize> = scene.points.iter().map(|p| p.row).collect();
        assert_eq!(rows, [5, 3, 4, 0], "{kind}");
        for point in &scene.points {
            let (x, y) = data[point.row];
            assert_eq!(point.x_text, x.to_string(), "{kind}");
            assert_eq!(point.y_text, y.unwrap().to_string(), "{kind}");
        }
    }
}

#[test]
fn rows_survive_the_reduction_of_a_long_series() {
    // Backwards, so the order of the data and of the screen differ.
    let data: Vec<(u32, u32)> = (0..20_000).rev().map(|i| (i, i * 7919 % 1000)).collect();
    for chart in [
        Chart::new().mark(Line::new(&data)),
        Chart::new().mark(Dot::new(&data)),
        Chart::new().mark(Bar::new(&data)),
    ] {
        let scene = chart.x(Axis::new().format(|v| v.to_string())).scene();
        assert!(scene.points.len() > 500);
        for p in &scene.points {
            assert_eq!(p.x_text, data[p.row].0.to_string());
            assert_eq!(p.y_text, data[p.row].1.to_string());
        }
    }
}

#[test]
fn a_line_and_its_markers_are_one_stop_each() {
    let data = [(0, 1), (1, 3), (2, 2)];
    let scene = Chart::new()
        .mark(Line::new(data).name("Squat"))
        .mark(Dot::new(data).name("Squat"))
        .scene();
    assert_eq!(scene.points.len(), 3);

    let other = Chart::new()
        .mark(Line::new(data).name("Squat"))
        .mark(Dot::new(data).name("Record"))
        .scene();
    assert_eq!(other.points.len(), 6, "another series is another stop");
}

#[test]
fn points_merge_with_another_series_between_them() {
    let scene = Chart::new()
        .mark(Line::new([(0, 1), (1, 2)]).name("Squat"))
        .mark(Line::new([(0, 1), (1, 3)]).name("Bench"))
        .mark(Dot::new([(0, 1), (1, 2)]).name("Squat"))
        .scene();
    let stops: Vec<String> = scene.points.iter().map(|p| scene.label(p)).collect();
    assert_eq!(
        stops,
        ["Squat, 0: 1", "Bench, 0: 1", "Bench, 1: 3", "Squat, 1: 2"]
    );
}

#[test]
fn different_values_at_one_x_all_stay() {
    let scene = line(Line::new([(1, 2), (2, 3), (2, 4), (3, 1)]));
    assert_eq!(scene.points.len(), 4);
    assert_eq!(items(&scene, "tl-line").len(), 1);
}

#[test]
fn categories_come_in_the_order_the_data_names_them_across_marks() {
    let scene = mono(
        &Chart::new()
            .mark(Dot::new([("Wed", 1), ("Mon", 2)]))
            .mark(Dot::new([("Sun", 3), ("Mon", 4), ("Wed", 5), ("Tue", 6)])),
    );
    assert_eq!(words(&x_ticks(&scene)), ["Wed", "Mon", "Sun", "Tue"]);
    // The second mark's points sit on the slots the first one made.
    let at = |series: usize, day: &str| {
        let mut points = scene.points.iter();
        points
            .find(|p| p.series == series && p.x_text == day)
            .unwrap()
            .x
    };
    assert_eq!(at(0, "Mon"), at(1, "Mon"));
    assert_eq!(at(0, "Wed"), at(1, "Wed"));
}

#[test]
fn fixed_categories_give_the_order_and_keep_empty_slots() {
    let days = Axis::new().categories(["Mon", "Tue", "Wed"]);
    let scene = mono(
        &Chart::new()
            .x(days)
            .mark(Bar::new([("Wed", 3), ("Mon", 5)])),
    );
    assert_eq!(words(&x_ticks(&scene)), ["Mon", "Tue", "Wed"]);
    let points: Vec<_> = scene
        .points
        .iter()
        .map(|p| (p.x_text.as_str(), p.row))
        .collect();
    assert_eq!(points, [("Mon", 1), ("Wed", 0)]);
}

#[test]
fn a_name_that_is_not_one_of_the_fixed_categories_is_counted() {
    let days = Axis::new().categories(["Mon", "Tue"]);
    let data = [("Mon", 1), ("Funday", 2), ("Tue", 3)];
    let scene = Chart::new().x(days).mark(Line::new(data)).scene();
    assert_eq!((scene.points.len(), scene.skipped), (2, 1));
    assert!(scene.summary.ends_with(" 1 point could not be drawn."));
}

#[test]
fn numbers_on_a_category_axis_are_places_in_its_list() {
    let lifts = Axis::new().categories(["Squat", "Bench", "Deadlift"]);
    let data = [(2.0, 180), (0.0, 140), (3.0, 1), (-1.0, 1), (0.5, 1)];
    let scene = Chart::new().x(lifts).mark(Bar::new(data)).scene();
    let points: Vec<String> = scene.points.iter().map(|p| scene.label(p)).collect();
    assert_eq!(points, ["Squat: 140", "Deadlift: 180"]);
    assert_eq!(
        scene.skipped, 3,
        "past the end, before the start, and between two"
    );
}

#[test]
fn numbers_in_one_mark_find_the_names_of_another() {
    let scene = Chart::new()
        .mark(Bar::new([("Squat", 140), ("Bench", 95)]))
        .mark(Dot::new([(1, 100)]))
        .scene();
    let dot = scene.points.iter().find(|p| p.series == 1).unwrap();
    assert_eq!(dot.x_text, "Bench");
}

#[test]
fn a_marks_data_is_of_the_kind_that_comes_first() {
    let lifts = Axis::new().categories(["Squat", "Bench", "Deadlift"]);
    let number = Value::from;
    let data = [
        (Value::Missing, 1),
        (Value::from("Deadlift"), 180),
        (number(1.0), 95),
        (Value::from("Squat"), 140),
    ];
    let scene = Chart::new().x(lifts).mark(Dot::new(data)).scene();
    let points: Vec<String> = scene.points.iter().map(|p| scene.label(p)).collect();
    assert_eq!(points, ["Squat: 140", "Deadlift: 180"]);
    assert_eq!(scene.skipped, 1, "a number has no place among names");
}

#[test]
fn your_own_type_can_be_data() {
    #[derive(Clone)]
    struct Kg(f64);
    impl From<Kg> for Value {
        fn from(kg: Kg) -> Value {
            Value::Number(kg.0)
        }
    }
    let data = [("Squat", Kg(140.0)), ("Bench", Kg(95.0))];
    let scene = Chart::new().mark(Bar::new(&data)).scene();
    assert_eq!(scene.points[0].y_text, "140");
}

#[test]
fn an_empty_chart_draws_its_frame_and_says_no_data() {
    let none: [(f64, f64); 0] = [];
    for chart in [
        Chart::new(),
        Chart::new().mark(Line::new(none)),
        Chart::new().mark(Dot::new(none)),
        Chart::new().mark(Bar::new(none).values()),
        Chart::new().stacked().mark(Bar::new(none)),
        Chart::new().mark(Line::new([(1, None::<f64>)])),
    ] {
        let scene = chart.scene();
        assert_eq!(texts(&scene, "tl-empty"), ["No data"]);
        assert_eq!(scene.summary, "No data.");
        assert_eq!(scene.skipped, 0);
        assert!(scene.points.is_empty());
        assert!(!items(&scene, "tl-axis").is_empty(), "a line to stand on");
        assert!(scene.nearest(0, 0).is_none());
    }
    let full = Chart::new().mark(Line::new([(1, 2)])).scene();
    assert!(texts(&full, "tl-empty").is_empty());
}

#[test]
fn data_that_cannot_be_drawn_at_all_says_why() {
    let scene = Chart::new()
        .mark(Line::new([(1, f64::NAN), (2, f64::NAN)]))
        .scene();
    assert_eq!(texts(&scene, "tl-empty"), ["No data"]);
    assert_eq!(scene.summary, "No data. 2 points could not be drawn.");
}

#[test]
fn one_point_sits_in_the_middle_with_one_tick_at_it() {
    let scene = mono(&Chart::new().mark(Line::new([(3, 42)])));
    assert_eq!(words(&y_ticks(&scene)), ["42"]);
    assert_eq!(words(&x_ticks(&scene)), ["3"]);
    let (p, plot) = (&scene.points[0], scene.plot);
    assert!((2 * p.x - (2 * plot.x + plot.w)).abs() <= 2);
    assert!((2 * p.y - (2 * plot.y + plot.h)).abs() <= 2);
}

#[test]
fn a_time_reads_as_the_clock_on_the_wall_there() {
    // 03:00 UTC on 5 January 2026: the 4th in New York, the 5th in Tokyo.
    let utc = 1_767_582_000_000;
    let data = [
        (Time::from_unix_ms(utc, -300), 1),
        (Time::from_unix_ms(utc, 540), 2),
    ];
    let scene = Chart::new().mark(Dot::new(data)).scene();
    let at: Vec<&str> = scene.points.iter().map(|p| p.x_text.as_str()).collect();
    assert_eq!(at, ["4 Jan 2026 22:00", "5 Jan 2026 12:00"]);
}

#[test]
fn a_time_of_day_can_be_set_on_a_date() {
    let day = Time::ymd(2026, 1, 5);
    assert_eq!(day.at(18, 30).clock(), (18, 30, 0));
    assert_eq!(day.at(18, 30).date(), (2026, 1, 5));
    assert_eq!(
        day.at(18, 30).at(7, 5),
        day.at(7, 5),
        "it replaces the time, not adds to it"
    );
    assert_eq!(day.at(23, 60), Time::ymd(2026, 1, 6));
    assert_eq!(day.at(25, 0), Time::ymd(2026, 1, 6).at(1, 0));
    assert_eq!(
        Time::ymd(1969, 12, 31).at(6, 0).to_string(),
        "31 Dec 1969 06:00"
    );
}

#[test]
fn a_time_prints_its_date_and_its_time_unless_midnight() {
    assert_eq!(Time::ymd(2026, 1, 5).to_string(), "5 Jan 2026");
    assert_eq!(
        Time::ymd(2026, 1, 5).at(14, 5).to_string(),
        "5 Jan 2026 14:05"
    );
    assert_eq!(
        Time::ymd(2026, 1, 5).at(0, 5).to_string(),
        "5 Jan 2026 00:05"
    );
}
