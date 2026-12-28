//! The colours: that they are used, and that people can tell them apart.

use tickline::{Axis, Bar, Chart, Dot, Line, Paint, Rule, Theme, Time};

use crate::common::{every_kind, items};

/// A colour as linear red, green and blue.
type Linear = [f64; 3];

/// Red, green and blue as CSS writes them, from 0 to 1.
fn channels(hex: &str) -> [f64; 3] {
    let digits = hex.strip_prefix('#').expect(hex);
    [0, 2, 4].map(|i| f64::from(u8::from_str_radix(&digits[i..i + 2], 16).unwrap()) / 255.0)
}

/// A colour with an opacity, as it looks on another.
fn over(hex: &str, page: &str) -> String {
    let [r, g, b] = {
        let opacity = f64::from(u8::from_str_radix(&hex[7..], 16).unwrap()) / 255.0;
        let (top, under) = (channels(hex), channels(page));
        [0, 1, 2].map(|i| 255.0 * (top[i] * opacity + under[i] * (1.0 - opacity)))
    };
    format!(
        "#{r:02x}{g:02x}{b:02x}",
        r = r as u8,
        g = g as u8,
        b = b as u8
    )
}

fn linear(hex: &str) -> Linear {
    assert_eq!(hex.len(), 7, "{hex}");
    channels(hex).map(|v| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// The contrast of two colours, as WCAG 2 defines it.
fn contrast(a: &str, b: &str) -> f64 {
    let luminance = |hex| {
        let [r, g, b] = linear(hex);
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (luminance(a), luminance(b));
    a.max(b) / a.min(b)
}

fn times(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

/// Lightness, green to red, and blue to yellow, where equal distances look
/// equal (Ottosson, 2020).
fn oklab(rgb: Linear) -> [f64; 3] {
    let lms = times(
        [
            [0.412_221_470_8, 0.536_332_536_3, 0.051_445_994_7],
            [0.211_903_498_2, 0.680_699_545_1, 0.107_396_956_6],
            [0.088_302_461_9, 0.281_718_837_6, 0.629_978_700_5],
        ],
        rgb,
    );
    times(
        [
            [0.210_454_255_3, 0.793_617_785_0, -0.004_072_046_8],
            [1.977_998_495_1, -2.428_592_205_0, 0.450_593_709_9],
            [0.025_904_037_1, 0.782_771_766_2, -0.808_675_766_0],
        ],
        lms.map(f64::cbrt),
    )
}

fn distance(a: Linear, b: Linear) -> f64 {
    let (a, b) = (oklab(a), oklab(b));
    (a.iter().zip(b).map(|(a, b)| (a - b).powi(2)))
        .sum::<f64>()
        .sqrt()
}

/// How a colour looks to someone, by Machado, Oliveira and Fernandes (2009).
fn seen(by: [[f64; 3]; 3], colour: Linear) -> Linear {
    times(by, colour).map(|v| v.clamp(0.0, 1.0))
}

const EYES: [(&str, [[f64; 3]; 3]); 3] = [
    ("full", [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
    (
        "protanopia",
        [
            [0.152_286, 1.052_583, -0.204_868],
            [0.114_503, 0.786_281, 0.099_216],
            [-0.003_882, -0.048_116, 1.051_998],
        ],
    ),
    (
        "deuteranopia",
        [
            [0.367_322, 0.860_646, -0.227_968],
            [0.280_085, 0.672_501, 0.047_413],
            [-0.011_820, 0.042_940, 0.968_881],
        ],
    ),
];

fn themes() -> [(&'static str, Theme); 2] {
    [("light", Theme::light()), ("dark", Theme::dark())]
}

#[test]
fn neighbouring_series_look_different_to_everyone() {
    for (name, theme) in themes() {
        assert_eq!(theme.series.len(), 8);
        // The ninth series is the first colour again, next to the eighth.
        let next = theme.series.iter().cycle().skip(1);
        for (a, b) in theme.series.iter().zip(next) {
            for (eyes, matrix) in EYES {
                let apart = distance(seen(matrix, linear(a)), seen(matrix, linear(b)));
                assert!(apart >= 0.08, "{name}: {a} and {b}, {eyes}: {apart:.3}");
            }
        }
    }
}

#[test]
fn series_and_words_stand_out_from_the_page() {
    for (name, theme) in themes() {
        for colour in &theme.series {
            let ratio = contrast(colour, &theme.surface);
            assert!(ratio >= 3.0, "{name}: {colour} is {ratio:.2} to 1");
        }
        for colour in [&theme.ink, &theme.muted] {
            let ratio = contrast(colour, &theme.surface);
            assert!(ratio >= 4.5, "{name}: {colour} is {ratio:.2} to 1");
        }
        let grid = contrast(&over(&theme.grid, &theme.surface), &theme.surface);
        assert!(
            (1.1..2.0).contains(&grid),
            "{name}: a quiet grid, {grid:.2}"
        );
    }
}

#[test]
fn busier_days_step_steadily_away_from_the_page() {
    for (name, theme) in themes() {
        let lightness: Vec<f64> = (theme.levels.iter())
            .map(|colour| oklab(linear(colour))[0])
            .collect();
        assert_eq!(lightness.len(), 5);
        let darker = name == "light";
        for pair in lightness.windows(2) {
            let step = if darker {
                pair[0] - pair[1]
            } else {
                pair[1] - pair[0]
            };
            assert!(step > 0.05, "{name}: {lightness:.2?}");
        }
    }
}

#[test]
fn a_chart_is_light_unless_told_otherwise() {
    let chart = Chart::new().mark(Line::new([(1, 2), (2, 3)]));
    assert_eq!(chart.scene().theme, Theme::light());
    assert_eq!(Theme::default(), Theme::light());
    let dark = chart.clone().theme(Theme::dark());
    assert_eq!(dark.scene().theme, Theme::dark());
    assert_eq!(
        dark.scene().items,
        chart.scene().items,
        "only colours change"
    );
    assert!(dark.to_svg().contains(&Theme::dark().series[0]));
    assert!(!dark.to_svg().contains(&Theme::light().series[0]));
}

/// A theme whose every colour names itself.
fn named() -> Theme {
    let mut theme = Theme::light();
    theme.ink = "my-ink".into();
    theme.muted = "my-muted".into();
    theme.grid = "my-grid".into();
    theme.surface = "my-surface".into();
    theme.series = (0..3).map(|i| format!("my-series-{i}")).collect();
    theme.levels = (0..4).map(|i| format!("my-level-{i}")).collect();
    theme
}

#[test]
fn every_colour_comes_from_the_theme() {
    let mut used = String::new();
    for (kind, chart) in every_kind() {
        let svg = chart.theme(named()).to_svg();
        for theme in [Theme::light(), Theme::dark()] {
            let fixed = [theme.ink, theme.muted, theme.grid, theme.surface];
            for colour in fixed.iter().chain(&theme.series).chain(&theme.levels) {
                assert!(!svg.contains(colour.as_str()), "{kind} has {colour}");
            }
        }
        used += &svg;
    }
    let theme = named();
    let quiet = [theme.ink, theme.muted, theme.grid, theme.surface];
    for colour in quiet.iter().chain(&theme.series).chain(&theme.levels) {
        assert!(
            used.contains(&format!("\"{colour}\"")),
            "{colour} is not used"
        );
    }
}

#[test]
fn each_part_has_its_own_tone() {
    let scene = Chart::new()
        .title("Squat")
        .y(Axis::new().label("Load"))
        .mark(Bar::new([("Mon", 2), ("Tue", 3)]).name("a").values())
        .mark(Dot::new([("Mon", 1)]).name("b"))
        .mark(Rule::y(2).name("Goal"))
        .scene();
    for (class, tone) in [
        ("tl-title", Paint::Ink),
        ("tl-value", Paint::Ink),
        ("tl-label", Paint::Muted),
        ("tl-legend", Paint::Muted),
        ("tl-tick", Paint::Muted),
    ] {
        let items = items(&scene, class);
        assert!(!items.is_empty(), "{class}");
        assert!(
            items.iter().all(|i| i.fill == Some(tone.clone())),
            "{class}"
        );
    }
    assert_eq!(items(&scene, "tl-grid")[0].stroke, Some(Paint::Grid));
    assert_eq!(items(&scene, "tl-axis")[0].stroke, Some(Paint::Muted));
    let empty = Chart::new().scene();
    assert_eq!(items(&empty, "tl-empty")[0].fill, Some(Paint::Muted));
}

#[test]
fn a_theme_may_have_any_number_of_colours() {
    let mut theme = named();
    theme.series.clear();
    theme.levels.clear();
    let lines = Chart::new().mark(Line::new([(1, 2), (2, 3)]).area());
    assert!(lines.theme(theme.clone()).to_svg().contains("my-ink"));
    let days = Chart::calendar([(Time::ymd(2026, 1, 5), 3), (Time::ymd(2026, 1, 9), 1)]);
    assert!(days.theme(theme).to_svg().ends_with("</svg>"));
}

#[test]
fn css_colours_are_variables_with_the_light_ones_as_fallback() {
    let (css, light) = (Theme::css(), Theme::light());
    let var = |name: &str, colour: &str| format!("var(--tl-{name}, {colour})");
    assert_eq!(css.ink, var("ink", &light.ink));
    assert_eq!(css.muted, var("muted", &light.muted));
    assert_eq!(css.grid, var("grid", &light.grid));
    assert_eq!(css.surface, var("surface", &light.surface));
    for (name, css, light) in [
        ("series", &css.series, &light.series),
        ("level", &css.levels, &light.levels),
    ] {
        assert_eq!(css.len(), light.len());
        for (i, (css, light)) in css.iter().zip(light).enumerate() {
            assert_eq!(*css, var(&format!("{name}-{i}"), light));
        }
    }
}
