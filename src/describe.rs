//! The words: series names and the summary.

use crate::mark::Mark;

/// Each mark's series name. Unnamed series are numbered when there are
/// several, and left blank when there is one.
pub(crate) fn names(marks: &[Mark]) -> Vec<String> {
    let several = marks.iter().filter(|m| m.is_data()).count() > 1;
    marks
        .iter()
        .enumerate()
        .map(|(i, m)| match &m.name {
            Some(name) => name.clone(),
            None if several && m.is_data() => format!("Series {}", i + 1),
            None => String::new(),
        })
        .collect()
}

/// What the summary says about one series.
pub(crate) struct Facts<'a> {
    pub(crate) name: &'a str,
    pub(crate) noun: &'static str,
    pub(crate) count: usize,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) low: String,
    pub(crate) high: String,
}

/// "Squat: 12 points from 5 Jan 2026 to 1 Dec 2026; lowest 100, highest 140."
pub(crate) fn series(f: &Facts) -> String {
    let lead = if f.name.is_empty() {
        String::new()
    } else {
        format!("{}: ", f.name)
    };
    if f.count == 1 {
        return format!("{lead}1 {}, {}: {}.", f.noun, f.from, f.low);
    }
    let span = if f.from == f.to {
        format!("at {}", f.from)
    } else {
        format!("from {} to {}", f.from, f.to)
    };
    let values = if f.low == f.high {
        format!("all {}", f.low)
    } else {
        format!("lowest {}, highest {}", f.low, f.high)
    };
    format!("{lead}{} {span}; {values}.", count(f.count, f.noun))
}

/// The sentences about points left out, if any were.
pub(crate) fn left_out(bad: usize, nonpositive: usize) -> Vec<String> {
    let mut out = Vec::new();
    if bad > 0 {
        out.push(format!("{} could not be drawn.", count(bad, "point")));
    }
    if nonpositive > 0 {
        let verb = if nonpositive == 1 { "was" } else { "were" };
        out.push(format!(
            "{} at or below zero {verb} left out of the log scale.",
            count(nonpositive, "point")
        ));
    }
    out
}

/// "1 point", "2 points".
pub(crate) fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}
