mod common;

use common::assert_deterministic;
use figsvg::{Anchor, Color, Figure, Stroke, FOREST, STEEL_BLUE, TERRACOTTA};

#[test]
fn test_subplot_uniform_and_gridspec_spans() {
    let svg = assert_deterministic(|| {
        let x = [1.0, 2.0, 3.0, 4.0];
        let y = [1.0, 1.414, 1.732, 2.0];
        let z = [1.0, 4.0, 9.0, 16.0];

        let mut fig = Figure::new(540.0, 420.0);
        fig.grid(3, 2)
            .col_ratios(&[1.3, 1.0])
            .row_ratios(&[1.2, 1.0, 1.0])
            .gaps(12.0, 14.0)
            .padding(10.0)
            .title("GridSpec Layout with Ratios")
            .panel_letters(true)
            .background(Some(Color::WHITE));

        fig.axes_span(0..2, 0..1)
            .title("Tall Left")
            .labels("$x$", "$\\sqrt{x}$")
            .plot(&x, &y)
            .color(STEEL_BLUE);

        fig.axes_span(0..1, 1..2).title("Top Right").plot(&x, &z).color(TERRACOTTA);

        fig.axes_span(1..2, 1..2).title("Mid Right").plot(&x, &y).color(FOREST);

        fig.axes_span(2..3, 0..2).title("Full Bottom Span").labels("$x$", "$y$").plot(&x, &z);

        fig.overlay(|canvas| {
            canvas.line([10.0, 412.0], [530.0, 412.0], &Stroke::hairline());
            canvas.text("footer", [270.0, 418.0], 8.0, Anchor::MiddleBaseline, Color::BLACK);
        });

        fig.finish()
    });
    assert_eq!(svg.matches("<clipPath ").count(), 4);
    for expected in ["GridSpec Layout with Ratios", "(a)", "(b)", "(c)", "(d)", "footer"] {
        assert!(svg.contains(expected), "missing `{expected}`");
    }
}

#[test]
fn test_subplot_row_major_helper() {
    let svg = assert_deterministic(|| {
        let mut fig = Figure::new(500.0, 220.0);
        fig.grid(1, 2);
        fig.subplot(0).plot(&[0.0, 1.0], &[0.0, 1.0]);
        fig.subplot(1).plot(&[0.0, 1.0], &[1.0, 0.0]);
        fig.finish()
    });
    assert_eq!(svg.matches("<clipPath ").count(), 2);
}
