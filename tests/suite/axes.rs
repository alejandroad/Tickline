//! How an axis places values and writes them.

use tickline::{Axis, Bar, Chart, Dot, Line, Rule, Scene, Time};

use crate::common::{
    Label, Mono, Rng, items, lines, mono, px, texts, week, words, x_ticks, y_ticks,
};

/// How the labels of an axis are written, for reading them back.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    Plain,
    Unit,
    Prefix,
    Percent,
    Compact,
    Duration,
}

const STYLES: [Style; 6] = [
    Style::Plain,
    Style::Unit,
    Style::Prefix,
    Style::Percent,
    Style::Compact,
    Style::Duration,
];

impl Style {
    fn axis(self) -> Axis {
        let axis = Axis::new();
        match self {
            Style::Plain => axis,
            Style::Unit => axis.unit("kg"),
            Style::Prefix => axis.prefix("$"),
            Style::Percent => axis.percent(),
            Style::Compact => axis.compact(),
            Style::Duration => axis.duration(),
        }
    }

    /// The number a label stands for.
    fn read(self, label: &str) -> f64 {
        let mut body = label.trim_start_matches('\u{2212}');
        let mut scale = if body.len() < label.len() { -1.0 } else { 1.0 };
        match self {
            Style::Plain => {}
            Style::Unit => body = body.strip_suffix(" kg").expect(label),
            Style::Prefix => body = body.strip_prefix('$').expect(label),
            Style::Percent => {
                body = body.strip_suffix('%').expect(label);
                scale /= 100.0;
            }
            Style::Compact => {
                for (suffix, unit) in [("k", 1e3), ("M", 1e6), ("B", 1e9), ("T", 1e12)] {
                    if let Some(rest) = body.strip_suffix(suffix) {
                        (body, scale) = (rest, scale * unit);
                    }
                }
            }
            Style::Duration => {
                let part = |p: &str| p.parse::<f64>().expect(label);
                return scale * body.split(':').fold(0.0, |t, p| t * 60.0 + part(p));
            }
        }
        let number = body.replace(',', "").replace('\u{2212}', "-");
        scale * number.parse::<f64>().expect(label)
    }
}

/// What must be the same on every label of an axis: the number of decimals,
/// the letters after the number, and how many parts a clock has.
fn notation(label: &str) -> (usize, String, usize) {
    let number = label.split('e').next().unwrap();
    let decimals = number.split_once('.').map_or(0, |(_, rest)| {
        rest.chars().take_while(char::is_ascii_digit).count()
    });
    let letters = |c: &char| c.is_alphabetic() || *c == '%';
    let letters = label.chars().filter(letters).collect();
    (decimals, letters, label.matches(':').count())
}

/// Where the grid and zero lines of a y axis are, from the bottom up.
fn rows(scene: &Scene) -> Vec<f64> {
    let across = |class| lines(scene, class).into_iter().map(|l| px(l[0][1]));
    let mut rows: Vec<f64> = across("tl-grid").chain(across("tl-axis")).collect();
    rows.sort_by(|a, b| b.total_cmp(a));
    rows
}

