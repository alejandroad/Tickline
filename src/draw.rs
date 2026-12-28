//! Turns each mark's points into shapes.

use std::collections::BTreeMap;

use crate::header::paint;
use crate::mark::{Curve, Geom, Symbol};
use crate::plot::{Area, Layer, Point};
use crate::scale::Scale;
use crate::scene::{Anchor, Datum, Item, Paint, Rect, Shape, Type, class, pt, rect, units};
use crate::text::{TextMetrics, fit};

/// The width of a line, in pixels, and of one with little room for its turns.
const LINE: f64 = 2.5;
const LINE_DENSE: f64 = 1.5;
/// The most markers a mark draws, about.
const DOTS: f64 = 6000.0;
/// The width of the ring that sets a marker apart from what is under it.
const RING: f64 = 2.0;

/// How a chart's bars share its slots.
pub(crate) struct Bars {
    /// Whether bars lie down, with their slots on y.
    pub(crate) horizontal: bool,
    /// Whether any bars write their values.
    pub(crate) values: bool,
    /// The room those take to the left and right of bars that lie down.
    pub(crate) beside: [f64; 2],
    /// Where bars stand along their axis, in order.
    pub(crate) stops: Vec<f64>,
    /// The least and the usual distance between two of them, as a part of the
    /// axis. See [`measure`](Bars::measure).
    gaps: Option<[f64; 2]>,
    /// The series that have bars, in order: their places in a slot.
    series: Vec<usize>,
    /// For each layer, where each of its bars starts and ends.
    spans: Vec<Vec<Span>>,
    stacked: bool,
}

#[derive(Clone, Copy)]
struct Span {
    from: f64,
    to: f64,
    /// Whether nothing is stacked beyond it, so its end is round.
    outer: bool,
}

impl Bars {
    pub(crate) fn new(layers: &[Layer], horizontal: bool, stacked: bool) -> Self {
        let mut out = Self {
            horizontal,
            values: false,
            beside: [0.0; 2],
            stops: Vec::new(),
            gaps: None,
            series: Vec::new(),
            spans: Vec::with_capacity(layers.len()),
            stacked,
        };
        // The height of each slot's stack so far, above and below zero, and
        // its outermost bar.
        let mut stacks: BTreeMap<(u64, bool), (f64, [usize; 2])> = BTreeMap::new();
        for (i, layer) in layers.iter().enumerate() {
            let Geom::Bar { values } = layer.mark.geom else {
                out.spans.push(Vec::new());
                continue;
            };
            out.values |= values && !stacked;
            if !out.series.contains(&layer.series) {
                out.series.push(layer.series);
            }
            let mut spans = Vec::with_capacity(layer.points.len());
            for (k, p) in layer.points.iter().enumerate() {
                let [slot, v] = if horizontal { [p.y, p.x] } else { [p.x, p.y] };
                out.stops.push(slot);
                let mut span = Span {
                    from: 0.0,
                    to: v,
                    outer: true,
                };
                if stacked && v != 0.0 {
                    let stack = (stacks.entry(((slot + 0.0).to_bits(), v < 0.0))).or_default();
                    span.from = stack.0;
                    span.to = (stack.0 + v).clamp(f64::MIN, f64::MAX);
                    span.outer = false;
                    *stack = (span.to, [i, k]);
                }
                spans.push(span);
            }
            out.spans.push(spans);
        }
        for (_, [i, k]) in stacks.into_values() {
            out.spans[i][k].outer = true;
        }
        out.stops.sort_by(f64::total_cmp);
        out.stops.dedup();
        out
    }

    pub(crate) fn any(&self) -> bool {
        !self.series.is_empty()
    }

    /// Where a layer's bar starts and ends, in data units.
    pub(crate) fn span(&self, layer: usize, k: usize) -> Option<[f64; 2]> {
        self.spans[layer].get(k).map(|s| [s.from, s.to])
    }

    /// The room that values take over bars that stand up.
    pub(crate) fn headroom(&self, font: f64) -> f64 {
        if self.values && !self.horizontal {
            font * 0.6
        } else {
            0.0
        }
    }

    /// The room that values take under bars that hang down.
    pub(crate) fn footroom(&self, reverse: bool, font: f64) -> f64 {
        let hangs = |s: &Span| s.to != 0.0 && (s.to < 0.0) != reverse;
        if self.values && !self.horizontal && self.spans.iter().flatten().any(hangs) {
            font + 4.0
        } else {
            0.0
        }
    }

