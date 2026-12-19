//! Lays out a calendar: a cell per day, in columns of Monday weeks.

use crate::chart::Chart;
use crate::describe::{self, count};
use crate::mark::Geom;
use crate::scene::{Anchor, Datum, Item, Scene, Shape, class, rect, units};
use crate::text::TextMetrics;
use crate::ticks::number;
use crate::time::{MONTHS, Time, WEEKDAYS, weekday};

/// About five years. Older days are left out: their cells would be too
/// small to see.
const MAX_DAYS: i64 = 1830;

pub(crate) fn build(chart: &Chart, metrics: &dyn TextMetrics) -> Scene {
    let font = f64::from(metrics.size().max(1));
    let format = chart.y.as_ref().and_then(|s| s.format.as_ref());
    let text = |v: f64| format.map_or_else(|| number(v), |f| f.call(v));

    let (days, bad) = days(chart);
    let all = || days.iter().flatten().map(|d| d.0);
    let last = all().max().unwrap_or(0);
    let first = all().min().unwrap_or(0).max(last - MAX_DAYS + 1);
    let too_old = all().filter(|d| *d < first).count();
    let empty = all().next().is_none();
    let grid = Grid::new(chart, first, last, font, metrics);

    let mut items = Vec::new();
    if chart.axes && !empty {
        grid.labels(&mut items, font, metrics);
    }
    let value = if empty {
        Vec::new()
    } else {
        totals(chart, &days, &grid)
    };
    let max = value.iter().copied().fold(0.0, f64::max);

    let mut points = Vec::new();
    let mut point = |day: i64, series: usize, v: f64| {
        let [x, y] = grid.centre(day);
        let (x, y) = (units(x), units(y));
        points.push(Datum {
            x,
            y,
            series,
            x_text: date(day),
            y_text: text(v),
        });
    };
    let cells = chart
        .marks
        .iter()
        .position(|m| m.geom == Geom::Cell)
        .unwrap_or(0);
    let role = chart.marks.get(cells).and_then(|m| m.role.as_deref());
    for (day, &v) in (first..).zip(&value) {
        let [x0, y0, x1, y1] = grid.cell(day);
        let class = format!(
            "{} tl-level-{}",
            class("cell", Some(cells), role),
            level(v, max)
        );
        items.push(Item::new(class, Shape::Rect(rect(x0, y0, x1, y1))));
        point(day, cells, v);
    }
    for (series, (mark, days)) in chart.marks.iter().zip(&days).enumerate() {
        if let Geom::Dot { symbol, radius } = mark.geom {
            // Small enough that the day's shade still shows around it.
            let radius = radius.min(grid.cw.min(grid.ch) * 0.25).max(1.0);
            let class = class("dot", Some(series), mark.role.as_deref());
            for &(day, v) in days.iter().filter(|d| d.0 >= first) {
                items.push(Item::new(
                    class.clone(),
                    symbol.shape(grid.centre(day), radius),
                ));
                point(day, series, v);
            }
        }
    }
    if empty {
        let (x, y) = (
            f64::from(chart.width) / 2.0,
            grid.top.midpoint(f64::from(chart.height)),
        );
        items.push(Item::text("tl-empty", x, y, Anchor::Middle, "No data"));
    }
    points.sort_by_key(|d| (d.x, d.y));

    let label = |scale: &Option<crate::Scale>, or: &str| {
        scale
            .as_ref()
            .and_then(|s| s.label.clone())
            .unwrap_or_else(|| or.into())
    };
    Scene {
        width: chart.width.max(1),
        height: chart.height.max(1),
        font_size: metrics.size().max(1),
        plot: grid.area(),
        items,
        points,
        series: (chart.marks.iter())
            .map(|m| {
                if m.geom == Geom::Cell {
                    None
                } else {
                    m.name.clone()
                }
            })
            .map(Option::unwrap_or_default)
            .collect(),
        title: chart.title.clone(),
        summary: summary(chart, &days, &value, first, bad + too_old, &text),
        x_label: label(&chart.x, "Date"),
        y_label: label(&chart.y, "Value"),
        skipped: bad + too_old,
    }
}

