//! Lays out a chart on an x and a y axis.

use std::collections::{BTreeMap, BTreeSet};

use crate::Axis;
use crate::chart::Chart;
use crate::describe::{self, Facts};
use crate::draw::{self, Bars, Canvas};
use crate::header::{self, Series};
use crate::mark::{Geom, Mark};
use crate::scale::{Check, Fit, Kind, Plan, Scale, thin};
use crate::scene::{Anchor, Item, Paint, Scene, Type, pt, rect};
use crate::text::{TextMetrics, fit};
use crate::time::DAY;

/// A data point, and its place in the data its mark was given. A NaN `y` is a
/// gap in a line.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Point {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) row: usize,
}

/// A mark's data, less what cannot be drawn, sorted by x.
pub(crate) struct Layer<'a> {
    pub(crate) mark: &'a Mark,
    /// Its series. A rule has none, and says 0.
    pub(crate) series: usize,
    pub(crate) points: Vec<Point>,
    /// A rule's position, if it can be drawn.
    pub(crate) rule: Option<f64>,
}

/// Counts of points left out, by reason.
#[derive(Default)]
struct LeftOut {
    bad: usize,
    nonpositive: usize,
}

impl LeftOut {
    /// Whether to keep a point, counting it if it is left out.
    fn keep(&mut self, checks: [Check; 2]) -> bool {
        if checks.contains(&Check::Bad) {
            self.bad += 1;
        } else if checks.contains(&Check::NonPositive) {
            self.nonpositive += 1;
        }
        checks == [Check::Keep; 2]
    }
}

/// The plot area, in pixels.
#[derive(Clone, Copy)]
pub(crate) struct Area {
    pub(crate) left: f64,
    pub(crate) top: f64,
    pub(crate) right: f64,
    pub(crate) bottom: f64,
}

pub(crate) fn build(chart: &Chart, metrics: &dyn TextMetrics) -> Scene {
    let size = metrics.size().max(1);
    let font = f64::from(size);
    let width = f64::from(chart.width.max(1));
    let (xp, yp) = (plan(chart, 0), plan(chart, 1));
    let series = Series::new(&chart.marks);
    let mut left_out = LeftOut::default();
    let layers: Vec<Layer> = (chart.marks.iter().zip(&series.of))
        .map(|(mark, series)| layer(mark, series.unwrap_or(0), &xp, &yp, &mut left_out))
        .collect();

    // Bars lie down when their categories are on y.
    let horizontal = yp.is_band() && !xp.is_band();
    let mut bars = Bars::new(&layers, horizontal, chart.stacked);
    let [x_fit, y_fit] = fits(&layers, &bars, &xp, &yp, chart.axes);

    let mut items = Vec::new();
    let mut area = frame(chart, &series, &layers, &bars, metrics, &mut items);

    // On a chart this low, values would lie on the bars or on the names.
    bars.values &= horizontal || area.bottom - area.top >= 4.0 * font;

    // The y axis comes first: its labels set the left margin, and so the x axis's length.
    let y_fit = Fit {
        most: y_intervals(area.bottom - area.top, font),
        ..y_fit
    };
    let mut ys = Scale::new(yp, &y_fit, &[]);
    if chart.axes {
        area.left = gutter(&chart.y, &mut ys, width, metrics);
    }
    area.right = area.right.max(area.left + 1.0);
    let ys = if ys.kind == Kind::Band {
        ys.onto(area.top, area.bottom)
    } else {
        ys.onto(area.bottom - bars.footroom(chart.y.reverse, font), area.top)
    };

    let x_fit = Fit {
        most: x_intervals(area, &bars, font),
        ..x_fit
    };
    let xs = Scale::new(xp, &x_fit, if horizontal { &[] } else { &bars.stops });
    if horizontal && bars.values {
        bars.fit_values(&xs, chart.x.reverse, area.right - area.left, metrics);
    }
    if !horizontal && xs.kind != Kind::Band {
        bars.measure(&xs);
    }
    let [before, after] = insets(chart, &xs, &bars, area, metrics);
    let xs = xs.onto(area.left + before, area.right - after);

    if chart.axes {
        axes(&mut items, chart, &xs, &ys, &bars, area, metrics);
    }
    let mut canvas = Canvas::new(&xs, &ys, area, metrics, items);
    let mut empty = true;
    for (i, layer) in layers.iter().enumerate() {
        let before = (canvas.items.len(), canvas.points.len());
        canvas.draw(layer, i, &bars);
        let nothing = before == (canvas.items.len(), canvas.points.len());
        empty &= nothing || layer.mark.is_rule();
    }
    let Canvas {
        mut items,
        values,
        mut points,
        ..
    } = canvas;
    items.extend(values);
    if chart.axes {
        items.extend(draw::rule_names(
            &layers, &xs, &ys, &bars, area, width, metrics,
        ));
    }
    if empty {
        let middle = area.top.midpoint(area.bottom) + font * 0.35;
        header::no_data(&mut items, [area.left.midpoint(area.right), middle], size);
    }
    header::whole_labels(&mut items, chart, metrics);
    if horizontal {
        points.sort_by_key(|d| (d.y, d.x, d.series, d.row));
    } else {
        points.sort_by_key(|d| (d.x, d.y, d.series, d.row));
    }
    // A line and its markers land on the same points: each is one stop.
    points.dedup_by(|b, a| {
        (a.x, a.y, a.series) == (b.x, b.y, b.series) && a.x_text == b.x_text && a.y_text == b.y_text
    });

    let summary = summary(&layers, &series.names, &xs, &ys, horizontal, &left_out);
    Scene {
        width: chart.width.max(1),
        height: chart.height.max(1),
        font_size: size,
        font_family: metrics.family().to_string(),
        theme: chart.theme.clone(),
        plot: rect(area.left, area.top, area.right, area.bottom),
        items,
        points,
        horizontal,
        series: series.names,
        title: chart.heading(),
        summary,
        x_label: column(&chart.x, &xs, horizontal),
        y_label: column(&chart.y, &ys, !horizontal),
        skipped: left_out.bad + left_out.nonpositive,
    }
}

