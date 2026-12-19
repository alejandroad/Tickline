//! Writes a scene as SVG.

use std::fmt::Write;

use crate::scene::{Anchor, Item, Scene, Shape};

impl Scene {
    /// Writes the scene as a standalone SVG document. Needs the `svg`
    /// feature, which is on by default.
    ///
    /// Every shape carries its classes, and plain presentation attributes
    /// (`fill="currentColor"`, a stroke width) so the SVG looks right with no
    /// stylesheet. Any CSS rule for a class overrides them. The SVG has no
    /// `<style>` element and no `style` attribute, so it suits a strict
    /// content security policy. Its `<title>` names it for screen readers
    /// and its `<desc>` holds the summary.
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
        let mut out = String::with_capacity(400 + 90 * self.items.len());
        let (w, h, size) = (self.width, self.height, self.font_size);
        let _ = write!(
            out,
            r#"<svg xmlns="http://www.w3.org/2000/svg" class="tl" width="{w}" height="{h}" viewBox="0 0 {w} {h}" role="img" font-family="system-ui, sans-serif" font-size="{size}">"#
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
        for item in &self.items {
            write_item(&mut out, item);
        }
        out.push_str("</svg>");
        out
    }
}

fn write_item(out: &mut String, item: &Item) {
    let class = item.class.as_str();
    let kind = class.split(' ').next().unwrap_or_default();
    match &item.shape {
        Shape::Line(points) => {
            open(out, "polyline", class);
            out.push_str(r#" points=""#);
            write_points(out, points);
            out.push_str(match kind {
                "tl-grid" => r#"" fill="none" stroke="currentColor" stroke-opacity="0.12"/>"#,
                "tl-axis" => r#"" fill="none" stroke="currentColor" stroke-opacity="0.4"/>"#,
                "tl-rule" => r#"" fill="none" stroke="currentColor" stroke-dasharray="4 3"/>"#,
                _ => r#"" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/>"#,
            });
        }
        Shape::Polygon(points) => {
            open(out, "polygon", class);
            out.push_str(r#" points=""#);
            write_points(out, points);
            out.push_str(r#"" fill="currentColor"/>"#);
        }
        Shape::Rect(r) => {
            open(out, "rect", class);
            attr(out, "x", r.x);
            attr(out, "y", r.y);
            attr(out, "width", r.w);
            attr(out, "height", r.h);
            out.push_str(r#" fill="currentColor""#);
            // Calendar days shade from faint to full.
            let level = class.split(' ').find_map(|c| c.strip_prefix("tl-level-"));
            if let Some(opacity) = level
                .and_then(|l| ["0.08", "0.3", "0.5", "0.75", "1"].get(l.parse::<usize>().ok()?))
            {
                let _ = write!(out, r#" fill-opacity="{opacity}""#);
            }
            out.push_str("/>");
        }
        Shape::Circle { x, y, r } => {
            open(out, "circle", class);
            attr(out, "cx", *x);
            attr(out, "cy", *y);
            attr(out, "r", *r);
            out.push_str(r#" fill="currentColor"/>"#);
        }
        Shape::Text { x, y, anchor, text } => {
            open(out, "text", class);
            attr(out, "x", *x);
            attr(out, "y", *y);
            out.push_str(match anchor {
                Anchor::Start => "",
                Anchor::Middle => r#" text-anchor="middle""#,
                Anchor::End => r#" text-anchor="end""#,
            });
            out.push_str(if kind == "tl-tick" {
                r#" fill="currentColor" fill-opacity="0.7">"#
            } else {
                r#" fill="currentColor">"#
            });
            escape(out, text);
            out.push_str("</text>");
        }
    }
}

fn open(out: &mut String, tag: &str, class: &str) {
    out.push('<');
    out.push_str(tag);
    out.push_str(r#" class=""#);
    escape(out, class);
    out.push('"');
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
    for (i, [x, y]) in points.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        number(out, *x);
        out.push(',');
        number(out, *y);
    }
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

fn escape(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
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
    }
}
