//! Strict readers for XML and JSON, so a mistake in the output cannot pass as
//! something a lenient parser would mend.

use std::collections::BTreeMap;

/// An XML element, with its attributes in order and its text unescaped.
#[derive(Debug, Default)]
pub struct Element {
    pub tag: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Element>,
    pub text: String,
}

impl Element {
    pub fn get(&self, name: &str) -> Option<&str> {
        let mut found = self.attributes.iter().filter(|(n, _)| n == name);
        found.next().map(|(_, v)| v.as_str())
    }

    /// The element and all under it, in the order of the document.
    pub fn all(&self) -> Vec<&Element> {
        let mut out = vec![self];
        out.extend(self.children.iter().flat_map(Element::all));
        out
    }
}

/// Reads a document of one element, by the rules of XML 1.0 that apply to
/// what Tickline writes. Anything else is an error.
pub fn xml(text: &str) -> Result<Element, String> {
    let legal = |c: char| matches!(c, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..);
    if let Some(c) = text.chars().find(|c| !legal(*c)) {
        return Err(format!("the character {c:?} is not allowed"));
    }
    let mut rest = text;
    let root = element(&mut rest)?;
    if rest.is_empty() {
        Ok(root)
    } else {
        Err(format!("after the end: {rest:.40}"))
    }
}

fn expect(rest: &mut &str, token: &str) -> Result<(), String> {
    match rest.strip_prefix(token) {
        Some(after) => {
            *rest = after;
            Ok(())
        }
        None => Err(format!("expected {token:?} at {rest:.40}")),
    }
}

/// Takes the text up to a character.
fn until<'a>(rest: &mut &'a str, end: &[char]) -> Result<&'a str, String> {
    let at = rest.find(end).ok_or("the document ends early")?;
    let (taken, after) = rest.split_at(at);
    *rest = after;
    Ok(taken)
}

fn name(rest: &mut &str) -> Result<String, String> {
    let name = until(rest, &[' ', '=', '>', '/', '<', '"'])?;
    let letters = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | ':' | '_');
    let good = name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.chars().all(letters);
    (good.then(|| name.to_string())).ok_or(format!("{name:?} is not a name"))
}

fn element(rest: &mut &str) -> Result<Element, String> {
    expect(rest, "<")?;
    let mut out = Element {
        tag: name(rest)?,
        ..Element::default()
    };
    while !rest.starts_with(['>', '/']) {
        expect(rest, " ")?;
        let name = name(rest)?;
        expect(rest, "=\"")?;
        let value = until(rest, &['"'])?;
        if value.contains('<') {
            return Err(format!("a bare < in {name}"));
        }
        expect(rest, "\"")?;
        if out.get(&name).is_some() {
            return Err(format!("{} has {name} twice", out.tag));
        }
        out.attributes.push((name, unescape(value)?));
    }
    if rest.starts_with('/') {
        expect(rest, "/>")?;
        return Ok(out);
    }
    expect(rest, ">")?;
    loop {
        let text = until(rest, &['<'])?;
        if text.contains('>') {
            return Err(format!("a bare > in {}", out.tag));
        }
        out.text += &unescape(text)?;
        if rest.starts_with("</") {
            expect(rest, &format!("</{}>", out.tag))?;
            return Ok(out);
        }
        out.children.push(element(rest)?);
    }
}

