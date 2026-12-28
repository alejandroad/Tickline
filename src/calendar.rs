//! Lays out a calendar: a cell per day, in columns of Monday weeks.

use crate::chart::Chart;
use crate::describe::{self, count};
use crate::header::{self, Series, paint};
use crate::mark::Geom;
use crate::scene::{Anchor, Datum, Item, Paint, Scene, Shape, Type, class, rect, units};
use crate::text::TextMetrics;
use crate::time::{MONTHS, Time, WEEKDAYS, weekday};

/// About five years. Older days are left out: their cells would be too
/// small to see.
const MAX_DAYS: i64 = 1830;

/// A mark's day: the day, its value, and its place in the mark's data.
type Day = (i64, f64, usize);

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn build(chart: &Chart, metrics: &dyn TextMetrics) -> Scene {
    let size = metrics.size().max(1);
    let series = Series::new(&chart.marks);
    let (days, bad) = days(chart);
    let all = || days.iter().flatten().map(|d| d.0);
    let last = all().max().unwrap_or(0);
    let first = all().min().unwrap_or(0).max(last - MAX_DAYS + 1);
    let too_old = all().filter(|d| *d < first).count();
    let empty = all().next().is_none();

    let mut items = Vec::new();
    let header = header::draw(chart, &series, metrics, &mut items);
    let grid = Grid::new(chart, [first, last], header, metrics);
    let mut value = Vec::new();
    if !empty {
        value = totals(&days[0], &grid);
    }
    let max = value.iter().copied().fold(0.0, f64::max);
    // Every number here has the decimals that suit the busiest day.
    let detail = chart.y.style.detail(&[max]);
    let text = |v: f64| chart.y.write(v, detail);
    if chart.axes && !empty {
        grid.labels(&mut items, f64::from(chart.width), metrics);
        if max > 0.0 {
            key(&mut items, chart, &grid, [text(0.0), text(max)], metrics);
        }
    }

    let mut points = Vec::new();
    let mut point = |day: i64, series: usize, v: f64, row: usize| {
        let [x, y] = grid.centre(day);
        points.push(Datum {
            x: units(x),
            y: units(y),
            series,
            row,
            x_text: date(day),
            y_text: text(v),
        });
    };
    let steps = chart.theme.levels.len();
    for (row, (day, &v)) in (first..).zip(&value).enumerate() {
        let level = level(v, max, steps);
        let class = format!("tl-cell tl-level-{level}");
        items.push(Item::filled(class, grid.cell(day), Paint::Level(level)));
        point(day, 0, v, row);
    }
    for ((mark, days), of) in chart.marks.iter().zip(&days).zip(&series.of) {
        let (Geom::Dot { symbol, radius }, Some(of)) = (mark.geom, *of) else {
            continue;
        };
        // Small enough that the day's shade still shows around it.
        let radius = radius.min(grid.size * 0.28).max(1.0);
        let class = class("dot", Some(of), &mark.class);
        for &(day, v, row) in days.iter().filter(|d| d.0 >= first) {
            let shape = symbol.shape(grid.centre(day), radius + 0.5);
            let item = Item::filled(class.as_str(), shape, paint(mark, of));
            items.push(item.outlined(Paint::Surface, 1.0));
            point(day, of, v, row);
        }
    }
    if empty {
        let middle = grid.top.midpoint(f64::from(chart.height));
        header::no_data(&mut items, [f64::from(chart.width) / 2.0, middle], size);
    }
    points.sort_by_key(|d| (d.x, d.y));
    header::whole_labels(&mut items, chart, metrics);

    // A long calendar has small cells, and needs less than its full height.
    let below = if chart.axes {
        f64::from(size) + 10.0
    } else {
        0.0
    };
    let height = match grid.bottom() + below {
        used if !empty && used < f64::from(chart.height) => used.ceil() as u32,
        _ => chart.height,
    };

    let or = |label: &str, other: &str| if label.is_empty() { other } else { label }.to_string();
    Scene {
        width: chart.width.max(1),
        height: height.max(1),
        font_size: size,
        font_family: metrics.family().to_string(),
        theme: chart.theme.clone(),
        plot: grid.area(),
        items,
        points,
        horizontal: false,
        title: chart.heading(),
        summary: summary(chart, &days, &value, first, bad + too_old, &text),
        series: series.names,
        x_label: or(&chart.x.label, "Date"),
        y_label: or(&chart.y.label, "Value"),
        skipped: bad + too_old,
    }
}

