mod common;

use common::assert_deterministic;
use figsvg::{linspace, Axes, Color, FillBetween, LegendPos, STEEL_BLUE, TERRACOTTA};

#[test]
fn test_fill_between_two_curves() {
    let svg = assert_deterministic(|| {
        let x = linspace(-1.0, 2.0, 21);
        let y1: Vec<f64> = x.iter().map(|&v| v * v).collect();
        let y2: Vec<f64> = x.to_vec();
        let mut ax = Axes::new();
        let mut fb = FillBetween::new(&x, &y1, Some(&y2));
        fb.color(STEEL_BLUE).alpha(0.3).label("between");
        ax.add_fill_between(fb);
        ax.legend(LegendPos::UpperLeft);
        ax.finish(340.0, 220.0)
    });
    assert!(svg.contains("<polygon "));
    assert!(svg.contains("fill-opacity=\"0.3\""));
    assert!(svg.contains("between"));
}

#[test]
fn test_fill_between_crossing_where_interpolation() {
    let svg = assert_deterministic(|| {
        let x = linspace(-1.0, 2.0, 21);
        let y1: Vec<f64> = x.iter().map(|&v| v * v).collect();
        let y2: Vec<f64> = x.to_vec();
        let mut ax = Axes::new();
        ax.fill_between(&x, &y1, Some(&y2))
            .color(Color::new(0xff, 0xaa, 0xbb))
            .alpha(0.6)
            .where_fn(|_, a, b| a >= b)
            .label("$y_1 \\ge y_2$");
        ax.fill_between(&x, &y1, Some(&y2))
            .color(Color::new(0xc1, 0xe3, 0xff))
            .alpha(0.6)
            .where_fn(|_, a, b| b >= a)
            .label("$y_2 \\ge y_1$");
        ax.legend(LegendPos::UpperLeft);
        ax.finish(360.0, 240.0)
    });
    // `x^2 >= x` has two disconnected intervals ([-1, 0] and [1, 2]); `x >= x^2` has one ([0, 1]).
    assert!(svg.matches("<polygon ").count() >= 3);
    assert!(svg.contains("#ffaabb"));
    assert!(svg.contains("#c1e3ff"));
}

#[test]
fn test_fill_between_to_zero_with_curve_and_threshold() {
    let svg = assert_deterministic(|| {
        let x = linspace(-1.0, 2.0, 21);
        let y: Vec<f64> = x.iter().map(|&v| v * v).collect();
        let mut ax = Axes::new();
        ax.plot(&x, &y).color(Color::BLACK).label("$y = x^2$");
        ax.fill_between(&x, &y, None)
            .color(TERRACOTTA)
            .alpha(0.45)
            .where_fn(|_, y1, _| y1 >= 0.5)
            .label("$y \\ge 0.5$");
        ax.legend(LegendPos::UpperLeft);
        ax.finish(340.0, 220.0)
    });
    assert!(svg.contains("<polyline "));
    assert!(svg.matches("<polygon ").count() >= 2);
}