    /// Finds the room for values beside bars that lie down, and leaves them
    /// out if it would take more than a third of the plot.
    pub(crate) fn fit_values(
        &mut self,
        xs: &Scale,
        reverse: bool,
        room: f64,
        metrics: &dyn TextMetrics,
    ) {
        for span in self.spans.iter().flatten() {
            let side = usize::from(span.to == 0.0 || (span.to > 0.0) != reverse);
            let wide = metrics.width(&xs.short(span.to)) + 8.0;
            self.beside[side] = self.beside[side].max(wide);
        }
        if self.beside[0] + self.beside[1] > room / 3.0 {
            self.values = false;
            self.beside = [0.0; 2];
        }
    }

    /// Measures the distances between bars on a scale without slots, before it
    /// has its place on screen.
    pub(crate) fn measure(&mut self, xs: &Scale) {
        let at: Vec<f64> = self.stops.iter().map(|s| xs.pos(*s)).collect();
        let mut gaps: Vec<f64> = at.windows(2).map(|w| w[1] - w[0]).collect();
        gaps.sort_by(f64::total_cmp);
        self.gaps = gaps.first().map(|least| [*least, gaps[gaps.len() / 2]]);
    }

    /// The room each bar has on an axis this long: up to its nearest
    /// neighbour, so that no bar hides another. One close pair among many
    /// still leaves bars wide enough to see.
    fn room(&self, length: f64) -> f64 {
        let Some([least, usual]) = self.gaps else {
            return length;
        };
        (least * length).max((usual * length).min(6.0)).max(1.0)
    }

    /// Space at each end of an axis without slots, for half of the outer bars.
    pub(crate) fn margin(&self, length: f64) -> f64 {
        let half = match self.gaps {
            // The axis is shorter by this space, and so is each bar's room.
            Some([least, _]) => self.room(length / (1.0 + least)) / 2.0,
            None => 30.0,
        };
        half.min(length / 4.0)
    }
}

/// A bar on screen.
#[derive(Clone, Copy)]
struct Placed {
    /// Its place among the layer's points.
    k: usize,
    /// The middle of its thickness.
    across: f64,
    /// Where it stands, and where its value is.
    from: f64,
    end: f64,
    /// Whether its far end is round: not if it is cut off or stacked upon.
    round: bool,
}

impl Placed {
    fn shape(&self, flat: bool, thick: f64, area: Area) -> (Rect, [i32; 4]) {
        let Self {
            across, from, end, ..
        } = *self;
        let (a, b) = (across - thick / 2.0, across + thick / 2.0);
        let bar = if flat {
            rect(from, a.max(area.top), end, b.min(area.bottom))
        } else {
            rect(a.max(area.left), from, b.min(area.right), end)
        };
        if self.round {
            let radius = (thick * 0.3).clamp(1.0, 8.0).min(thick / 2.0);
            let radius = units(radius.min((end - from).abs()));
            let radius = radius.min(if flat { bar.h } else { bar.w } / 2);
            let radii = match (flat, end > from) {
                (false, false) => [radius, radius, 0, 0],
                (false, true) => [0, 0, radius, radius],
                (true, true) => [0, radius, radius, 0],
                (true, false) => [radius, 0, 0, radius],
            };
            return (bar, radii);
        }
        (bar, [0; 4])
    }
}

/// Where marks are drawn.
pub(crate) struct Canvas<'a> {
    xs: &'a Scale<'a>,
    ys: &'a Scale<'a>,
    area: Area,
    /// The part of the plot that the axes cover: all, or up to fixed ends.
    shown: Area,
    metrics: &'a dyn TextMetrics,
    pub(crate) items: Vec<Item>,
    /// The values of bars, which go over every mark.
    pub(crate) values: Vec<Item>,
    pub(crate) points: Vec<Datum>,
}

impl<'a> Canvas<'a> {
    pub(crate) fn new(
        xs: &'a Scale,
        ys: &'a Scale,
        area: Area,
        metrics: &'a dyn TextMetrics,
        items: Vec<Item>,
    ) -> Self {
        let ([left, right], [top, bottom]) = (xs.ends(), ys.ends());
        Self {
            xs,
            ys,
            area,
            shown: Area {
                left,
                top,
                right,
                bottom,
            },
            metrics,
            items,
            values: Vec::new(),
            points: Vec::new(),
        }
    }

    pub(crate) fn draw(&mut self, layer: &Layer, index: usize, bars: &Bars) {
        let px: Vec<[f64; 2]> = (layer.points.iter())
            .map(|p| [self.xs.pos(p.x), self.ys.pos(p.y)])
            .collect();
        match layer.mark.geom {
            Geom::Line {
                curve,
                area,
                dots,
                end,
            } => {
                self.line(layer, &px, curve, area);
                self.markers(layer, &px, dots, end);
            }
            Geom::Dot { symbol, radius } => self.dots(layer, &px, symbol, radius),
            Geom::Bar { values } => self.bars(layer, index, bars, values && bars.values),
            Geom::Rule { vertical } => self.rule(layer, vertical),
            Geom::Cell => {}
        }
    }