/// Each mark's days, and how many points could not be drawn. A calendar draws
/// days and markers only, and only on dates.
fn days(chart: &Chart) -> (Vec<Vec<Day>>, usize) {
    let mut bad = 0;
    let days = (chart.marks.iter())
        .map(|m| {
            let drawn = matches!(m.geom, Geom::Cell | Geom::Dot { .. }) && m.data.columns[0].time;
            let days: Vec<Day> = (m.data.points.iter().enumerate())
                .filter(|(_, p)| drawn && p[0].is_finite() && p[1].is_finite())
                .map(|(row, &[x, y])| (Time::from_f64(x).day(), y, row))
                .collect();
            // A gap is not an error, and nor is a rule that was not set.
            let gaps = if drawn || m.is_rule() {
                m.data.missing
            } else {
                0
            };
            bad += m.data.points.len() - days.len() - gaps;
            days
        })
        .collect();
    (days, bad)
}

/// Each day's value, added up.
fn totals(days: &[Day], grid: &Grid) -> Vec<f64> {
    let mut value = vec![0.0; grid.index(grid.last) + 1];
    for &(day, v, _) in days.iter().filter(|d| d.0 >= grid.first) {
        value[grid.index(day)] += v;
    }
    value
}

/// A day's shade, from 0 for nothing to the last for the busiest days.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn level(v: f64, max: f64, steps: usize) -> usize {
    let top = steps.saturating_sub(1).max(1) as f64;
    if v > 0.0 && max > 0.0 {
        (v / max * top).ceil().clamp(1.0, top) as usize
    } else {
        0
    }
}

