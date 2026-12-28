//! Draws one of everything, as SVG files in light and dark and as JSON, with
//! an `index.html` that shows them all.
//!
//! ```text
//! cargo run --example gallery [output directory]
//! ```
//!
//! The README's images come from here, by way of `assets/update.sh`, and the
//! tests of `@tickline/dom` draw its JSON.

use std::{env, fmt::Write as _, fs, io, path::PathBuf};

use tickline::{Axis, Bar, Chart, Dot, Line, Rule, Symbol, Theme, Time};

fn main() -> io::Result<()> {
    let dir = env::args().nth(1).unwrap_or("target/gallery".into());
    let dir = PathBuf::from(dir);
    fs::create_dir_all(&dir)?;
    let charts = [
        ("area", area()),
        ("lines", lines()),
        ("bars", bars()),
        ("grouped-bars", grouped_bars()),
        ("stacked-bars", stacked_bars()),
        ("horizontal-bars", horizontal_bars()),
        ("records", records()),
        ("pace", pace()),
        ("scatter", scatter()),
        ("share", share()),
        ("calendar", calendar()),
        ("sparkline", sparkline()),
        ("empty", Chart::new().title("Nothing yet")),
    ];
    let mut index = String::from(
        "<!DOCTYPE html><html lang=en><meta charset=utf-8><title>Tickline gallery</title>\n\
         <link rel=stylesheet href=gallery.css>\n",
    );
    for (theme, colours) in [("light", Theme::light()), ("dark", Theme::dark())] {
        let _ = writeln!(index, "<section class={theme}>");
        for (name, chart) in &charts {
            let scene = chart.clone().theme(colours.clone()).scene();
            fs::write(dir.join(format!("{name}-{theme}.svg")), scene.to_svg())?;
            fs::write(dir.join(format!("{name}-{theme}.json")), scene.to_json())?;
            let _ = writeln!(index, "<figure>{}</figure>", scene.to_svg());
        }
        index.push_str("</section>\n");
    }
    fs::write(dir.join("index.html"), index)?;
    fs::write(dir.join("gallery.css"), CSS)?;
    println!("wrote {}", dir.join("index.html").display());
    Ok(())
}