#[test]
fn the_labels_of_an_axis_always_match() {
    let mut rng = Rng(0x5eed);
    for round in 0..1_500 {
        let style = *rng.pick(&STYLES);
        // Real series: from thousandths to billions, near zero and far from it.
        let size = 10f64.powf(rng.unit() * 12.0 - 3.0);
        let from = [0.0, -0.5, 3.0, 40.0][rng.below(4) as usize] * size;
        let whole = rng.coin();
        let data: Vec<(u32, f64)> = (0..2 + rng.below(12))
            .map(|i| (i, from + rng.unit() * size))
            .map(|(i, v)| (i, if whole { v.round() } else { v }))
            .collect();
        let height = 100 + rng.below(500);
        let chart = Chart::new().size(640, height).y(style.axis());
        let scene = mono(&chart.mark(Line::new(&data)));
        let ticks = y_ticks(&scene);
        let labels = words(&ticks);
        let say = || format!("round {round}: {style:?} {labels:?} for {data:?}");

        // A bare "0" goes with 0.5k and 5e20: it needs no decimals or suffix.
        let bare = |l: &str| l == "0" && labels.iter().any(|l| l.contains(char::is_alphabetic));
        let written: Vec<_> = (labels.iter().filter(|l| !bare(l)))
            .map(|l| notation(l))
            .collect();
        assert!(written.windows(2).all(|w| w[0] == w[1]), "{}", say());

        let values: Vec<f64> = labels.iter().map(|l| style.read(l)).collect();
        if let [first, second, ..] = values[..] {
            let step = second - first;
            assert!(step > 0.0, "labels rise: {}", say());
            let even = |w: &[f64]| ((w[1] - w[0]) / step - 1.0).abs() < 1e-6;
            assert!(values.windows(2).all(even), "even steps: {}", say());
        }

        // Each label is centred on a line of its own. Labels too close
        // together are thinned, so there can be more lines than labels.
        let rows = rows(&scene);
        for tick in &ticks {
            let near = (rows.iter()).any(|row| (tick.middle()[1] - row).abs() <= 1.0);
            assert!(near, "{tick:?} is on none of {rows:?}: {}", say());
        }
        let gaps: Vec<f64> = rows.windows(2).map(|w| w[0] - w[1]).collect();
        let even = gaps.iter().all(|g| (g - gaps[0]).abs() <= 1.0);
        assert!(even, "{rows:?}: {}", say());
    }
}

#[test]
fn a_label_says_the_value_of_its_place() {
    let mut rng = Rng(31);
    for round in 0..400 {
        let size = 10f64.powf(rng.unit() * 8.0 - 2.0);
        let data = [0, 1, 2].map(|i| (i, (rng.unit() - 0.4) * size));
        let axis = match round % 2 {
            0 => Axis::new(),
            _ => Axis::new().reverse(),
        };
        let scene = mono(&Chart::new().y(axis).mark(Dot::new(data)));
        let ticks = y_ticks(&scene);
        let (a, b) = (&ticks[0], &ticks[ticks.len() - 1]);
        let (low, high) = (Style::Plain.read(&a.text), Style::Plain.read(&b.text));
        for p in &scene.points {
            let along = (px(p.y) - a.middle()[1]) / (b.middle()[1] - a.middle()[1]);
            let read = low + along * (high - low);
            assert!(
                (read - data[p.row].1).abs() < (high - low) * 0.001,
                "{p:?} reads as {read} between {a:?} and {b:?}, not {:?}",
                data[p.row]
            );
        }
    }
}

#[test]
fn whole_data_never_gets_a_fraction_of_a_tick() {
    let mut rng = Rng(77);
    for round in 0..600 {
        let from = [0, 1, -3, 2020, 100_000][rng.below(5) as usize];
        let spread = 1 + rng.below(9);
        let n = 1 + rng.below(6);
        let mut value = || from + i64::from(rng.below(spread));
        let data: Vec<(i64, i64)> = (0..n).map(|_| (value(), value())).collect();
        let chart = Chart::new().size(700, 600);
        let chart = match round % 4 {
            0 => chart.mark(Line::new(&data)),
            1 => chart.mark(Dot::new(&data)),
            2 => chart.mark(Bar::new(&data)),
            _ => (chart.stacked().mark(Bar::new(&data))).mark(Bar::new(&data)),
        };
        for tick in texts(&chart.scene(), "tl-tick") {
            assert!(!tick.contains('.'), "{tick} on an axis of {data:?}");
        }
    }
}

#[test]
fn whole_seconds_each_get_one_label() {
    for (low, high) in [(10, 12), (0, 1), (55, 58), (3_598, 3_601), (290, 330)] {
        let data = [(0, low), (1, high)];
        let scene = mono(&Chart::new().y(Axis::new().duration()).mark(Line::new(data)));
        let ticks = y_ticks(&scene);
        let mut once = words(&ticks);
        once.dedup();
        assert_eq!(words(&ticks), once, "{low} to {high} seconds");
    }
}

/// The y axis of a chart of two values, as its ticks and its last value.
fn written(axis: Axis, values: [f64; 2]) -> (String, String) {
    let data = [(0, values[0]), (1, values[1])];
    let scene = mono(&Chart::new().y(axis).mark(Line::new(data)));
    let ticks = words(&y_ticks(&scene)).join(" | ");
    (ticks, scene.points[1].y_text.clone())
}