/// What the shades mean: nothing on the left, the busiest day on the right.
fn key(
    items: &mut Vec<Item>,
    chart: &Chart,
    grid: &Grid,
    [low, high]: [String; 2],
    metrics: &dyn TextMetrics,
) {
    const CELL: f64 = 10.0;
    let font = f64::from(metrics.size());
    let style = Type::plain("tl-tick", metrics.size());
    let steps = u32::try_from(chart.theme.levels.len()).unwrap_or(0);
    let shades = f64::from(steps) * (CELL + 2.0) - 2.0;
    let (low_w, high_w) = (metrics.width(&low), metrics.width(&high));
    let width = low_w + 6.0 + shades + 6.0 + high_w;
    let end = grid.right().max(grid.left + width);
    let base = grid.bottom() + 8.0 + font * 0.8;
    if end > f64::from(chart.width) || base > f64::from(chart.height) {
        return;
    }
    let left = end - width;
    items.push(style.at(left, base, Anchor::Start, low, Paint::Muted));
    items.push(style.at(end, base, Anchor::End, high, Paint::Muted));
    let middle = base - font * 0.35;
    for step in 0..steps {
        let x = left + low_w + 6.0 + f64::from(step) * (CELL + 2.0);
        let rect = rect(x, middle - CELL / 2.0, x + CELL, middle + CELL / 2.0);
        let radii = [250; 4];
        let class = format!("tl-key tl-level-{step}");
        items.push(Item::filled(
            class,
            Shape::Rect { rect, radii },
            Paint::Level(step as usize),
        ));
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
    /// The width and height of a cell with the space around it.
    size: f64,
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
impl Grid {
    fn new(chart: &Chart, [first, last]: [i64; 2], header: f64, metrics: &dyn TextMetrics) -> Self {
        let monday = first - weekday(first);
        let weeks = ((last - monday) / 7 + 1) as f64;
        let font = f64::from(metrics.size().max(1));
        let widest = (WEEKDAYS.iter().map(|d| metrics.width(d))).fold(0.0, f64::max);
        let (left, top, below) = if chart.axes {
            ((widest + 8.0).ceil(), header + font + 6.0, font + 10.0)
        } else {
            (0.0, header, 0.0)
        };
        let across = (f64::from(chart.width) - left) / weeks;
        let down = (f64::from(chart.height) - top - below) / 7.0;
        Self {
            first,
            last,
            monday,
            left,
            top,
            size: across.min(down).max(1.0),
        }
    }

    fn index(&self, day: i64) -> usize {
        (day - self.first).max(0) as usize
    }

    fn column(&self, day: i64) -> f64 {
        ((day - self.monday) / 7) as f64
    }

    /// The top left of a day's cell.
    fn corner(&self, day: i64) -> [f64; 2] {
        [
            self.left + self.column(day) * self.size,
            self.top + weekday(day) as f64 * self.size,
        ]
    }

    fn cell(&self, day: i64) -> Shape {
        let [x, y] = self.corner(day);
        // Space between the days, unless they are too small to spare it.
        let side = self.size - (self.size * 0.18).min(3.0);
        let rect = rect(x, y, x + side, y + side);
        let radii = [units((side * 0.22).min(4.0)); 4];
        Shape::Rect { rect, radii }
    }

    fn centre(&self, day: i64) -> [f64; 2] {
        let half = (self.size - (self.size * 0.18).min(3.0)) / 2.0;
        self.corner(day).map(|v| v + half)
    }

    fn right(&self) -> f64 {
        self.left + (self.column(self.last) + 1.0) * self.size
    }

    fn bottom(&self) -> f64 {
        self.top + 7.0 * self.size
    }

    fn area(&self) -> crate::Rect {
        rect(self.left, self.top, self.right(), self.bottom())
    }

    /// Weekday names down the side and month names along the top.
    fn labels(&self, items: &mut Vec<Item>, width: f64, metrics: &dyn TextMetrics) {
        let font = f64::from(metrics.size().max(1));
        let style = Type::plain("tl-tick", metrics.size().max(1));
        // Fewer weekdays when the rows are too short for all seven.
        let every = ((font + 3.0) / self.size).ceil().clamp(1.0, 7.0) as usize;
        for (row, name) in WEEKDAYS.iter().enumerate().step_by(every) {
            let y = self.centre(self.monday)[1] + row as f64 * self.size + font * 0.35;
            items.push(style.at(self.left - 8.0, y, Anchor::End, *name, Paint::Muted));
        }
        // A month's name sits over the week of its first day. Across several
        // years, January is named by its year.
        let year_of = |day: i64| Time::from_day(day).date().0;
        let years = year_of(self.first) != year_of(self.last);
        let mut clear_from = f64::MIN;
        for day in self.first..=self.last {
            let (year, month, dom) = Time::from_day(day).date();
            // The first, partial month is named only when its next month is three weeks away.
            let starts =
                dom == 1 || (day == self.first && Time::ymd(year, month + 1, 1).day() - day >= 21);
            let x = self.corner(day)[0];
            if starts && x >= clear_from {
                let name = match month {
                    1 if years => year.to_string(),
                    _ => MONTHS[month as usize - 1].to_string(),
                };
                let end = x + metrics.width(&name);
                // Leave room for the next year's name.
                let next = Time::ymd(year + 1, 1, 1).day();
                let clear = month == 1 || next > self.last || end + 6.0 <= self.corner(next)[0];
                if end <= width && clear {
                    items.push(style.at(x, self.top - 6.0, Anchor::Start, name, Paint::Muted));
                    clear_from = end + 6.0;
                }
            }
        }
    }
}

/// "Sets: 365 days from Mon 6 Jan 2025 to Sun 4 Jan 2026; 180 above zero, the
/// highest 32 on Mon 3 Mar 2025. Run: 52 days."
fn summary(
    chart: &Chart,
    days: &[Vec<Day>],
    value: &[f64],
    first: i64,
    left_out: usize,
    text: &dyn Fn(f64) -> String,
) -> String {
    let mut sentences = Vec::new();
    if value.is_empty() {
        sentences.push("No data.".to_string());
    } else {
        let label = &chart.y.label;
        let lead = if label.is_empty() {
            String::new()
        } else {
            format!("{label}: ")
        };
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
                let name = if mark.name.is_empty() {
                    "Markers"
                } else {
                    &mark.name
                };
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
