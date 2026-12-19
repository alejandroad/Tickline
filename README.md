# Tickline

Small, accessible charts for Rust, with no dependencies.

Tickline turns data into a **scene**: positioned shapes, the points a pointer
or keyboard can land on, and the words a screen reader needs. It computes
everything and draws nothing, so every host gets the same chart from the same
numbers. Write it as SVG, or as JSON for a renderer elsewhere, such as
[`@tickline/dom`](https://github.com/alejandroad/Tickline/tree/main/dom) in a browser.

```rust
use tickline::{Chart, Line};

let svg = Chart::new().mark(Line::new([(1, 3.0), (2, 5.0), (3, 4.0)])).to_svg();
```

## A chart

A chart is a few marks that share an x and a y scale. Marks take the data you
already have: `(x, y)` tuples or `[x, y]` arrays of any number type or a
`Time`, by value or by reference.

```rust
use tickline::{Chart, Dot, Line, Rule, Scale, Symbol, Time};

let best = [
    (Time::ymd(2026, 1, 5), 100.0),
    (Time::ymd(2026, 2, 2), 105.0),
    (Time::ymd(2026, 3, 2), 112.5),
];

let scene = Chart::new()
    .title("Squat, best set")
    .y(Scale::linear().label("Load (kg)").format(|kg| format!("{kg} kg")))
    .mark(Line::new(&best).name("Squat"))
    .mark(Dot::new(&best[2..]).symbol(Symbol::Shield).name("Record").role("medal-gold"))
    .mark(Rule::y(120).name("Goal"))
    .scene();

assert_eq!(scene.label(&scene.points[3]), "Record, 2 Mar 2026: 112.5 kg");
let svg = scene.to_svg();
```

The x axis is a calendar axis because the data holds `Time`s. Every default is
meant to look right as it is: 640 × 320 pixels, nice ticks, a zero baseline only
under bars.

| Build with | Draws |
|------------|-------|
| `Line::new(data)` | A line through the points; `.step()` for values that hold until they change |
| `Dot::new(data)` | A marker at each point: `Symbol::Circle`, `Square`, `Diamond`, `Triangle`, `Hexagon` or `Shield` |
| `Bar::new(data)` | A bar from zero to each point |
| `Rule::x(v)`, `Rule::y(v)` | A reference line across the plot |
| `Chart::sparkline(data)` | A small step line with no axes |
| `Chart::calendar(days)` | A cell per day in Monday weeks, shaded by value; `Dot` marks become day markers |

| Scale | Maps |
|-------|------|
| `Scale::linear()` | Equal distances for equal differences |
| `Scale::log()` | Equal distances for equal ratios |
| `Scale::time()` | Local calendar time, with ticks on hours, days, Monday weeks, months or years |
| `Scale::band(labels)` | Named slots of equal width, by index |

Each scale also takes `.label()`, `.reverse()` (for "lower is better"),
`.domain(start, end)` and `.format(|v| ...)`.

## The scene

`Chart::scene()` returns a `Scene`. Its coordinates are whole hundredths of a
pixel, so output is identical on every platform and safe to send where floats
are not.

| Field or method | What it is |
|-----------------|------------|
| `items` | Shapes in paint order: `Line`, `Polygon`, `Rect`, `Circle`, `Text`, each with CSS classes |
| `points` | Every drawn point, sorted by x: the keyboard's path and the table's rows |
| `nearest(x, y)` | The point a crosshair snaps to |
| `label(point)` | Its words: "Squat, 5 Jan 2026: 100" |
| `summary` | What the chart shows, in a few sentences |
| `skipped` | How many points could not be drawn, and the summary says why |
| `to_svg()` | A standalone SVG document |
| `to_json()` | The scene as JSON, with camelCase keys, for a renderer in another process or language |

A chart never fails on its data. NaN, infinities and values at or below zero on
a log scale are left out and counted. An empty chart draws its frame and "No
data". A line with more points than its width can show keeps the lowest and
highest point of each pixel column, so a million points make a small scene.
On an Apple M1, a 100,000-point line becomes SVG in about 3 ms, and a million
points in about 23 ms (`cargo bench`).

## Styling

A scene holds no colours. Shapes carry classes, and your stylesheet styles
them. The SVG adds plain presentation attributes, so it looks right with no
CSS, and any CSS rule overrides them. It has no `<style>` element and no
`style` attribute, so it suits a strict content security policy.

| Class | On |
|-------|----|
| `tl-line`, `tl-dot`, `tl-bar`, `tl-rule` | Each mark's shapes |
| `tl-series-0`, `tl-series-1`, ... | A mark's shapes, by the order it was added |
| `tl-cell`, `tl-level-0` to `tl-level-4` | Calendar days, from none to the busiest |
| `tl-grid`, `tl-axis`, `tl-tick` | Grid lines, the baseline and tick labels |
| `tl-empty` | The "No data" note |
| Your roles | Whatever you pass to `.role()` |

```css
.tl { color: #1d1d1f; }
.tl-series-0 { stroke: #0a84ff; }
.medal-gold { fill: #c9a227; }
.tl-level-4 { fill: #30d158; fill-opacity: 1; }
```

## In a browser

[`@tickline/dom`](https://github.com/alejandroad/Tickline/tree/main/dom) draws a scene from
`to_json()` in the browser, with a crosshair, keyboard focus from point to
point, and "Show as table". It has no dependencies and weighs about 4.5 KB
gzipped.

## Measuring text

Axes leave the room their labels need. Without a font, Tickline estimates label
widths at 12 px. To measure with your own font, implement `TextMetrics` and call
`Chart::scene_with(&metrics)`.

## Features

| Feature | Default | Adds |
|---------|---------|------|
| `svg` | yes | `Scene::to_svg` and `Chart::to_svg` |
| `json` | yes | `Scene::to_json` and `Chart::to_json` |

## Support

Tickline needs Rust 1.85 or later. It has no dependencies and no `unsafe`
code.

## Licence

MIT
