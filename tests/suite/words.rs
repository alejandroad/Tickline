//! What a chart says to someone who cannot see it.

use tickline::{Axis, Bar, Chart, Dot, Line, Rule, Time};

use crate::common::{texts, week};

#[test]
fn a_summary_tells_what_each_kind_of_chart_shows() {
    let kg = || Axis::new().unit("kg");
    let line = Line::new([(week(0), 100.0), (week(4), 140.0), (week(8), 122.5)]);
    let table = [
        (Chart::new(), "No data."),
        (
            Chart::new().y(kg()).mark(line.clone()),
            "3 points from 5 Jan 2026 to 2 Mar 2026; lowest 100 kg, highest 140 kg.",
        ),
        (
            (Chart::new().y(kg()).mark(line.name("Squat"))).mark(Rule::y(150).name("Goal")),
            "Squat: 3 points from 5 Jan 2026 to 2 Mar 2026; lowest 100 kg, highest 140 kg. \
             Goal: 150 kg.",
        ),
        (
            Chart::new().mark(Bar::new([("Squat", 140), ("Bench", 95)])),
            "2 bars from Squat to Bench; lowest 95, highest 140.",
        ),
        (
            Chart::new().mark(Bar::new([(140, "Squat"), (95, "Bench"), (180, "Deadlift")])),
            "3 bars from Squat to Deadlift; lowest 95, highest 180.",
        ),
        (
            Chart::new()
                .mark(Dot::new([(1, 5)]).name("Easy"))
                .mark(Dot::new([(1, 5), (2, 5)]).name("Long")),
            "Easy: 1 point, 1: 5. Long: 2 points from 1 to 2; all 5.",
        ),
        (
            Chart::new().mark(Dot::new([(1, 5), (1, 7)])),
            "2 points at 1; lowest 5, highest 7.",
        ),
        (
            Chart::sparkline([3, 5, 4]),
            "3 points from 0 to 2; lowest 3, highest 5.",
        ),
        (
            Chart::new()
                .stacked()
                .mark(Bar::new([("Mon", 3), ("Tue", 5)]).name("Legs"))
                .mark(Bar::new([("Mon", 4), ("Tue", 1)]).name("Back")),
            "Legs: 2 bars from Mon to Tue; lowest 3, highest 5. \
             Back: 2 bars from Mon to Tue; lowest 1, highest 4.",
        ),
    ];
    for (chart, summary) in table {
        assert_eq!(chart.scene().summary, summary);
    }
}

#[test]
fn a_calendar_sums_up_its_days() {
    let day = |n: u32| Time::ymd(2026, 1, 5 + n);
    let sets = [(day(0), 18), (day(2), 22), (day(3), 22), (day(6), 0)];
    let chart = Chart::calendar(sets).y(Axis::new().label("Sets").unit("sets"));
    assert_eq!(
        chart
            .clone()
            .mark(Dot::new([(day(1), 5)]).name("Run"))
            .scene()
            .summary,
        "Sets: 7 days from Mon 5 Jan 2026 to Sun 11 Jan 2026; 3 above zero, \
         the highest 22 sets on Wed 7 Jan 2026. Run: 1 day."
    );
    let dots = Dot::new([(day(1), 5), (day(2), 5)]);
    assert!(
        chart
            .mark(dots)
            .scene()
            .summary
            .ends_with(" Markers: 2 days.")
    );
    assert_eq!(
        Chart::calendar([(day(0), 0)]).scene().summary,
        "1 day from Mon 5 Jan 2026 to Mon 5 Jan 2026; none above zero."
    );
}

#[test]
fn a_line_and_its_own_markers_are_described_once() {
    let data = [(0, 1), (1, 3)];
    let chart = Chart::new()
        .mark(Line::new(data).name("Squat"))
        .mark(Dot::new(data).name("Squat"));
    let once = "Squat: 2 points from 0 to 1; lowest 1, highest 3.";
    assert_eq!(chart.scene().summary, once);
}

#[test]
fn a_rule_without_a_name_is_not_worth_a_sentence() {
    let chart = Chart::new().mark(Line::new([(0, 1), (1, 3)]));
    let summary = chart.scene().summary;
    assert_eq!(chart.mark(Rule::y(2)).scene().summary, summary);
}

#[test]
fn a_title_is_drawn_and_names_the_chart() {
    let line = || Line::new([(0, 1), (1, 3)]);
    let scene = Chart::new().title("Squat").mark(line()).scene();
    assert_eq!(texts(&scene, "tl-title"), ["Squat"]);
    assert_eq!(scene.title, "Squat");
    let bare = Chart::new().mark(line()).scene();
    assert!(scene.plot.y > bare.plot.y, "the title takes room");
    assert_eq!(bare.title, "");
}

#[test]
fn an_alternative_names_the_chart_and_draws_nothing() {
    let line = || Line::new([(0, 1), (1, 3)]);
    let bare = Chart::new().mark(line()).scene();
    let scene = Chart::new().alt("Squat over time").mark(line()).scene();
    assert_eq!(scene.title, "Squat over time");
    assert_eq!(scene.items, bare.items);

    let both = Chart::new()
        .title("Squat")
        .alt("Squat over time")
        .mark(line());
    let scene = both.scene();
    assert_eq!(texts(&scene, "tl-title"), ["Squat"]);
    assert_eq!(scene.title, "Squat over time");
}

#[test]
fn a_label_says_the_series_the_place_and_the_value() {
    let label = |chart: Chart| {
        let scene = chart.scene();
        scene.label(&scene.points[0])
    };
    let kg = Axis::new().unit("kg");
    let data = [(week(0), 140), (week(1), 145)];
    let chart = Chart::new().y(kg.clone());
    assert_eq!(
        label(chart.clone().mark(Line::new(data).name("Squat"))),
        "Squat, 5 Jan 2026: 140 kg"
    );
    assert_eq!(label(chart.mark(Line::new(data))), "5 Jan 2026: 140 kg");
    let lying = Bar::new([(140, "Squat")]).name("Best");
    assert_eq!(label(Chart::new().x(kg).mark(lying)), "Best, Squat: 140 kg");
}

#[test]
fn numbers_are_read_with_a_true_minus() {
    let scene = Chart::new().mark(Line::new([(0, -1.5), (1, 3.0)])).scene();
    assert_eq!(scene.points[0].y_text, "\u{2212}1.5");
}

#[test]
fn a_summary_speaks_only_of_what_a_fixed_axis_shows() {
    let chart = Chart::new()
        .x(Axis::new().domain(0..=10))
        .y(Axis::new().domain(0..=10));
    let data = [(1, 5), (2, 50), (3, 6), (99, 7)];
    let scene = chart.clone().mark(Line::new(data)).scene();
    assert_eq!(scene.summary, "2 points from 1 to 3; lowest 5, highest 6.");
    let scene = chart.mark(Bar::new(data)).scene();
    assert_eq!(scene.summary, "3 bars from 1 to 3; lowest 5, highest 50.");
}
