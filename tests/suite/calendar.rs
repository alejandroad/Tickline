//! The calendar: a cell per day, in columns of Monday weeks.

use tickline::{Axis, Bar, Chart, Dot, Line, Paint, Rect, Rule, Scene, Symbol, Theme, Time};

use crate::common::{bounds, has, items, labels, mono, rects, rounded, texts};

fn day(n: u32) -> Time {
    // 5 January 2026 is a Monday.
    Time::ymd(2026, 1, 5 + n)
}

/// The shade of every day, in the order of the days.
fn levels(scene: &Scene) -> Vec<usize> {
    (items(scene, "tl-cell").iter())
        .map(|item| match item.fill {
            Some(Paint::Level(level)) => {
                assert!(has(item, &format!("tl-level-{level}")), "{}", item.class);
                level
            }
            ref other => panic!("a day is shaded, not {other:?}"),
        })
        .collect()
}

#[test]
fn every_day_from_the_first_to_the_last_has_a_cell() {
    let scene = Chart::calendar([(day(13), 4), (day(0), 2)]).scene();
    assert_eq!(rects(&scene, "tl-cell").len(), 14);
    assert_eq!(scene.points.len(), 14);
    assert_eq!(scene.label(&scene.points[0]), "Mon 5 Jan 2026: 2");
    assert_eq!(scene.label(&scene.points[1]), "Tue 6 Jan 2026: 0");
    assert_eq!(scene.label(&scene.points[13]), "Sun 18 Jan 2026: 4");
}

#[test]
fn values_on_one_day_add_up() {
    let sets = [
        (day(0).at(8, 0), Some(3)),
        (day(0).at(19, 30), Some(4)),
        (day(0), None),
        (day(1), Some(5)),
    ];
    let scene = Chart::calendar(sets).scene();
    let said: Vec<&str> = scene.points.iter().map(|p| p.y_text.as_str()).collect();
    assert_eq!(said, ["7", "5"]);
    assert_eq!(scene.skipped, 0);
}

#[test]
fn a_column_is_a_week_from_monday_down_to_sunday() {
    // From a Wednesday, so the first column is not full.
    let scene = Chart::calendar((2..16).map(|n| (day(n), n))).scene();
    let cells = rects(&scene, "tl-cell");
    let columns: Vec<i32> = cells.iter().map(|c| c.x).collect();
    assert!(columns[..5].iter().all(|x| *x == columns[0]), "Wed to Sun");
    assert!(columns[5..12].iter().all(|x| *x == columns[5]), "a week");
    assert!(columns[5] > columns[4], "Monday starts a column");
    assert_eq!(cells[7].y, cells[0].y, "a Wednesday is level with the next");
    assert!(cells[5].y < cells[0].y, "Monday is over Wednesday");
    let down = |w: &[Rect]| w[0].y + w[0].h < w[1].y;
    assert!(cells[5..12].windows(2).all(down), "with space between");
}

#[test]
fn days_are_square_at_every_size() {
    for (width, height) in [(200, 168), (640, 168), (1200, 200), (400, 600)] {
        let chart = Chart::calendar((0..200).map(|n| (day(n), n % 5)));
        let scene = chart.size(width, height).scene();
        let [left, top, right, bottom] = bounds(scene.plot);
        for cell in rects(&scene, "tl-cell") {
            assert!((cell.w - cell.h).abs() <= 1, "{cell:?}");
            let [l, t, r, b] = bounds(cell);
            assert!(l >= left && t >= top && r <= right && b <= bottom);
        }
        assert!(rounded(&scene, "tl-cell").iter().all(|r| *r == [true; 4]));
        assert!(right <= f64::from(width) && bottom <= f64::from(height));
    }
}

