# Changelog

All notable changes to Tickline. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). The README's
[Versions](README.md#versions) section says what a version number covers.

## [Unreleased]

## [1.0.0] - 2026-12-28

Charts look finished as they come: a palette, gradients, rounded bars, a drawn
title and a legend, in light and dark. The labels on an axis always match. There
is no scale to choose, because the data decides each axis. The API is now stable.

Most charts from 0.1 need a few renames: see "Moving from 0.1" below.

### Added

- `Theme`, with `light`, `dark` and `css`. Series take their colours from its
  palette in order. `css` writes CSS variables, so one inline SVG follows a page
  between light and dark.
- `.color()` on every mark.
- A legend when two or more series have names. `Chart::legend(false)` turns it
  off.
- `Line::smooth`, `Line::area` and `Line::dots`. A smooth line never passes the
  points it joins, so it shows no value the data lacks.
- Bars of several series side by side, or on top of each other with
  `Chart::stacked`. Bars with their categories on y lie down. `Bar::values`
  writes each bar's value at its end.
- Number styles on an axis: `unit`, `prefix`, `percent`, `compact` and
  `duration`, and `format_time` for times.
- Names as data: `("Squat", 140)`. `Axis::categories` fixes their order, and
  keeps a slot for one with no data.
- `None` as data. A line breaks there, and a `Rule` at `None` is not drawn. Two
  columns zip into points, with or without gaps: `xs.iter().zip(&ys)`.
- `Axis::width`, so the plots of charts one above another line up.
- A crowded scatter shows its points through each other. Past a few thousand,
  points that share a place share a marker, stronger the more points it holds,
  so a hundred thousand draw as a few thousand shapes.
- `Chart::alt`, to name a chart for screen readers without drawing a title.
- `i128` and `u128` as data, and a reference to anything that is data itself.
- `Time::at`, for a time of day, `Time::clock` to read it, and `Display` for
  `Time`.
- `Scene`: `theme`, `font_family` and `horizontal`. `Item`: `fill`, `stroke`,
  `stroke_width`, `dashed`, `opacity` and `sideways`. `Shape::Rect`: `radii`.
  `Shape::Text`: `size` and `bold`. `Datum::row`, a point's place in your data.
- `Paint`, which names a colour, and `Theme::paint`, which looks it up.
- `TextMetrics::family`, the font labels are drawn in.
- A `version` in the JSON, now 1, and a `theme` with each paint's name and colour,
  so `theme[paint] ?? paint` is the colour of a shape.
- `@tickline/dom`: a card with every series' values under the pointer, touch,
  arrow keys that move along a series or between them, and a short animation when
  a chart is first drawn. `tickline.css` has the colours for light and dark pages,
  styles the button and the table, and adapts charts to high-contrast mode and to
  paper.

### Changed

- `Axis` replaces `Scale`, and takes its type from the data.
- The title, the names of axes and the names of rules are drawn. In 0.1 only
  screen readers got them.
- SVG and JSON carry colours. In 0.1 every shape took the colour of the text
  around the chart.
- A shape takes its colour from the CSS `color` property, whether it is filled
  or drawn.
- Marks with the same name are one series, with one colour and one legend entry.
  `Datum::series` counts series, not marks.
- `domain` takes a range, `0..=100`, and can fix one end: `0..`. Outside it, a
  line is cut at the edge of the plot. In 0.1 a line skipped the points outside
  and joined the rest.
- An axis under an area starts at zero, as it does under bars.
- A sparkline is a straight line with a soft fill and a dot at its end, instead
  of steps.
- A calendar is up to 168 pixels tall instead of 110, but no taller than its cells
  need. It has a key.
- `Value` is an enum instead of a trait, and `IntoPoint` cannot be implemented
  outside the crate.
- `Shape::Rect` has named fields, `rect` and `radii`.
- `Rect`, `Anchor`, `Shape::Rect`, `Shape::Circle` and `Shape::Text` are
  `#[non_exhaustive]`, so they can grow without a breaking change.
- `Scene` and `Datum` are `PartialEq`, but no longer `Eq`.

### Removed

- `Scale`, `Value::to_f64`, `Value::TIME` and `Time::from_f64`. The table below
  has what to use instead.
- The `svg` and `json` cargo features. Both writers are always there.

### Moving from 0.1

| In 0.1 | In 1.0 |
|--------|--------|
| `Scale::linear()` | `Axis::new()`, or nothing at all |
| `Scale::time()` | Nothing: `Time` values get a calendar |
| `Scale::log()` | `Axis::new().log()` |
| `Scale::band(["Squat", "Bench"])` with `(0, 140)` | Names in the data: `("Squat", 140)`. Or `Axis::new().categories(["Squat", "Bench"])`, which still takes `(0, 140)` |
| `.label("Load (kg)")` | `.label("Load").unit("kg")`. The label is now drawn |
| `.domain(0, 100)` | `.domain(0..=100)` |
| `.format(f)` on a time scale | `.format_time(f)`, where `f` gets a `Time` |
| `.title("Lifts")` | The same, and now drawn. `.alt("Lifts")` if the page already has a heading |
| `.role("gold")` | `.class("gold")` |
| `Chart::sparkline(values.into_iter().enumerate())` | `Chart::sparkline(values)` |
| `impl Value for Kg` | `impl From<Kg> for Value` |
| `Time::from_f64` in a formatter | `.format_time(f)` |
| `.tl-series-0 { stroke: red }` or `{ fill: red }` | `.tl-series-0 { color: red }` |
| `Shape::Rect(rect)` | `Shape::Rect { rect, radii, .. }` |
| `features = ["svg"]`, `default-features = false` | Neither: there are no features |
| Colours from the page's text | `Theme::css()`, or `Theme::light()` and `Theme::dark()` |
| JSON for `@tickline/dom` 0.1 | `@tickline/dom` 1.0. The two do not mix |

### Fixed

- Tick labels on one axis share their decimals: "0.05, 0.10, 0.15" instead of
  "0.05, 0.1, 0.15". Notations no longer mix, as in "500000000000000, 1e15".
- Whole numbers get whole ticks: 2021, 2022, 2023, with no 2021.5 between them.
- A long value is rounded in labels, the table and the summary: "168.02" instead
  of "168.017647059".
- Thousands are separated from 10,000 up, and a minus sign is a true minus.
- Bars of several series no longer cover each other, and nor do bars on dates. The
  date labels sit under their bars.
- A line no longer joins the points on either side of a NaN.
- Time axes have ticks for minutes and seconds. Forty minutes of data used to
  get one tick.
- One pair of bars close together no longer makes every bar thin.
- Labels no longer run into each other or off the chart. A long name is cut short
  with an ellipsis, a number never is, and a label with no room is left out.

## [0.1.0] - 2026-12-27

### Added

- `Chart`: a builder for marks on a shared x and y scale, with `sparkline` and
  `calendar` presets.
- Marks: `Line` (straight or `step`), `Dot` with six `Symbol` shapes, `Bar`
  and `Rule`.
- Scales: `linear`, `log`, `time` (local calendar time, Monday weeks) and
  `band`, each with a label, `reverse`, a fixed `domain` and a `format`.
- Nice ticks by Talbot, Lin and Hanrahan's extension of Wilkinson's algorithm,
  and calendar-aware time ticks.
- `Scene`: integer shapes with CSS classes, a hit index with `nearest` and
  `label`, a summary, and a count of skipped points.
- `Scene::to_svg` and `Chart::to_svg`, behind the default `svg` feature.
- `Scene::to_json` and `Chart::to_json`, behind the default `json` feature:
  the scene for a renderer in another process or language.
- `TextMetrics`, to measure labels with a real font.
- `Time`, a local time that carries its UTC offset.
- `@tickline/dom`, attached to the GitHub release: draws a scene from `to_json`
  in the browser, with a crosshair, keyboard focus from point to point, a table
  view and pick events.

[Unreleased]: https://github.com/alejandroad/Tickline/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/alejandroad/Tickline/compare/v0.1.0...v1.0.0
[0.1.0]: https://github.com/alejandroad/Tickline/releases/tag/v0.1.0