#[test]
fn an_axis_writes_numbers_in_the_style_it_is_given() {
    let axis = Axis::new;
    let table = [
        (
            axis(),
            [95.0, 104.5],
            "94 | 96 | 98 | 100 | 102 | 104 | 106",
            "104.5",
        ),
        (
            axis().unit("kg"),
            [95.5, 98.0],
            "95.5 kg | 96.0 kg | 96.5 kg | 97.0 kg | 97.5 kg | 98.0 kg",
            "98 kg",
        ),
        (
            axis().unit("°C"),
            [20.0, 24.0],
            "20°C | 21°C | 22°C | 23°C | 24°C",
            "24°C",
        ),
        (
            axis().prefix("$"),
            [0.0, 12_500.0],
            "$0 | $5,000 | $10,000 | $15,000",
            "$12,500",
        ),
        (
            axis().percent(),
            [0.0, 0.5],
            "0% | 10% | 20% | 30% | 40% | 50%",
            "50%",
        ),
        (
            axis().compact(),
            [0.0, 12_400.0],
            "0 | 5k | 10k | 15k",
            "12,400",
        ),
        (
            axis().compact(),
            [0.0, 1_250_000.0],
            "0 | 0.5M | 1.0M | 1.5M",
            "1,250,000",
        ),
        (
            axis().duration(),
            [285.0, 330.0],
            "4:40 | 4:50 | 5:00 | 5:10 | 5:20 | 5:30",
            "5:30",
        ),
        (
            axis().duration(),
            [0.0, 5_400.0],
            "0:00:00 | 0:15:00 | 0:30:00 | 0:45:00 | 1:00:00 | 1:15:00 | 1:30:00",
            "1:30:00",
        ),
    ];
    for (axis, values, ticks, value) in table {
        assert_eq!(written(axis, values), (ticks.into(), value.into()));
    }
}

#[test]
fn styles_apply_to_the_x_axis_as_well() {
    let chart = Chart::new()
        .x(Axis::new().unit("km"))
        .y(Axis::new().prefix("$"))
        .mark(Line::new([(0, 1), (10, 2)]));
    let scene = mono(&chart);
    assert_eq!(
        words(&x_ticks(&scene)),
        ["0 km", "2 km", "4 km", "6 km", "8 km", "10 km"]
    );
    assert_eq!(scene.points[1].x_text, "10 km");
    assert_eq!(scene.points[1].y_text, "$2");
}

#[test]
fn a_custom_format_writes_ticks_values_and_the_summary() {
    let axis = Axis::new()
        .unit("lost")
        .format(|v| format!("<{}>", v * 2.0));
    let scene = mono(&Chart::new().y(axis).mark(Line::new([(0, 10), (1, 12)])));
    assert_eq!(words(&y_ticks(&scene)), ["<20>", "<22>", "<24>"]);
    assert_eq!(scene.points[0].y_text, "<20>");
    assert!(scene.summary.ends_with("lowest <20>, highest <24>."));
}

#[test]
fn a_custom_format_never_sees_rounding_noise() {
    let axis = Axis::new().format(|v| v.to_string());
    let data = [(0, 0.1), (1, 0.1 + 0.2)];
    let scene = mono(&Chart::new().y(axis).mark(Line::new(data)));
    assert_eq!(scene.points[1].y_text, "0.3");
    let ticks = y_ticks(&scene);
    assert!(words(&ticks).iter().all(|t| t.len() <= 4), "{ticks:?}");
}

#[test]
fn a_custom_time_format_writes_ticks_and_values() {
    let axis = Axis::new().format_time(|t| format!("day {}", t.date().2));
    let days = [(Time::ymd(2026, 1, 5), 1), (Time::ymd(2026, 1, 11), 2)];
    let scene = mono(&Chart::new().x(axis).mark(Line::new(days)));
    assert_eq!(
        words(&x_ticks(&scene)),
        [
            "day 5", "day 6", "day 7", "day 8", "day 9", "day 10", "day 11"
        ]
    );
    assert_eq!(scene.points[1].x_text, "day 11");
}