#[test]
fn a_busier_day_has_a_darker_shade() {
    let scene = Chart::calendar((0..=8).map(|n| (day(n), n))).scene();
    assert_eq!(levels(&scene), [0, 1, 1, 2, 2, 3, 3, 4, 4]);
    let below = Chart::calendar([(day(0), -5), (day(1), 5)]).scene();
    assert_eq!(levels(&below), [0, 4], "a day below zero is an empty one");
    let quiet = Chart::calendar([(day(0), 0), (day(1), 0)]).scene();
    assert_eq!(levels(&quiet), [0, 0]);
}

#[test]
fn a_theme_with_more_shades_is_used_to_the_last() {
    let mut theme = Theme::light();
    theme.levels.extend(theme.levels.clone());
    let chart = Chart::calendar((0..=9).map(|n| (day(n), n))).theme(theme);
    let scene = chart.scene();
    assert_eq!(levels(&scene), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
    assert_eq!(items(&scene, "tl-key").len(), 10);
}

#[test]
fn markers_stand_on_their_days_and_can_extend_the_calendar() {
    let runs = [(day(1), 5.2), (day(9), 8.0)];
    let chart = Chart::calendar([(day(0), 3), (day(2), 4)])
        .y(Axis::new().label("Sets"))
        .mark(Dot::new(runs).symbol(Symbol::Triangle).name("Run"));
    let scene = chart.scene();
    assert_eq!(rects(&scene, "tl-cell").len(), 10, "up to the last run");
    assert_eq!(items(&scene, "tl-dot").len(), 2);
    assert_eq!(texts(&scene, "tl-legend"), ["Run"]);
    let run = scene.points.iter().find(|p| p.series == 1).unwrap();
    assert_eq!(scene.label(run), "Run, Tue 6 Jan 2026: 5.2");
    assert_eq!(run.row, 0);
    let [left, top, right, bottom] = bounds(rects(&scene, "tl-cell")[1]);
    let (x, y) = (f64::from(run.x) / 100.0, f64::from(run.y) / 100.0);
    assert!((x - left.midpoint(right)).abs() < 0.02);
    assert!((y - top.midpoint(bottom)).abs() < 0.02);
}

#[test]
fn what_a_calendar_cannot_draw_is_counted() {
    let chart = Chart::calendar([(day(0), 3.0), (day(1), f64::NAN), (day(2), 4.0)])
        .mark(Line::new([(day(0), 1), (day(1), 2)]))
        .mark(Bar::new([(day(0), 1)]))
        .mark(Dot::new([("Monday", 1)]));
    let scene = chart.scene();
    assert_eq!(scene.skipped, 5, "a NaN, two on a line, a bar and a name");
    assert!(scene.summary.ends_with(" 5 points could not be drawn."));
    let drawn = ["tl-line", "tl-bar", "tl-dot"];
    assert!(drawn.iter().all(|class| items(&scene, class).is_empty()));

    let chart = Chart::calendar([(day(0), Some(3)), (day(1), None)]);
    let rule = chart.clone().mark(Rule::x(None::<Time>));
    assert_eq!(chart.scene().skipped, 0, "a missing value is no error");
    assert_eq!(rule.scene().skipped, 0, "nor is a rule that is not set");
}

#[test]
fn a_calendar_keeps_the_last_five_years() {
    let old = [(Time::ymd(2010, 1, 1), 1), (Time::ymd(2026, 1, 1), 2)];
    let scene = Chart::calendar(old).scene();
    assert_eq!(scene.points.len(), 1830);
    assert_eq!(scene.points[1829].x_text, "Thu 1 Jan 2026");
    assert_eq!(scene.skipped, 1);
    assert!(
        scene.summary.starts_with("1830 days from Tue 29 Dec 2020"),
        "{}",
        scene.summary
    );
}

#[test]
fn a_key_says_what_the_shades_mean() {
    let chart = Chart::calendar((0..60).map(|n| (day(n), n % 10)));
    let scene = mono(&chart.y(Axis::new().unit("sets")));
    let key = items(&scene, "tl-key");
    let shades: Vec<_> = key.iter().map(|i| i.fill.clone()).collect();
    let expected: Vec<_> = (0..5).map(|i| Some(Paint::Level(i))).collect();
    assert_eq!(shades, expected);
    let (cells, words) = (rects(&scene, "tl-key"), labels(&scene, &["tl-tick"]));
    let word = |text: &str| words.iter().find(|l| l.text == text).unwrap();
    assert!(
        word("0 sets").bounds[2] < bounds(cells[0])[0],
        "least on the left"
    );
    assert!(
        word("9 sets").bounds[0] > bounds(cells[4])[2],
        "most on the right"
    );
    let under = rects(&scene, "tl-cell")
        .iter()
        .all(|c| c.y + c.h <= cells[0].y);
    assert!(under, "below the days");

    let quiet = Chart::calendar([(day(0), 0), (day(1), 0)]).scene();
    assert!(
        items(&quiet, "tl-key").is_empty(),
        "there is nothing to explain"
    );
}

#[test]
fn weekdays_and_months_are_named_where_they_start() {
    let scene = mono(&Chart::calendar((0..90).map(|n| (day(n), 1))));
    let words = labels(&scene, &["tl-tick"]);
    let find = |text: &str| words.iter().find(|l| l.text == text).unwrap();
    let cells = rects(&scene, "tl-cell");
    let monday = bounds(cells[0]);
    assert!((find("Mon").middle()[1] - monday[1].midpoint(monday[3])).abs() < 0.1);
    // 1 February 2026 is a Sunday, 27 days after the first Monday.
    let first = bounds(cells[27]);
    assert!((find("Feb").bounds[0] - first[0]).abs() < 0.1);
    assert!(find("Feb").bounds[3] < monday[1], "over the days");
    assert!(words.iter().any(|l| l.text == "Mar"));
}

#[test]
fn an_empty_calendar_says_no_data() {
    let none: [(Time, i32); 0] = [];
    for chart in [
        Chart::calendar(none),
        Chart::calendar([(day(0), None::<i32>)]),
        Chart::calendar(none).axes(false),
    ] {
        let scene = chart.scene();
        assert_eq!(texts(&scene, "tl-empty"), ["No data"]);
        assert_eq!(scene.summary, "No data.");
        assert!(scene.points.is_empty() && items(&scene, "tl-cell").is_empty());
        assert_eq!(scene.skipped, 0);
    }
}

#[test]
fn a_calendar_without_axes_is_only_its_days() {
    let days = (0..30).map(|n| (day(n), n));
    let calendar = Chart::calendar(days).axes(false);
    let titled = calendar.clone().title("Sets").scene();
    assert_eq!(texts(&titled, "tl-title"), ["Sets"]);
    assert_eq!(titled.items.len(), 31);
    let scene = calendar.scene();
    assert_eq!(scene.items.len(), 30);
    assert_eq!((scene.plot.x, scene.plot.y), (0, 0));
}

#[test]
fn a_calendar_heads_its_columns() {
    let scene = Chart::calendar([(day(0), 1)]).scene();
    assert_eq!([scene.x_label, scene.y_label], ["Date", "Value"]);
    let scene = Chart::calendar([(day(0), 1)])
        .y(Axis::new().label("Sets"))
        .scene();
    assert!(texts(&scene, "tl-label").is_empty(), "it is not drawn");
    assert_eq!(scene.y_label, "Sets");
}

#[test]
fn every_year_of_a_long_calendar_is_named() {
    for width in (300..900).step_by(20) {
        let days = (0..1000).map(|n| (Time::ymd(2024, 2, 1 + n), n % 7));
        let scene = mono(&Chart::calendar(days).size(width, 200));
        let shown = texts(&scene, "tl-tick");
        for year in ["2025", "2026"] {
            assert!(shown.contains(&year), "{width} px: {shown:?}");
        }
    }
}
