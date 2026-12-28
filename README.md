# Tickline

Clean, accessible charts for Rust, in light and dark. Plain data in, SVG out,
no dependencies.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/alejandroad/Tickline/v1.0.0/assets/grouped-bars-dark.svg">
  <img src="https://raw.githubusercontent.com/alejandroad/Tickline/v1.0.0/assets/grouped-bars-light.svg" alt="Best lifts, 2025 against 2026. Squat 130 and 142.5 kg, bench 95 and 97.5 kg, deadlift 165 and 180 kg, press 57.5 and 62.5 kg." width="688">
</picture>

```rust
use tickline::{Axis, Bar, Chart};

let last = [("Squat", 130.0), ("Bench", 95.0), ("Deadlift", 165.0), ("Press", 57.5)];
let this = [("Squat", 142.5), ("Bench", 97.5), ("Deadlift", 180.0), ("Press", 62.5)];

let svg = Chart::new()
    .title("Best lifts")
    .y(Axis::new().unit("kg"))
    .mark(Bar::new(last).name("2025").values())
    .mark(Bar::new(this).name("2026").values())
    .to_svg();
```

That is all the code behind this chart. A dark page shows the same one with
`.theme(Theme::dark())`. `svg` is a whole SVG document: save it as a file, or
write it straight into an HTML page.

```sh
cargo add tickline
```

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/alejandroad/Tickline/v1.0.0/assets/area-dark.svg">
    <img src="https://raw.githubusercontent.com/alejandroad/Tickline/v1.0.0/assets/area-light.svg" alt="A smooth line over a fading area: weekly volume from January to April." width="49%">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/alejandroad/Tickline/v1.0.0/assets/lines-dark.svg">
    <img src="https://raw.githubusercontent.com/alejandroad/Tickline/v1.0.0/assets/lines-light.svg" alt="Three smooth lines with a legend: estimated one-rep max by lift." width="49%">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/alejandroad/Tickline/v1.0.0/assets/stacked-bars-dark.svg">
    <img src="https://raw.githubusercontent.com/alejandroad/Tickline/v1.0.0/assets/stacked-bars-light.svg" alt="Stacked bars in four colours: sets per week by muscle." width="49%">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/alejandroad/Tickline/v1.0.0/assets/horizontal-bars-dark.svg">
    <img src="https://raw.githubusercontent.com/alejandroad/Tickline/v1.0.0/assets/horizontal-bars-light.svg" alt="Horizontal bars with a value at the end of each: the most trained exercises." width="49%">
  </picture>
</p>