/// Each mark's points as `(day, value)`, and how many could not be drawn.
/// A calendar draws days and markers only.
fn days(chart: &Chart) -> (Vec<Vec<(i64, f64)>>, usize) {
    let mut bad = 0;
    let days = (chart.marks.iter())
        .map(|m| match m.geom {
            Geom::Cell | Geom::Dot { .. } => (m.points.iter())
                .filter_map(|&[x, y]| {
                    let finite = x.is_finite() && y.is_finite();
                    bad += usize::from(!finite);
                    finite.then(|| (Time::from_f64(x).day(), y))
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect();
    (days, bad)
}

/// Each day's value: the cells of every day mark, added up.
fn totals(chart: &Chart, days: &[Vec<(i64, f64)>], grid: &Grid) -> Vec<f64> {
    let mut value = vec![0.0; grid.days()];
    for (mark, days) in chart.marks.iter().zip(days) {
        if mark.geom == Geom::Cell {
            for &(day, v) in days.iter().filter(|d| d.0 >= grid.first) {
                value[grid.index(day)] += v;
            }
        }
    }
    value
}

/// A day's shade, from 0 for nothing to 4 for the busiest days.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn level(v: f64, max: f64) -> usize {
    if v > 0.0 && max > 0.0 {
        (v / max * 4.0).ceil().clamp(1.0, 4.0) as usize
    } else {
        0
    }
}

/// Where each day's cell goes.
struct Grid {
    first: i64,
    last: i64,
    /// The Monday of the first week.
    monday: i64,
    left: f64,
    top: f64,
    /// Cell width and height, and the space inside each edge.
    cw: f64,
    ch: f64,
    gap: f64,
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
impl Grid {
    fn new(chart: &Chart, first: i64, last: i64, font: f64, metrics: &dyn TextMetrics) -> Self {
        let monday = first - weekday(first);
        let weeks = ((last - monday) / 7 + 1) as f64;
        let widest = WEEKDAYS
            .iter()
            .map(|d| metrics.width(d))
            .fold(0.0, f64::max);
        let (left, top) = if chart.axes {
            ((widest + 6.0).ceil(), font + 6.0)
        } else {
            (1.0, 1.0)
        };
        let cw = ((f64::from(chart.width) - left - 1.0) / weeks).max(1.0);
        let ch = ((f64::from(chart.height) - top - 1.0) / 7.0).max(1.0);
        let gap = if cw.min(ch) >= 6.0 { 1.0 } else { 0.0 };
        Self {
            first,
            last,
            monday,
            left,
            top,
            cw,
            ch,
            gap,
        }
    }

    fn days(&self) -> usize {
        self.index(self.last) + 1
    }

    fn index(&self, day: i64) -> usize {
        (day - self.first).max(0) as usize
    }

    fn column(&self, day: i64) -> f64 {
        ((day - self.monday) / 7) as f64
    }

    fn cell(&self, day: i64) -> [f64; 4] {
        let x = self.left + self.column(day) * self.cw;
        let y = self.top + weekday(day) as f64 * self.ch;
        [
            x + self.gap,
            y + self.gap,
            x + self.cw - self.gap,
            y + self.ch - self.gap,
        ]
    }

    fn centre(&self, day: i64) -> [f64; 2] {
        let [x0, y0, x1, y1] = self.cell(day);
        [x0.midpoint(x1), y0.midpoint(y1)]
    }

    fn area(&self) -> crate::Rect {
        let right = self.left + (self.column(self.last) + 1.0) * self.cw;
        rect(self.left, self.top, right, self.top + 7.0 * self.ch)
    }

    /// Weekday names down the side and month names along the top.
    fn labels(&self, items: &mut Vec<Item>, font: f64, metrics: &dyn TextMetrics) {
        // Every other weekday when the rows are too short for all seven.
        let every = if self.ch < font + 1.0 { 2 } else { 1 };
        for (row, name) in WEEKDAYS.iter().enumerate().step_by(every) {
            let y = self.top + (row as f64 + 0.5) * self.ch + font * 0.35;
            items.push(Item::text(
                "tl-tick",
                self.left - 6.0,
                y,
                Anchor::End,
                *name,
            ));
        }
        // A month's name sits over the week of its first day.
        let mut clear_from = f64::MIN;
        for day in self.first..=self.last {
            let (year, month, dom) = Time::from_day(day).date();
            // The first, partial month is named only when its next month is three weeks away.
            let starts =
                dom == 1 || (day == self.first && Time::ymd(year, month + 1, 1).day() - day >= 21);
            let x = self.left + self.column(day) * self.cw;
            if starts && x >= clear_from {
                let name = MONTHS[month as usize - 1];
                items.push(Item::text(
                    "tl-tick",
                    x,
                    self.top - 6.0,
                    Anchor::Start,
                    name,
                ));
                clear_from = x + metrics.width(name) + 6.0;
            }
        }
    }
}

/// "Sets: 365 days from Mon 6 Jan 2025 to Sun 4 Jan 2026; 180 above zero, the
/// highest 32 on Mon 3 Mar 2025. Run: 52 days."
fn summary(
    chart: &Chart,
    days: &[Vec<(i64, f64)>],
    value: &[f64],
    first: i64,
    left_out: usize,
    text: &dyn Fn(f64) -> String,
) -> String {
    let mut sentences = Vec::new();
    if value.is_empty() {
        sentences.push("No data.".to_string());
    } else {
        let label = chart.y.as_ref().and_then(|s| s.label.as_deref());
        let lead = label.map_or_else(String::new, |l| format!("{l}: "));
        let last = first.saturating_add_unsigned(value.len() as u64 - 1);
        let range = format!(
            "{lead}{} from {} to {}",
            count(value.len(), "day"),
            date(first),
            date(last)
        );
        let active = value.iter().filter(|v| **v > 0.0).count();
        // The first of the busiest days.
        let busiest = (first..)
            .zip(value)
            .filter(|(_, v)| **v > 0.0)
            .reduce(|a, b| if b.1 > a.1 { b } else { a });
        sentences.push(match busiest {
            Some((day, v)) => format!(
                "{range}; {active} above zero, the highest {} on {}.",
                text(*v),
                date(day)
            ),
            None => format!("{range}; none above zero."),
        });
        for (mark, days) in chart.marks.iter().zip(days) {
            let shown = days.iter().filter(|d| d.0 >= first).count();
            if matches!(mark.geom, Geom::Dot { .. }) && shown > 0 {
                let name = mark.name.as_deref().unwrap_or("Markers");
                sentences.push(format!("{name}: {}.", count(shown, "day")));
            }
        }
    }
    sentences.extend(describe::left_out(left_out, 0));
    sentences.join(" ")
}

/// "Mon 5 Jan 2026".
#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
fn date(day: i64) -> String {
    format!(
        "{} {}",
        WEEKDAYS[weekday(day) as usize],
        Time::from_day(day).day_label()
    )
}
