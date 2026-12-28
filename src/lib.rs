//! Clean, accessible charts in light and dark. Plain data in, SVG or JSON out,
//! no dependencies.
//!
//! ```
//! use tickline::{Axis, Bar, Chart};
//!
//! let svg = Chart::new()
//!     .title("Best lifts")
//!     .y(Axis::new().unit("kg"))
//!     .mark(Bar::new([("Squat", 142.5), ("Bench", 97.5), ("Deadlift", 180.0)]).values())
//!     .to_svg();
//! assert!(svg.starts_with("<svg"));
//! ```
//!
//! # Building a chart
//!
//! A [`Chart`] is a few marks that share an x and a y [`Axis`]: a [`Line`],
//! [`Bar`], [`Dot`] or [`Rule`]. [`Chart::sparkline`] and [`Chart::calendar`]
//! are charts of their own.
//!
//! Marks take the data you have: arrays, slices or iterators of `(x, y)` tuples
//! or `[x, y]` arrays. What the data holds decides each axis: numbers get a
//! number line, a [`Time`] a calendar, and names a slot each. `None` is a gap.
//! See [`Value`] to pass types of your own.
//!
//! ```
//! use tickline::{Axis, Chart, Dot, Line, Rule, Symbol, Time};
//!
//! let best = [
//!     (Time::ymd(2026, 1, 5), 100.0),
//!     (Time::ymd(2026, 2, 2), 105.0),
//!     (Time::ymd(2026, 3, 2), 112.5),
//! ];
//! let scene = Chart::new()
//!     .title("Squat")
//!     .y(Axis::new().unit("kg"))
//!     .mark(Line::new(best).step().name("Best set"))
//!     .mark(Dot::new(&best[2..]).symbol(Symbol::Shield).name("Record"))
//!     .mark(Rule::y(120).name("Goal"))
//!     .scene();
//!
//! assert_eq!(scene.points.len(), 4);
//! assert_eq!(scene.label(&scene.points[3]), "Record, 2 Mar 2026: 112.5 kg");
//! ```
//!
//! # From chart to screen
//!
//! [`Chart::scene`] lays a chart out as a [`Scene`]: positioned shapes, the
//! points a pointer or keyboard can land on, and the words a screen reader
//! needs. [`Scene::to_svg`] writes it as an SVG document. [`Scene::to_json`]
//! hands it to a renderer elsewhere, such as `@tickline/dom` in a browser. Any
//! other host can draw a scene's five kinds of [`Shape`].
//!
//! # What a scene promises
//!
//! - **Colours by name.** A shape names its [`Paint`], such as the second
//!   series or the grid, and the scene carries the [`Theme`] that says which
//!   colour that is. Shapes also carry CSS classes (`tl-line`, `tl-series-0`,
//!   [your own](Line::class)). In an SVG placed inline in a page, any CSS rule
//!   overrides the theme. Nothing needs a `<style>` element or a `style`
//!   attribute.
//! - **Labels that match.** The tick labels of a number axis share their
//!   decimals, unit and notation. On a [log axis](Axis::log), whose ticks span
//!   magnitudes, each keeps the decimals it needs.
//! - **Integers.** Coordinates are whole hundredths of a pixel, so output is
//!   identical on every platform and safe to send where floats are not.
//! - **Deterministic.** The same chart and size give the same scene, byte for
//!   byte. Tickline reads no clock and uses no randomness. A later version may
//!   improve a scene's exact shapes, positions and colours, but keeps its CSS
//!   classes, which [`Scene::to_svg`] lists.
//! - **No panics on data.** Values that cannot be drawn (NaN, infinities, zero
//!   on a log axis) are left out and counted in [`Scene::skipped`], and the
//!   summary says so. An empty chart draws its frame and "No data".
//! - **Bounded size.** A line with more points than its width can show is
//!   reduced to the first, lowest, highest and last point of each pixel column,
//!   so a scene stays small however long the series is.

mod axis;
mod calendar;
mod chart;
mod describe;
mod draw;
mod format;
mod header;
mod json;
mod mark;
mod plot;
mod scale;
mod scene;
mod svg;
mod text;
mod theme;
mod ticks;
mod time;
mod value;

pub use axis::Axis;
pub use chart::Chart;
pub use mark::{Bar, Dot, Line, Mark, Rule, Symbol};
pub use scene::{Anchor, Datum, Item, Paint, Rect, Scene, Shape};
pub use text::TextMetrics;
pub use theme::Theme;
pub use time::Time;
pub use value::{IntoPoint, Value};

/// Compiles the README's examples, so they cannot go stale.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