#[test]
fn time_ticks_fall_where_a_calendar_turns() {
    let day = Time::ymd;
    let monday = Time::ymd(2026, 1, 5);
    for (from, to, expected) in [
        (
            monday.at(7, 0),
            monday.at(31, 0),
            "09:00 | 12:00 | 15:00 | 18:00 | 21:00 | 6 Jan | 03:00 | 06:00",
        ),
        (
            monday.at(10, 1),
            monday.at(10, 40),
            "10:05 | 10:10 | 10:15 | 10:20 | 10:25 | 10:30 | 10:35 | 10:40",
        ),
        (
            day(2026, 2, 26),
            day(2026, 3, 3),
            "26 Feb | 27 Feb | 28 Feb | 1 Mar | 2 Mar | 3 Mar",
        ),
        (
            day(2025, 12, 18),
            day(2026, 1, 21),
            "22 Dec | 29 Dec | 5 Jan | 12 Jan | 19 Jan",
        ),
        (
            day(2025, 9, 10),
            day(2026, 3, 20),
            "Oct | Nov | Dec | 2026 | Feb | Mar",
        ),
        (
            day(2018, 5, 1),
            day(2025, 5, 1),
            "2019 | 2020 | 2021 | 2022 | 2023 | 2024 | 2025",
        ),
    ] {
        let scene = mono(&Chart::new().mark(Line::new([(from, 1), (to, 2)])));
        assert_eq!(words(&x_ticks(&scene)).join(" | "), expected);
    }
}

#[test]
fn a_time_tick_is_under_its_own_day() {
    let days = (0..12).map(|d| (Time::ymd(2026, 1, 3 + d), d));
    let scene = mono(&Chart::new().mark(Dot::new(days)));
    let ticks = x_ticks(&scene);
    assert!(ticks.len() >= 5);
    for tick in ticks {
        let date = format!("{} 2026", tick.text);
        let point = scene.points.iter().find(|p| p.x_text == date).unwrap();
        let apart = (px(point.x) - tick.middle()[0]).abs();
        assert!(apart < 0.02, "{tick:?} {point:?}");
    }
}

#[test]
fn a_time_of_day_shows_only_when_the_axis_is_that_fine() {
    let at = |days: [u32; 2]| {
        let data = days.map(|d| (Time::ymd(2026, 1, d).at(18, 30), d));
        let scene = Chart::new().mark(Dot::new(data)).scene();
        scene.points[0].x_text.clone()
    };
    assert_eq!(at([5, 26]), "5 Jan 2026");
    assert_eq!(at([5, 6]), "5 Jan 2026 18:30");
}

#[test]
fn dates_without_a_time_of_day_get_whole_days() {
    for days in 2..10 {
        let data = (0..days).map(|d| (Time::ymd(2026, 1, 5 + d), d));
        let scene = mono(&Chart::new().mark(Line::new(data)));
        assert_eq!(scene.points[0].x_text, "5 Jan 2026", "{days} days");
        let ticks = x_ticks(&scene);
        assert!(
            !words(&ticks).join(" ").contains(':'),
            "{:?}",
            words(&ticks)
        );
    }
}

#[test]
fn a_log_axis_gives_equal_ratios_equal_distances() {
    let data = [(1, 1), (10, 10), (100, 100), (1000, 1000)];
    let log = || Axis::new().log();
    let scene = mono(&Chart::new().x(log()).y(log()).mark(Dot::new(data)));
    for (name, at) in [("x", 0), ("y", 1)] {
        let place = |i: usize| [scene.points[i].x, scene.points[i].y][at];
        let steps = [1, 2, 3].map(|i| place(i) - place(i - 1));
        let even = |s: &i32| *s != 0 && (s - steps[0]).abs() <= 1;
        assert!(steps.iter().all(even), "{name}: {steps:?}");
    }
    assert_eq!(words(&y_ticks(&scene)), ["1", "10", "100", "1000"]);
    assert_eq!(
        words(&x_ticks(&scene)),
        ["1", "3", "10", "30", "100", "300", "1000"]
    );
}

