# Changelog

All notable changes to Tickline. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Until 1.0, a
minor version may change the public API or the scene format.

## [Unreleased]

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

[Unreleased]: https://github.com/alejandroad/Tickline/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/alejandroad/Tickline/releases/tag/v0.1.0
