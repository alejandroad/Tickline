//! Lays out a chart on an x and a y scale.

use crate::axis::{Axis, thin};
use crate::chart::Chart;
use crate::describe::{self, Facts};
use crate::mark::{Geom, Mark};
use crate::scale::{Check, Scale};
use crate::scene::{Anchor, Datum, Item, Scene, Shape, class, pt, rect, units};
use crate::text::TextMetrics;

/// A mark's data, less what cannot be drawn, sorted by x.
struct Layer<'a> {
    mark: &'a Mark,
    points: Vec<[f64; 2]>,
    /// A rule's position, if it can be drawn.
    rule: Option<f64>,
}

/// Counts of points left out, by reason.
#[derive(Default)]
struct LeftOut {
    bad: usize,
    nonpositive: usize,
}

impl LeftOut {
    /// Whether to keep a value, counting it if it is left out for a reason
    /// the reader should hear about.
    fn keep(&mut self, check: Check) -> bool {
        match check {
            Check::Keep => return true,
            Check::Outside => {}
            Check::Bad => self.bad += 1,
            Check::NonPositive => self.nonpositive += 1,
        }
        false
    }
}

impl<'a> Layer<'a> {
    fn new(mark: &'a Mark, xs: &Scale, ys: &Scale, left_out: &mut LeftOut) -> Self {
        let mut points: Vec<[f64; 2]> = (mark.points.iter().copied())
            .filter(|p| left_out.keep(xs.check(p[0])) && left_out.keep(ys.check(p[1])))
            .collect();
        if !points.is_sorted_by(|a, b| a[0] <= b[0]) {
            points.sort_by(|a, b| a[0].total_cmp(&b[0]));
        }
        let rule = match mark.geom {
            Geom::Rule { vertical, at } => {
                Some(at).filter(|v| left_out.keep(if vertical { xs } else { ys }.check(*v)))
            }
            _ => None,
        };
        Self { mark, points, rule }
    }
}

/// The plot area, in pixels.
#[derive(Clone, Copy)]
struct Area {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

pub(crate) fn build(chart: &Chart, metrics: &dyn TextMetrics) -> Scene {
    let font = f64::from(metrics.size().max(1));
    let (width, height) = (
        f64::from(chart.width.max(1)),
        f64::from(chart.height.max(1)),
    );
    let time = chart.marks.iter().any(|m| m.time);
    let xs = chart
        .x
        .clone()
        .unwrap_or_else(|| if time { Scale::time() } else { Scale::linear() });
    let ys = chart.y.clone().unwrap_or_else(Scale::linear);

    let mut left_out = LeftOut::default();
    let layers: Vec<Layer> = chart
        .marks
        .iter()
        .map(|m| Layer::new(m, &xs, &ys, &mut left_out))
        .collect();
    let (x_extent, y_extent) = extents(&layers, &xs, &ys);

    // The y axis comes first: its labels set the left margin, and so the x axis's length.
    let edge = if chart.axes { 0.0 } else { edge(&chart.marks) };
    let top = if chart.axes {
        (font / 2.0).ceil() + 2.0
    } else {
        edge
    };
    let bottom = (height - if chart.axes { font + 10.0 } else { edge }).max(top + 1.0);
    let y_range = if ys.is_band() {
        [top, bottom]
    } else {
        [bottom, top]
    };
    let ya = Axis::new(&ys, y_extent, y_range, tick_count(bottom - top, 3.5 * font));
    let widest = ya
        .ticks
        .iter()
        .map(|(_, label)| metrics.width(label))
        .fold(0.0, f64::max);
    let left = if chart.axes {
        (widest + 8.0).ceil()
    } else {
        edge
    };
    let right = (width - if chart.axes { 12.0 } else { edge }).max(left + 1.0);
    let xa = Axis::new(
        &xs,
        x_extent,
        [left, right],
        tick_count(right - left, 7.0 * font),
    );
    let area = Area {
        left,
        top,
        right,
        bottom,
    };

    let mut items = Vec::new();
    if chart.axes {
        axes(&mut items, &xa, &ya, area, width, font, metrics);
    }
    let mut points = Vec::new();
    for (series, layer) in layers.iter().enumerate() {
        draw(layer, series, &xa, &ya, area, &mut items, &mut points);
    }
    if layers.iter().all(|l| l.points.is_empty()) {
        let (x, y) = (left.midpoint(right), top.midpoint(bottom) + font * 0.35);
        items.push(Item::text("tl-empty", x, y, Anchor::Middle, "No data"));
    }
    points.sort_by_key(|d| (d.x, d.y));

    let series = describe::names(&chart.marks);
    let summary = summary(&layers, &series, &xa, &ya, &left_out);
    Scene {
        width: chart.width.max(1),
        height: chart.height.max(1),
        font_size: metrics.size().max(1),
        plot: rect(left, top, right, bottom),
        items,
        points,
        series,
        title: chart.title.clone(),
        summary,
        x_label: xs
            .label
            .clone()
            .unwrap_or_else(|| if time { "Date" } else { "x" }.into()),
        y_label: ys.label.clone().unwrap_or_else(|| "y".into()),
        skipped: left_out.bad + left_out.nonpositive,
    }
}

/// About one tick per `spacing` pixels, between 2 and 10.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn tick_count(length: f64, spacing: f64) -> usize {
    ((length / spacing) as usize).clamp(2, 10)
}