#[test]
fn a_log_axis_leaves_out_what_has_no_logarithm_and_says_so() {
    let log = || Chart::new().y(Axis::new().log());
    let data = [(1, 1.0), (2, 0.0), (3, -5.0), (4, 10.0), (5, f64::NAN)];
    let scene = log().mark(Line::new(data)).scene();
    assert_eq!((scene.points.len(), scene.skipped), (2, 3));
    assert_eq!(
        scene.summary,
        "2 points from 1 to 4; lowest 1, highest 10. 1 point could not be drawn. \
         2 points at or below zero were left out of the log axis."
    );
    let one = log().mark(Line::new([(1, 0), (2, 5)])).scene();
    assert!(
        (one.summary).ends_with("1 point at or below zero was left out of the log axis."),
        "{}",
        one.summary
    );
}

#[test]
fn a_log_axis_has_at_least_two_labels() {
    let mut rng = Rng(8);
    for (w, h) in [(160, 90), (320, 160), (640, 320)] {
        for _ in 0..200 {
            let low = 10f64.powf(rng.unit() * 6.0 - 3.0);
            let high = low * 10f64.powf(rng.unit() * 5.0 + 0.05);
            let chart = Chart::new().size(w, h).y(Axis::new().log());
            let ticks = y_ticks(&mono(&chart.mark(Line::new([(0, low), (1, high)]))));
            let labels = words(&ticks);
            assert!(labels.len() >= 2, "{w}x{h}: {labels:?} for {low}..{high}");
        }
    }
}

#[test]
fn log_is_only_for_numbers() {
    let data = [(week(0), 1), (week(1), 2), (week(2), 3)];
    let scene = |x| Chart::new().x(x).mark(Line::new(data)).scene();
    assert_eq!(scene(Axis::new().log()), scene(Axis::new()));
}

#[test]
fn a_reversed_axis_runs_the_other_way() {
    let data = [(0, 200), (10, 300)];
    let reverse = || Axis::new().reverse();
    let up = Chart::new().mark(Dot::new(data)).scene();
    assert!(up.points[0].y > up.points[1].y, "larger is higher");
    let down = Chart::new().y(reverse()).mark(Dot::new(data)).scene();
    assert!(down.points[0].y < down.points[1].y, "larger is lower");
    let left = Chart::new().x(reverse()).mark(Dot::new(data)).scene();
    assert_eq!(left.points[0].x_text, "10", "larger is further left");

    let names = reverse().categories(["a", "b", "c"]);
    let chart = Chart::new().x(names).mark(Dot::new([("a", 1)]));
    let mut ticks = x_ticks(&mono(&chart));
    ticks.sort_by(|a, b| a.bounds[0].total_cmp(&b.bounds[0]));
    assert_eq!(words(&ticks), ["c", "b", "a"]);
}

#[test]
fn a_fixed_domain_sets_the_ends_in_either_order() {
    let scene = |axis: Axis| mono(&Chart::new().y(axis).mark(Line::new([(0, 40), (1, 60)])));
    let fixed = scene(Axis::new().domain(0..=100));
    assert_eq!(
        words(&y_ticks(&fixed)),
        ["0", "20", "40", "60", "80", "100"]
    );
    assert_eq!(fixed, scene(Axis::new().domain(0..100)), "`..` too");
    let (low, high) = (0, 100);
    assert_eq!(fixed, scene(Axis::new().domain(high..=low)));
    let bottom = fixed.plot.y + fixed.plot.h;
    assert_eq!(bottom - fixed.points[0].y, fixed.plot.h * 40 / 100);

    let ragged = scene(Axis::new().domain(36..=64));
    let ticks = y_ticks(&ragged);
    assert_eq!(words(&ticks), ["40", "45", "50", "55", "60"]);
    let bottom = px(ragged.plot.y + ragged.plot.h);
    assert!(ticks[0].middle()[1] < bottom - 20.0, "40 is above the end");
}

#[test]
fn one_end_of_an_axis_can_be_fixed_and_the_other_fits_the_data() {
    let ticks = |axis: Axis| {
        let scene = mono(&Chart::new().y(axis).mark(Line::new([(0, 41), (1, 58)])));
        words(&y_ticks(&scene)).join(" ")
    };
    assert_eq!(ticks(Axis::new()), "40 45 50 55 60");
    assert_eq!(ticks(Axis::new().domain(0..)), "0 10 20 30 40 50 60");
    assert_eq!(ticks(Axis::new().domain(..=100)), "40 50 60 70 80 90 100");
}

