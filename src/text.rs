//! Measuring labels.

/// Measures labels, so axes and legends leave exactly the room they need.
///
/// Tickline needs no font. By default it estimates widths from a table of
/// typical sans-serif character widths at 12 px, with digits of equal width.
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
///     fn width(&self, text: &str) -> f64 {
///         text.chars().count() as f64 * 8.4
///     }
///     fn size(&self) -> u32 {
///         14
///     }
///     fn family(&self) -> &str {
///         "ui-monospace, monospace"
///     }
/// }
///
/// let scene = Chart::new().mark(Line::new([(0, 1.0), (1, 2.0)])).scene_with(&Mono);
/// assert_eq!(scene.font_size, 14);
/// ```
pub trait TextMetrics {
    /// The width of `text` at [`size`](TextMetrics::size), in pixels.
    fn width(&self, text: &str) -> f64;

    /// The font size labels are drawn at, in pixels. 12 unless you say.
    fn size(&self) -> u32 {
        12
    }

    /// The font, as a CSS `font-family`. The system's own unless you say.
    #[allow(clippy::unnecessary_literal_bound)] // an implementor may own its name
    fn family(&self) -> &str {
        "system-ui, sans-serif"
    }
}

/// The default: estimated widths at 12 px.
pub(crate) struct Approx;

impl TextMetrics for Approx {
    fn width(&self, text: &str) -> f64 {
        let ems: f64 = text
            .chars()
            .map(|c| match c {
                '0'..='9' => 0.63,
                ' ' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' | 'i' | 'j' | 'l' | 'I' => 0.3,
                '-' | '(' | ')' | 'f' | 'r' | 't' | '/' => 0.4,
                'm' | 'w' | 'M' | 'W' | '%' | '@' | '\u{2026}' => 0.95,
                'A'..='Z' | '+' | '\u{2212}' | '$' => 0.7,
                // Letters that fill a square, and emoji.
                '\u{1100}'..='\u{11ff}'
                | '\u{2e80}'..='\u{d7ff}'
                | '\u{f900}'..='\u{faff}'
                | '\u{ff00}'..='\u{ff60}'
                | '\u{20000}'..='\u{3ffff}' => 1.0,
                '\u{2600}'..='\u{27bf}' | '\u{1f000}'..='\u{1faff}' => 1.3,
                // Accents that sit on the letter before, and joiners.
                '\u{300}'..='\u{36f}' | '\u{200b}'..='\u{200f}' | '\u{fe00}'..='\u{fe0f}' => 0.0,
                _ => 0.57,
            })
            .sum();
        ems * 12.0
    }
}

/// `text`, cut short with an ellipsis if it is wider than `room` pixels.
pub(crate) fn fit(text: &str, room: f64, metrics: &dyn TextMetrics) -> String {
    if metrics.width(text) <= room {
        return text.to_string();
    }
    let mut short = String::new();
    let mut out = String::from("\u{2026}");
    for c in text.chars() {
        short.push(c);
        let next = format!("{}\u{2026}", short.trim_end());
        if metrics.width(&next) > room {
            break;
        }
        out = next;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_to_fit() {
        assert_eq!(fit("Bench press", 200.0, &Approx), "Bench press");
        let cut = fit("Bulgarian split squat", 60.0, &Approx);
        assert!(
            cut.ends_with('\u{2026}') && cut.starts_with("Bulg"),
            "{cut}"
        );
        assert!(Approx.width(&cut) <= 60.0);
        assert_eq!(fit("Squat", 1.0, &Approx), "\u{2026}");
    }

    #[test]
    fn wide_letters_measure_wide() {
        let kana = "ベンチプレス";
        assert!((Approx.width(kana) - 72.0).abs() < 1.0);
        assert!(Approx.width("100%") > 30.0);
    }
}
