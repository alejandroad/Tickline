//! What sits above the plot: the title, the y axis's name and the legend.

use crate::chart::Chart;
use crate::mark::{Geom, Mark};
use crate::scene::{Anchor, Item, Paint, Shape, Type, pt, rect};
use crate::text::{TextMetrics, fit};

/// A chart's series, and which one each mark belongs to.
pub(crate) struct Series<'a> {
    /// A name for each, or blank for a lone one without a name.
    pub(crate) names: Vec<String>,
    /// The series of each mark, by the mark's place. A rule has none.
    pub(crate) of: Vec<Option<usize>>,
    /// The first mark of each series, which draws its place in the legend.
    first: Vec<&'a Mark>,
}

impl<'a> Series<'a> {
    pub(crate) fn new(marks: &'a [Mark]) -> Self {
        let mut first: Vec<&Mark> = Vec::new();
        let mut of = Vec::with_capacity(marks.len());
        for mark in marks {
            of.push(mark.is_data().then(|| {
                let same = |m: &&Mark| !mark.name.is_empty() && m.name == mark.name;
                first.iter().position(same).unwrap_or_else(|| {
                    first.push(mark);
                    first.len() - 1
                })
            }));
        }
        let names = (first.iter().enumerate())
            .map(|(i, m)| match m.name.as_str() {
                "" if first.len() > 1 && m.geom != Geom::Cell => format!("Series {}", i + 1),
                name => name.to_string(),
            })
            .collect();
        Self { names, of, first }
    }
}

/// What a mark is painted with: its own colour, or its series'.
pub(crate) fn paint(mark: &Mark, series: usize) -> Paint {
    match &mark.color {
        Some(colour) => Paint::Color(colour.clone()),
        None => Paint::Series(series),
    }
}

/// Draws the header and returns its height in pixels. It takes at most two
/// fifths of the chart: what does not fit is left out.
pub(crate) fn draw(
    chart: &Chart,
    series: &Series,
    metrics: &dyn TextMetrics,
    items: &mut Vec<Item>,
) -> f64 {
    let size = metrics.size().max(1);
    let font = f64::from(size);
    let width = f64::from(chart.width);
    let most = f64::from(chart.height) * 0.4;
    let mut y = 0.0;
    let size_of_title = size.saturating_add(size.div_ceil(4));
    if !chart.title.is_empty() && f64::from(size_of_title) + font * 0.75 <= most {
        let size = size_of_title;
        let scale = f64::from(size) / font * 1.08; // semibold runs wider
        let title = fit(&chart.title, width / scale, metrics);
        let style = Type {
            class: "tl-title",
            size,
            bold: true,
        };
        y += f64::from(size);
        items.push(style.at(0.0, y, Anchor::Start, title, Paint::Ink));
        y += font * 0.75;
    }

    // The axis's name on the left and the legend on the right, or on a row of
    // its own when they do not fit side by side.
    let named = chart.axes && !chart.calendar;
    let name = if named { chart.y.label.as_str() } else { "" };
    let style = Type::plain("tl-label", size);
    let shown: Vec<usize> = (0..series.first.len())
        .filter(|&i| !series.first[i].name.is_empty())
        .collect();
    let several = chart.legend && shown.len() > usize::from(!chart.calendar);
    let shown = if several { shown } else { Vec::new() };
    let row = font * 1.5;
    if (name.is_empty() && shown.is_empty()) || y + row > most {
        return y;
    }
    let entry = |i: usize| SWATCH + font * 0.5 + metrics.width(&series.names[i]);
    let gap = font * 1.25;
    #[allow(clippy::cast_precision_loss)]
    let total =
        shown.iter().map(|i| entry(*i)).sum::<f64>() + gap * shown.len().saturating_sub(1) as f64;
    let wide = metrics.width(name);
    if !name.is_empty() {
        let text = fit(name, width, metrics);
        items.push(style.at(0.0, y + font, Anchor::Start, text, Paint::Muted));
    }
    let mut x = 0.0;
    let beside = name.is_empty() || wide + 2.0 * gap + total <= width;
    if beside && !name.is_empty() {
        x = width - total;
    } else if !beside && !shown.is_empty() {
        if y + 2.0 * row > most {
            return y + row + 2.0;
        }
        y += row;
    }
    let left = x;
    let style = Type::plain("tl-legend", size);
    let mut rest = total;
    for (n, &i) in shown.iter().enumerate() {
        let wide = entry(i).min(width);
        let more = format!("+{} more", shown.len() - n);
        // On the last row there is, keep room to say how many are left out.
        let last = y + 2.0 * row > most;
        let cut = last && x + rest > width + 0.01;
        let room = if cut { gap + metrics.width(&more) } else { 0.0 };
        if x > left && x + wide + room > width + 0.01 {
            if last {
                items.push(style.at(x, y + font, Anchor::Start, more, Paint::Muted));
                break;
            }
            (x, y) = (0.0, y + row);
        }
        rest -= wide + gap;
        swatch(series.first[i], i, x, y + font * 0.64, items);
        let at = x + SWATCH + font * 0.5;
        let text = fit(&series.names[i], width - at + 0.5, metrics);
        items.push(style.at(at, y + font, Anchor::Start, text, Paint::Muted));
        x += wide + gap;
    }
    y + row + 2.0
}

/// Says that a chart is empty, around a point.
pub(crate) fn no_data(items: &mut Vec<Item>, [x, y]: [f64; 2], size: u32) {
    let style = Type::plain("tl-empty", size);
    items.push(style.at(x, y, Anchor::Middle, "No data", Paint::Muted));
}

/// Leaves out the labels that would be cut off at the chart's edges, as on a
/// chart too small for them.
pub(crate) fn whole_labels(items: &mut Vec<Item>, chart: &Chart, metrics: &dyn TextMetrics) {
    let (width, height) = (f64::from(chart.width), f64::from(chart.height));
    items.retain(|item| {
        let Shape::Text {
            x,
            y,
            anchor,
            size,
            ref text,
            ..
        } = item.shape
        else {
            return true;
        };
        let size = f64::from(size);
        let wide = metrics.width(text) * size / f64::from(metrics.size().max(1));
        let (x, y) = (f64::from(x) / 100.0, f64::from(y) / 100.0);
        let start = match anchor {
            Anchor::Start => x,
            Anchor::Middle => x - wide / 2.0,
            Anchor::End => x - wide,
        };
        let across = start >= -1.0 && start + wide <= width + 1.0;
        across && y - size * 0.8 >= -1.0 && y + size * 0.2 <= height + 1.0
    });
}

/// The width of a legend's swatch.
const SWATCH: f64 = 12.0;

/// A small picture of a series: a line, a marker, or a block.
fn swatch(mark: &Mark, series: usize, x: f64, middle: f64, items: &mut Vec<Item>) {
    let class = crate::scene::class("swatch", Some(series), &mark.class);
    let paint = paint(mark, series);
    let centre = [x + SWATCH / 2.0, middle];
    items.push(match mark.geom {
        Geom::Line { .. } => {
            let ends = vec![pt(x + 1.5, middle), pt(x + SWATCH - 1.5, middle)];
            Item::line(class, ends, paint, 3.0)
        }
        Geom::Dot { symbol, .. } => Item::filled(class, symbol.shape(centre, 4.5), paint),
        _ => {
            let rect = rect(x + 1.0, middle - 5.0, x + 11.0, middle + 5.0);
            let radii = [300; 4];
            Item::filled(class, Shape::Rect { rect, radii }, paint)
        }
    });
}
