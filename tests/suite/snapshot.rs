//! The exact output of one small chart of each kind. Coordinates are
//! integers, so a snapshot changes only when the drawing does.
//!
//! After an intended change, regenerate with `TICKLINE_BLESS=1 cargo test`
//! and review the diff. Each item is on a line of its own there.

use std::{env, fs, path::Path};

use tickline::{Chart, Dot, Line, Symbol, Theme};

use crate::common::every_kind;

fn check(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name);
    if env::var_os("TICKLINE_BLESS").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, actual).unwrap();
    }
    let expected = fs::read_to_string(&path).unwrap_or_default();
    let mut lines = actual.lines().zip(expected.lines()).enumerate();
    if let Some((n, (is, was))) = lines.find(|(_, (is, was))| is != was) {
        panic!(
            "{name} changed on line {}; TICKLINE_BLESS=1 accepts it\n was {was}\n is  {is}",
            n + 1
        );
    }
    assert!(
        actual == expected,
        "{name} ends elsewhere; TICKLINE_BLESS=1 accepts it"
    );
}

fn svg(chart: &Chart) -> String {
    chart.to_svg().replace("><", ">\n<") + "\n"
}

fn json(chart: &Chart) -> String {
    chart
        .to_json()
        .replace("},{", "},\n{")
        .replace("],\"", "],\n\"")
        + "\n"
}

#[test]
fn every_kind_draws_as_it_did() {
    for (kind, chart) in every_kind() {
        let name = kind.replace(' ', "-");
        check(&format!("{name}.svg"), &svg(&chart.size(320, 180)));
    }
}

#[test]
fn a_page_can_give_its_own_colours() {
    let chart = Chart::sparkline([3, 5, 4]).theme(Theme::css());
    check("css-theme.svg", &svg(&chart));
}

/// `@tickline/dom` reads the JSON in its tests, so a change to the format
/// shows up on both sides.
#[test]
fn a_small_line_with_a_record() {
    let chart = Chart::new()
        .size(240, 120)
        .title("Squat")
        .mark(Line::new([(1, 100.0), (2, 105.0), (3, 102.5)]).name("Squat"))
        .mark(
            Dot::new([(2, 105.0)])
                .symbol(Symbol::Diamond)
                .name("Record")
                .class("medal-gold"),
        );
    check("small-line.svg", &svg(&chart));
    check("small-line.json", &json(&chart));
}

#[test]
fn json_carries_every_shape() {
    for (kind, chart) in every_kind() {
        if matches!(kind, "area" | "horizontal bars") {
            let name = kind.replace(' ', "-");
            check(&format!("{name}.json"), &json(&chart.size(320, 180)));
        }
    }
}
