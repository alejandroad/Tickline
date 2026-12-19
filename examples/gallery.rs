//! Draws one of each chart Tickline was made for, as SVG and JSON files, with
//! an `index.html` that shows them all.
//!
//! ```text
//! cargo run --example gallery [output directory]
//! ```

use std::{env, fmt::Write as _, fs, io, path::PathBuf};

use tickline::{Bar, Chart, Dot, Line, Rule, Scale, Symbol, Time};

fn main() -> io::Result<()> {
    let dir = PathBuf::from(
        env::args()
            .nth(1)
            .unwrap_or_else(|| "target/gallery".into()),
    );
    fs::create_dir_all(&dir)?;
    let charts = [
        ("sparkline", sparkline()),
        ("results-over-time", results_over_time()),
        ("strength-curve", strength_curve()),
        ("pace-curve", pace_curve()),
        ("weekly-volume", weekly_volume()),
        ("training-calendar", training_calendar()),
        ("empty", Chart::new().title("Nothing yet")),
    ];
    let mut index = String::from("<!DOCTYPE html><meta charset=utf-8><title>Tickline</title>\n");
    for (name, chart) in charts {
        let scene = chart.scene();
        fs::write(dir.join(format!("{name}.svg")), scene.to_svg())?;
        fs::write(dir.join(format!("{name}.json")), scene.to_json())?;
        let _ = writeln!(
            index,
            "<h2>{name}</h2><img src={name}.svg><p>{}</p>",
            scene.summary
        );
    }
    fs::write(dir.join("index.html"), index)?;
    println!("wrote {}", dir.join("index.html").display());
    Ok(())
}

/// A season of squats: a best set every five days.
fn squats() -> Vec<(Time, f64)> {
    (0..60)
        .map(|i| {
            let load = 100.0 + f64::from(i) * 0.6 + (f64::from(i) * 0.9).sin() * 4.0;
            (Time::ymd(2026, 1, 5 + i * 5), (load / 2.5).round() * 2.5)
        })
        .collect()
}

fn sparkline() -> Chart {
    Chart::sparkline(squats().into_iter().map(|(_, load)| load).enumerate())
}

fn results_over_time() -> Chart {
    let squats = squats();
    let mut best = squats[0].1;
    let records: Vec<(Time, f64)> = squats
        .iter()
        .copied()
        .filter(|&(_, load)| {
            load > best && {
                best = load;
                true
            }
        })
        .collect();
    Chart::new()
        .title("Squat, best set")
        .y(Scale::linear()
            .label("Load (kg)")
            .format(|kg| format!("{kg} kg")))
        .mark(Line::new(&squats).name("Squat"))
        .mark(
            Dot::new(&records)
                .symbol(Symbol::Shield)
                .name("Record")
                .role("medal-gold"),
        )
        .mark(Rule::y(130).name("Goal"))
}

fn strength_curve() -> Chart {
    let best = [
        (1, 150.0),
        (2, 142.5),
        (3, 137.5),
        (5, 127.5),
        (8, 115.0),
        (10, 107.5),
    ];
    Chart::new()
        .title("Best load by reps")
        .x(Scale::linear().label("Reps"))
        .y(Scale::linear().label("Load (kg)"))
        .mark(Line::new(best))
        .mark(Dot::new(best))
}

fn pace_curve() -> Chart {
    let best = [
        (400, 205),
        (1000, 228),
        (1609, 236),
        (5000, 262),
        (10_000, 275),
        (21_097, 291),
        (42_195, 318),
    ];
    Chart::new()
        .title("Best pace by distance")
        .x(Scale::log().label("Distance (m)"))
        .y(Scale::linear().label("Pace (s/km)").reverse())
        .mark(Line::new(best))
        .mark(Dot::new(best).symbol(Symbol::Diamond))
}

fn weekly_volume() -> Chart {
    let weeks = (0..16).map(|w| (Time::ymd(2026, 1, 5 + w * 7), 9000 + w % 4 * 1500 + w * 120));
    Chart::new()
        .title("Weekly volume")
        .y(Scale::linear().label("Volume (kg)"))
        .mark(Bar::new(weeks))
}

fn training_calendar() -> Chart {
    let sets = (0..365)
        .filter(|d| d % 7 != 2 && d % 3 != 0)
        .map(|d| (Time::ymd(2026, 1, 1 + d), 8 + d * 7 % 17));
    let runs = (0..52).map(|w| (Time::ymd(2026, 1, 3 + w * 7), 5.0));
    Chart::calendar(sets)
        .title("Training, 2026")
        .y(Scale::linear().label("Sets"))
        .mark(Dot::new(runs).symbol(Symbol::Triangle).name("Run"))
}
