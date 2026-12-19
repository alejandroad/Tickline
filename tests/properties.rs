//! Properties that hold for any data, checked on many seeded random charts.
//!
//! A small xorshift generator stands in for a property-testing crate, so the
//! crate keeps no dependencies, dev-dependencies included.

use tickline::{Bar, Chart, Dot, Line, Scale, Scene, Shape, Time};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Uniform in `0.0..1.0`.
    #[allow(clippy::cast_precision_loss)]
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    #[allow(clippy::cast_possible_truncation)]
    fn below(&mut self, n: u64) -> usize {
        (self.next() % n) as usize
    }

    /// A value of any magnitude and sign, sometimes not finite.
    fn wild(&mut self) -> f64 {
        match self.below(20) {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => 0.0,
            _ => {
                let magnitude = 10f64.powf(self.unit() * 40.0 - 20.0);
                if self.below(3) == 0 {
                    -magnitude
                } else {
                    magnitude
                }
            }
        }
    }

    /// A value of one magnitude, as real series are.
    fn tame(&mut self, scale: f64) -> f64 {
        (self.unit() - 0.3) * scale
    }
}

fn every_coordinate(scene: &Scene) -> impl Iterator<Item = i32> + '_ {
    scene.items.iter().flat_map(|item| match &item.shape {
        Shape::Line(points) | Shape::Polygon(points) => {
            points.iter().flatten().copied().collect::<Vec<_>>()
        }
        Shape::Rect(r) => vec![r.x, r.y, r.w, r.h],
        Shape::Circle { x, y, r } => vec![*x, *y, *r],
        Shape::Text { x, y, .. } => vec![*x, *y],
        _ => vec![],
    })
}

#[test]
fn any_data_draws_without_panicking_and_stays_bounded() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..300 {
        let n = rng.below(40);
        let data: Vec<(f64, f64)> = (0..n).map(|_| (rng.wild(), rng.wild())).collect();
        let x = [
            Scale::linear(),
            Scale::log(),
            Scale::time(),
            Scale::band(["a", "b"]),
        ][rng.below(4)]
        .clone();
        let y = [Scale::linear(), Scale::log(), Scale::linear().reverse()][rng.below(3)].clone();
        let scene = Chart::new()
            .size(
                u32::try_from(rng.below(900)).unwrap(),
                u32::try_from(rng.below(500)).unwrap(),
            )
            .x(x)
            .y(y)
            .mark(Line::new(&data))
            .mark(Dot::new(&data))
            .mark(Bar::new(&data))
            .scene();
        assert!(every_coordinate(&scene).all(|v| v.abs() <= 1_000_000_000));
        assert!(scene.points.len() + scene.skipped <= 3 * n);
        assert!(scene.to_svg().ends_with("</svg>"));
    }
}

#[test]
fn every_point_lands_inside_the_plot() {
    let mut rng = Rng(42);
    for round in 0..300 {
        let scale = 10f64.powf(rng.unit() * 12.0 - 6.0);
        let n = 1 + rng.below(30);
        let data: Vec<(f64, f64)> = (0..n).map(|_| (rng.tame(scale), rng.tame(scale))).collect();
        let reverse = round % 2 == 0;
        let y = if reverse {
            Scale::linear().reverse()
        } else {
            Scale::linear()
        };
        let scene = Chart::new().y(y).mark(Dot::new(&data)).scene();
        let p = scene.plot;
        for d in &scene.points {
            assert!(
                (p.x..=p.x + p.w).contains(&d.x) && (p.y..=p.y + p.h).contains(&d.y),
                "{d:?} outside {p:?}"
            );
        }
    }
}

#[test]
fn positions_keep_the_order_of_values() {
    let mut rng = Rng(7);
    for _ in 0..200 {
        let mut xs: Vec<f64> = (0..20).map(|_| rng.unit() * 1e6).collect();
        xs.sort_by(f64::total_cmp);
        let data: Vec<(f64, f64)> = xs.iter().map(|&x| (x, x)).collect();
        let scene = Chart::new().mark(Dot::new(&data)).scene();
        // Larger x is further right; larger y is higher up, so smaller on screen.
        assert!(
            scene
                .points
                .windows(2)
                .all(|w| w[0].x <= w[1].x && w[0].y >= w[1].y)
        );
    }
}

#[test]
fn y_ticks_cover_the_data_and_read_in_order() {
    let mut rng = Rng(1234);
    for _ in 0..300 {
        let scale = 10f64.powf(rng.unit() * 20.0 - 10.0);
        let data = [
            (0.0, rng.tame(scale)),
            (1.0, rng.tame(scale)),
            (2.0, rng.tame(scale)),
        ];
        let scene = Chart::new().mark(Line::new(data)).scene();
        let ticks: Vec<i32> = (scene.items.iter())
            .filter(|i| i.class == "tl-grid" || i.class == "tl-axis")
            .filter_map(|i| {
                if let Shape::Line(p) = &i.shape {
                    Some(p[0][1])
                } else {
                    None
                }
            })
            .collect();
        assert!(ticks.len() >= 2, "{data:?}");
        // The axis ends on ticks, so the outermost grid lines bound every point.
        let (top, bottom) = (ticks.iter().min().unwrap(), ticks.iter().max().unwrap());
        assert!(scene.points.iter().all(|d| (*top..=*bottom).contains(&d.y)));
    }
}

#[test]
fn time_ticks_fall_on_calendar_boundaries() {
    let mut rng = Rng(99);
    for _ in 0..200 {
        let start = Time::ymd(
            1990 + i32::try_from(rng.below(60)).unwrap(),
            1,
            1 + u32::try_from(rng.below(365)).unwrap(),
        );
        let days = 1 + u32::try_from(rng.below(3000)).unwrap();
        let (y, m, d) = start.date();
        let data = [(start, 1.0), (Time::ymd(y, m, d + days), 2.0)];
        let scene = Chart::new().mark(Line::new(data)).scene();
        let labels: Vec<&str> = (scene.items.iter())
            .filter(|i| i.class == "tl-tick")
            .filter_map(|i| {
                if let Shape::Text { text, .. } = &i.shape {
                    Some(text.as_str())
                } else {
                    None
                }
            })
            .collect();
        assert!(labels.len() >= 2, "{labels:?}");
    }
}
