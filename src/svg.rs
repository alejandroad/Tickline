//! Writes a scene as SVG.

use std::collections::BTreeSet;
use std::fmt::Write;

use crate::Theme;
use crate::scene::{Anchor, Item, Rect, Scene, Shape};

impl Scene {
    /// Writes the scene as a standalone SVG document.
    ///
    /// The colours are written in as attributes, so the SVG looks right with
    /// no stylesheet. Inline in a page, any CSS rule overrides them: each
    /// shape takes its colour from the CSS `color` property, so
    /// `.tl-series-0 { color: hotpink }` recolours a series' line, area, dots
    /// and legend at once. The SVG has no `<style>` element and no `style`
    /// attribute, so it suits a strict content security policy. Its `<title>`
    /// names it for screen readers and its `<desc>` holds the summary.
    ///
    /// Every shape has a class: `tl-title`, `tl-label` (the names of axes and
    /// rules), `tl-legend`, `tl-swatch`, `tl-grid`, `tl-axis`, `tl-tick`,
    /// `tl-line`, `tl-area`, `tl-dot`, `tl-bar`, `tl-value`, `tl-rule`,
    /// `tl-cell`, `tl-key` or `tl-empty`. A series' shapes also have
    /// `tl-series-0` and so on, a calendar's cells `tl-level-0` and so on, and
    /// a mark's shapes the [`class`](crate::Line::class) you gave it.
    ///
    /// ```
    /// use tickline::{Chart, Line};
    ///
    /// let svg = Chart::new().title("Squat").mark(Line::new([(0, 1.0), (1, 2.0)])).scene().to_svg();
    /// assert!(svg.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg""#));
    /// assert!(svg.contains("<title>Squat</title>"));
    /// ```
    #[must_use]
    pub fn to_svg(&self) -> String {
        let mut out = String::with_capacity(600 + 130 * self.items.len());
        let (w, h, size) = (self.width, self.height, self.font_size);
        // Every label is placed by its left, middle or right, so the chart
        // keeps its direction on a right-to-left page.
        let _ = write!(
            out,
            r#"<svg xmlns="http://www.w3.org/2000/svg" class="tl" width="{w}" height="{h}" viewBox="0 0 {w} {h}" role="img" direction="ltr" font-family=""#
        );
        escape(&mut out, &self.font_family);
        let _ = write!(
            out,
            r#"" font-size="{size}" font-variant="tabular-nums" stroke-linecap="round" stroke-linejoin="round">"#
        );
        let (name, desc) = if self.title.is_empty() {
            (&self.summary, None)
        } else {
            (&self.title, Some(&self.summary))
        };
        element(&mut out, "title", name);
        if let Some(desc) = desc {
            element(&mut out, "desc", desc);
        }
        // Charts share a page's ids, so a gradient's comes from what is drawn:
        // only gradients that look the same get the same one.
        let mut fades = Fades {
            seed: hash(hash(BASIS, &self.title), &self.summary),
            written: BTreeSet::new(),
        };
        for item in &self.items {
            self.write_item(&mut out, item, &mut fades);
        }
        out.push_str("</svg>");
        out
    }