#[test]
fn a_value_is_rounded_only_when_it_has_many_decimals() {
    let said = |low: f64, high: f64| {
        let scene = Chart::new().mark(Line::new([(0, low), (1, high)])).scene();
        scene.points[1].y_text.clone()
    };
    assert_eq!(said(100.0, 102.125), "102.125");
    assert_eq!(said(100.0, 168.017_647), "168.02");
    assert_eq!(said(0.0, 1.0 / 3.0), "0.333", "two more than the ticks");
    assert_eq!(
        said(0.0, 0.001_234_5),
        "0.001234",
        "small values keep digits"
    );
}

#[test]
fn a_domain_can_be_times() {
    let year = Axis::new().domain(Time::ymd(2026, 1, 1)..=Time::ymd(2026, 12, 31));
    let chart = Chart::new().x(year);
    let scene = mono(&chart.mark(Line::new([(week(0), 1), (week(4), 2)])));
    let ticks = x_ticks(&scene);
    assert_eq!(words(&ticks), ["2026", "Mar", "May", "Jul", "Sep", "Nov"]);
}

#[test]
fn a_domain_that_makes_no_sense_is_ignored() {
    let y = |axis| {
        let line = Line::new([(1, 1), (2, 10)]);
        Chart::new().y(axis).mark(line).scene()
    };
    let free = y(Axis::new());
    assert_eq!(y(Axis::new().domain(f64::NAN..)), free);
    assert_eq!(y(Axis::new().domain(..f64::INFINITY)), free);
    assert_eq!(y(Axis::new().domain("a".."b")), free);
    assert_eq!(
        y(Axis::new().domain(week(0)..week(9))),
        free,
        "no dates here"
    );

    let log = || Axis::new().log();
    let free = y(log());
    assert_eq!(y(log().domain(0..)), free, "log axes cannot reach zero");
    assert_ne!(y(log().domain(1..=1000)), free);

    let x = |axis| {
        let bar = Bar::new([("Mon", 1), ("Tue", 2)]);
        Chart::new().x(axis).mark(bar).scene()
    };
    assert_eq!(x(Axis::new().domain(0..5)), x(Axis::new()), "categories");
}

#[test]
fn an_axis_without_a_domain_ends_on_ticks_around_the_data() {
    let mut rng = Rng(1234);
    for _ in 0..300 {
        let size = 10f64.powf(rng.unit() * 20.0 - 10.0);
        let data = [0, 1, 2].map(|i| (i, (rng.unit() - 0.3) * size));
        let scene = Chart::new().mark(Line::new(data)).scene();
        let rows = rows(&scene);
        let (top, bottom) = (px(scene.plot.y), px(scene.plot.y + scene.plot.h));
        assert!((rows[0] - bottom).abs() <= 1.0, "{data:?}");
        assert!((rows[rows.len() - 1] - top).abs() <= 1.0, "{data:?}");
        assert_eq!(scene.points.len(), 3);
        for p in &scene.points {
            assert!((top..=bottom).contains(&px(p.y)), "{data:?}");
        }
    }
}

#[test]
fn the_zero_line_stands_out_from_the_grid() {
    let scene = mono(&Chart::new().mark(Line::new([(0, -5), (1, 5)])));
    let [axis] = lines(&scene, "tl-axis")[..] else {
        panic!("one zero line")
    };
    let ticks = y_ticks(&scene);
    let zero = ticks.iter().find(|t| t.text == "0").unwrap();
    assert!((zero.middle()[1] - px(axis[0][1])).abs() <= 1.0);
    let grid = lines(&scene, "tl-grid");
    assert_eq!(grid.len(), ticks.len() - 1, "a line for every other tick");
    assert!(grid.iter().all(|l| l[0][1] != axis[0][1]));

    let far = Chart::new().mark(Line::new([(0, 100), (1, 105)])).scene();
    assert!(items(&far, "tl-axis").is_empty(), "no zero on this axis");
}

#[test]
fn grid_lines_are_sharp_and_span_the_plot() {
    let scene = Chart::new().mark(Line::new([(0, 97), (1, 131)])).scene();
    let grid = lines(&scene, "tl-grid");
    assert!(grid.len() >= 3);
    for line in grid {
        assert_eq!(line[0][1].rem_euclid(100), 50, "one row of pixels");
        let ends = [line[0][0], line[1][0]];
        assert_eq!(ends, [scene.plot.x, scene.plot.x + scene.plot.w]);
    }
}