    fn width(&self) -> f64 {
        self.area.right - self.area.left
    }

    /// Whether a point is on the axes. A chart with fixed ends has points that
    /// are not.
    fn shows(&self, [x, y]: [f64; 2]) -> bool {
        let Area {
            left,
            top,
            right,
            bottom,
        } = self.shown;
        x >= left - 0.01 && x <= right + 0.01 && y >= top - 0.01 && y <= bottom + 0.01
    }

    fn point(&mut self, layer: &Layer, p: &Point, [x, y]: [f64; 2]) {
        self.points.push(Datum {
            x: units(x),
            y: units(y),
            series: layer.series,
            row: p.row,
            x_text: self.xs.text(p.x),
            y_text: self.ys.text(p.y),
        });
    }

    fn line(&mut self, layer: &Layer, px: &[[f64; 2]], curve: Curve, area: bool) {
        let paint = paint(layer.mark, layer.series);
        let class = |kind| class(kind, Some(layer.series), &layer.mark.class);
        // The area stands on zero, or on the end nearest it.
        let Area { top, bottom, .. } = self.shown;
        let base = self.ys.zero().unwrap_or(self.ys.start());
        let base = base.clamp(top, bottom);
        let crowded = dense(px.len(), self.width());
        let width = match px.len() {
            _ if self.area.bottom < 48.0 => 2.0,
            n if dense(n * 16, self.width()) => LINE_DENSE,
            _ => LINE,
        };
        let bridged = if crowded { bridge(px) } else { Vec::new() };
        let px_drawn = if crowded { &bridged } else { px };
        let mut lines = Vec::new();
        for run in px_drawn
            .split(|p| p[1].is_nan())
            .filter(|run| !run.is_empty())
        {
            let kept: Vec<[f64; 2]> = if crowded {
                reduce(run).into_iter().map(|k| run[k]).collect()
            } else {
                run.to_vec()
            };
            let path = match curve {
                Curve::Step => step(&kept),
                Curve::Smooth if !crowded => smooth(&kept),
                _ => kept,
            };
            if let ([only], true) = (path.as_slice(), self.shows(path[0])) {
                // One point makes no line: show it as a small dot.
                let dot = Symbol::Circle.shape(*only, 3.0);
                lines.push(Item::filled(class("line"), dot, paint.clone()));
                continue;
            }
            if area {
                let mut ring = path.clone();
                ring.extend([[path[path.len() - 1][0], base], [path[0][0], base]]);
                // Strongest by the line, both above zero and below it.
                for (top, bottom, fade) in [(top, base, [36, 0]), (base, bottom, [0, 36])] {
                    let half = Area {
                        top,
                        bottom,
                        ..self.shown
                    };
                    let part = tidy(clip_polygon(ring.clone(), half));
                    if bottom - top > 0.01 && part.len() > 2 {
                        let area = Shape::Polygon(part);
                        let item = Item::filled(class("area"), area, paint.clone());
                        self.items.push(item.fade(fade, false));
                    }
                }
            }
            for part in self.clip_line(&path) {
                let part = tidy(part);
                if part.len() > 1 {
                    lines.push(Item::line(class("line"), part, paint.clone(), width));
                }
            }
        }
        self.items.append(&mut lines);

        let keep: Vec<usize> = if crowded {
            reduce(px)
        } else {
            (0..px.len()).collect()
        };
        for k in keep {
            if !px[k][1].is_nan() && self.shows(px[k]) {
                self.point(layer, &layer.points[k], px[k]);
            }
        }
    }

    /// The dots on a line's points, or only on its last.
    #[allow(clippy::cast_precision_loss)]
    fn markers(&mut self, layer: &Layer, px: &[[f64; 2]], dots: bool, end: bool) {
        let shown: Vec<[f64; 2]> = (px.iter().copied())
            .filter(|p| !p[1].is_nan() && self.shows(*p))
            .collect();
        let from = match shown.len() {
            0 => return,
            // Closer than this, their rings cut the line into beads.
            n if dots && n as f64 * 24.0 <= self.width() => 0,
            n if end => n - 1,
            _ => return,
        };
        let class = class("dot", Some(layer.series), &layer.mark.class);
        for c in &shown[from..] {
            if end {
                let paint = paint(layer.mark, layer.series);
                let dot = Symbol::Circle.shape(*c, 3.0);
                self.items.push(Item::filled(class.as_str(), dot, paint));
            } else {
                self.marker(&class, layer, *c, Symbol::Circle, 3.5);
            }
        }
    }

