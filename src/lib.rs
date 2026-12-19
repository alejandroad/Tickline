//! Small, accessible charts with no dependencies.
//!
//! Tickline turns data into a [`Scene`]: a flat list of positioned shapes, the
//! points a pointer or keyboard can land on, and the words a screen reader
//! needs. It computes everything and draws nothing: [`Scene::to_svg`] writes
//! an SVG document, [`Scene::to_json`] hands the scene to a renderer
//! elsewhere (such as `@tickline/dom` in a browser), and any other host can
//! draw a scene's five kinds of [`Shape`].
//!
//! ```
//! use tickline::{Chart, Line};
//!
//! let svg = Chart::new().mark(Line::new([(1, 3.0), (2, 5.0), (3, 4.0)])).to_svg();
//! assert!(svg.starts_with("<svg"));
//! ```
//!
//! A chart is a few [marks](Mark) that share an x and a y [`Scale`]. Marks
//! take the data you already have: slices or iterators of `(x, y)` tuples or
//! `[x, y]` arrays, of any number type or a [`Time`].
//!
//! ```
//! use tickline::{Chart, Dot, Line, Scale, Symbol, Time};
//!
//! let best = [
//!     (Time::ymd(2026, 1, 5), 100.0),
//!     (Time::ymd(2026, 2, 2), 105.0),
//!     (Time::ymd(2026, 3, 2), 112.5),
//! ];
//! let scene = Chart::new()
//!     .title("Squat, best set")
//!     .y(Scale::linear().label("Load (kg)"))
//!     .mark(Line::new(&best).name("Squat"))
//!     .mark(Dot::new(&best[2..]).symbol(Symbol::Shield).name("Record").role("medal-gold"))
//!     .scene();
//!
//! assert_eq!(scene.points.len(), 4);
//! assert_eq!(scene.label(&scene.points[3]), "Record, 2 Mar 2026: 112.5");
//! ```
//!
//! # What a scene promises
//!
//! - **No styles.** Shapes carry CSS classes (`tl-line`, `tl-series-0`, your
//!   own [roles](Line::role)), and your stylesheet gives the colours. The SVG
//!   writer adds plain presentation attributes, so a bare SVG still looks
//!   right and any CSS rule overrides them. Nothing needs a `<style>` element
//!   or a `style` attribute.
//! - **Integers.** Coordinates are whole hundredths of a pixel, so output is
//!   identical on every platform and safe to send where floats are not.
//! - **Deterministic.** The same chart and size give the same scene, byte for
//!   byte. Tickline reads no clock and uses no randomness.
//! - **No panics on data.** Values that cannot be drawn (NaN, infinities,
//!   zero on a log scale) are left out and counted in [`Scene::skipped`], and
//!   the summary says so. An empty chart draws its frame and "No data".
//! - **Bounded size.** A line with more points than its width can show is
//!   reduced to the lowest and highest point of each pixel column, so a scene
//!   stays small however long the series is.
//!
//! # Cargo features
//!
//! | Feature | Default | What it adds |
//! |---------|---------|--------------|
//! | `svg`   | yes     | [`Scene::to_svg`] and [`Chart::to_svg`] |
//! | `json`  | yes     | [`Scene::to_json`] and [`Chart::to_json`] |

mod axis;
mod calendar;
mod chart;
mod describe;
#[cfg(feature = "json")]
mod json;
mod mark;
mod plot;
mod scale;
mod scene;
#[cfg(feature = "svg")]
mod svg;
mod text;
mod ticks;
mod time;
mod value;

pub use chart::Chart;
pub use mark::{Bar, Dot, Line, Mark, Rule, Symbol};
pub use scale::Scale;
pub use scene::{Anchor, Datum, Item, Rect, Scene, Shape};
pub use text::TextMetrics;
pub use time::Time;
pub use value::{IntoPoint, Value};

/// Compiles the README's examples, so they cannot go stale.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