/// Room at the edges of a chart without axes, so lines and markers are not cut.
fn edge(marks: &[Mark]) -> f64 {
    let marker = marks.iter().map(|m| {
        if let Geom::Dot { radius, .. } = m.geom {
            radius * 1.35
        } else {
            0.0
        }
    });
    2.0 + marker.fold(0.0, f64::max)
}

#[derive(Default)]
struct Extent(Option<[f64; 2]>);

impl Extent {
    fn add(&mut self, v: f64) {
        self.0 = Some(self.0.map_or([v, v], |[lo, hi]| [lo.min(v), hi.max(v)]));
    }
}

/// The x and y extents of everything drawn.
fn extents(layers: &[Layer], xs: &Scale, ys: &Scale) -> (Option<[f64; 2]>, Option<[f64; 2]>) {
    let (mut x, mut y) = (Extent::default(), Extent::default());
    for layer in layers {
        for p in &layer.points {
            x.add(p[0]);
            y.add(p[1]);
        }
        if let (Geom::Rule { vertical, .. }, Some(at)) = (layer.mark.geom, layer.rule) {
            if vertical { x.add(at) } else { y.add(at) }
        }
    }
    let bars: Vec<f64> = layers
        .iter()
        .filter(|l| l.mark.geom == Geom::Bar)
        .flat_map(|l| l.points.iter().map(|p| p[0]))
        .collect();
    if !bars.is_empty() {
        if !ys.is_log() {
            y.add(0.0);
        }
        // Half a gap at each end, so the outer bars stay inside the plot.
        if let (false, false, Some([lo, hi]), Some(gap)) =
            (xs.is_band(), xs.is_log(), x.0, min_gap(bars))
        {
            x.0 = Some([lo - gap / 2.0, hi + gap / 2.0]);
        }
    }
    (x.0, y.0)
}

/// The smallest distance between two different values.
fn min_gap(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    values.dedup();
    values.windows(2).map(|w| w[1] - w[0]).reduce(f64::min)
}

