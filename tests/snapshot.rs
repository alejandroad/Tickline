//! Exact output, byte for byte. Coordinates are integers, so a snapshot only
//! changes when the drawing does.
//!
//! After an intended change, regenerate with `TICKLINE_BLESS=1 cargo test`
//! and review the diff.

use std::{env, fs, path::Path};

use tickline::{Chart, Dot, Line, Symbol};

fn check(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name);
    if env::var_os("TICKLINE_BLESS").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, actual).unwrap();
    }
    let expected = fs::read_to_string(&path).unwrap_or_default();
    assert!(
        actual == expected,
        "{name} changed; rerun with TICKLINE_BLESS=1 to accept:\n{actual}"
    );
}

/// The SVG and JSON of one small chart. `@tickline/dom`'s tests read the
/// JSON too, so a change to the scene format shows up on both sides.
#[test]
fn a_small_line_with_a_record() {
    let scene = Chart::new()
        .size(240, 120)
        .title("Squat")
        .mark(Line::new([(1, 100.0), (2, 105.0), (3, 102.5)]).name("Squat"))
        .mark(
            Dot::new([(2, 105.0)])
                .symbol(Symbol::Diamond)
                .name("Record")
                .role("medal-gold"),
        )
        .scene();
    check("small-line.svg", &scene.to_svg());
    check("small-line.json", &scene.to_json());
}
