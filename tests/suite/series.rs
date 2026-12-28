//! How marks become series: their names, colours, classes and legend.

use tickline::{Bar, Chart, Dot, Line, Paint, Rule, Shape, Symbol};

use crate::common::{has, items, texts};

const DATA: [(i32, i32); 3] = [(0, 1), (1, 3), (2, 2)];

fn line() -> Line {
    Line::new(DATA)
}

#[test]
fn marks_with_one_name_are_one_series() {
    let scene = Chart::new()
        .mark(line().name("Squat"))
        .mark(line().name("Bench"))
        .mark(Dot::new([(1, 3)]).name("Squat"))
        .mark(Bar::new(DATA).name("Bench"))
        .scene();
    assert_eq!(scene.series, ["Squat", "Bench"]);
    assert_eq!(texts(&scene, "tl-legend"), ["Squat", "Bench"]);
    for (kind, series) in [("tl-dot", 0), ("tl-bar", 1)] {
        let item = items(&scene, kind)[0];
        assert!(has(item, &format!("tl-series-{series}")), "{}", item.class);
        assert_eq!(item.fill, Some(Paint::Series(series)));
    }
    for (line, series) in items(&scene, "tl-line").into_iter().zip(0..) {
        assert!(has(line, &format!("tl-series-{series}")), "{}", line.class);
        assert_eq!(line.stroke, Some(Paint::Series(series)));
    }
}

#[test]
fn marks_without_names_are_series_of_their_own() {
    let scene = Chart::new().mark(line()).mark(Dot::new([(1, 5)])).scene();
    assert_eq!(scene.series, ["Series 1", "Series 2"]);
    assert_eq!(items(&scene, "tl-dot")[0].fill, Some(Paint::Series(1)));
    assert!(
        texts(&scene, "tl-legend").is_empty(),
        "nothing to call them"
    );

    let lone = Chart::new().mark(line()).scene();
    assert_eq!(lone.series, [""], "no need to tell one apart");
    assert_eq!(lone.label(&lone.points[0]), "0: 1");
}

#[test]
fn a_legend_shows_only_with_two_named_series() {
    let legend = |chart: Chart| texts(&chart.scene(), "tl-legend").len();
    let one = Chart::new().mark(line().name("Squat"));
    assert_eq!(legend(one.clone()), 0);
    assert_eq!(legend(one.clone().mark(Dot::new(DATA).name("Squat"))), 0);
    assert_eq!(legend(one.clone().mark(Rule::y(2).name("Goal"))), 0);
    assert_eq!(legend(one.clone().mark(line())), 0, "one of two is named");
    let two = one.mark(line().name("Bench"));
    assert_eq!(legend(two.clone()), 2);
    assert_eq!(legend(two.legend(false)), 0);
}

#[test]
fn turning_the_legend_off_gives_its_room_to_the_plot() {
    let chart = Chart::new()
        .mark(line().name("Squat"))
        .mark(line().name("Bench"));
    let without = chart.clone().legend(false).scene();
    assert!(items(&without, "tl-swatch").is_empty());
    assert!(without.plot.h > chart.scene().plot.h);
    assert_eq!(
        without.series,
        ["Squat", "Bench"],
        "points keep their names"
    );
}

#[test]
fn a_swatch_looks_like_its_series() {
    let scene = Chart::new()
        .mark(line().name("line"))
        .mark(Dot::new(DATA).symbol(Symbol::Diamond).name("dot"))
        .mark(Bar::new(DATA).name("bar").color("#123456"))
        .scene();
    let swatches = items(&scene, "tl-swatch");
    assert!(matches!(swatches[0].shape, Shape::Line(_)));
    assert!(matches!(&swatches[1].shape, Shape::Polygon(p) if p.len() == 4));
    assert!(matches!(swatches[2].shape, Shape::Rect { .. }));
    assert_eq!(swatches[0].stroke, Some(Paint::Series(0)));
    assert_eq!(swatches[1].fill, Some(Paint::Series(1)));
    assert_eq!(swatches[2].fill, Some(Paint::Color("#123456".into())));
}

#[test]
fn a_color_paints_every_part_of_its_mark_and_no_other() {
    let own = Some(Paint::Color("tomato".into()));
    let scene = Chart::new()
        .mark(line().area().dots().color("tomato"))
        .mark(Dot::new(DATA).color("tomato"))
        .mark(Bar::new(DATA).color("tomato"))
        .mark(Rule::y(2).color("tomato"))
        .mark(line())
        .scene();
    for item in &scene.items {
        let mine = ["tl-series-0", "tl-series-1", "tl-series-2", "tl-rule"];
        if mine.iter().any(|class| has(item, class)) {
            assert_eq!(item.fill.as_ref().or(item.stroke.as_ref()), own.as_ref());
        } else {
            assert!(item.fill != own && item.stroke != own, "{item:?}");
        }
    }
    assert_eq!(items(&scene, "tl-line")[1].stroke, Some(Paint::Series(3)));
}

#[test]
fn a_class_is_added_to_every_shape_of_its_mark() {
    let scene = Chart::new()
        .mark(line().area().dots().class("mine"))
        .mark(Dot::new(DATA).class("mine"))
        .mark(Bar::new(DATA).class("mine"))
        .mark(Rule::y(2).class("mine"))
        .mark(line())
        .scene();
    for item in &scene.items {
        let kinds = ["tl-line", "tl-area", "tl-dot", "tl-bar", "tl-rule"];
        let drawn = kinds.iter().any(|kind| has(item, kind));
        assert_eq!(
            has(item, "mine"),
            drawn && !has(item, "tl-series-3"),
            "{item:?}"
        );
    }
}

#[test]
fn classes_add_up() {
    let scene = Chart::new().mark(line().class("a b").class("c")).scene();
    assert_eq!(
        items(&scene, "tl-line")[0].class,
        "tl-line tl-series-0 a b c"
    );
}

#[test]
fn a_ninth_series_starts_the_palette_again() {
    let mut chart = Chart::new();
    for i in 0..9 {
        chart = chart.mark(line().name(format!("Lift {i}")));
    }
    let scene = chart.scene();
    let colour = |i: usize| {
        let paint = items(&scene, "tl-line")[i].stroke.as_ref().unwrap();
        scene.theme.paint(paint)
    };
    assert_eq!(colour(8), colour(0));
    assert_ne!(colour(7), colour(0));
}