/// Grid lines, the x axis's baseline, and tick labels.
fn axes(
    items: &mut Vec<Item>,
    xa: &Axis,
    ya: &Axis,
    area: Area,
    width: f64,
    font: f64,
    metrics: &dyn TextMetrics,
) {
    let Area {
        left,
        top: _,
        right,
        bottom,
    } = area;
    let ys: Vec<f64> = ya.ticks.iter().map(|(v, _)| ya.pos(*v)).collect();
    if ya.band().is_none() {
        for &y in ys.iter().filter(|y| (*y - bottom).abs() > 0.5) {
            items.push(Item::line("tl-grid", &[[left, y], [right, y]]));
        }
        items.push(Item::line("tl-axis", &[[left, bottom], [right, bottom]]));
    }
    let extents: Vec<[f64; 2]> = ys
        .iter()
        .map(|y| [y - font / 2.0, y + font / 2.0])
        .collect();
    for (y, (_, label)) in ys.iter().zip(&ya.ticks).step_by(thin(&extents, 2.0)) {
        items.push(Item::text(
            "tl-tick",
            left - 6.0,
            y + font * 0.35,
            Anchor::End,
            label,
        ));
    }

    // Labels keep inside the chart: the last one moves left rather than be cut.
    let placed: Vec<[f64; 2]> = (xa.ticks.iter())
        .map(|(v, label)| {
            let half = metrics.width(label) / 2.0;
            [xa.pos(*v).min(width - half).max(half), half]
        })
        .collect();
    let extents: Vec<[f64; 2]> = placed
        .iter()
        .map(|[x, half]| [x - half, x + half])
        .collect();
    let baseline = bottom + 4.0 + font * 0.8;
    for ([x, _], (_, label)) in placed.iter().zip(&xa.ticks).step_by(thin(&extents, 6.0)) {
        items.push(Item::text("tl-tick", *x, baseline, Anchor::Middle, label));
    }
}

/// Draws one mark, and adds its points to the hit index.
fn draw(
    layer: &Layer,
    series: usize,
    xa: &Axis,
    ya: &Axis,
    area: Area,
    items: &mut Vec<Item>,
    points: &mut Vec<Datum>,
) {
    let role = layer.mark.role.as_deref();
    let px: Vec<[f64; 2]> = layer
        .points
        .iter()
        .map(|p| [xa.pos(p[0]), ya.pos(p[1])])
        .collect();
    let datum = |k: usize| Datum {
        x: units(px[k][0]),
        y: units(px[k][1]),
        series,
        x_text: xa.text(layer.points[k][0]),
        y_text: ya.text(layer.points[k][1]),
    };
    let plot_width = area.right - area.left;
    match layer.mark.geom {
        Geom::Line { step } => {
            let keep = reduce(&px, plot_width);
            let mut path = Vec::with_capacity(keep.len() * 2);
            for (n, &k) in keep.iter().enumerate() {
                if let (true, Some(&before)) = (step, n.checked_sub(1).and_then(|n| keep.get(n))) {
                    extend(&mut path, pt(px[k][0], px[before][1]));
                }
                extend(&mut path, pt(px[k][0], px[k][1]));
                points.push(datum(k));
            }
            let class = class("line", Some(series), role);
            match path.as_slice() {
                [] => {}
                // One point makes no line: show it as a small dot.
                &[[x, y]] => items.push(Item::new(class, Shape::Circle { x, y, r: 200 })),
                _ => items.push(Item::new(class, Shape::Line(path))),
            }
        }
        Geom::Dot { symbol, radius } => {
            let mut order: Vec<usize> = (0..px.len()).collect();
            if dense(px.len(), plot_width) {
                // Far more markers than pixels: one per pixel looks the same.
                order.sort_by_key(|&k| pixel(px[k]));
                order.dedup_by_key(|k| pixel(px[*k]));
            }
            let class = class("dot", Some(series), role);
            for k in order {
                items.push(Item::new(class.clone(), symbol.shape(px[k], radius)));
                points.push(datum(k));
            }
        }
        Geom::Bar => {
            let half = bar_width(xa, &px, plot_width) / 2.0;
            let [low, high] = ya.span();
            let base = if ya.is_log() { ya.r0 } else { ya.pos(0.0) }.clamp(low, high);
            let class = class("bar", Some(series), role);
            for (k, &[x, y]) in px.iter().enumerate() {
                items.push(Item::new(
                    class.clone(),
                    Shape::Rect(rect(x - half, base, x + half, y)),
                ));
                points.push(datum(k));
            }
        }
        Geom::Rule { vertical, .. } => {
            let Some(at) = layer.rule else { return };
            let line = if vertical {
                let x = xa.pos(at);
                [[x, area.top], [x, area.bottom]]
            } else {
                let y = ya.pos(at);
                [[area.left, y], [area.right, y]]
            };
            items.push(Item::line(&class("rule", None, role), &line));
        }
        Geom::Cell => {}
    }
}