    /// Writes an item, after its gradient if it is the first to need it.
    fn write_item(&self, out: &mut String, item: &Item, fades: &mut Fades) {
        let [top, bottom] = item.opacity;
        let fade = (top != bottom && item.fill.is_some()).then(|| {
            let fill = item.fill.as_ref().map_or("", |p| self.theme.paint(p));
            let look = [top, bottom, u8::from(item.sideways)];
            let id = hash(hash(fades.seed, &item.class), fill);
            let id = look.iter().fold(id, |h, b| step(h, *b));
            if !fades.written.insert(id) {
                return id;
            }
            open(out, "linearGradient", &item.class);
            paint(out, "color", item.fill.as_ref(), &self.theme);
            let _ = write!(
                out,
                r#" id="tl-{id:016x}"{}><stop stop-color="currentColor" stop-opacity="{}"/><stop offset="1" stop-color="currentColor" stop-opacity="{}"/></linearGradient>"#,
                if item.sideways { "" } else { r#" x2="0" y2="1""# },
                percent(top),
                percent(bottom)
            );
            id
        });
        match &item.shape {
            Shape::Line(points) => {
                open(out, "polyline", &item.class);
                write_points(out, points);
            }
            Shape::Polygon(points) => {
                open(out, "polygon", &item.class);
                write_points(out, points);
            }
            Shape::Rect { rect, radii } => write_rect(out, *rect, *radii, &item.class),
            Shape::Circle { x, y, r } => {
                open(out, "circle", &item.class);
                attr(out, "cx", *x);
                attr(out, "cy", *y);
                attr(out, "r", *r);
            }
            Shape::Text {
                x,
                y,
                anchor,
                size,
                bold,
                ..
            } => {
                open(out, "text", &item.class);
                attr(out, "x", *x);
                attr(out, "y", *y);
                out.push_str(match anchor {
                    Anchor::Start => "",
                    Anchor::Middle => r#" text-anchor="middle""#,
                    Anchor::End => r#" text-anchor="end""#,
                });
                if *size != self.font_size {
                    let _ = write!(out, r#" font-size="{size}""#);
                }
                if *bold {
                    out.push_str(r#" font-weight="600""#);
                }
            }
        }
        // One property, `color`, recolours a shape whether it is filled or
        // drawn. A filled shape's outline is always the page showing through.
        if item.fill.is_some() {
            paint(out, "color", item.fill.as_ref(), &self.theme);
            match fade {
                Some(id) => {
                    let _ = write!(out, r#" fill="url(#tl-{id:016x})"#);
                    // A copy of the chart may be the one with the gradient,
                    // and hidden. A bar stays a bar without it.
                    let bar = matches!(item.shape, Shape::Rect { .. });
                    out.push_str(if bar { r#" currentColor""# } else { "\"" });
                }
                None => out.push_str(r#" fill="currentColor""#),
            }
            paint(out, "stroke", item.stroke.as_ref(), &self.theme);
        } else {
            paint(out, "color", item.stroke.as_ref(), &self.theme);
            out.push_str(r#" fill="none" stroke="currentColor""#);
        }
        if item.stroke.is_some() && item.stroke_width != 100 {
            attr(out, "stroke-width", item.stroke_width);
        }
        if let (Shape::Text { .. }, Some(_)) = (&item.shape, &item.stroke) {
            out.push_str(r#" paint-order="stroke""#);
        }
        if item.dashed {
            out.push_str(r#" stroke-dasharray="4 4" stroke-linecap="butt""#);
        }
        if top == bottom && top != 100 {
            let _ = write!(out, r#" opacity="{}""#, percent(top));
        }
        if let Shape::Text { text, .. } = &item.shape {
            out.push('>');
            escape(out, text);
            out.push_str("</text>");
        } else {
            out.push_str("/>");
        }
    }
}

/// The gradients written so far.
struct Fades {
    /// What sets this chart's ids apart from another's.
    seed: u64,
    written: BTreeSet<u64>,
}

/// Where a hash starts (FNV-1a).
const BASIS: u64 = 0xcbf2_9ce4_8422_2325;

fn step(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
}

fn hash(from: u64, text: &str) -> u64 {
    step(text.bytes().fold(from, step), 0)
}

fn open(out: &mut String, tag: &str, class: &str) {
    out.push('<');
    out.push_str(tag);
    out.push_str(r#" class=""#);
    escape(out, class);
    out.push('"');
}

fn paint(out: &mut String, name: &str, paint: Option<&crate::Paint>, theme: &Theme) {
    if let Some(paint) = paint {
        let _ = write!(out, r#" {name}=""#);
        escape(out, theme.paint(paint));
        out.push('"');
    }
}

/// 36 → "0.36".
fn percent(v: u8) -> f64 {
    f64::from(v) / 100.0
}

#[allow(clippy::many_single_char_names)]
fn write_rect(out: &mut String, r: Rect, radii: [i32; 4], class: &str) {
    let [a, b, c, d] = radii;
    if radii == [a; 4] {
        open(out, "rect", class);
        attr(out, "x", r.x);
        attr(out, "y", r.y);
        attr(out, "width", r.w);
        attr(out, "height", r.h);
        if a > 0 {
            attr(out, "rx", a);
        }
        return;
    }
    open(out, "path", class);
    out.push_str(r#" d=""#);
    // Clockwise from the left end of the top edge. Each corner turns from one
    // edge's direction to the next.
    let steps: [(&str, i32, i32, [i32; 2]); 4] = [
        ("h", r.w - a - b, b, [1, 1]),
        ("v", r.h - b - c, c, [-1, 1]),
        ("h", d + c - r.w, d, [-1, -1]),
        ("v", a + d - r.h, a, [1, -1]),
    ];
    out.push('M');
    number(out, r.x + a);
    out.push(' ');
    number(out, r.y);
    for (edge, length, radius, [dx, dy]) in steps {
        out.push_str(edge);
        number(out, length);
        if radius > 0 {
            out.push('a');
            for (v, after) in [
                (radius, " "),
                (radius, " 0 0 1 "),
                (radius * dx, " "),
                (radius * dy, ""),
            ] {
                number(out, v);
                out.push_str(after);
            }
        }
    }
    out.push_str("z\"");
}

fn attr(out: &mut String, name: &str, value: i32) {
    out.push(' ');
    out.push_str(name);
    out.push_str("=\"");
    number(out, value);
    out.push('"');
}

fn element(out: &mut String, tag: &str, text: &str) {
    let _ = write!(out, "<{tag}>");
    escape(out, text);
    let _ = write!(out, "</{tag}>");
}

fn write_points(out: &mut String, points: &[[i32; 2]]) {
    out.push_str(r#" points=""#);
    for (i, [x, y]) in points.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        number(out, *x);
        out.push(',');
        number(out, *y);
    }
    out.push('"');
}

/// Hundredths of a pixel as a decimal: 150 → "1.5", -5 → "-0.05".
fn number(out: &mut String, v: i32) {
    let a = v.unsigned_abs();
    let sign = if v < 0 { "-" } else { "" };
    let _ = match a % 100 {
        0 => write!(out, "{sign}{}", a / 100),
        f if f % 10 == 0 => write!(out, "{sign}{}.{}", a / 100, f / 10),
        f => write!(out, "{sign}{}.{f:02}", a / 100),
    };
}

/// Escapes markup, and drops the characters XML does not allow.
fn escape(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(' '),
            c if c < ' ' || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hundredths() {
        for (v, s) in [
            (0, "0"),
            (150, "1.5"),
            (-5, "-0.05"),
            (12_345, "123.45"),
            (-100, "-1"),
            (i32::MIN, "-21474836.48"),
        ] {
            let mut out = String::new();
            number(&mut out, v);
            assert_eq!(out, s);
        }
    }

    #[test]
    fn escapes_markup() {
        let mut out = String::new();
        escape(&mut out, r#"<b> & "q""#);
        assert_eq!(out, "&lt;b&gt; &amp; &quot;q&quot;");
        out.clear();
        escape(&mut out, "a\u{0}\u{8}b\nc\u{ffff}");
        assert_eq!(out, "ab c");
    }

    #[test]
    fn rounds_only_the_corners_asked_for() {
        let bar = |radii| {
            let mut out = String::new();
            let r = Rect {
                x: 1000,
                y: 2000,
                w: 3000,
                h: 4000,
            };
            write_rect(&mut out, r, radii, "b");
            out
        };
        assert_eq!(
            bar([0; 4]),
            r#"<rect class="b" x="10" y="20" width="30" height="40""#
        );
        assert!(bar([300; 4]).ends_with(r#" rx="3""#));
        assert_eq!(
            bar([500, 500, 0, 0]),
            r#"<path class="b" d="M15 20h20a5 5 0 0 1 5 5v35h-30v-35a5 5 0 0 1 5 -5z""#
        );
    }
}
