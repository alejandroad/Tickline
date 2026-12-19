//! Measuring labels.

/// Measures labels, so axes leave exactly the room their labels need.
///
/// Tickline needs no font. By default it estimates widths from a table of
/// typical sans-serif character widths at 12 px, with tabular figures.
/// Implement this trait to measure with the font you draw with, and pass it
/// to [`Chart::scene_with`](crate::Chart::scene_with).
///
/// ```
/// use tickline::{Chart, Line, TextMetrics};
///
/// /// A monospace font at 14 px.
/// struct Mono;
///
/// impl TextMetrics for Mono {
///     fn size(&self) -> u32 {
///         14
///     }
///     fn width(&self, text: &str) -> f64 {
///         text.chars().count() as f64 * 8.4
///     }
/// }
///
/// let scene = Chart::new().mark(Line::new([(0, 1.0), (1, 2.0)])).scene_with(&Mono);
/// assert_eq!(scene.font_size, 14);
/// ```
pub trait TextMetrics {
    /// The font size labels are drawn at, in pixels. 12 unless you say.
    fn size(&self) -> u32 {
        12
    }

    /// The width of `text` at that size, in pixels.
    fn width(&self, text: &str) -> f64;
}

/// The default: estimated widths at 12 px.
pub(crate) struct Approx;

impl TextMetrics for Approx {
    fn width(&self, text: &str) -> f64 {
        let ems: f64 = text
            .chars()
            .map(|c| match c {
                '0'..='9' => 0.58,
                ' ' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' | 'i' | 'j' | 'l' | 'I' => 0.28,
                '-' | '(' | ')' | 'f' | 'r' | 't' => 0.38,
                'm' | 'w' | 'M' | 'W' => 0.85,
                'A'..='Z' => 0.66,
                _ => 0.54,
            })
            .sum();
        ems * 12.0
    }
}