    fn marker(&mut self, class: &str, layer: &Layer, c: [f64; 2], symbol: Symbol, radius: f64) {
        // Half of the ring covers the marker, so draw it that much larger.
        let shape = symbol.shape(c, radius + RING / 2.0);
        let item = Item::filled(class, shape, paint(layer.mark, layer.series));
        self.items.push(item.outlined(Paint::Surface, RING));
    }

    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn dots(&mut self, layer: &Layer, px: &[[f64; 2]], symbol: Symbol, radius: f64) {
        // Each marker, and how many points it stands for.
        let mut order: Vec<(usize, u32)> = (0..px.len())
            .filter(|&k| self.shows(px[k]))
            .map(|k| (k, 1))
            .collect();
        // In a crowd, rings would hide neighbours: let overlaps show through,
        // and keep a cloud a cloud.
        let crowded = dense(order.len() * 32, self.width());
        let area = self.width() * (self.area.bottom - self.area.top);
        let mut radius = if crowded {
            radius.min((area / order.len() as f64 * 0.16).sqrt().max(1.5))
        } else {
            radius
        };
        if dense(order.len(), self.width()) {
            // Far more markers than anyone can tell apart: one in every few
            // pixels, large enough to meet the next, and stronger the more
            // points it stands for.
            let cell = (area / DOTS).sqrt().max(1.0);
            order.sort_by_key(|&(k, _)| square(px[k], cell));
            order.dedup_by(|next, kept| {
                let same = square(px[next.0], cell) == square(px[kept.0], cell);
                kept.1 += u32::from(same);
                same
            });
            radius = radius.max(cell * 0.6);
        }
        let most = order.iter().map(|&(_, n)| n).max().unwrap_or(1);
        let class = class("dot", Some(layer.series), &layer.mark.class);
        for (k, n) in order {
            if crowded {
                let paint = paint(layer.mark, layer.series);
                let item = Item::filled(class.as_str(), symbol.shape(px[k], radius), paint);
                self.items.push(item.opacity(if most == 1 {
                    60
                } else {
                    let share = (f64::from(n) / f64::from(most)).sqrt();
                    (30.0 + 70.0 * share).round() as u8
                }));
            } else {
                self.marker(&class, layer, px[k], symbol, radius);
            }
            self.point(layer, &layer.points[k], px[k]);
        }
    }

    fn bars(&mut self, layer: &Layer, index: usize, bars: &Bars, values: bool) {
        let flat = bars.horizontal;
        let value = if flat { self.xs } else { self.ys };
        let (placed, thick, slot) = self.place(layer, index, bars);
        let texts: Vec<String> = if values {
            (placed.iter())
                .map(|b| value.short(bars.spans[index][b.k].to))
                .collect()
        } else {
            Vec::new()
        };
        let font = f64::from(self.metrics.size());
        let fits = |text: &String| {
            if flat {
                thick >= font * 0.8
            } else {
                self.metrics.width(text) <= slot
            }
        };
        let values = values && texts.iter().all(fits);

        let class = class("bar", Some(layer.series), &layer.mark.class);
        let paint = paint(layer.mark, layer.series);
        let style = Type::plain("tl-value", self.metrics.size());
        for (n, bar) in placed.iter().enumerate() {
            let (rect, radii) = bar.shape(flat, thick, self.area);
            // Whether the value is at the right or the bottom.
            let after = if flat {
                bar.end >= bar.from
            } else {
                bar.end > bar.from
            };
            if rect.w > 0 && rect.h > 0 {
                let shape = Shape::Rect { rect, radii };
                let item = Item::filled(class.as_str(), shape, paint.clone());
                self.items.push(match (bars.stacked, after) {
                    (true, _) => item,
                    // Strongest at the value.
                    (false, true) => item.fade([82, 100], flat),
                    (false, false) => item.fade([100, 82], flat),
                });
            }
            let Placed { across, end, .. } = *bar;
            if values {
                let (x, y, anchor) = match (flat, after) {
                    (false, false) => (across, end - 5.0, Anchor::Middle),
                    (false, true) => (across, end + 4.0 + font * 0.8, Anchor::Middle),
                    (true, true) => (end + 6.0, across + font * 0.35, Anchor::Start),
                    (true, false) => (end - 6.0, across + font * 0.35, Anchor::End),
                };
                let text = texts[n].as_str();
                let text = style.at(x, y, anchor, text, Paint::Ink);
                self.values.push(text.outlined(Paint::Surface, 3.0));
            }
            let at = if flat { [end, across] } else { [across, end] };
            self.point(layer, &layer.points[bar.k], at);
        }
    }