#[test]
fn charts_with_everyday_labels_line_up() {
    let mut left = Vec::new();
    for (axis, low, high) in [
        (Axis::new(), 0.0, 5.0),
        (Axis::new(), 0.0, 16_000.0),
        (Axis::new(), -40.0, 40.0),
        (Axis::new().unit("kg"), 80.0, 100.0),
        (Axis::new().percent(), 0.0, 1.0),
        (Axis::new().compact(), 0.0, 9e6),
        (Axis::new().duration(), 280.0, 330.0),
        (Axis::new().prefix("$"), 0.0, 900.0),
    ] {
        let data = [(0, low), (1, high)];
        let chart = Chart::new().y(axis);
        left.push(chart.clone().mark(Line::new(data)).scene().plot.x);
        left.push(chart.mark(Bar::new(data)).scene().plot.x);
    }
    assert!(left.iter().all(|x| *x == left[0]), "{left:?}");
}

#[test]
fn a_fixed_width_lines_up_charts_whose_labels_differ() {
    let left = |axis: Axis, high: f64| {
        let bar = Bar::new([("Mon", high)]);
        mono(&Chart::new().y(axis).mark(bar)).plot.x
    };
    let wide = || Axis::new().unit("repetitions");
    let alone = left(wide(), 90.0);
    assert!(alone > left(Axis::new(), 5.0), "long labels take more room");
    assert_eq!(left(Axis::new().width(150), 5.0), 15_000);
    assert_eq!(left(wide().width(150), 90.0), 15_000);
    assert_eq!(left(wide().width(20), 90.0), alone, "it cuts no label");
}

#[test]
fn labels_too_long_for_the_chart_are_cut_with_an_ellipsis() {
    let bars = [(5, "Bulgarian split squat with a barbell"), (3, "Row")];
    let scene = mono(&Chart::new().size(300, 160).mark(Bar::new(bars)));
    let ticks = y_ticks(&scene);
    assert!(ticks[0].text.starts_with("Bulgarian"));
    assert!(ticks[0].text.ends_with('\u{2026}'));
    assert_eq!(ticks[1].text, "Row");
    assert!(scene.plot.w > 300 * 100 / 2, "the bars keep more than half");
    assert_eq!(scene.points[0].y_text, bars[0].1, "a point keeps it whole");
}

#[test]
fn a_larger_chart_has_more_ticks_and_a_larger_font_fewer() {
    let count = |w, h, font| {
        let chart = Chart::new().size(w, h);
        let scene = chart
            .mark(Line::new([(0, 0), (100, 100)]))
            .scene_with(&Mono(font));
        (x_ticks(&scene).len(), y_ticks(&scene).len())
    };
    let (small, large) = (count(300, 120, 12), count(900, 600, 12));
    assert!(
        large.0 > small.0 && large.1 > small.1,
        "{small:?} {large:?}"
    );
    let huge = count(900, 600, 40);
    assert!(large.0 > huge.0 && large.1 > huge.1, "{huge:?} {large:?}");
}

#[test]
fn ticks_stay_readable_at_the_ends_of_what_a_float_can_hold() {
    let log = || Axis::new().log();
    let tiny = f64::MIN_POSITIVE;
    for chart in [
        Chart::new().mark(Line::new([(0.0, 1.0), (1.0, 1e300)])),
        Chart::new().mark(Line::new([(0.0, -1e-300), (1.0, 1e-300)])),
        Chart::new().mark(Line::new([(-f64::MAX, -f64::MAX), (f64::MAX, f64::MAX)])),
        Chart::new().mark(Dot::new([(tiny, 1.0), (1.0, tiny)])),
        (Chart::new().x(log()).y(log())).mark(Line::new([(1e-300, 1e-300), (1e300, 1e300)])),
    ] {
        let scene = mono(&chart);
        assert_eq!((scene.skipped, scene.points.len()), (0, 2));
        let ticks = texts(&scene, "tl-tick");
        assert!(ticks.len() >= 4, "{ticks:?}");
        assert!(ticks.iter().all(|t| t.chars().count() <= 8), "{ticks:?}");
    }
}