/// Adds a point to a path, dropping repeats, and the middle of three points
/// that run straight across or straight up or down.
fn extend(path: &mut Vec<[i32; 2]>, p: [i32; 2]) {
    let between = |a: i32, b: i32, c: i32| a.min(c) <= b && b <= a.max(c);
    match path.as_slice() {
        [.., last] if *last == p => {}
        [.., a, b]
            if (a[0] == b[0] && b[0] == p[0] && between(a[1], b[1], p[1]))
                || (a[1] == b[1] && b[1] == p[1] && between(a[0], b[0], p[0])) =>
        {
            let n = path.len();
            path[n - 1] = p;
        }
        _ => path.push(p),
    }
}

/// Whether there are more than four points per pixel of width.
#[allow(clippy::cast_precision_loss)]
fn dense(points: usize, width: f64) -> bool {
    points as f64 > 4.0 * width
}

#[allow(clippy::cast_possible_truncation)]
fn pixel(p: [f64; 2]) -> (i64, i64) {
    (p[0].round() as i64, p[1].round() as i64)
}

/// A bar's width: most of its band, or of the gap to its nearest neighbour.
fn bar_width(xa: &Axis, px: &[[f64; 2]], plot_width: f64) -> f64 {
    let width = match xa.band() {
        Some(band) => band * 0.8,
        None => min_gap(px.iter().map(|p| p[0]).collect())
            .map_or((plot_width * 0.8).min(40.0), |gap| gap * 0.8),
    };
    width.max(1.0)
}

/// The points of a line worth drawing: all of them, unless there are more
/// than four per pixel column. Then each column keeps its first, lowest,
/// highest and last point, which draws the same line.
#[allow(clippy::cast_possible_truncation)]
fn reduce(px: &[[f64; 2]], width: f64) -> Vec<usize> {
    if !dense(px.len(), width) {
        return (0..px.len()).collect();
    }
    let column = |k: usize| px[k][0].floor() as i64;
    let mut keep = Vec::new();
    let mut start = 0;
    while start < px.len() {
        let (mut end, mut low, mut high) = (start, start, start);
        while end < px.len() && column(end) == column(start) {
            if px[end][1] < px[low][1] {
                low = end;
            }
            if px[end][1] > px[high][1] {
                high = end;
            }
            end += 1;
        }
        let mut four = [start, low, high, end - 1];
        four.sort_unstable();
        for k in four {
            if keep.last() != Some(&k) {
                keep.push(k);
            }
        }
        start = end;
    }
    keep
}

fn summary(layers: &[Layer], names: &[String], xa: &Axis, ya: &Axis, left_out: &LeftOut) -> String {
    let mut sentences = Vec::new();
    for (layer, name) in layers.iter().zip(names) {
        let p = &layer.points;
        match layer.mark.geom {
            Geom::Rule { vertical, .. } => {
                if let (Some(at), false) = (layer.rule, name.is_empty()) {
                    sentences.push(format!(
                        "{name}: {}.",
                        if vertical { xa } else { ya }.text(at)
                    ));
                }
            }
            _ if p.is_empty() => {}
            geom => {
                let y =
                    |pick: fn(f64, f64) -> f64| p.iter().map(|q| q[1]).reduce(pick).unwrap_or(0.0);
                sentences.push(describe::series(&Facts {
                    name,
                    noun: if geom == Geom::Bar { "bar" } else { "point" },
                    count: p.len(),
                    from: xa.text(p[0][0]),
                    to: xa.text(p[p.len() - 1][0]),
                    low: ya.text(y(f64::min)),
                    high: ya.text(y(f64::max)),
                }));
            }
        }
    }
    if layers.iter().all(|l| l.points.is_empty()) {
        sentences.insert(0, "No data.".into());
    }
    sentences.extend(describe::left_out(left_out.bad, left_out.nonpositive));
    sentences.join(" ")
}