[`examples/gallery.rs`](https://github.com/alejandroad/Tickline/blob/main/examples/gallery.rs)
draws these and more: `cargo run --example gallery`.

## Data

A mark takes the data you have: an array, a slice, a `Vec` or any iterator of
`(x, y)` tuples or `[x, y]` arrays. What the data holds decides each axis, so
there is no scale to choose.

| Your data holds | You get |
|-----------------|---------|
| Any primitive number | A number line |
| `Time` | A calendar, with ticks from seconds to years and weeks that start on Monday |
| `&str` or `String` | A slot for each name, in the order they first appear |
| `Option` of any of these | The same axis. `None` is a gap, and a line breaks there |

Two columns zip into points:

```rust
use tickline::{Chart, Line};

let weeks = [1, 2, 3, 4];
let weights = [Some(82.4), None, Some(81.6), Some(81.1)];
let chart = Chart::new().mark(Line::new(weeks.iter().zip(&weights)));
```

A `Time` is what the clock on the wall showed, so Tickline needs no time-zone
database. Make one from a date, a date and a time of day, or a timestamp and its
UTC offset in minutes:

```rust
use tickline::Time;

let day = Time::ymd(2026, 1, 5);
let run = day.at(18, 30);
let logged = Time::from_unix_ms(1_767_634_200_000, 60);

assert_eq!(run, logged);
assert_eq!(run.to_string(), "5 Jan 2026 18:30");
```

From a date library, take the local date and time, count its milliseconds as if it
were in UTC, and give an offset of 0. With chrono's `NaiveDateTime`, that is
`Time::from_unix_ms(local.and_utc().timestamp_millis(), 0)`.

To chart a type of your own, implement `From<YourType> for Value`.

A chart never fails on its data. NaN, infinities, and values at or below zero
on a log axis are left out and counted, and the summary says so. An empty chart
says "No data".

## Marks

| Build with | Draws |
|------------|-------|
| `Line::new(data)` | A line. Add `.smooth()` or `.step()`, `.area()` to fill under it, `.dots()` to mark each point |
| `Dot::new(data)` | A marker at each point, with a `.symbol()` and a `.radius()` |
| `Bar::new(data)` | A bar from zero to each value. `.values()` writes the value at its end |
| `Rule::x(value)`, `Rule::y(value)` | A dashed line across the plot, such as a goal, with its name at the end. `None` draws nothing |
| `Chart::sparkline(values)` | A small line with no axes, from plain values |
| `Chart::calendar(days)` | A cell for each day, shaded by its value. `Dot` marks become markers on their days |

Bars of several series stand side by side, or on top of each other with
`.stacked()` on the chart. A standing bar cuts a long name to fit its place. For
long names or a long list, put the names on y, and the bars lie down:

```rust
use tickline::{Axis, Bar, Chart};

let sets = [(212, "Back squat"), (164, "Romanian deadlift"), (40, "Bulgarian split squat")];
let chart = Chart::new()
    .x(Axis::new().label("Sets"))
    .mark(Bar::new(sets).values());
```

Give several `Dot` series a `.symbol()` each, so the chart does not rely on
colour alone.

Marks share the chart's axes and paint in the order you add them:

```rust
use tickline::{Axis, Chart, Dot, Line, Rule, Symbol, Time};

let best = [
    (Time::ymd(2026, 1, 5), 100.0),
    (Time::ymd(2026, 2, 2), 105.0),
    (Time::ymd(2026, 3, 2), 112.5),
];

let scene = Chart::new()
    .title("Squat")
    .y(Axis::new().unit("kg"))
    .mark(Line::new(best).step().name("Best set"))
    .mark(Dot::new(&best[2..]).symbol(Symbol::Shield).name("Record"))
    .mark(Rule::y(120).name("Goal"))
    .scene();

assert_eq!(scene.label(&scene.points[3]), "Record, 2 Mar 2026: 112.5 kg");
```

## Axes

The labels on an axis always match: the same decimals, the same unit and the
same notation. You get "0.5, 1.0, 1.5", never "0.5, 1, 1.5". Whole numbers get
whole ticks, so no axis counts half a session. A point's own label keeps its
decimals, and rounds a long one: an average of 168.017647 reads "168.02".

| On an `Axis` | Tick labels |
|--------------|-------------|
| `.unit("kg")` | 100 kg, 105 kg, 110 kg |
| `.prefix("$")` | $0, $5,000, $10,000 |
| `.percent()` | 0%, 20%, 40%, from 0, 0.2 and 0.4 |
| `.compact()` | 0, 5k, 10k. Point labels and the table keep the full number |
| `.duration()` | 4:00, 4:30, 5:00, from seconds |
| `.format(f)`, `.format_time(f)` | Whatever your function returns, for a number or a `Time` |

| On an `Axis` | What it does |
|--------------|--------------|
| `.label("Volume")` | Names the axis, on the chart and in the table |
| `.log()` | Gives equal distances to equal ratios. Each label keeps its own decimals: 0.1, 1, 10 |
| `.reverse()` | Turns the axis round, for values where lower is better |
| `.domain(0..=100)`, `.domain(0..)` | Fixes both ends, or one. What lies outside is cut off at the edge |
| `.categories(["Mon", "Tue"])` | Fixes the names and their order. One with no data keeps its slot |
| `.width(60)` | Keeps at least 60 px for the y axis's labels, so charts one above another line up |

```rust
use tickline::{Axis, Chart, Line};

let best = [(400, 205), (1609, 236), (5000, 262), (10_000, 275), (42_195, 318)];
let scene = Chart::new()
    .x(Axis::new().label("Distance").unit("m").log())
    .y(Axis::new().label("Pace per km").duration().reverse())
    .mark(Line::new(best).smooth().dots())
    .scene();

assert_eq!(scene.label(&scene.points[1]), "1,609 m: 3:56");
```

With `.compact()`, put the unit in the name, `.label("Volume (kg)")`: next to a
unit, a label would read "20k kg".

`.axes(false)` on the chart hides both axes, their names and the grid. The title
and the legend stay.

## Series, colours and themes

`.name()` names a series. Marks with the same name are one series, and share a
colour. Two or more named series get a legend, unless you call
`.legend(false)`. Colours come from the theme in order, or from `.color()` on a
mark.

A `Theme` holds every colour a chart uses, as CSS colours you can change:

```rust
use tickline::{Chart, Line, Theme};

let mut theme = Theme::dark();
theme.series[0] = "#ff5fa2".into();
let chart = Chart::new().theme(theme).mark(Line::new([(1, 3), (2, 5), (3, 4)]).area());
```

| Theme | For |
|-------|-----|
| `Theme::light()` | Light pages. The default |
| `Theme::dark()` | Dark pages |
| `Theme::css()` | SVG placed inline in a page that has both |

`Theme::css()` writes each colour as a CSS variable with the light colour behind
it, such as `var(--tl-series-0, #8a00fc)`, so one SVG follows the page.
[`tickline.css`](https://github.com/alejandroad/Tickline/blob/main/dom/tickline.css)
sets every variable for light and dark pages. Copy those rules, or set your own:

```css
:root { --tl-series-0: hotpink; }
```

The variables are `--tl-ink`, `--tl-muted`, `--tl-grid`, `--tl-surface`,
`--tl-series-0` to `--tl-series-7` and `--tl-level-0` to `--tl-level-4`.

An SVG in an `<img>` cannot see the page's CSS. Write a light and a dark file, and
choose with `<picture>`, as this page does.

A chart is transparent, so it takes the background you put it on. If that is not
white, or `#110f1a` for the dark theme, set `theme.surface` to its colour, or
`--tl-surface` in CSS: it rings markers and values, to set them apart from what is
beneath them.

## Styling with CSS

Inline in a page, any CSS rule overrides a chart's own colours. Every shape
takes its colour from the `color` property, so one rule recolours a series'
line, area, dots and legend entry:

```css
.tl-series-0 { color: hotpink; }
```

| Class | On |
|-------|----|
| `tl` | The `<svg>` |
| `tl-line`, `tl-area`, `tl-dot`, `tl-bar`, `tl-rule` | Each mark's shapes |
| `tl-series-0`, `tl-series-1`, ... | Everything in a series, in the order the series were added |
| `tl-title`, `tl-label`, `tl-legend`, `tl-swatch` | The title, the names of axes and rules, and the legend |
| `tl-grid`, `tl-axis`, `tl-tick`, `tl-value` | Grid lines, the zero line, tick labels and the values on bars |
| `tl-cell`, `tl-key`, `tl-level-0` to `tl-level-4` | A calendar's days, its key, and their shades |
| `tl-empty` | "No data" |
| Yours | Whatever you give a mark with `.class()` |

The SVG has no `<style>` element and no `style` attribute, so it works under a
strict content security policy.

## Accessibility

- Every chart describes itself. `scene.summary` reads "2025: 4 bars from Squat
  to Press; lowest 57.5 kg, highest 165 kg.", and the SVG carries it with the
  title. For an SVG in an `<img>`, use the summary as the `alt` text.
- The title names the chart. `.alt("Best lifts")` names it without drawing
  anything, for when a heading on the page already says it, and wins over the
  title when a chart has both.
- `scene.points` holds every point with its words: the rows of a table, and the
  stops for a keyboard.
- On their own surface, both themes give text a contrast of at least 4.5:1 and
  series at least 3:1. Neighbouring series stay distinct for people who are
  colour-blind, and markers can differ by `Symbol` too.

## The scene

`to_svg()` is a shortcut. `Chart::scene()` gives you the finished chart as data,
to draw anywhere or to make interactive:

| On a `Scene` | What it is |
|--------------|------------|
| `items` | Shapes in paint order: `Line`, `Polygon`, `Rect`, `Circle` and `Text`, each with its classes and paint |
| `points` | Every drawn point, in reading order |
| `nearest(x, y)` | The point a crosshair snaps to |
| `label(point)` | A point's words: "Record, 2 Mar 2026: 112.5 kg" |
| `summary`, `title`, `x_label`, `y_label` | The words around it |
| `skipped` | How many points could not be drawn |
| `to_svg()`, `to_json()` | The scene as an SVG document, or as JSON for a renderer elsewhere |

Coordinates are whole hundredths of a pixel, and the same chart gives the same
bytes on every platform. Labels are measured without a font. To measure with
yours, implement `TextMetrics` and call `Chart::scene_with`.

## In a browser

[`@tickline/dom`](https://github.com/alejandroad/Tickline/tree/main/dom) draws a
scene from `to_json()`, and adds a card with the values under the pointer, keyboard
focus from point to point, and a "Show as table" button. It has no dependencies,
and is about 6 KB gzipped.

## Size and speed

Tickline has no dependencies and no unsafe code. It is an 82 KB download, and
compiles from scratch in under 2 seconds.

From data to a finished SVG, on an Apple M1:

| Chart | Time | SVG |
|-------|------|-----|
| A line of 20 points | 0.03 ms | 3 KB |
| A calendar of 365 days | 0.25 ms | 49 KB |
| A line of 100,000 points | 5.8 ms | 30 KB |
| 100,000 bars | 9 ms | 404 KB |
| 100,000 dots | 11 ms | 297 KB |

A chart draws only what its width can show, so the SVG stops growing long before
the data does. A long line keeps every peak. Crowded dots share a marker, which is
stronger the more points it holds. To measure on your machine, run `cargo bench`.

## Not for

- **Pie charts, two y axes and 3D.** Bars, or two charts one above the other,
  say the same more clearly. If you need them,
  [charts-rs](https://crates.io/crates/charts-rs) has pies and a second axis, and
  [plotters](https://crates.io/crates/plotters) has 3D.
- **PNG or canvas.** Tickline writes SVG. charts-rs and
  [kuva](https://crates.io/crates/kuva) also write PNG, and plotters draws on
  bitmaps and canvas.
- **Exploring data.** There are no histograms, box plots or fitted curves. kuva
  has dozens of scientific plots.

## Versions

Tickline follows [SemVer](https://semver.org). Within 1.x these stay, though new
ones may join them: the Rust API, the CSS class and variable names, and the
JSON's keys. These can improve in any release: the exact shapes, positions and
colours in a `Scene`, which ticks an axis picks, and the bytes of the SVG and the
JSON. If you compare output in snapshot tests, expect to update them.

It needs Rust 1.85. A newer minimum comes only with a minor version. There are no
cargo features to choose.

Coming from 0.1? The
[changelog](https://github.com/alejandroad/Tickline/blob/main/CHANGELOG.md) maps
each old name to its new one.

## Licence

MIT