#[test]
fn an_axis_name_is_drawn_and_heads_its_column() {
    let line = || Line::new([(0, 1), (1, 2)]);
    let chart = Chart::new()
        .x(Axis::new().label("Day"))
        .y(Axis::new().label("Load"));
    let scene = chart.mark(line()).scene();
    assert_eq!(texts(&scene, "tl-label"), ["Load", "Day"]);
    assert_eq!([scene.x_label, scene.y_label], ["Day", "Load"]);

    let plain = Chart::new().mark(line()).scene();
    assert!(texts(&plain, "tl-label").is_empty());
    assert_eq!([plain.x_label, plain.y_label], ["x", "Value"]);
    let dates = Line::new([(week(0), 1), (week(1), 2)]);
    assert_eq!(Chart::new().mark(dates).scene().x_label, "Date");
    let lying = Bar::new([(5, "Squat")]);
    let lying = Chart::new().mark(lying).scene();
    assert_eq!([lying.x_label, lying.y_label], ["Value", "Name"]);
}

#[test]
fn a_chart_without_axes_is_only_its_marks() {
    let bars = || Bar::new([("Mon", 3), ("Tue", 5)]);
    let chart = Chart::new()
        .x(Axis::new().label("Day"))
        .y(Axis::new().label("Load"))
        .axes(false)
        .mark(bars().name("a"))
        .mark(bars().name("b"))
        .mark(Rule::y(4).name("Goal"));
    let scene = chart.clone().legend(false).scene();
    assert_eq!(items(&scene, "tl-bar").len(), 4);
    assert_eq!(scene.items.len(), 5, "nothing but the bars and the rule");
    let titled = chart.title("Squat").scene();
    assert_eq!(texts(&titled, "tl-title"), ["Squat"]);
    assert_eq!(texts(&titled, "tl-legend"), ["a", "b"]);
    assert!(titled.plot.y > scene.plot.y, "they take their room");
    assert!(scene.plot.w > 63_000 && scene.plot.h > 31_000);
}

#[test]
fn long_durations_step_by_whole_hours() {
    let hours = |n: f64| {
        let data = [(0, 0.0), (1, n * 3600.0)];
        let chart = Chart::new().y(Axis::new().duration());
        words(&y_ticks(&mono(&chart.mark(Line::new(data))))).join(" ")
    };
    assert_eq!(
        hours(5.0),
        "0:00:00 1:00:00 2:00:00 3:00:00 4:00:00 5:00:00"
    );
    assert_eq!(
        hours(10.0),
        "0:00:00 2:00:00 4:00:00 6:00:00 8:00:00 10:00:00"
    );
    assert_eq!(hours(24.0), "0:00:00 6:00:00 12:00:00 18:00:00 24:00:00");
    let far = [(0, 360_000), (1, 363_600)];
    let chart = Chart::new().y(Axis::new().duration());
    let ticks = y_ticks(&mono(&chart.mark(Line::new(far))));
    let ticks = words(&ticks);
    assert!(
        ticks.len() >= 4,
        "minutes, however far from zero: {ticks:?}"
    );
}

#[test]
fn a_rule_between_whole_numbers_splits_only_its_own_axis() {
    let line = || Line::new([(1, 1), (2, 2)]);
    let ticks = |chart: Chart| {
        let scene = mono(&chart.mark(line()));
        let whole = |t: Vec<Label>| words(&t).iter().all(|t| !t.contains('.'));
        [whole(x_ticks(&scene)), whole(y_ticks(&scene))]
    };
    assert_eq!(ticks(Chart::new()), [true, true]);
    assert_eq!(ticks(Chart::new().mark(Rule::y(1.5))), [true, false]);
    assert_eq!(ticks(Chart::new().mark(Rule::x(1.5))), [false, true]);
}

#[test]
fn names_have_no_domain_of_numbers() {
    let bars = || Bar::new([("Mon", 1), ("Tue", 2), ("Wed", 3)]);
    let plain = Chart::new().mark(bars()).scene();
    let fixed = Chart::new().x(Axis::new().domain(1..=1)).mark(bars());
    assert_eq!(fixed.scene(), plain);
}
