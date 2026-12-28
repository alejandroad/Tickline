//! Draws one chart of every mark and scale Tickline has, in the order the
//! README lists them, as SVG and JSON files with an `index.html` that shows
//! them all.
//!
//! ```text
//! cargo run --example all_types [output directory]
//! ```

use std::{env, fmt::Write as _, fs, io, path::PathBuf};

use tickline::{Bar, Chart, Dot, Line, Rule, Scale, Symbol, Time};

fn main() -> io::Result<()> {
    let dir = PathBuf::from(
        env::args()
            .nth(1)
            .unwrap_or_else(|| "target/all-types".into()),
    );
    fs::create_dir_all(&dir)?;
    let charts = [
        // Marks
        ("1-line", "Line::new", line()),
        ("2-step-line", "Line::new(..).step()", step_line()),
        ("3-dots", "Dot::new, every Symbol", dots()),
        ("4-bars", "Bar::new", bars()),
        ("5-rules", "Rule::x and Rule::y", rules()),
        ("6-sparkline", "Chart::sparkline", sparkline()),
        ("7-calendar", "Chart::calendar", calendar()),
        // Scales
        ("8-linear", "Scale::linear", linear()),
        ("9-log", "Scale::log", log()),
        ("10-time", "Scale::time", time()),
        ("11-band", "Scale::band", band()),
        ("12-empty", "No data", Chart::new().title("Nothing yet")),
    ];
    let mut index = String::from(
        "<!DOCTYPE html><meta charset=utf-8><title>Tickline: every type</title>\n\
         <style>body{font:14px system-ui;max-width:720px;margin:2em auto}\
         img{display:block;border:1px solid #ddd;margin:.5em 0}\
         code{background:#f3f3f3;padding:0 .3em}</style>\n\
         <h1>Tickline: every type</h1>\n",
    );
    for (name, api, chart) in charts {
        let scene = chart.scene();
        fs::write(dir.join(format!("{name}.svg")), scene.to_svg())?;
        fs::write(dir.join(format!("{name}.json")), scene.to_json())?;
        let _ = writeln!(
            index,
            "<h2>{name} <code>{api}</code></h2><img src={name}.svg alt=''><p>{}</p>",
            scene.summary
        );
    }
    fs::write(dir.join("index.html"), index)?;
    println!("wrote {}", dir.join("index.html").display());
    Ok(())
}

/// Twelve weekly body-weight readings.
fn weights() -> Vec<(Time, f64)> {
    (0..12)
        .map(|w| {
            let kg = 82.0 - f64::from(w) * 0.35 + (f64::from(w) * 1.3).sin() * 0.6;
            (Time::ymd(2026, 1, 5 + w * 7), (kg * 10.0).round() / 10.0)
        })
        .collect()
}

fn line() -> Chart {
    Chart::new()
        .title("Body weight")
        .y(Scale::linear().label("Weight (kg)"))
        .mark(Line::new(weights()).name("Weight"))
}

fn step_line() -> Chart {
    // A training max holds until it is retested.
    let max = [
        (Time::ymd(2026, 1, 5), 120.0),
        (Time::ymd(2026, 2, 2), 125.0),
        (Time::ymd(2026, 3, 2), 125.0),
        (Time::ymd(2026, 3, 30), 132.5),
        (Time::ymd(2026, 4, 27), 137.5),
    ];
    Chart::new()
        .title("Training max")
        .y(Scale::linear().label("Load (kg)"))
        .mark(Line::new(max).step().name("Training max"))
}

fn dots() -> Chart {
    let symbols = [
        Symbol::Circle,
        Symbol::Square,
        Symbol::Diamond,
        Symbol::Triangle,
        Symbol::Hexagon,
        Symbol::Shield,
    ];
    let mut chart = Chart::new()
        .title("Every symbol")
        .x(Scale::band([
            "Circle", "Square", "Diamond", "Triangle", "Hexagon", "Shield",
        ]))
        .y(Scale::linear().domain(0, 4));
    for (i, symbol) in (0u32..).zip(symbols) {
        chart = chart.mark(
            Dot::new([(i, 1.0), (i, 2.0), (i, 3.0)])
                .symbol(symbol)
                .name(format!("{symbol:?}")),
        );
    }
    chart
}

fn bars() -> Chart {
    let weeks = (0..10).map(|w| (Time::ymd(2026, 1, 5 + w * 7), 3 + (w * 5) % 4));
    Chart::new()
        .title("Sessions per week")
        .y(Scale::linear().label("Sessions"))
        .mark(Bar::new(weeks).name("Sessions"))
}

fn rules() -> Chart {
    Chart::new()
        .title("Weight against goal")
        .y(Scale::linear().label("Weight (kg)"))
        .mark(Line::new(weights()).name("Weight"))
        .mark(Rule::y(79).name("Goal"))
        .mark(Rule::x(Time::ymd(2026, 2, 16)).name("Diet starts"))
}

fn sparkline() -> Chart {
    Chart::sparkline(weights().into_iter().map(|(_, kg)| kg).enumerate())
}

fn calendar() -> Chart {
    let sets = (0..120)
        .filter(|d| d % 7 != 6 && d % 3 != 1)
        .map(|d| (Time::ymd(2026, 1, 1 + d), 6 + d * 7 % 19));
    let runs = (0..17).map(|w| (Time::ymd(2026, 1, 4 + w * 7), 5.0));
    Chart::calendar(sets)
        .title("Training, Jan to Apr 2026")
        .y(Scale::linear().label("Sets"))
        .mark(Dot::new(runs).symbol(Symbol::Triangle).name("Run"))
}

fn linear() -> Chart {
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
        .y(Scale::linear()
            .label("Load (kg)")
            .format(|kg| format!("{kg} kg")))
        .mark(Line::new(best))
        .mark(Dot::new(best))
}

fn log() -> Chart {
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

fn time() -> Chart {
    // Two years of monthly bests, so the axis ticks on months and years.
    let months = (0u32..24).map(|m| (Time::ymd(2025, 1 + m, 1), 60.0 + f64::from(m) * 1.5));
    Chart::new()
        .title("Bench press, monthly best")
        .x(Scale::time().label("Month"))
        .y(Scale::linear().label("Load (kg)"))
        .mark(Line::new(months).name("Bench"))
}

fn band() -> Chart {
    Chart::new()
        .title("Best lifts")
        .x(Scale::band(["Squat", "Bench", "Deadlift", "Press"]))
        .y(Scale::linear().label("Load (kg)"))
        .mark(Bar::new([(0, 140.0), (1, 95.0), (2, 180.0), (3, 62.5)]))
}