/// The heading of an axis's column in the table: its label, or what it holds.
fn column(axis: &Axis, scale: &Scale, value: bool) -> String {
    let kind = match scale.kind {
        _ if !axis.label.is_empty() => &axis.label,
        Kind::Time => "Date",
        Kind::Band => "Name",
        _ if value => "Value",
        _ => "x",
    };
    kind.to_string()
}

/// The plot area inside the header, the x axis and the names of rules. The y
/// axis's labels take their room later. Draws the header.
fn frame(
    chart: &Chart,
    series: &Series,
    layers: &[Layer],
    bars: &Bars,
    metrics: &dyn TextMetrics,
    items: &mut Vec<Item>,
) -> Area {
    let width = f64::from(chart.width.max(1));
    let height = f64::from(chart.height.max(1));
    let font = f64::from(metrics.size().max(1));
    let header = header::draw(chart, series, metrics, items);
    if !chart.axes {
        let margin = edge(&chart.marks);
        let top = header + margin + bars.headroom(font);
        return Area {
            left: margin,
            top,
            right: width - margin,
            bottom: (height - margin).max(top + 1.0),
        };
    }
    let top = header + font + bars.headroom(font);
    let [over, beside] = rule_names(layers, width, metrics);
    let below = font
        + 12.0
        + if x_named(chart, font) {
            font * 1.4
        } else {
            0.0
        };
    let top = (top + over).ceil();
    Area {
        left: 0.0,
        top,
        right: width - beside - 2.0,
        bottom: (height - below).floor().max(top + 1.0),
    }
}

/// Whether to write the x axis's name: not on a chart too low to spare it.
fn x_named(chart: &Chart, font: f64) -> bool {
    !chart.x.label.is_empty() && f64::from(chart.height) >= 12.0 * font
}

/// What the marks' data makes of an axis: 0 for x, 1 for y.
fn plan(chart: &Chart, axis: usize) -> Plan<'_> {
    let of: &Axis = if axis == 0 { &chart.x } else { &chart.y };
    let columns = || chart.marks.iter().map(|m| &m.data.columns[axis]);
    let mut names = of.categories.clone();
    if names.is_empty() {
        let mut seen = BTreeSet::new();
        for name in columns().flat_map(|c| &c.names) {
            if seen.insert(name) {
                names.push(name.clone());
            }
        }
    }
    let blank = chart.marks.iter().all(|m| m.data.points.is_empty());
    let kind = if !names.is_empty() {
        Kind::Band
    } else if columns().any(|c| c.time) || (blank && of.dated) {
        Kind::Time
    } else if of.log {
        Kind::Log
    } else {
        Kind::Linear
    };
    let fixed = of.domain.map(|end| {
        end.filter(|v| match kind {
            Kind::Band => false,
            Kind::Time => of.dated,
            Kind::Log => *v > 0.0 && !of.dated,
            Kind::Linear => !of.dated,
        })
    });
    Plan {
        axis: of,
        kind,
        names,
        fixed,
    }
}