    /// Where a layer's bars go, how thick each is, and the room it has.
    fn place(&self, layer: &Layer, index: usize, bars: &Bars) -> (Vec<Placed>, f64, f64) {
        let flat = bars.horizontal;
        let Area {
            left,
            top,
            right,
            bottom,
        } = self.shown;
        let (slots, value, [first, last], [low, high]) = if flat {
            (self.ys, self.xs, [top, bottom], [left, right])
        } else {
            (self.xs, self.ys, [left, right], [top, bottom])
        };
        let room = (slots.band().unwrap_or_else(|| bars.room(last - first))).max(1.0);
        let mut beside = 1;
        let mut place = 0;
        if !bars.stacked {
            beside = bars.series.len().max(1);
            let same = |series: &usize| *series == layer.series;
            place = bars.series.iter().position(same).unwrap_or(0);
        }
        let (thick, offset, slot) = share(room, beside, place);

        let base = value.zero().unwrap_or(value.start()).clamp(low, high);
        let at = |v: f64| {
            if v == 0.0 { base } else { value.pos(v) }
        };
        let mut placed: Vec<Placed> = (layer.points.iter().zip(&bars.spans[index]).enumerate())
            .map(|(k, (p, span))| {
                let (from, to) = (at(span.from).clamp(low, high), at(span.to));
                let end = to.clamp(low, high);
                // A hair of space between the parts of a stack.
                let apart = span.from != 0.0 && (end - from).abs() > 4.0;
                let space = if apart {
                    (end - from).signum() * 2.0
                } else {
                    0.0
                };
                Placed {
                    k,
                    across: slots.pos(if flat { p.y } else { p.x }),
                    from: from + space,
                    end,
                    round: span.outer && (end - to).abs() < 0.01,
                }
            })
            .filter(|b| b.across >= first - 0.01 && b.across <= last + 0.01)
            .collect();
        if dense(placed.len(), last - first) {
            // Far more bars than pixels: the longest in each looks the same.
            placed.sort_by(|a, b| a.across.total_cmp(&b.across));
            let ends: Vec<[f64; 2]> = placed.iter().map(|b| [b.across, b.end]).collect();
            placed = reduce(&ends).into_iter().map(|k| placed[k]).collect();
        }
        for bar in &mut placed {
            // Side by side in a plot narrower than they are, some would leave it.
            let [first, last] = if flat {
                [self.area.top, self.area.bottom]
            } else {
                [self.area.left, self.area.right]
            };
            bar.across = (bar.across + offset).clamp(first, last);
        }
        (placed, thick, slot)
    }

    fn rule(&mut self, layer: &Layer, vertical: bool) {
        let Some(at) = layer.rule else { return };
        let Area {
            left,
            top,
            right,
            bottom,
        } = self.area;
        let scale = if vertical { self.xs } else { self.ys };
        let at = scale.pos(at);
        let ends = if vertical {
            vec![pt(at, top), pt(at, bottom)]
        } else {
            vec![pt(left, at), pt(right, at)]
        };
        let paint = (layer.mark.color.clone()).map_or(Paint::Ink, Paint::Color);
        let class = class("rule", None, &layer.mark.class);
        self.items
            .push(Item::line(class, ends, paint, 1.5).dashed());
    }

    /// The parts of a path inside the plot.
    fn clip_line(&self, path: &[[f64; 2]]) -> Vec<Vec<[f64; 2]>> {
        if path.iter().all(|p| self.shows(*p)) {
            return vec![path.to_vec()];
        }
        let mut parts: Vec<Vec<[f64; 2]>> = Vec::new();
        for w in path.windows(2) {
            let Some([a, b]) = self.clip_segment(w[0], w[1]) else {
                continue;
            };
            match parts.last_mut() {
                Some(part) if part.last() == Some(&a) => part.push(b),
                _ => parts.push(vec![a, b]),
            }
        }
        parts
    }

    /// The part of a segment inside the plot (Liang and Barsky).
    fn clip_segment(&self, a: [f64; 2], b: [f64; 2]) -> Option<[[f64; 2]; 2]> {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let edges = [
            (-dx, a[0] - self.shown.left),
            (dx, self.shown.right - a[0]),
            (-dy, a[1] - self.shown.top),
            (dy, self.shown.bottom - a[1]),
        ];
        let (mut enter, mut leave) = (0.0_f64, 1.0_f64);
        for (step, room) in edges {
            if step == 0.0 {
                if room < 0.0 {
                    return None;
                }
            } else if step < 0.0 {
                enter = enter.max(room / step);
            } else {
                leave = leave.min(room / step);
            }
        }
        let at = |t: f64| [a[0] + dx * t, a[1] + dy * t];
        (enter <= leave).then(|| {
            [
                if enter > 0.0 { at(enter) } else { a },
                if leave < 1.0 { at(leave) } else { b },
            ]
        })
    }
}

