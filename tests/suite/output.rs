//! The SVG and JSON a scene is written as.

use std::collections::BTreeSet;

use tickline::{Axis, Bar, Chart, Dot, Line, Rule, Scene, Shape, TextMetrics, Theme, Time};

use crate::common::{Mono, every_kind, items, px};
use crate::parse::{Element, Json, json, xml};

#[track_caller]
fn svg(scene: &Scene) -> Element {
    let text = scene.to_svg();
    xml(&text).unwrap_or_else(|e| panic!("{e} in {text}"))
}

#[track_caller]
fn data(scene: &Scene) -> Json {
    let text = scene.to_json();
    json(&text).unwrap_or_else(|e| panic!("{e} in {text}"))
}

/// Text that means something in markup, in JSON or to a terminal, or that a
/// careless writer would break.
const HOSTILE: [&str; 12] = [
    "</title><script>alert(1)</script>",
    "\" onload=\"alert(1)",
    "' & &amp; &#x41; <![CDATA[ ]]> <!--",
    "\\ \\\" \\u0041 \\n",
    "a\u{0}b\u{1}c\u{8}d\u{b}e\u{1b}f\u{1f}g",
    "tab\tnew\nline\rreturn",
    "\u{fffe}\u{ffff}\u{7f}\u{85}\u{2028}\u{2029}",
    "تمرين القرفصاء",
    "\u{202e}reversed\u{202c}",
    "ベンチプレス 臥推",
    "🏋️‍♀️👩🏽‍🚀",
    "e\u{301}\u{200d}\u{200b}\u{feff}",
];

/// A chart with a text in every place that takes one.
fn dressed_in(text: &'static str) -> Vec<Chart> {
    let mut theme = Theme::light();
    theme.ink = text.into();
    theme.muted = text.into();
    theme.grid = text.into();
    theme.surface = text.into();
    theme.series = vec![text.into()];
    theme.levels = vec![text.into(); 3];
    let axis = || Axis::new().label(text).unit(text).prefix(text);
    let plain = Chart::new()
        .title(text)
        .alt(text)
        .x(axis())
        .y(axis().format(move |v| format!("{text}{v}")))
        .theme(theme.clone())
        .mark(
            Line::new([(1, 2), (2, 3)])
                .name(text)
                .class(text)
                .area()
                .dots(),
        )
        .mark(Dot::new([(1, 2)]).name("b").color(text))
        .mark(Bar::new([(1, 2)]).values())
        .mark(Rule::y(2).name(text).class(text).color(text));
    let named = Chart::new()
        .y(Axis::new().categories([text, "b"]))
        .mark(Bar::new([(1, text), (2, "b")]).name(text).values());
    let days = [(Time::ymd(2026, 1, 5), 1)];
    let calendar = Chart::calendar(days)
        .title(text)
        .y(axis())
        .theme(theme)
        .mark(Dot::new(days).name(text).class(text));
    vec![plain, named, calendar]
}

#[test]
fn every_kind_of_chart_is_well_formed() {
    for (kind, chart) in every_kind() {
        for theme in [Theme::light(), Theme::dark(), Theme::css()] {
            let scene = chart.clone().theme(theme).scene();
            let root = svg(&scene);
            assert_eq!(root.tag, "svg", "{kind}");
            data(&scene);
        }
    }
}

