//! The colours a chart is drawn in.

/// The colours a chart is drawn in: a palette for series, a ramp for
/// calendars, and the quiet tones around them.
///
/// Neighbouring series are told apart by people with any kind of colour vision,
/// and every one stands out from the page: the tests check both. Beyond five
/// series, prefer fewer lines or more charts: no palette keeps eight apart for
/// everyone.
///
/// Charts use [`light`](Theme::light) unless you give one to
/// [`Chart::theme`](crate::Chart::theme). Every field is a CSS colour, so you
/// can change any of them:
///
/// ```
/// use tickline::{Chart, Line, Theme};
///
/// let mut theme = Theme::dark();
/// theme.series[0] = "#ff5fa2".into();
/// let svg = Chart::new().theme(theme).mark(Line::new([(1, 3), (2, 5)])).to_svg();
/// assert!(svg.contains("#ff5fa2"));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Theme {
    /// Titles, values and rules.
    pub ink: String,
    /// Tick labels, legends, and the names of axes and rules.
    pub muted: String,
    /// Grid lines. The built-in ones are see-through, to suit any page.
    pub grid: String,
    /// What the chart sits on: set it to the colour of your page or card. It
    /// rings markers and values, so they stand apart from what is beneath
    /// them. Tickline does not paint it behind the chart.
    pub surface: String,
    /// One colour per series, in order. A ninth series starts again at the
    /// first.
    pub series: Vec<String>,
    /// A calendar's shades, from an empty day to the busiest.
    pub levels: Vec<String>,
}

fn strings<const N: usize>(colours: [&str; N]) -> Vec<String> {
    colours.map(String::from).to_vec()
}

impl Theme {
    /// For light pages. The default.
    #[must_use]
    pub fn light() -> Self {
        Self {
            ink: "#1a162e".into(),
            muted: "#626079".into(),
            grid: "#1a162e1a".into(),
            surface: "#ffffff".into(),
            series: strings([
                "#8a00fc", "#d91d83", "#009bc6", "#e86c0f", "#0043b0", "#4ea201", "#cc0322",
                "#008765",
            ]),
            levels: strings(["#e9e8f3", "#c299fe", "#9d64fd", "#6f00f4", "#380097"]),
        }
    }

    /// For dark pages: the same hues, tuned to glow on a dark background.
    #[must_use]
    pub fn dark() -> Self {
        Self {
            ink: "#f0eff8".into(),
            muted: "#9e9bb3".into(),
            grid: "#f0eff81f".into(),
            surface: "#110f1a".into(),
            series: strings([
                "#a88cff", "#ff5194", "#3dddff", "#ff914b", "#0a6cf5", "#bbf60a", "#ff002c",
                "#00fabc",
            ]),
            levels: strings(["#222130", "#5416c3", "#7d43fc", "#aa83fd", "#e6c0fe"]),
        }
    }

    /// The colours of the page's stylesheet, for SVG placed inline in HTML:
    /// each is a CSS variable, such as `var(--tl-series-0, #8a00fc)`, with the
    /// light colour as its fallback. `@tickline/dom` ships a `tickline.css`
    /// that sets them for light and dark pages.
    ///
    /// Image viewers and converters do not read variables; give them
    /// [`light`](Theme::light) or [`dark`](Theme::dark).
    #[must_use]
    pub fn css() -> Self {
        let light = Self::light();
        let var = |name: &str, colour: &str| format!("var(--tl-{name}, {colour})");
        let vars = |name: &str, colours: &[String]| {
            (colours.iter().enumerate())
                .map(|(i, colour)| var(&format!("{name}-{i}"), colour))
                .collect()
        };
        Self {
            ink: var("ink", &light.ink),
            muted: var("muted", &light.muted),
            grid: var("grid", &light.grid),
            surface: var("surface", &light.surface),
            series: vars("series", &light.series),
            levels: vars("level", &light.levels),
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}