/// One mark's points, with its categories turned into the axis's slots.
fn layer<'a>(
    mark: &'a Mark,
    series: usize,
    xp: &Plan,
    yp: &Plan,
    left_out: &mut LeftOut,
) -> Layer<'a> {
    // Where each of the mark's own category numbers lies on the axis.
    #[allow(clippy::cast_precision_loss)]
    let slots = |plan: &Plan, axis: usize| -> Vec<f64> {
        let on_axis: BTreeMap<&str, usize> = (plan.names.iter().enumerate())
            .map(|(i, n)| (n.as_str(), i))
            .collect();
        (mark.data.columns[axis].names.iter())
            .map(|n| on_axis.get(n.as_str()).map_or(f64::NAN, |i| *i as f64))
            .collect()
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let place = |slots: &[f64], v: f64| match slots {
        [] => v,
        _ if v.is_nan() => v,
        _ => slots.get(v as usize).copied().unwrap_or(f64::NAN),
    };
    let (x_slots, y_slots) = (slots(xp, 0), slots(yp, 1));
    // A number has no place among times.
    let check = |plan: &Plan, axis: usize, v: f64| {
        if plan.kind == Kind::Time && !mark.data.columns[axis].time {
            Check::Bad
        } else {
            plan.check(v)
        }
    };

    if let Geom::Rule { vertical } = mark.geom {
        let [x, y] = mark.data.points[0];
        let (plan, axis, at) = if vertical {
            (xp, 0, place(&x_slots, x))
        } else {
            (yp, 1, place(&y_slots, y))
        };
        // A rule at `None` is one that was not set.
        let set = mark.data.missing == 0;
        let keep = set && left_out.keep([check(plan, axis, at), Check::Keep]) && plan.inside(at);
        return Layer {
            mark,
            series,
            points: Vec::new(),
            rule: keep.then_some(at),
        };
    }
    let mut points = Vec::with_capacity(mark.data.points.len());
    let line = matches!(mark.geom, Geom::Line { .. });
    for (row, &[x, y]) in mark.data.points.iter().enumerate() {
        let (x, mut y) = (place(&x_slots, x), place(&y_slots, y));
        let checks = [check(xp, 0, x), check(yp, 1, y)];
        if !left_out.keep(checks) {
            // A line stops here rather than run on to its next point.
            if !line || checks[0] != Check::Keep {
                continue;
            }
            y = f64::NAN;
        }
        points.push(Point { x, y, row });
    }
    left_out.bad = left_out.bad.saturating_sub(mark.data.missing);
    if !points.is_sorted_by(|a, b| a.x <= b.x) {
        points.sort_by(|a, b| a.x.total_cmp(&b.x));
    }
    Layer {
        mark,
        series,
        points,
        rule: None,
    }
}

#[derive(Default)]
struct Extent(Option<[f64; 2]>);

impl Extent {
    fn add(&mut self, v: f64) {
        self.0 = Some(self.0.map_or([v, v], |[lo, hi]| [lo.min(v), hi.max(v)]));
    }
}