#[test]
fn no_text_can_break_out_of_its_place() {
    /// A font with a hostile name.
    struct Font(&'static str);
    impl TextMetrics for Font {
        fn width(&self, _: &str) -> f64 {
            10.0
        }
        fn family(&self) -> &str {
            self.0
        }
    }
    for text in HOSTILE {
        for chart in dressed_in(text) {
            let scene = chart.scene_with(&Font(text));
            let root = svg(&scene);
            let tags: BTreeSet<&str> = root.all().iter().map(|e| e.tag.as_str()).collect();
            assert!(!tags.contains("script"), "{tags:?}");
            for element in root.all() {
                for (name, _) in &element.attributes {
                    assert!(!name.starts_with("on"), "{name} from {text:?}");
                }
            }
            // JSON keeps every character, and can stand inside a <script>.
            assert_eq!(data(&scene).at("fontFamily").text(), text);
            let raw = scene.to_json();
            assert!(
                !raw.contains(['<', '>', '&', '\u{2028}', '\u{2029}']),
                "{raw}"
            );
        }
    }
}

#[test]
fn hostile_text_arrives_whole_where_it_is_allowed() {
    let text = "<b> \"5\" & 'six' é 臥推 🏋";
    let line = Line::new([(1, 2), (2, 3)]);
    let scene = Chart::new().title(text).mark(line).scene_with(&Mono(12));
    let root = svg(&scene);
    assert_eq!(root.children[0].text, text);
    let drawn = root.all().into_iter().find(|e| e.tag == "text").unwrap();
    assert_eq!(drawn.text, text);
    assert_eq!(data(&scene).at("title").text(), text);
}

#[test]
fn nothing_needs_a_style() {
    for (kind, chart) in every_kind() {
        let root = svg(&chart.scene());
        for element in root.all() {
            assert_ne!(element.tag, "style", "{kind}");
            assert_eq!(element.get("style"), None, "{kind}");
        }
    }
}

#[test]
fn an_svg_says_its_size_and_what_it_shows() {
    let line = || Line::new([(1, 2), (2, 3)]);
    let scene = Chart::new()
        .size(300, 200)
        .title("Squat")
        .mark(line())
        .scene();
    let root = svg(&scene);
    assert_eq!(root.get("width"), Some("300"));
    assert_eq!(root.get("height"), Some("200"));
    assert_eq!(root.get("viewBox"), Some("0 0 300 200"));
    assert_eq!(root.get("role"), Some("img"));
    assert_eq!(root.get("xmlns"), Some("http://www.w3.org/2000/svg"));
    assert_eq!(root.get("font-size"), Some("12"));
    assert_eq!(root.get("font-family"), Some("system-ui, sans-serif"));
    let said = |i: usize| {
        (
            root.children[i].tag.as_str(),
            root.children[i].text.as_str(),
        )
    };
    assert_eq!(said(0), ("title", "Squat"));
    assert_eq!(said(1), ("desc", scene.summary.as_str()));

    // Without a name, the summary is the name, and is not read twice.
    let bare = Chart::new().mark(line()).scene();
    let root = svg(&bare);
    assert_eq!(root.children[0].text, bare.summary);
    assert!(root.all().iter().all(|e| e.tag != "desc"));
}

#[test]
fn every_item_becomes_one_element_in_its_colours() {
    for (kind, chart) in every_kind() {
        let scene = chart.scene();
        let root = svg(&scene);
        let drawn: Vec<&Element> = (root.children.iter())
            .filter(|e| !matches!(e.tag.as_str(), "title" | "desc" | "linearGradient"))
            .collect();
        assert_eq!(drawn.len(), scene.items.len(), "{kind}");
        for (element, item) in drawn.into_iter().zip(&scene.items) {
            assert_eq!(element.get("class"), Some(item.class.as_str()));
            let tags: &[&str] = match &item.shape {
                Shape::Line(_) => &["polyline"],
                Shape::Polygon(_) => &["polygon"],
                Shape::Rect { .. } => &["rect", "path"],
                Shape::Circle { .. } => &["circle"],
                Shape::Text { .. } => &["text"],
                other => panic!("a new shape: {other:?}"),
            };
            assert!(tags.contains(&element.tag.as_str()), "{element:?}");
            let main = item.fill.as_ref().or(item.stroke.as_ref()).unwrap();
            assert_eq!(element.get("color"), Some(scene.theme.paint(main)));
            assert_eq!(element.get("stroke-dasharray").is_some(), item.dashed);
            if let (Some(_), Some(ring)) = (&item.fill, &item.stroke) {
                assert_eq!(element.get("stroke"), Some(scene.theme.paint(ring)));
            }
            if item.stroke.is_some() {
                let width = element.get("stroke-width").unwrap_or("1");
                let width: f64 = width.parse().unwrap();
                assert!((width - px(item.stroke_width)).abs() < 1e-9);
            }
            if let Shape::Text { text, .. } = &item.shape {
                assert_eq!(&element.text, text);
            }
        }
    }
}

#[test]
fn shapes_are_written_where_they_are() {
    let mut chart = Chart::new()
        .mark(Bar::new([(1, 4), (2, -3)]))
        .mark(Dot::new([(1, 2)]))
        .mark(Line::new([(1, 1), (2, 3)]).area());
    chart = chart.mark(Line::new([(1, 1), (2, 3)]).name("a"));
    let scene = chart.scene();
    let root = svg(&scene);
    let number = |e: &Element, name: &str| e.get(name).unwrap().parse::<f64>().unwrap();
    let close = |a: f64, b: i32| assert!((a - px(b)).abs() < 1e-9, "{a} and {b}");
    let drawn = root.children.iter().filter(|e| e.get("class").is_some());
    let drawn = drawn.filter(|e| e.tag != "linearGradient");
    for (element, item) in drawn.zip(&scene.items) {
        match &item.shape {
            Shape::Line(points) | Shape::Polygon(points) => {
                let written: Vec<&str> = element.get("points").unwrap().split(' ').collect();
                assert_eq!(written.len(), points.len());
                for (pair, [x, y]) in written.iter().zip(points) {
                    let (a, b) = pair.split_once(',').unwrap();
                    close(a.parse().unwrap(), *x);
                    close(b.parse().unwrap(), *y);
                }
            }
            Shape::Circle { x, y, r, .. } => {
                close(number(element, "cx"), *x);
                close(number(element, "cy"), *y);
                close(number(element, "r"), *r);
            }
            Shape::Text { x, y, .. } => {
                close(number(element, "x"), *x);
                close(number(element, "y"), *y);
            }
            Shape::Rect { rect: r, .. } if element.tag == "path" => {
                assert_eq!(
                    outline(element.get("d").unwrap()),
                    [r.x, r.y, r.x + r.w, r.y + r.h]
                );
            }
            _ => {}
        }
    }
    assert!(
        root.all().iter().any(|e| e.tag == "path"),
        "a bar has round ends"
    );
}

/// The left, top, right and bottom of a path of `M`, `h`, `v` and `a`, in
/// hundredths, which must end where it began.
fn outline(d: &str) -> [i32; 4] {
    let mut at = [0.0_f64; 2];
    let mut corners: Vec<[f64; 2]> = Vec::new();
    let body = d.strip_suffix('z').unwrap();
    let starts = body.match_indices(|c: char| c.is_ascii_alphabetic());
    let starts: Vec<usize> = starts.map(|(i, _)| i).chain([body.len()]).collect();
    for part in starts.windows(2).map(|w| &body[w[0]..w[1]]) {
        let v: Vec<f64> = part[1..].split(' ').map(|n| n.parse().unwrap()).collect();
        match (&part[..1], &v[..]) {
            ("M", [x, y]) => at = [*x, *y],
            ("h", [x]) => at[0] += x,
            ("v", [y]) => at[1] += y,
            // A quarter turn outwards: its radius is as far as it goes.
            ("a", [rx, ry, 0.0, 0.0, 1.0, x, y]) => {
                assert!(rx == ry && x.abs() == *rx && y.abs() == *ry, "{part}");
                at = [at[0] + x, at[1] + y];
            }
            _ => panic!("{part} in {d}"),
        }
        corners.push(at);
    }
    let last = corners[corners.len() - 1];
    assert!((last[0] - corners[0][0]).abs() < 1e-6 && (last[1] - corners[0][1]).abs() < 1e-6);
    let ends = |axis: usize, of: fn(f64, f64) -> f64| {
        let v = corners.iter().map(|c| c[axis]).reduce(of).unwrap();
        format!("{:.0}", v * 100.0).parse().unwrap()
    };
    [
        ends(0, f64::min),
        ends(1, f64::min),
        ends(0, f64::max),
        ends(1, f64::max),
    ]
}

#[test]
fn gradients_are_defined_once_and_before_they_are_used() {
    for (kind, chart) in every_kind() {
        let root = svg(&chart.scene());
        let mut defined = BTreeSet::new();
        let mut used = BTreeSet::new();
        for element in root.all() {
            if let Some(id) = element.get("id") {
                assert_eq!(element.tag, "linearGradient");
                assert!(defined.insert(id.to_string()), "{kind}: {id} twice");
            }
            let fill = element.get("fill").and_then(|f| f.strip_prefix("url(#"));
            // A bar keeps its colour if the gradient is out of reach.
            let id = fill.and_then(|f| f.strip_suffix(')').or(f.strip_suffix(") currentColor")));
            if let Some(id) = id {
                assert!(defined.contains(id), "{kind}: {id} is not there yet");
                used.insert(id.to_string());
            }
        }
        assert_eq!(defined, used, "{kind}");
    }
}

#[test]
fn a_gradient_fades_the_way_its_item_does() {
    let area = Chart::new()
        .mark(Line::new([(1, 4), (2, 3)]).area())
        .scene();
    let root = svg(&area);
    let gradient = root
        .all()
        .into_iter()
        .find(|e| e.tag == "linearGradient")
        .unwrap();
    assert_eq!(
        (gradient.get("x2"), gradient.get("y2")),
        (Some("0"), Some("1")),
        "down"
    );
    let [top, bottom] = items(&area, "tl-area")[0].opacity;
    let stops: Vec<f64> = (gradient.children.iter())
        .map(|stop| stop.get("stop-opacity").unwrap().parse().unwrap())
        .collect();
    assert_eq!(stops, [f64::from(top) / 100.0, f64::from(bottom) / 100.0]);

    let lying = Chart::new().mark(Bar::new([(4, "a"), (3, "b")])).scene();
    let root = svg(&lying);
    let gradient = root
        .all()
        .into_iter()
        .find(|e| e.tag == "linearGradient")
        .unwrap();
    assert_eq!(
        (gradient.get("x2"), gradient.get("y2")),
        (None, None),
        "across"
    );
}

/// Two charts on one page share its ids, so a gradient of one must not paint
/// the other.
#[test]
fn different_charts_have_different_gradients() {
    let ids = |chart: Chart| -> BTreeSet<String> {
        let root = svg(&chart.scene());
        let ids = root.all().into_iter().filter_map(|e| e.get("id"));
        ids.map(String::from).collect()
    };
    let area = |v| Line::new([(1, v), (2, 3)]).area();
    let charts = [
        Chart::new().mark(area(4)),
        Chart::new().mark(area(5)),
        Chart::new().title("Squat").mark(area(4)),
        Chart::new().theme(Theme::dark()).mark(area(4)),
        Chart::new().mark(area(4).color("tomato")),
        Chart::new().mark(area(4).class("mine")),
        Chart::new().mark(Bar::new([("a", 4), ("b", 3)])),
        Chart::new().mark(Bar::new([(4, "a"), (3, "b")])),
    ];
    let mut seen = BTreeSet::new();
    for (i, chart) in charts.into_iter().enumerate() {
        for id in ids(chart) {
            assert!(seen.insert(id), "chart {i}");
        }
    }
}

#[test]
fn json_mirrors_the_scene() {
    for (kind, chart) in every_kind() {
        let scene = chart.scene();
        let json = data(&scene);
        assert_eq!(json.at("version").int(), 1, "{kind}");
        for (key, value) in [
            ("width", i64::from(scene.width)),
            ("height", i64::from(scene.height)),
            ("fontSize", i64::from(scene.font_size)),
            ("skipped", i64::try_from(scene.skipped).unwrap()),
        ] {
            assert_eq!(json.at(key).int(), value, "{kind}: {key}");
        }
        for (key, value) in [
            ("fontFamily", &scene.font_family),
            ("title", &scene.title),
            ("summary", &scene.summary),
            ("xLabel", &scene.x_label),
            ("yLabel", &scene.y_label),
        ] {
            assert_eq!(json.at(key).text(), value, "{kind}: {key}");
        }
        assert_eq!(*json.at("horizontal"), Json::Bool(scene.horizontal));
        let plot = json.at("plot");
        let sides = ["x", "y", "w", "h"].map(|key| plot.at(key).int());
        let expected = [scene.plot.x, scene.plot.y, scene.plot.w, scene.plot.h];
        assert_eq!(sides, expected.map(i64::from), "{kind}");

        let names: Vec<&str> = json.at("series").list().iter().map(Json::text).collect();
        assert_eq!(names, scene.series);
        let theme = json.at("theme");
        assert_eq!(theme.at("ink").text(), scene.theme.ink);
        assert_eq!(theme.at("muted").text(), scene.theme.muted);
        assert_eq!(theme.at("grid").text(), scene.theme.grid);
        assert_eq!(theme.at("surface").text(), scene.theme.surface);
        for (key, colours) in [
            ("series", &scene.theme.series),
            ("level", &scene.theme.levels),
        ] {
            for (i, colour) in colours.iter().enumerate() {
                assert_eq!(theme.at(&format!("{key}-{i}")).text(), colour);
            }
        }

        let points = json.at("points").list();
        assert_eq!(points.len(), scene.points.len(), "{kind}");
        for (json, p) in points.iter().zip(&scene.points) {
            assert_eq!(
                [json.at("x").int(), json.at("y").int()],
                [p.x, p.y].map(i64::from)
            );
            assert_eq!(json.at("series").int(), i64::try_from(p.series).unwrap());
            assert_eq!(json.at("row").int(), i64::try_from(p.row).unwrap());
            assert_eq!(
                [json.at("xText").text(), json.at("yText").text()],
                [&p.x_text, &p.y_text]
            );
        }
        let items = json.at("items").list();
        assert_eq!(items.len(), scene.items.len(), "{kind}");
        for (json, item) in items.iter().zip(&scene.items) {
            check_item(json, item, theme, &scene.theme);
        }
    }
}

/// A reader finds the colour of a paint as `theme[paint] ?? paint`.
fn check_item(json: &Json, item: &tickline::Item, keys: &Json, theme: &Theme) {
    assert_eq!(json.at("class").text(), item.class);
    for (key, paint) in [("fill", &item.fill), ("stroke", &item.stroke)] {
        let written = json.get(key).map(Json::text);
        let read = written.map(|name| keys.get(name).map_or(name, Json::text));
        assert_eq!(read, paint.as_ref().map(|paint| theme.paint(paint)));
    }
    let width = json.get("strokeWidth").map(Json::int);
    assert_eq!(
        width,
        item.stroke
            .is_some()
            .then_some(i64::from(item.stroke_width))
    );
    assert_eq!(json.get("dashed").is_some(), item.dashed);
    assert_eq!(json.get("sideways").is_some(), item.sideways);
    let opacity = json.get("opacity").map(|v| {
        let v: Vec<i64> = v.list().iter().map(Json::int).collect();
        [v[0], v[1]]
    });
    assert_eq!(opacity.unwrap_or([100, 100]), item.opacity.map(i64::from));
    let numbers = |keys: &[&str]| -> Vec<i64> { keys.iter().map(|k| json.at(k).int()).collect() };
    let kind = match &item.shape {
        Shape::Line(points) | Shape::Polygon(points) => {
            let written = json.at("points").list().iter();
            let written: Vec<Vec<i64>> = written
                .map(|p| p.list().iter().map(Json::int).collect())
                .collect();
            assert_eq!(written.len(), points.len());
            assert!(
                written
                    .iter()
                    .zip(points)
                    .all(|(a, b)| *a == b.map(i64::from))
            );
            if matches!(item.shape, Shape::Line(_)) {
                "line"
            } else {
                "polygon"
            }
        }
        Shape::Rect {
            rect: r,
            radii: round,
            ..
        } => {
            assert_eq!(
                numbers(&["x", "y", "w", "h"]),
                [r.x, r.y, r.w, r.h].map(i64::from)
            );
            let radii = json
                .get("radii")
                .map(|v| v.list().iter().map(Json::int).collect());
            let radii: Vec<i64> = radii.unwrap_or(vec![0; 4]);
            assert_eq!(radii, round.map(i64::from));
            "rect"
        }
        Shape::Circle { x, y, r, .. } => {
            assert_eq!(numbers(&["x", "y", "r"]), [*x, *y, *r].map(i64::from));
            "circle"
        }
        Shape::Text {
            x,
            y,
            size,
            text,
            bold,
            ..
        } => {
            assert_eq!(numbers(&["x", "y"]), [*x, *y].map(i64::from));
            assert_eq!(json.at("size").int(), i64::from(*size));
            assert_eq!(json.at("text").text(), text);
            assert_eq!(json.get("bold").is_some(), *bold);
            "text"
        }
        other => panic!("a new shape: {other:?}"),
    };
    assert_eq!(json.at("type").text(), kind);
}

#[test]
fn output_never_has_a_number_that_is_not_one() {
    let extremes = [
        f64::NAN,
        f64::INFINITY,
        f64::MAX,
        f64::MIN,
        f64::MIN_POSITIVE,
        -0.0,
    ];
    let data: Vec<(f64, f64)> = (extremes.iter())
        .flat_map(|x| extremes.iter().map(move |y| (*x, *y)))
        .collect();
    for chart in [
        Chart::new().mark(Line::new(&data).smooth().area()),
        Chart::new().mark(Bar::new(&data).values()),
        Chart::new().stacked().mark(Bar::new(&data)),
        Chart::new().mark(Dot::new(&data)),
    ] {
        for text in [chart.to_svg(), chart.to_json()] {
            assert!(
                !text.contains("NaN") && !text.contains("inf"),
                "{text:.300}"
            );
        }
    }
}

#[test]
fn a_chart_writes_what_its_scene_writes() {
    for (_, chart) in every_kind() {
        assert_eq!(chart.to_svg(), chart.scene().to_svg());
        assert_eq!(chart.to_json(), chart.scene().to_json());
    }
}