/// The names of rules, at the end of each: over a vertical one, and to the
/// right of a horizontal one.
pub(crate) fn rule_names(
    layers: &[Layer],
    xs: &Scale,
    ys: &Scale,
    bars: &Bars,
    area: Area,
    width: f64,
    metrics: &dyn TextMetrics,
) -> Vec<Item> {
    let font = f64::from(metrics.size());
    let mut over = Vec::new();
    let mut beside = Vec::new();
    for layer in layers {
        let (Geom::Rule { vertical }, Some(at)) = (layer.mark.geom, layer.rule) else {
            continue;
        };
        let name = &layer.mark.name;
        if name.is_empty() {
            continue;
        }
        let class = class("label", None, &layer.mark.class);
        if vertical {
            let text = fit(name, width - area.left - 8.0, metrics);
            let half = metrics.width(&text) / 2.0 + 4.0;
            over.push(Name {
                at: xs.pos(at),
                half,
                text,
                class,
            });
        } else {
            let text = fit(name, width - area.right - 6.0, metrics);
            beside.push(Name {
                at: ys.pos(at),
                half: font * 0.6,
                text,
                class,
            });
        }
    }
    spread(&mut over, area.left - 4.0, width + 4.0);
    // Clear of the names over the plot.
    let top = area.top - if over.is_empty() { font } else { 2.0 };
    spread(&mut beside, top, area.bottom + font);

    let label = |n: Name, x: f64, y: f64, anchor: Anchor| {
        let style = Type::plain("tl-label", metrics.size());
        let mut item = style.at(x, y, anchor, n.text, Paint::Muted);
        item.class = n.class;
        item
    };
    let y = area.top - 6.0 - bars.headroom(font);
    let x = area.right + 6.0;
    let over = over.into_iter().map(|n| {
        let at = n.at;
        label(n, at, y, Anchor::Middle)
    });
    let beside = beside.into_iter().map(|n| {
        let at = n.at + font * 0.35;
        label(n, x, at, Anchor::Start)
    });
    over.chain(beside).collect()
}

/// A name along an edge: its middle, and half of the room it takes there.
struct Name {
    at: f64,
    half: f64,
    text: String,
    class: String,
}

/// Moves names apart where they overlap, and inside `start..end`. When there
/// is no room for them all, the last are left out.
fn spread(names: &mut Vec<Name>, start: f64, end: f64) {
    names.sort_by(|a, b| a.at.total_cmp(&b.at));
    while names.iter().map(|n| n.half * 2.0).sum::<f64>() > end - start {
        names.pop();
    }
    let along = |at: &mut [f64]| {
        let mut from = start;
        for (at, n) in at.iter_mut().zip(names.iter()) {
            *at = at.max(from + n.half);
            from = *at + n.half;
        }
    };
    let back = |at: &mut [f64]| {
        let mut to = end;
        for (at, n) in at.iter_mut().zip(names.iter()).rev() {
            *at = at.min(to - n.half);
            to = *at - n.half;
        }
    };
    // Pushed one way they are apart, and pushed the other way too. So they are
    // halfway between, where a group is centred on its lines.
    let mut one: Vec<f64> = names.iter().map(|n| n.at).collect();
    let mut two = one.clone();
    along(&mut one);
    back(&mut one);
    back(&mut two);
    along(&mut two);
    for ((n, one), two) in names.iter_mut().zip(one).zip(two) {
        n.at = one.midpoint(two);
    }
}