/// What the x and y scales are fitted to: everything drawn.
fn fits(layers: &[Layer], bars: &Bars, xp: &Plan, yp: &Plan, axes: bool) -> [Fit; 2] {
    let (mut x, mut y) = (Extent::default(), Extent::default());
    let mut whole = [true; 2];
    #[allow(clippy::cast_precision_loss)]
    let is_whole = |plan: &Plan, v: f64| match plan.kind {
        Kind::Time => v % DAY as f64 == 0.0,
        _ => v.fract() == 0.0,
    };
    let zeroed = (if bars.horizontal { xp } else { yp }).kind == Kind::Linear;
    for (i, layer) in layers.iter().enumerate() {
        for (k, p) in layer
            .points
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.y.is_nan())
        {
            whole[0] &= is_whole(xp, p.x);
            whole[1] &= is_whole(yp, p.y);
            // Logs and times have no zero for a bar to start from.
            let ends = (bars.span(i, k)).map(|[from, to]| [if zeroed { from } else { to }, to]);
            if bars.horizontal {
                y.add(p.y);
                ends.unwrap_or([p.x; 2]).iter().for_each(|v| x.add(*v));
            } else {
                x.add(p.x);
                // With the ends of x fixed, y fits what shows between them.
                if xp.inside(p.x) {
                    ends.unwrap_or([p.y; 2]).iter().for_each(|v| y.add(*v));
                }
            }
        }
        if let (Geom::Rule { vertical }, Some(at)) = (layer.mark.geom, layer.rule) {
            whole[usize::from(!vertical)] &= is_whole(if vertical { xp } else { yp }, at);
            if vertical { x.add(at) } else { y.add(at) }
        }
    }
    let value = if bars.horizontal {
        (&mut x, xp)
    } else {
        (&mut y, yp)
    };
    // The height of a bar or an area reads as its amount, so it starts at zero.
    let filled = |l: &Layer| {
        matches!(
            l.mark.geom,
            Geom::Line {
                area: true,
                end: false,
                ..
            }
        )
    };
    let area = !bars.horizontal && layers.iter().any(filled);
    if (bars.any() || area) && value.1.kind == Kind::Linear {
        if value.0.0.is_some() {
            value.0.add(0.0);
        }
        if value.0.0 == Some([0.0, 0.0]) {
            // Bars that are all zero still stand on the bottom of the chart.
            value.0.add(1.0);
        }
    }
    if let (true, Kind::Log, Some([lo, hi])) = (bars.any(), value.1.kind, value.0.0) {
        // Zero has no place here, so bars stand on the power of ten below.
        value.0.0 = Some([
            10f64.powf(lo.log10().ceil() - 1.0).max(f64::MIN_POSITIVE),
            hi,
        ]);
    }
    // Only a value axis with labels ends on round numbers. Written values need
    // no tick past the longest bar.
    let loose = [
        axes && bars.horizontal && !bars.values,
        axes && !bars.horizontal,
    ];
    [(x.0, whole[0], loose[0]), (y.0, whole[1], loose[1])].map(|(extent, whole, loose)| Fit {
        extent,
        whole,
        loose,
        most: 0,
    })
}

/// The most intervals on the y axis: close on a low chart, which has few, and
/// further apart on a high one, where many lines would only be busy.
fn y_intervals(height: f64, font: f64) -> usize {
    let close = height / (3.0 * font);
    intervals(close.min(4.0 + close / 3.0), 1.0)
}

/// The most intervals on the x axis. Values beside lying bars will take some of
/// its length.
fn x_intervals(area: Area, bars: &Bars, font: f64) -> usize {
    let part = if bars.horizontal && bars.values {
        0.8
    } else {
        1.0
    };
    intervals((area.right - area.left) * part, 5.0 * font)
}

/// About one interval per `spacing` pixels, between 2 and 10.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn intervals(length: f64, spacing: f64) -> usize {
    ((length / spacing) as usize).clamp(2, 10)
}

/// Room at the edges of a chart without axes, so lines and markers are not cut.
fn edge(marks: &[Mark]) -> f64 {
    let marker = marks.iter().map(|m| match m.geom {
        Geom::Dot { radius, .. } => radius * 1.35 + 1.0,
        Geom::Line { dots, end, .. } if dots || end => 3.0,
        _ => 0.0,
    });
    2.0 + marker.fold(0.0, f64::max)
}

/// The room for the y axis's labels. It is the same for most charts, so charts
/// one above another line up. Long names are cut to fit; a number never is, as
/// it would read as another.
fn gutter(axis: &Axis, ys: &mut Scale, width: f64, metrics: &dyn TextMetrics) -> f64 {
    const GAP: f64 = 10.0;
    let widest =
        |ticks: &[(f64, String)]| (ticks.iter().map(|(_, l)| metrics.width(l))).fold(0.0, f64::max);
    let least = (f64::from(metrics.size()) * 4.4).min(width / 8.0);
    let named = ys.kind == Kind::Band;
    let most = width * if named { 0.4 } else { 0.6 };
    let room = (widest(&ys.ticks) + GAP)
        .max(least)
        .min(most)
        .max(f64::from(axis.width).min(width))
        .ceil();
    if named {
        for (_, label) in &mut ys.ticks {
            *label = fit(label, room - GAP + 0.5, metrics);
        }
    }
    room
}

