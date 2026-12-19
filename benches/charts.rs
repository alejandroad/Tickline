//! How long a chart takes, from data to finished output.
//!
//! ```text
//! cargo bench
//! ```
//!
//! The target for 0.1: a 100,000-point line drawn to SVG in under 10 ms.

#![allow(
    missing_docs,
    reason = "criterion_group! writes an undocumented public function"
)]

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use tickline::{Chart, Dot, Line, Time};

/// A noisy, rising series of `n` points.
fn series(n: u32) -> Vec<(f64, f64)> {
    (0..n)
        .map(|i| {
            let x = f64::from(i);
            (x, x * 0.01 + (x * 0.37).sin() * 20.0)
        })
        .collect()
}

fn line_svg(c: &mut Criterion) {
    let mut group = c.benchmark_group("line_svg");
    for n in [1_000, 10_000, 100_000, 1_000_000] {
        let data = series(n);
        group.throughput(Throughput::Elements(n.into()));
        group.bench_with_input(BenchmarkId::from_parameter(n), &data, |b, data| {
            b.iter(|| Chart::new().mark(Line::new(data)).to_svg());
        });
    }
    group.finish();
}

fn dot_svg(c: &mut Criterion) {
    let mut group = c.benchmark_group("dot_svg");
    group.sample_size(10);
    for n in [1_000, 10_000, 100_000, 1_000_000] {
        let data = series(n);
        group.throughput(Throughput::Elements(n.into()));
        group.bench_with_input(BenchmarkId::from_parameter(n), &data, |b, data| {
            b.iter(|| Chart::new().mark(Dot::new(data)).to_svg());
        });
    }
    group.finish();
}

fn calendar_svg(c: &mut Criterion) {
    let days: Vec<(Time, u32)> = (0..365)
        .filter(|d| d % 3 != 0)
        .map(|d| (Time::ymd(2026, 1, 1 + d), d * 7 % 17))
        .collect();
    c.bench_function("calendar_svg/365", |b| {
        b.iter(|| Chart::calendar(&days).to_svg());
    });
}

/// What a host sends to a renderer elsewhere, such as `@tickline/dom`.
fn line_json(c: &mut Criterion) {
    let mut group = c.benchmark_group("line_json");
    for n in [1_000, 100_000] {
        let data = series(n);
        group.throughput(Throughput::Elements(n.into()));
        group.bench_with_input(BenchmarkId::from_parameter(n), &data, |b, data| {
            b.iter(|| Chart::new().mark(Line::new(data)).to_json());
        });
    }
    group.finish();
}

criterion_group!(benches, line_svg, dot_svg, calendar_svg, line_json);
criterion_main!(benches);
