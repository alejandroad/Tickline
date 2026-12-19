//! The edge cases a chart library must survive, one test each.

use tickline::{Bar, Chart, Dot, Line, Scale, Scene, Shape, Symbol, Time};

/// The tick labels, y axis first.
fn ticks(scene: &Scene) -> Vec<&str> {
    texts(scene, "tl-tick")
}

fn texts<'a>(scene: &'a Scene, class: &str) -> Vec<&'a str> {
    (scene.items.iter())
        .filter(|item| item.class == class)
        .filter_map(|item| match &item.shape {
            Shape::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn rects(scene: &Scene) -> Vec<tickline::Rect> {
    (scene.items.iter())
        .filter_map(|item| match &item.shape {
            Shape::Rect(r) => Some(*r),
            _ => None,
        })
        .collect()
}

fn inside(scene: &Scene, x: i32, y: i32) -> bool {
    let p = scene.plot;
    (p.x..=p.x + p.w).contains(&x) && (p.y..=p.y + p.h).contains(&y)
}

#[test]
fn an_empty_chart_draws_its_frame_and_says_no_data() {
    for chart in [
        Chart::new(),
        Chart::new().mark(Line::new(Vec::<(f64, f64)>::new())),
    ] {
        let scene = chart.scene();
        assert_eq!(ticks(&scene), [""; 0]);
        assert_eq!(texts(&scene, "tl-empty"), ["No data"]);
        assert_eq!(scene.summary, "No data.");
        assert_eq!(scene.points, []);
        assert!(scene.items.iter().any(|i| i.class == "tl-axis"));
    }
    let calendar = Chart::calendar(Vec::<(Time, f64)>::new()).scene();
    assert_eq!(texts(&calendar, "tl-empty"), ["No data"]);
}

#[test]
fn one_point_gets_a_padded_domain_and_one_tick_at_it() {
    let scene = Chart::new().mark(Line::new([(3.0, 42.0)])).scene();
    assert_eq!(ticks(&scene), ["42", "3"]);
    let only = &scene.points[0];
    assert!(inside(&scene, only.x, only.y));
    // A lone point of a line still shows.
    assert!(matches!(
        scene.items.last().unwrap().shape,
        Shape::Circle { .. }
    ));
}

#[test]
fn equal_values_get_one_tick() {
    let scene = Chart::new()
        .mark(Line::new([(0, 5.0), (1, 5.0), (2, 5.0)]))
        .scene();
    assert_eq!(ticks(&scene)[0], "5");
    assert!(scene.summary.ends_with("all 5."), "{}", scene.summary);
}

#[test]
fn ticks_run_through_zero_and_bars_grow_down_from_it() {
    let scene = Chart::new().mark(Bar::new([(0, -30.0), (1, 45.0)])).scene();
    assert!(ticks(&scene).contains(&"0"));
    let [down, up] = rects(&scene)[..] else {
        panic!("two bars")
    };
    // The negative bar hangs from the baseline the positive one stands on.
    assert_eq!(down.y, up.y + up.h);
    assert!(down.h > 0 && up.h > 0);
}

#[test]
fn extreme_values_stay_finite_and_readable() {
    let charts = [
        Chart::new().mark(Line::new([(0.0, 1.0), (1.0, 1e300)])),
        Chart::new().mark(Line::new([(0.0, -1e-300), (1.0, 1e-300)])),
        Chart::new().mark(Line::new([(-f64::MAX, -f64::MAX), (f64::MAX, f64::MAX)])),
        Chart::new().mark(Dot::new([
            (f64::MIN_POSITIVE, 1.0),
            (1.0, f64::MIN_POSITIVE),
        ])),
        Chart::new()
            .x(Scale::log())
            .y(Scale::log())
            .mark(Line::new([(1e-300, 1e-300), (1e300, 1e300)])),
    ];
    for chart in charts {
        let scene = chart.scene();
        assert_eq!(scene.skipped, 0);
        for label in ticks(&scene) {
            assert!(label.len() <= 8, "unreadable tick {label}");
        }
        for point in &scene.points {
            assert!(
                inside(&scene, point.x, point.y),
                "{point:?} outside {:?}",
                scene.plot
            );
        }
    }
}

#[test]
fn nan_and_infinity_are_left_out_and_counted() {
    let data = [
        (0.0, 1.0),
        (1.0, f64::NAN),
        (f64::INFINITY, 2.0),
        (3.0, f64::NEG_INFINITY),
        (4.0, 4.0),
    ];
    let scene = Chart::new().mark(Line::new(data)).scene();
    assert_eq!(scene.skipped, 3);
    assert_eq!(scene.points.len(), 2);
    assert!(
        scene.summary.ends_with("3 points could not be drawn."),
        "{}",
        scene.summary
    );
}

#[test]
fn zero_and_negatives_on_a_log_scale_are_left_out_with_the_reason() {
    let scene = Chart::new()
        .y(Scale::log())
        .mark(Line::new([(1, 1.0), (2, 0.0), (3, -5.0), (4, 10.0)]))
        .scene();
    assert_eq!(scene.skipped, 2);
    assert_eq!(scene.points.len(), 2);
    assert!(
        scene
            .summary
            .contains("2 points at or below zero were left out of the log scale.")
    );
}

#[test]
fn unsorted_and_duplicate_x_draw_in_order_and_keep_every_point() {
    let scene = Chart::new()
        .mark(Line::new([(3, 1.0), (1, 2.0), (2, 3.0), (2, 4.0)]))
        .scene();
    assert_eq!(scene.points.len(), 4);
    let Some(Shape::Line(path)) = scene
        .items
        .iter()
        .find(|i| i.class.starts_with("tl-line"))
        .map(|i| &i.shape)
    else {
        panic!("a line")
    };
    assert!(
        path.windows(2).all(|w| w[0][0] <= w[1][0]),
        "drawn in x order"
    );
    assert!(
        scene
            .points
            .windows(2)
            .all(|w| (w[0].x, w[0].y) <= (w[1].x, w[1].y)),
        "hit index in order"
    );
}

#[test]
fn local_days_follow_each_points_offset() {
    // 03:00 UTC on 5 January 2026: the 4th in New York, the 5th in Tokyo.
    let utc = 1_767_582_000_000;
    let data = [
        (Time::from_unix_ms(utc, -300), 1.0),
        (Time::from_unix_ms(utc, 540), 2.0),
    ];
    let scene = Chart::new().mark(Dot::new(data)).scene();
    let days: Vec<&str> = scene.points.iter().map(|p| p.x_text.as_str()).collect();
    // Fourteen hours apart, so the axis reads in hours and the labels say the time.
    assert_eq!(days, ["4 Jan 2026 22:00", "5 Jan 2026 12:00"]);
}

#[test]
fn week_ticks_are_mondays_across_a_year_end() {
    let data = [
        (Time::ymd(2025, 12, 18), 1.0),
        (Time::ymd(2026, 1, 21), 2.0),
    ];
    let scene = Chart::new().mark(Line::new(data)).scene();
    let x_ticks = &ticks(&scene)[ticks(&scene).len() - 5..];
    assert_eq!(x_ticks, ["22 Dec", "29 Dec", "5 Jan", "12 Jan", "19 Jan"]);
}

#[test]
fn a_million_points_make_a_scene_bounded_by_the_width() {
    let data: Vec<(u32, f64)> = (0..1_000_000)
        .map(|i| (i, (f64::from(i) * 0.001).sin()))
        .collect();
    let line = Chart::new().mark(Line::new(&data)).scene();
    assert!(line.points.len() <= 4 * 640, "{} points", line.points.len());
    assert!(
        line.to_svg().len() < 100_000,
        "{} bytes",
        line.to_svg().len()
    );

    // Markers keep one per pixel, so they are bounded by the plot's area.
    let dots = Chart::new().mark(Dot::new(&data)).scene();
    let area = (dots.plot.w / 100 + 1) * (dots.plot.h / 100 + 1);
    assert!(
        dots.items.len() <= usize::try_from(area).unwrap(),
        "{} items",
        dots.items.len()
    );
}

#[test]
fn band_scales_take_indices_and_count_the_rest() {
    let scene = Chart::new()
        .x(Scale::band(["Squat", "Bench", "Deadlift"]))
        .mark(Bar::new([
            (0, 140.0),
            (1, 95.0),
            (2, 180.0),
            (3, 60.0),
            (-1, 1.0),
        ]))
        .scene();
    assert_eq!(scene.skipped, 2);
    assert_eq!(
        &ticks(&scene)[ticks(&scene).len() - 3..],
        ["Squat", "Bench", "Deadlift"]
    );
    assert_eq!(scene.label(&scene.points[2]), "Deadlift: 180");
}

#[test]
fn a_fixed_domain_leaves_out_what_lies_outside_it_quietly() {
    let scene = Chart::new()
        .y(Scale::linear().domain(0, 100))
        .mark(Line::new([(0, 50.0), (1, 150.0)]))
        .scene();
    assert_eq!(scene.points.len(), 1);
    assert_eq!(scene.skipped, 0);
    assert_eq!(ticks(&scene).first(), Some(&"0"));
}

#[test]
fn reverse_puts_lower_values_higher() {
    let chart = |y: Scale| {
        Chart::new()
            .y(y)
            .mark(Dot::new([(0, 200.0), (1, 300.0)]))
            .scene()
    };
    let (up, down) = (chart(Scale::linear()), chart(Scale::linear().reverse()));
    assert!(up.points[0].y > up.points[1].y);
    assert!(down.points[0].y < down.points[1].y);
}

#[test]
fn nearest_snaps_in_x_then_y() {
    let scene = Chart::new()
        .mark(Line::new([(0, 10.0), (10, 20.0)]).name("Squat"))
        .mark(Line::new([(0, 30.0), (10, 40.0)]).name("Bench"))
        .scene();
    let right = scene.plot.x + scene.plot.w;
    let near_top = scene.nearest(right - 5, scene.plot.y).unwrap();
    assert_eq!(scene.label(near_top), "Bench, 10: 40");
    let near_bottom = scene
        .nearest(right + 500, scene.plot.y + scene.plot.h)
        .unwrap();
    assert_eq!(scene.label(near_bottom), "Squat, 10: 20");
    assert!(Chart::new().scene().nearest(0, 0).is_none());
}

#[test]
fn the_same_chart_gives_the_same_bytes() {
    let chart = || {
        Chart::new()
            .title("Squat")
            .mark(Line::new([
                (Time::ymd(2026, 1, 5), 100.0),
                (Time::ymd(2026, 2, 2), 105.5),
            ]))
            .mark(Dot::new([(Time::ymd(2026, 2, 2), 105.5)]).symbol(Symbol::Hexagon))
    };
    assert_eq!(chart().scene(), chart().scene());
    assert_eq!(chart().to_svg(), chart().to_svg());
}

#[test]
fn a_calendar_covers_every_day_and_leaves_out_what_is_too_old() {
    let days = [(Time::ymd(2026, 1, 5), 3.0), (Time::ymd(2026, 1, 11), 6.0)];
    let scene = Chart::calendar(days).scene();
    // Monday to Sunday: seven cells, shaded from nothing to the busiest.
    assert_eq!(scene.points.len(), 7);
    assert!(scene.items.iter().any(|i| i.class.ends_with("tl-level-4")));
    assert!(scene.items.iter().any(|i| i.class.ends_with("tl-level-0")));
    assert_eq!(
        scene.summary,
        "7 days from Mon 5 Jan 2026 to Sun 11 Jan 2026; 2 above zero, the highest 6 on Sun 11 Jan 2026."
    );

    let old = [(Time::ymd(2010, 1, 1), 1.0), (Time::ymd(2026, 1, 1), 1.0)];
    let scene = Chart::calendar(old).scene();
    assert_eq!(scene.skipped, 1);
}