fn unescape(text: &str) -> Result<String, String> {
    let mut parts = text.split('&');
    let mut out = parts.next().unwrap_or("").to_string();
    for part in parts {
        let (entity, after) = part.split_once(';').ok_or("a bare &")?;
        out.push(match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            _ => return Err(format!("&{entity}; is not an entity")),
        });
        out += after;
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Bool(bool),
    Int(i64),
    Text(String),
    List(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

impl Json {
    /// A field of an object, which must be there.
    #[track_caller]
    pub fn at(&self, key: &str) -> &Json {
        self.get(key)
            .unwrap_or_else(|| panic!("no {key} in {self:?}"))
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(fields) => fields.get(key),
            other => panic!("{other:?} is not an object"),
        }
    }

    #[track_caller]
    pub fn list(&self) -> &[Json] {
        match self {
            Json::List(values) => values,
            other => panic!("{other:?} is not a list"),
        }
    }

    #[track_caller]
    pub fn text(&self) -> &str {
        match self {
            Json::Text(text) => text,
            other => panic!("{other:?} is not a string"),
        }
    }

    #[track_caller]
    pub fn int(&self) -> i64 {
        match self {
            Json::Int(v) => *v,
            other => panic!("{other:?} is not a number"),
        }
    }
}

/// Reads JSON without spaces, whose numbers are all integers, as Tickline
/// promises. A repeated key is an error.
pub fn json(text: &str) -> Result<Json, String> {
    let mut rest = text;
    let value = value(&mut rest)?;
    if rest.is_empty() {
        Ok(value)
    } else {
        Err(format!("after the end: {rest:.40}"))
    }
}

fn value(rest: &mut &str) -> Result<Json, String> {
    match rest.chars().next() {
        Some('"') => string(rest).map(Json::Text),
        Some('{') => {
            let mut fields = BTreeMap::new();
            items(rest, "{", "}", |rest| {
                let key = string(rest)?;
                expect(rest, ":")?;
                match fields.insert(key.clone(), value(rest)?) {
                    Some(_) => Err(format!("{key} is there twice")),
                    None => Ok(()),
                }
            })?;
            Ok(Json::Object(fields))
        }
        Some('[') => {
            let mut values = Vec::new();
            items(rest, "[", "]", |rest| {
                values.push(value(rest)?);
                Ok(())
            })?;
            Ok(Json::List(values))
        }
        Some('t') => expect(rest, "true").map(|()| Json::Bool(true)),
        Some('f') => expect(rest, "false").map(|()| Json::Bool(false)),
        _ => {
            let digit = |c: char| c.is_ascii_digit() || c == '-';
            let end = rest.find(|c| !digit(c)).unwrap_or(rest.len());
            let (number, after) = rest.split_at(end);
            *rest = after;
            let v: i64 = number.parse().map_err(|_| format!("{number:?} here"))?;
            // No leading zeros, no plus, no minus zero.
            (v.to_string() == number)
                .then_some(Json::Int(v))
                .ok_or(format!("{number:?} is not how JSON writes {v}"))
        }
    }
}

fn items(
    rest: &mut &str,
    open: &str,
    close: &str,
    mut item: impl FnMut(&mut &str) -> Result<(), String>,
) -> Result<(), String> {
    expect(rest, open)?;
    if rest.starts_with(close) {
        return expect(rest, close);
    }
    loop {
        item(rest)?;
        if rest.starts_with(close) {
            return expect(rest, close);
        }
        expect(rest, ",")?;
    }
}

fn string(rest: &mut &str) -> Result<String, String> {
    expect(rest, "\"")?;
    let mut out = String::new();
    let mut chars = rest.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => {
                *rest = &rest[at + 1..];
                return Ok(out);
            }
            '\\' => match chars.next().map(|(_, c)| c) {
                Some(c @ ('"' | '\\' | '/')) => out.push(c),
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).map(|(_, c)| c).collect();
                    let code = u32::from_str_radix(&hex, 16).map_err(|e| e.to_string())?;
                    out.push(char::from_u32(code).ok_or("half a surrogate pair")?);
                }
                other => return Err(format!("the escape {other:?}")),
            },
            c if c < ' ' => return Err(format!("a bare {c:?} in a string")),
            c => out.push(c),
        }
    }
    Err("a string that does not end".into())
}

#[test]
fn the_readers_refuse_what_is_not_well_formed() {
    for good in ["<a/>", "<a b=\"1\">x &amp; y<c/></a>"] {
        assert!(xml(good).is_ok(), "{good}");
    }
    for bad in [
        "",
        "<a>",
        "<a></b>",
        "<a/><b/>",
        "<a b=1/>",
        "<a b=\"1\" b=\"2\"/>",
        "<a b=\"<\"/>",
        "<a>&</a>",
        "<a>&nbsp;</a>",
        "<a>\u{1}</a>",
        "<a>\u{fffe}</a>",
        "<a>1 > 0</a>",
    ] {
        assert!(xml(bad).is_err(), "{bad}");
    }
    for good in ["[]", "{\"a\":[1,-2,true,\"\\u0001\\n\"]}"] {
        assert!(json(good).is_ok(), "{good}");
    }
    for bad in [
        "",
        "[1,]",
        "[1 ,2]",
        "{\"a\":1,\"a\":2}",
        "[01]",
        "[-0]",
        "[1.5]",
        "[NaN]",
        "[null]",
        "\"\n\"",
        "\"\\x\"",
        "\"a",
        "[] []",
    ] {
        assert!(json(bad).is_err(), "{bad}");
    }
}