/// The room for the names of rules: over the plot, and to the right of it. They
/// stand outside, where no mark can hide them.
fn rule_names(layers: &[Layer], width: f64, metrics: &dyn TextMetrics) -> [f64; 2] {
    let mut room = [0.0_f64; 2];
    for layer in layers {
        let named = layer.rule.is_some() && !layer.mark.name.is_empty();
        if let (Geom::Rule { vertical }, true) = (layer.mark.geom, named) {
            if vertical {
                room[0] = f64::from(metrics.size()) * 1.2;
            } else {
                let wide = metrics.width(&layer.mark.name) + 8.0;
                room[1] = room[1].max(wide.min(width * 0.3)).ceil();
            }
        }
    }
    room
}

/// Space inside the plot's left and right edges, so nothing starts on an axis
/// label or ends cut off.
fn insets(
    chart: &Chart,
    xs: &Scale,
    bars: &Bars,
    area: Area,
    metrics: &dyn TextMetrics,
) -> [f64; 2] {
    let room = area.right - area.left;
    if xs.kind == Kind::Band {
        return [0.0; 2];
    }
    let [before, after] = if bars.horizontal {
        bars.beside
    } else if bars.any() {
        [bars.margin(room); 2]
    } else if chart.axes {
        [edge(&chart.marks).max(10.0).min(room / 8.0); 2]
    } else {
        [0.0; 2]
    };
    if !chart.axes {
        return [before, after];
    }
    // A label near the right edge stays under its tick: solve for the space
    // that keeps its far half on the chart.
    let spare = f64::from(chart.width) - area.left - before;
    let ends = xs.ticks.iter().map(|(v, label)| {
        let at = xs.pos(*v);
        let at = if chart.x.reverse { 1.0 - at } else { at };
        let half = metrics.width(label) / 2.0;
        room - before - (spare - half) / at.max(0.01)
    });
    [
        before,
        ends.fold(after, f64::max).min(after.max(room / 4.0)),
    ]
}

/// Grid lines, the zero line, tick labels and the x axis's name.
fn axes(
    items: &mut Vec<Item>,
    chart: &Chart,
    xs: &Scale,
    ys: &Scale,
    bars: &Bars,
    area: Area,
    metrics: &dyn TextMetrics,
) {
    let size = metrics.size().max(1);
    let font = f64::from(size);
    let Area {
        left,
        top,
        right,
        bottom,
    } = area;
    let width = f64::from(chart.width);
    let tick = Type::plain("tl-tick", size);
    // A one-pixel line is sharp when it covers one row of pixels.
    let sharp = |v: f64| (v + 0.001).floor() + 0.5;
    let across = |y: f64| vec![pt(left, sharp(y)), pt(right, sharp(y))];
    let down = |x: f64| vec![pt(sharp(x), top), pt(sharp(x), bottom)];

    // Grid lines cross the values, and the zero line stands out from them.
    let value = if bars.horizontal { xs } else { ys };
    let line = |at: f64| {
        if bars.horizontal {
            down(at)
        } else {
            across(at)
        }
    };
    let zero = value.zero();
    if value.kind != Kind::Band {
        for (v, _) in &value.ticks {
            let at = value.pos(*v);
            if zero.is_none_or(|z| (z - at).abs() > 0.5) {
                items.push(Item::line("tl-grid", line(at), Paint::Grid, 1.0));
            }
        }
    }
    let empty = value.ticks.is_empty() || (value.kind == Kind::Band && !bars.any());
    let edge = if bars.horizontal { left } else { bottom };
    if let Some(at) = zero.or(empty.then_some(edge)) {
        let axis = Item::line("tl-axis", line(at), Paint::Muted, 1.0);
        items.push(axis.opacity(45));
    }

    let at: Vec<f64> = ys.ticks.iter().map(|(v, _)| ys.pos(*v)).collect();
    let extents: Vec<[f64; 2]> = (at.iter())
        .map(|y| [y - font / 2.0, y + font / 2.0])
        .collect();
    for (y, (_, label)) in at.iter().zip(&ys.ticks).step_by(thin(&extents, 2.0)) {
        let y = y + font * 0.35;
        items.push(tick.at(left - 10.0, y, Anchor::End, label, Paint::Muted));
    }

    // Labels keep inside the chart: the last one moves left rather than be
    // cut. A category's name is cut to its slot, or to as many slots as make
    // room for a few letters.
    let placed: Vec<([f64; 2], String)> = (xs.ticks.iter())
        .map(|(v, label)| {
            let label = match xs.band() {
                Some(band) => {
                    let slots = (3.0 * font / band.max(1.0)).ceil();
                    fit(label, slots * band - 3.0, metrics)
                }
                None => label.clone(),
            };
            let half = metrics.width(&label) / 2.0;
            ([xs.pos(*v).min(width - half).max(half), half], label)
        })
        .collect();
    let extents: Vec<[f64; 2]> = (placed.iter())
        .map(|([x, half], _)| [x - half, x + half])
        .collect();
    let gap = if xs.kind == Kind::Band { 3.0 } else { 8.0 };
    for ([x, _], label) in placed.iter().step_by(thin(&extents, gap)) {
        items.push(tick.at(
            *x,
            bottom + 8.0 + font * 0.8,
            Anchor::Middle,
            label,
            Paint::Muted,
        ));
    }
    if x_named(chart, font) {
        let label = fit(&chart.x.label, right - left, metrics);
        let style = Type::plain("tl-label", size);
        let x = left.midpoint(right);
        let y = f64::from(chart.height) - font * 0.3;
        items.push(style.at(x, y, Anchor::Middle, label, Paint::Muted));
    }
}