const CSS: &str = "\
body { margin: 0; display: grid; grid-template-columns: 1fr 1fr }
section { padding: 24px; display: grid; gap: 20px; align-content: start; justify-items: center }
figure { margin: 0; padding: 20px; border-radius: 16px }
svg { display: block }
.light { background: #f6f5fb }
.light figure { background: #fff; box-shadow: 0 1px 3px #1a162e1a }
.dark { background: #09080f }
.dark figure { background: #110f1a; box-shadow: 0 0 0 1px #282735 }
";

/// The Monday of a week of 2026, from 0.
fn week(n: u32) -> Time {
    Time::ymd(2026, 1, 5 + n * 7)
}

/// A number that rises and falls, for made-up data.
fn wave(i: u32, speed: f64, height: f64) -> f64 {
    (f64::from(i) * speed).sin() * height
}

fn area() -> Chart {
    let volume = (0..16).map(|i| {
        let kg = 9_000.0 + f64::from(i) * 420.0 + wave(i, 1.3, 1_900.0);
        (week(i), kg.round())
    });
    Chart::new()
        .title("Weekly volume")
        .y(Axis::new().unit("kg").compact())
        .mark(Line::new(volume).smooth().area())
}

fn lines() -> Chart {
    let lift = |start: f64, gain: f64, speed: f64| {
        (0..20).map(move |i| {
            let kg = start + f64::from(i) * gain + wave(i, speed, 3.0);
            (week(i), (kg * 2.0).round() / 2.0)
        })
    };
    Chart::new()
        .title("Estimated one-rep max")
        .y(Axis::new().unit("kg"))
        .mark(Line::new(lift(150.0, 1.4, 0.9)).name("Deadlift").smooth())
        .mark(Line::new(lift(118.0, 1.2, 1.2)).name("Squat").smooth())
        .mark(Line::new(lift(82.0, 0.7, 0.7)).name("Bench").smooth())
}

fn bars() -> Chart {
    let sessions = (0..12).map(|i| (week(i), 2 + (i * 5) % 4));
    Chart::new()
        .title("Sessions per week")
        .mark(Bar::new(sessions))
        .mark(Rule::y(4).name("Goal"))
}

fn grouped_bars() -> Chart {
    let this = [
        ("Squat", 142.5),
        ("Bench", 97.5),
        ("Deadlift", 180.0),
        ("Press", 62.5),
    ];
    let last = [
        ("Squat", 130.0),
        ("Bench", 95.0),
        ("Deadlift", 165.0),
        ("Press", 57.5),
    ];
    Chart::new()
        .title("Best lifts")
        .y(Axis::new().unit("kg"))
        .mark(Bar::new(last).name("2025").values())
        .mark(Bar::new(this).name("2026").values())
}

fn stacked_bars() -> Chart {
    let sets =
        |base: u32, step: u32| (0..10).map(move |i| (week(i), base + i / 2 + (i * step) % 8));
    Chart::new()
        .title("Sets by muscle")
        .stacked()
        .mark(Bar::new(sets(12, 3)).name("Legs"))
        .mark(Bar::new(sets(8, 5)).name("Back"))
        .mark(Bar::new(sets(6, 4)).name("Chest"))
        .mark(Bar::new(sets(3, 2)).name("Arms"))
}

fn horizontal_bars() -> Chart {
    let sets = [
        (212, "Back squat"),
        (180, "Bench press"),
        (164, "Romanian deadlift"),
        (120, "Pull-up"),
        (86, "Overhead press"),
        (40, "Bulgarian split squat"),
    ];
    Chart::new()
        .title("Most trained")
        .mark(Bar::new(sets).values())
}

fn records() -> Chart {
    let sets: Vec<(Time, f64)> = (0..40)
        .map(|i| {
            let kg = 100.0 + f64::from(i) * 0.9 + wave(i, 0.9, 5.0);
            (Time::ymd(2026, 1, 5 + i * 6), (kg / 2.5).round() * 2.5)
        })
        .collect();
    let mut best = 0.0;
    let mut records = Vec::new();
    for &(day, kg) in &sets {
        if kg > best {
            best = kg;
            records.push((day, kg));
        }
    }
    Chart::new()
        .title("Squat, every top set")
        .y(Axis::new().unit("kg"))
        .mark(Line::new(&records).step().name("Best so far"))
        .mark(Dot::new(&sets).radius(3.0).name("Top set"))
        .mark(
            Dot::new(records.iter().step_by(4))
                .symbol(Symbol::Shield)
                .radius(7.0)
                .name("Record"),
        )
}

fn pace() -> Chart {
    let best = [
        (400, 205),
        (1_000, 228),
        (1_609, 236),
        (5_000, 262),
        (10_000, 275),
        (21_097, 291),
        (42_195, 318),
    ];
    Chart::new()
        .title("Best pace by distance")
        .x(Axis::new().label("Distance").unit("m").log())
        .y(Axis::new().label("Pace per km").duration().reverse())
        .mark(Line::new(best).smooth().dots())
}

fn scatter() -> Chart {
    let runs = |n: u32, km: f64, pace: f64| {
        (0..n).map(move |i| {
            let km = km + wave(i, 2.4, km * 0.35);
            (km, pace + km * 3.0 + wave(i, 5.1, 14.0))
        })
    };
    Chart::new()
        .title("Every run")
        .x(Axis::new().label("Distance").unit("km"))
        .y(Axis::new().duration())
        .mark(Dot::new(runs(32, 6.0, 300.0)).name("Easy"))
        .mark(
            Dot::new(runs(16, 4.0, 235.0))
                .symbol(Symbol::Diamond)
                .name("Tempo"),
        )
        .mark(
            Dot::new(runs(9, 16.0, 270.0))
                .symbol(Symbol::Triangle)
                .name("Long"),
        )
}

fn share() -> Chart {
    let rate = [
        ("Mon", 0.92),
        ("Tue", 0.74),
        ("Wed", 0.88),
        ("Thu", 0.61),
        ("Fri", 0.79),
        ("Sat", 0.35),
        ("Sun", 0.12),
    ];
    Chart::new()
        .title("Planned sessions done")
        .y(Axis::new().percent().domain(0..=1))
        .mark(Bar::new(rate).values())
}

fn calendar() -> Chart {
    let sets = (0..360)
        .filter(|d| d % 7 != 3 && d * 5 % 11 > 3)
        .map(|d| (Time::ymd(2026, 1, 1 + d), 6 + d * 7 % 13 + d / 30));
    let runs = (0..25).map(|w| (Time::ymd(2026, 1, 4 + w * 14), 5));
    Chart::calendar(sets)
        .title("Training in 2026")
        .size(720, 176)
        .y(Axis::new().label("Sets").unit("sets"))
        .mark(Dot::new(runs).name("Run"))
}

fn sparkline() -> Chart {
    Chart::sparkline((0..24).map(|i| 100.0 + f64::from(i) * 0.8 + wave(i, 0.9, 4.0)))
}
