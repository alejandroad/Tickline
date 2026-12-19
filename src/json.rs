//! Writes a scene as JSON.

use std::fmt::Write;

use crate::scene::{Anchor, Datum, Item, Rect, Scene, Shape};

impl Scene {
    /// Writes the scene as JSON, for a renderer in another process or
    /// language, such as `@tickline/dom`. Needs the `json` feature, which is
    /// on by default.
    ///
    /// The JSON has the scene's fields, with camelCase keys (`fontSize`,
    /// `xLabel`, `xText`). Each item is one object: its `type` (`line`,
    /// `polygon`, `rect`, `circle` or `text`), its `class`, and its shape's
    /// fields. Every number is an integer, as in the scene. `<`, `>` and `&`
    /// are escaped, so the JSON is safe inside an HTML `<script>` element.
    ///
    /// ```
    /// use tickline::{Chart, Line};
    ///
    /// let json = Chart::new().size(200, 100).mark(Line::new([(0, 1.0), (1, 2.0)])).to_json();
    /// assert!(json.starts_with(r#"{"width":200,"height":100,"fontSize":12,"plot":{"#));
    /// assert!(json.contains(r#"{"type":"line","class":"tl-line tl-series-0","points":[["#));
    /// assert!(json.contains(r#""xText":"0","yText":"1"}"#));
    /// ```
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(300 + 60 * (self.items.len() + self.points.len()));
        let _ = write!(
            out,
            r#"{{"width":{},"height":{},"fontSize":{},"plot":"#,
            self.width, self.height, self.font_size
        );
        rect(&mut out, self.plot);
        for (key, text) in [
            ("title", &self.title),
            ("summary", &self.summary),
            ("xLabel", &self.x_label),
            ("yLabel", &self.y_label),
        ] {
            let _ = write!(out, r#","{key}":"#);
            string(&mut out, text);
        }
        let _ = write!(out, r#","skipped":{},"series":["#, self.skipped);
        list(&mut out, &self.series, |out, name| string(out, name));
        out.push_str(r#"],"items":["#);
        list(&mut out, &self.items, item);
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

fn item(out: &mut String, item: &Item) {
    let kind = match item.shape {
        Shape::Line(_) => "line",
        Shape::Polygon(_) => "polygon",
        Shape::Rect(_) => "rect",
        Shape::Circle { .. } => "circle",
        Shape::Text { .. } => "text",
    };
    let _ = write!(out, r#"{{"type":"{kind}","class":"#);
    string(out, &item.class);
    match &item.shape {
        Shape::Line(points) | Shape::Polygon(points) => {
            out.push_str(r#","points":["#);
            list(out, points, |out, &[x, y]| {
                let _ = write!(out, "[{x},{y}]");
            });
            out.push(']');
        }
        Shape::Rect(r) => {
            let _ = write!(out, r#","x":{},"y":{},"w":{},"h":{}"#, r.x, r.y, r.w, r.h);
        }
        Shape::Circle { x, y, r } => {
            let _ = write!(out, r#","x":{x},"y":{y},"r":{r}"#);
        }
        Shape::Text { x, y, anchor, text } => {
            let anchor = match anchor {
                Anchor::Start => "start",
                Anchor::Middle => "middle",
                Anchor::End => "end",
            };
            let _ = write!(out, r#","x":{x},"y":{y},"anchor":"{anchor}","text":"#);
            string(out, text);
        }
    }
    out.push('}');
}

fn datum(out: &mut String, d: &Datum) {
    let _ = write!(
        out,
        r#"{{"x":{},"y":{},"series":{},"xText":"#,
        d.x, d.y, d.series
    );
    string(out, &d.x_text);
    out.push_str(r#","yText":"#);
    string(out, &d.y_text);
    out.push('}');
}

fn rect(out: &mut String, r: Rect) {
    let _ = write!(
        out,
        r#"{{"x":{},"y":{},"w":{},"h":{}}}"#,
        r.x, r.y, r.w, r.h
    );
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
    fn writes_every_shape() {
        let shapes = [
            Shape::Line(vec![[1, 2], [-3, 4]]),
            Shape::Polygon(vec![]),
            Shape::Rect(Rect {
                x: 1,
                y: 2,
                w: 3,
                h: 4,
            }),
            Shape::Circle { x: 1, y: 2, r: 3 },
            Shape::Text {
                x: 1,
                y: 2,
                anchor: Anchor::End,
                text: "a".into(),
            },
        ];
        let written: Vec<String> = shapes
            .into_iter()
            .map(|shape| {
                let mut out = String::new();
                item(&mut out, &Item::new("c", shape));
                out
            })
            .collect();
        assert_eq!(
            written,
            [
                r#"{"type":"line","class":"c","points":[[1,2],[-3,4]]}"#,
                r#"{"type":"polygon","class":"c","points":[]}"#,
                r#"{"type":"rect","class":"c","x":1,"y":2,"w":3,"h":4}"#,
                r#"{"type":"circle","class":"c","x":1,"y":2,"r":3}"#,
                r#"{"type":"text","class":"c","x":1,"y":2,"anchor":"end","text":"a"}"#,
            ]
        );
    }
}