/// The part of a polygon inside an area (Sutherland and Hodgman).
fn clip_polygon(mut ring: Vec<[f64; 2]>, area: Area) -> Vec<[f64; 2]> {
    // Each edge: which coordinate it limits, where, and which side is in.
    for (axis, at, sign) in [
        (0, area.left, 1.0),
        (0, area.right, -1.0),
        (1, area.top, 1.0),
        (1, area.bottom, -1.0),
    ] {
        let inside = |p: &[f64; 2]| (p[axis] - at) * sign >= 0.0;
        if ring.iter().all(inside) {
            continue;
        }
        let mut out = Vec::with_capacity(ring.len() + 2);
        for (i, b) in ring.iter().enumerate() {
            let a = ring[(i + ring.len() - 1) % ring.len()];
            if inside(&a) != inside(b) {
                let t = (at - a[axis]) / (b[axis] - a[axis]);
                out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
            if inside(b) {
                out.push(*b);
            }
        }
        ring = out;
    }
    ring
}

/// A crowded line without the gaps too narrow to see, which would only cut it
/// into thousands of pieces.
fn bridge(px: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(px.len());
    for p in px {
        if let ([.., before, gap], false) = (out.as_slice(), p[1].is_nan()) {
            if gap[1].is_nan() && p[0] - before[0] <= 1.0 {
                out.pop();
            }
        }
        // Several gaps in a row are one.
        if !(p[1].is_nan() && out.last().is_some_and(|l| l[1].is_nan())) {
            out.push(*p);
        }
    }
    out
}

/// How thick each of a slot's bars is, how far it sits from the middle, and
/// how much of the slot it has.
#[allow(clippy::cast_precision_loss)]
fn share(room: f64, beside: usize, place: usize) -> (f64, f64, f64) {
    let n = beside as f64;
    let filled = if beside == 1 { 0.68 } else { 0.8 };
    let gap = if room / n >= 10.0 { 3.0 } else { 0.0 };
    let thick = ((room * filled - gap * (n - 1.0)) / n).clamp(1.0, 56.0);
    let offset = (place as f64 - (n - 1.0) / 2.0) * (thick + gap);
    (thick, offset, if beside == 1 { room } else { thick + gap })
}

/// Pixels to scene units, without repeats or the middle of three points that
/// run straight across or straight up or down.
fn tidy(path: Vec<[f64; 2]>) -> Vec<[i32; 2]> {
    let between = |a: i32, b: i32, c: i32| a.min(c) <= b && b <= a.max(c);
    let mut out: Vec<[i32; 2]> = Vec::with_capacity(path.len());
    for [x, y] in path {
        let p = pt(x, y);
        match out.as_slice() {
            [.., last] if *last == p => {}
            [.., a, b]
                if (a[0] == b[0] && b[0] == p[0] && between(a[1], b[1], p[1]))
                    || (a[1] == b[1] && b[1] == p[1] && between(a[0], b[0], p[0])) =>
            {
                let n = out.len();
                out[n - 1] = p;
            }
            _ => out.push(p),
        }
    }
    out
}

/// A path that goes across and then up or down.
fn step(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut path = Vec::with_capacity(points.len() * 2);
    for (i, p) in points.iter().enumerate() {
        if i > 0 {
            path.push([p[0], points[i - 1][1]]);
        }
        path.push(*p);
    }
    path
}

/// A curve through every point that never leaves the range of the two points
/// it joins (Steffen, 1990), as steps too short to see.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names
)]
fn smooth(p: &[[f64; 2]]) -> Vec<[f64; 2]> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let n = p.len();
    let slope = |i: usize| {
        let dx = p[i + 1][0] - p[i][0];
        if dx > 0.0 {
            (p[i + 1][1] - p[i][1]) / dx
        } else {
            0.0
        }
    };
    // The slope of the curve at each point.
    let mut m = vec![0.0; n];
    for i in 1..n - 1 {
        let (h0, h1) = (p[i][0] - p[i - 1][0], p[i + 1][0] - p[i][0]);
        let (s0, s1) = (slope(i - 1), slope(i));
        if s0 * s1 > 0.0 {
            let mean = (s0 * h1 + s1 * h0) / (h0 + h1);
            m[i] = 2.0 * s0.signum() * s0.abs().min(s1.abs()).min(0.5 * mean.abs());
        }
    }
    m[0] = (3.0 * slope(0) - m[1]) / 2.0;
    m[n - 1] = (3.0 * slope(n - 2) - m[n - 2]) / 2.0;

    let mut path = vec![p[0]];
    for i in 0..n - 1 {
        let (a, b) = (p[i], p[i + 1]);
        let (dx, s) = (b[0] - a[0], slope(i));
        // Enough steps to stay within a twentieth of a pixel of the curve.
        let bend = dx * (m[i] - s).abs().max((m[i + 1] - s).abs());
        let steps = (15.0 * bend).sqrt().ceil().clamp(1.0, 48.0) as usize;
        for k in 1..steps {
            let t = k as f64 / steps as f64;
            let (t2, t3) = (t * t, t * t * t);
            let y = a[1] * (2.0 * t3 - 3.0 * t2 + 1.0)
                + b[1] * (3.0 * t2 - 2.0 * t3)
                + dx * (m[i] * (t3 - 2.0 * t2 + t) + m[i + 1] * (t3 - t2));
            path.push([a[0] + dx * t, y]);
        }
        path.push(b);
    }
    path
}

/// Whether there are more than four points per pixel of width.
#[allow(clippy::cast_precision_loss)]
fn dense(points: usize, width: f64) -> bool {
    points as f64 > 4.0 * width
}

/// The square of a grid that a point falls in.
#[allow(clippy::cast_possible_truncation)]
fn square(p: [f64; 2], size: f64) -> (i64, i64) {
    ((p[0] / size).round() as i64, (p[1] / size).round() as i64)
}