fn summary(
    layers: &[Layer],
    names: &[String],
    xs: &Scale,
    ys: &Scale,
    horizontal: bool,
    left_out: &LeftOut,
) -> String {
    let (at, value) = if horizontal { (ys, xs) } else { (xs, ys) };
    let mut sentences = Vec::new();
    let mut described: Vec<(usize, Vec<[f64; 2]>)> = Vec::new();
    for layer in layers {
        if let Geom::Rule { vertical } = layer.mark.geom {
            if let (Some(v), false) = (layer.rule, layer.mark.name.is_empty()) {
                let v = if vertical { xs } else { ys }.text(v);
                sentences.push(format!("{}: {v}.", layer.mark.name));
            }
            continue;
        }
        let bar = matches!(layer.mark.geom, Geom::Bar { .. });
        let mut drawn: Vec<[f64; 2]> = (layer.points.iter().filter(|p| !p.y.is_nan()))
            .map(|p| if horizontal { [p.y, p.x] } else { [p.x, p.y] })
            // Past an axis's fixed end only a bar still shows, cut off.
            .filter(|p| at.shows(p[0]) && (bar || value.shows(p[1])))
            .collect();
        if horizontal {
            drawn.sort_by(|a, b| a[0].total_cmp(&b[0]));
        }
        let (Some(first), Some(last)) = (drawn.first(), drawn.last()) else {
            continue;
        };
        // A line and its markers say the same.
        if (described.iter()).any(|(series, d)| *series == layer.series && *d == drawn) {
            continue;
        }
        let pick = |of: fn(f64, f64) -> f64| (drawn.iter().map(|p| p[1])).reduce(of).unwrap_or(0.0);
        sentences.push(describe::series(&Facts {
            name: names.get(layer.series).map_or("", String::as_str),
            noun: if bar { "bar" } else { "point" },
            count: drawn.len(),
            from: at.text(first[0]),
            to: at.text(last[0]),
            low: value.text(pick(f64::min)),
            high: value.text(pick(f64::max)),
        }));
        described.push((layer.series, drawn));
    }
    if described.is_empty() {
        sentences.insert(0, "No data.".into());
    }
    sentences.extend(describe::left_out(left_out.bad, left_out.nonpositive));
    sentences.join(" ")
}

#[cfg(test)]
mod tests {
    use crate::{Axis, Bar, Chart, Shape};

    #[test]
    fn bars_on_a_log_axis_stand_on_the_power_of_ten_below() {
        let bars = [("a", 10), ("b", 100), ("c", 1000)];
        let scene = Chart::new()
            .y(Axis::new().log())
            .mark(Bar::new(bars))
            .scene();
        let heights: Vec<i32> = (scene.items.iter().filter(|i| i.class.starts_with("tl-bar")))
            .filter_map(|i| match i.shape {
                Shape::Rect { rect, .. } => Some(rect.h),
                _ => None,
            })
            .collect();
        let third = scene.plot.h / 3;
        assert_eq!(heights.len(), 3);
        for (height, thirds) in heights.iter().zip(1..) {
            assert!((height - thirds * third).abs() <= 2, "{heights:?}");
        }
        let stacked = Chart::new().y(Axis::new().log()).stacked();
        let stacked = stacked
            .mark(Bar::new([("a", 60)]))
            .mark(Bar::new([("a", 40)]));
        let scene = stacked.scene();
        assert_eq!(
            scene.points[0].y, scene.plot.y,
            "the total, 100, is at the top"
        );
    }
}
