//! Writes a scene as JSON.

use std::fmt::Write;

use crate::Theme;
use crate::scene::{Anchor, Datum, Item, Paint, Rect, Scene, Shape};

/// The version of the format. It goes up when a renderer written for the old
/// one would draw a new scene wrongly.
const VERSION: u32 = 1;

impl Scene {
    /// Writes the scene as JSON, for a renderer in another process or
    /// language, such as `@tickline/dom`.
    ///
    /// The JSON has the scene's fields, with camelCase keys (`fontSize`,
    /// `xLabel`, `xText`), and a `version`, now 1. Each item is one object:
    /// its `type` (`line`, `polygon`, `rect`, `circle` or `text`), its
    /// `class`, its shape's fields, and how to paint it. A paint is a key of
    /// `theme` (`ink`, `muted`, `grid`, `surface`, `series-0`, `level-0`) or
    /// else a CSS colour, so `theme[paint] ?? paint` is the colour. Every
    /// number is an integer, as in the scene. What has its usual value is left
    /// out: no stroke, not dashed, solid, square corners. `<`, `>` and `&` are
    /// escaped, so the JSON is safe inside an HTML `<script>` element.
    ///
    /// Later versions of Tickline may add keys and item types: a renderer
    /// skips the ones it does not know, and still draws a true chart. A change
    /// that would make it draw a wrong one raises `version`, so a renderer
    /// turns down a version it does not know.
    ///
    /// ```
    /// use tickline::{Chart, Line};
    ///
    /// let json = Chart::new().size(200, 100).mark(Line::new([(0, 1.0), (1, 2.0)])).to_json();
    /// assert!(json.starts_with(r#"{"version":1,"width":200,"height":100,"fontSize":12,"#));
    /// assert!(json.contains(r#"{"type":"line","class":"tl-line tl-series-0","stroke":"series-0","#));
    /// assert!(json.contains(r#""xText":"0","yText":"1"}"#));
    /// ```
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(900 + 80 * (self.items.len() + self.points.len()));
        let _ = write!(
            out,
            r#"{{"version":{VERSION},"width":{},"height":{},"fontSize":{}"#,
            self.width, self.height, self.font_size
        );
        for (key, text) in [
            ("fontFamily", &self.font_family),
            ("title", &self.title),
            ("summary", &self.summary),
            ("xLabel", &self.x_label),
            ("yLabel", &self.y_label),
        ] {
            field(&mut out, key, text);
        }
        out.push_str(r#","theme":{"#);
        theme(&mut out, &self.theme);
        out.push_str(r#"},"plot":{"#);
        rect(&mut out, self.plot);
        let _ = write!(
            out,
            r#"}},"horizontal":{},"skipped":{},"series":["#,
            self.horizontal, self.skipped
        );
        list(&mut out, &self.series, |out, name| string(out, name));
        out.push_str(r#"],"items":["#);
        list(&mut out, &self.items, |out, i| item(out, i, &self.theme));
        out.push_str(r#"],"points":["#);
        list(&mut out, &self.points, datum);
        out.push_str("]}");
        out
    }
}

fn list<T>(out: &mut String, values: &[T], mut write: impl FnMut(&mut String, &T)) {
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write(out, value);
    }
}

/// `,"key":"text"`.
fn field(out: &mut String, key: &str, text: &str) {
    let _ = write!(out, r#","{key}":"#);
    string(out, text);
}

/// Every paint name and its colour.
fn theme(out: &mut String, theme: &Theme) {
    out.push_str(r#""ink":"#);
    string(out, &theme.ink);
    field(out, "muted", &theme.muted);
    field(out, "grid", &theme.grid);
    field(out, "surface", &theme.surface);
    for (key, colours) in [("series", &theme.series), ("level", &theme.levels)] {
        for (i, colour) in colours.iter().enumerate() {
            field(out, &format!("{key}-{i}"), colour);
        }
    }
}

fn paint(out: &mut String, key: &str, paint: Option<&Paint>, theme: &Theme) {
    let Some(paint) = paint else { return };
    // The colours repeat, and a theme without any draws in ink.
    let nth = |key: &str, i: usize, colours: &[String]| match colours.len() {
        0 => "ink".into(),
        n => format!("{key}-{}", i % n),
    };
    let name = match paint {
        Paint::Ink => "ink".into(),
        Paint::Muted => "muted".into(),
        Paint::Grid => "grid".into(),
        Paint::Surface => "surface".into(),
        Paint::Series(i) => nth("series", *i, &theme.series),
        Paint::Level(i) => nth("level", *i, &theme.levels),
        Paint::Color(colour) => colour.clone(),
    };
    field(out, key, &name);
}

fn item(out: &mut String, item: &Item, theme: &Theme) {
    let kind = match item.shape {
        Shape::Line(_) => "line",
        Shape::Polygon(_) => "polygon",
        Shape::Rect { .. } => "rect",
        Shape::Circle { .. } => "circle",
        Shape::Text { .. } => "text",
    };
    let _ = write!(out, r#"{{"type":"{kind}""#);
    field(out, "class", &item.class);
    paint(out, "fill", item.fill.as_ref(), theme);
    paint(out, "stroke", item.stroke.as_ref(), theme);
    if item.stroke.is_some() {
        let _ = write!(out, r#","strokeWidth":{}"#, item.stroke_width);
    }
    if item.dashed {
        out.push_str(r#","dashed":true"#);
    }
    let [top, bottom] = item.opacity;
    if [top, bottom] != [100, 100] {
        let _ = write!(out, r#","opacity":[{top},{bottom}]"#);
    }
    if item.sideways {
        out.push_str(r#","sideways":true"#);
    }
    match &item.shape {
        Shape::Line(points) | Shape::Polygon(points) => {
            out.push_str(r#","points":["#);
            list(out, points, |out, &[x, y]| {
                let _ = write!(out, "[{x},{y}]");
            });
            out.push(']');
        }
        Shape::Rect { rect: r, radii } => {
            out.push(',');
            rect(out, *r);
            if *radii != [0; 4] {
                out.push_str(r#","radii":["#);
                list(out, radii, |out, radius| {
                    let _ = write!(out, "{radius}");
                });
                out.push(']');
            }
        }
        Shape::Circle { x, y, r } => {
            let _ = write!(out, r#","x":{x},"y":{y},"r":{r}"#);
        }
        Shape::Text {
            x,
            y,
            anchor,
            size,
            bold,
            text,
        } => {
            let anchor = match anchor {
                Anchor::Start => "start",
                Anchor::Middle => "middle",
                Anchor::End => "end",
            };
            let _ = write!(out, r#","x":{x},"y":{y},"anchor":"{anchor}","size":{size}"#);
            if *bold {
                out.push_str(r#","bold":true"#);
            }
            field(out, "text", text);
        }
    }
    out.push('}');
}

fn datum(out: &mut String, d: &Datum) {
    let _ = write!(
        out,
        r#"{{"x":{},"y":{},"series":{},"row":{}"#,
        d.x, d.y, d.series, d.row
    );
    field(out, "xText", &d.x_text);
    field(out, "yText", &d.y_text);
    out.push('}');
}

/// A rectangle's fields, without braces.
fn rect(out: &mut String, r: Rect) {
    let _ = write!(out, r#""x":{},"y":{},"w":{},"h":{}"#, r.x, r.y, r.w, r.h);
}

/// A JSON string that is also safe inside an HTML `<script>` element.
fn string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str(r#"\""#),
            '\\' => out.push_str(r"\\"),
            '\n' => out.push_str(r"\n"),
            '\t' => out.push_str(r"\t"),
            c if c < ' ' || matches!(c, '<' | '>' | '&' | '\u{2028}' | '\u{2029}') => {
                let _ = write!(out, r"\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_strings() {
        let mut out = String::new();
        string(&mut out, "a\"b\\c\nd\te\r\u{1}</script>&\u{2028}é");
        assert_eq!(
            out,
            r#""a\"b\\c\nd\te\u000d\u0001\u003c/script\u003e\u0026\u2028é""#
        );
    }

    #[test]
    fn writes_every_shape_and_paint() {
        let bar = Rect {
            x: 1,
            y: 2,
            w: 3,
            h: 4,
        };
        let bar = Shape::Rect {
            rect: bar,
            radii: [5, 5, 0, 0],
        };
        let text = Shape::Text {
            x: 1,
            y: 2,
            anchor: Anchor::End,
            size: 12,
            bold: true,
            text: "a".into(),
        };
        let items = [
            Item::line("c", vec![[1, 2], [-3, 4]], Paint::Series(9), 2.5).dashed(),
            Item::filled("c", Shape::Polygon(vec![]), Paint::Level(1)).fade([36, 0], true),
            Item::filled("c", bar, Paint::Color("red".into())),
            Item::filled("c", Shape::Circle { x: 1, y: 2, r: 3 }, Paint::Ink)
                .outlined(Paint::Surface, 2.0),
            Item::filled("c", text, Paint::Muted),
        ];
        let written = items.map(|i| {
            let mut out = String::new();
            item(&mut out, &i, &Theme::light());
            out
        });
        assert_eq!(
            written,
            [
                r#"{"type":"line","class":"c","stroke":"series-1","strokeWidth":250,"dashed":true,"points":[[1,2],[-3,4]]}"#,
                r#"{"type":"polygon","class":"c","fill":"level-1","opacity":[36,0],"sideways":true,"points":[]}"#,
                r#"{"type":"rect","class":"c","fill":"red","x":1,"y":2,"w":3,"h":4,"radii":[5,5,0,0]}"#,
                r#"{"type":"circle","class":"c","fill":"ink","stroke":"surface","strokeWidth":200,"x":1,"y":2,"r":3}"#,
                r#"{"type":"text","class":"c","fill":"muted","x":1,"y":2,"anchor":"end","size":12,"bold":true,"text":"a"}"#,
            ]
        );
    }
}