/// The points worth drawing when there are more than pixels: the first,
/// lowest, highest and last of each pixel column, which look the same.
#[allow(clippy::cast_possible_truncation)]
fn reduce(px: &[[f64; 2]]) -> Vec<usize> {
    let column = |k: usize| px[k][0].floor() as i64;
    let mut keep = Vec::new();
    let mut start = 0;
    while start < px.len() {
        let (mut end, mut low, mut high) = (start, start, start);
        while end < px.len() && column(end) == column(start) {
            if px[end][1] < px[low][1] || px[low][1].is_nan() {
                low = end;
            }
            if px[end][1] > px[high][1] || px[high][1].is_nan() {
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

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn a_smooth_curve_never_leaves_the_range_of_its_neighbours() {
        let points = [
            [0.0, 0.0],
            [10.0, 0.0],
            [20.0, 0.0],
            [30.0, 100.0],
            [40.0, 100.0],
            [55.0, 40.0],
            [60.0, 90.0],
        ];
        let path = smooth(&points);
        assert!(path.len() > points.len());
        for w in points.windows(2) {
            let (low, high) = (w[0][1].min(w[1][1]), w[0][1].max(w[1][1]));
            for p in path.iter().filter(|p| p[0] >= w[0][0] && p[0] <= w[1][0]) {
                assert!(p[1] >= low - 1e-9 && p[1] <= high + 1e-9, "{p:?} in {w:?}");
            }
        }
        assert!(
            points.iter().all(|p| path.contains(p)),
            "through every point"
        );
    }

    #[test]
    fn bars_share_a_slot_without_touching() {
        let (thick, first, slot) = share(100.0, 2, 0);
        let (_, second, _) = share(100.0, 2, 1);
        assert!(first < 0.0 && second > 0.0);
        assert!((second - first - slot).abs() < 1e-9);
        assert!((slot - thick - 3.0).abs() < 1e-9);
        assert!((share(100.0, 1, 0).1).abs() < 1e-9, "a lone bar is centred");
        assert!(share(1000.0, 1, 0).0 <= 56.0, "never a slab");
    }

    #[test]
    fn names_move_apart_and_stay_inside() {
        let at = |places: &[f64], end: f64| {
            let name = |at: &f64| Name {
                at: *at,
                half: 5.0,
                text: String::new(),
                class: String::new(),
            };
            let mut names: Vec<Name> = places.iter().map(name).collect();
            spread(&mut names, 0.0, end);
            names.into_iter().map(|n| n.at).collect::<Vec<_>>()
        };
        assert_eq!(at(&[50.0, 20.0], 100.0), [20.0, 50.0]);
        assert_eq!(at(&[50.0, 52.0], 100.0), [46.0, 56.0], "centred");
        assert_eq!(
            at(&[0.0, 98.0, 99.0, 100.0], 100.0),
            [5.0, 75.0, 85.0, 95.0]
        );
        assert_eq!(at(&[1.0, 2.0, 3.0], 25.0), [5.0, 15.0], "no room for all");
    }

    #[test]
    fn a_bar_never_hides_its_neighbour() {
        let room = |gaps, length| {
            let bars = Bars {
                gaps,
                ..Bars::new(&[], false, false)
            };
            (bars.room(length), bars.margin(length))
        };
        // Weekends: bars a day apart, and most of a week apart.
        assert_eq!(room(Some([0.05, 0.25]), 600.0).0, 30.0);
        // One close pair in a year of weeks: thin bars, but not hairlines.
        assert_eq!(room(Some([0.002, 0.02]), 600.0).0, 6.0);
        // More bars than pixels.
        assert_eq!(room(Some([1e-6, 1e-6]), 600.0), (1.0, 0.5));
        // The margin holds half of what is left once both margins are taken.
        let (_, margin) = room(Some([0.5, 0.5]), 600.0);
        assert!((margin - 0.5 * (600.0 - 2.0 * margin) / 2.0).abs() < 1e-9);
        assert_eq!(room(None, 600.0), (600.0, 30.0));
    }

    #[test]
    fn only_gaps_too_narrow_to_see_are_bridged() {
        let gap = f64::NAN;
        let kept = |px: &[[f64; 2]]| bridge(px).iter().map(|p| p[0]).collect::<Vec<_>>();
        assert_eq!(kept(&[[0.0, 1.0], [0.2, gap], [0.4, 2.0]]), [0.0, 0.4]);
        assert_eq!(
            kept(&[[0.0, 1.0], [2.0, gap], [3.0, gap], [4.0, 2.0]]),
            [0.0, 2.0, 4.0]
        );
    }
}
