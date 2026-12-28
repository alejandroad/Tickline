//! That the public types fit where Rust programs put them.

use std::fmt::Debug;

use tickline::{
    Axis, Bar, Chart, Datum, Dot, Item, Line, Paint, Rect, Rule, Scene, Shape, Symbol, TextMetrics,
    Theme, Time, Value,
};

#[test]
fn every_type_can_be_shared_copied_and_printed() {
    fn holds<T: Send + Sync + Clone + Debug + 'static>() {}
    holds::<Chart>();
    holds::<Axis>();
    holds::<Line>();
    holds::<Dot>();
    holds::<Bar>();
    holds::<Rule>();
    holds::<Symbol>();
    holds::<Theme>();
    holds::<Time>();
    holds::<Value>();
    holds::<Scene>();
    holds::<Item>();
    holds::<Shape>();
    holds::<Paint>();
    holds::<Rect>();
    holds::<Datum>();
}

#[test]
fn a_chart_is_a_value() {
    let mut charts = vec![Chart::default(), Chart::new()];
    charts.extend((1..4).map(|n| Chart::new().mark(Line::new((0..n).map(|i| (i, i))))));
    let points = |charts: &[Chart]| -> Vec<usize> {
        charts.iter().map(|c| c.scene().points.len()).collect()
    };
    let here = points(&charts);
    assert_eq!(here, [0, 0, 1, 2, 3]);
    let there = std::thread::spawn(move || points(&charts)).join().unwrap();
    assert_eq!(there, here);
}

#[test]
fn marks_can_be_added_in_a_loop() {
    let lifts = [("Squat", [140, 145]), ("Bench", [95, 100])];
    let chart = lifts.iter().fold(Chart::new(), |chart, (name, loads)| {
        chart.mark(Line::new(loads.iter().enumerate()).name(*name))
    });
    assert_eq!(chart.scene().series, ["Squat", "Bench"]);
}

#[test]
fn a_font_is_three_answers() {
    struct Wide;
    impl TextMetrics for Wide {
        fn width(&self, text: &str) -> f64 {
            text.chars().count() as f64 * 30.0
        }
        fn size(&self) -> u32 {
            14
        }
        fn family(&self) -> &str {
            "Wide"
        }
    }
    let chart = Chart::new().mark(Line::new([(0, 1000), (1, 9000)]));
    let (usual, wide) = (chart.scene(), chart.scene_with(&Wide));
    assert_eq!(
        (usual.font_size, usual.font_family.as_str()),
        (12, "system-ui, sans-serif")
    );
    assert_eq!((wide.font_size, wide.font_family.as_str()), (14, "Wide"));
    assert!(wide.plot.x > usual.plot.x, "labels take the room they need");
}

/// A font that measures nonsense must not take the chart with it.
#[test]
fn a_broken_font_still_draws() {
    struct Broken(f64, u32);
    impl TextMetrics for Broken {
        fn width(&self, _: &str) -> f64 {
            self.0
        }
        fn size(&self) -> u32 {
            self.1
        }
    }
    for width in [f64::NAN, f64::INFINITY, -50.0, 0.0, 1e300] {
        for size in [0, 12, u32::MAX] {
            for (kind, chart) in crate::common::every_kind() {
                let scene = chart.scene_with(&Broken(width, size));
                let far = crate::common::coordinates(&scene)
                    .into_iter()
                    .map(i32::abs)
                    .max();
                assert!(far.unwrap_or(0) <= 1_000_000_000, "{kind}, {width}, {size}");
            }
        }
    }
}
