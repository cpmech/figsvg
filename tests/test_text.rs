mod common;

use common::assert_deterministic;
use figsvg::{Anchor, Axes, Canvas, Color, Stroke, GRAY_TINT, STEEL_BLUE, TERRACOTTA};

#[test]
fn test_text_annotations_boxed_callouts_and_arrows() {
    let svg = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.range(0.0, 10.0, 0.0, 10.0).grid(true);
        ax.plot(&[1.0, 9.0], &[2.0, 8.0]).color(STEEL_BLUE);

        ax.text(5.0, 5.5, r"Midpoint $\alpha = 0.5$")
            .color(TERRACOTTA)
            .font_size(9.0)
            .anchor(Anchor::MiddleBaseline);

        ax.text_axes(0.95, 0.94, "mean = 8.5\nmax = 16")
            .anchor(Anchor::EndTop)
            .font_size(8.2)
            .boxed()
            .box_fill(GRAY_TINT.fill())
            .box_border(Stroke::hairline().with_color(STEEL_BLUE));

        ax.text_axes(0.05, 0.08, "Bottom-left\nnote").anchor(Anchor::StartBottom).boxed();

        ax.annotate_arrow([2.0, 8.0], [4.5, 5.2]).color(Color::BLACK).width(1.1);
        ax.annotate_arrow([8.0, 2.0], [6.0, 4.5]).stroke(Stroke::medium().with_color(TERRACOTTA));

        ax.finish(380.0, 260.0)
    });
    assert!(svg.contains("Midpoint"));
    assert!(svg.contains("mean = 8.5"));
    assert!(svg.contains("max = 16"));
    assert!(svg.contains("Bottom-left"));
}

#[test]
fn test_text_positive_and_negative_rotations() {
    let svg = assert_deterministic(|| {
        let mut canvas = Canvas::new(260.0, 180.0);
        canvas.set_background(Some(Color::WHITE));
        canvas.rich_text_rotated(r"$\sigma_1$ (+45°)", [60.0, 90.0], 45.0, 10.0, Anchor::MiddleBaseline, Color::BLACK);
        canvas.rich_text_rotated(r"$\sigma_2$ (-90°)", [160.0, 90.0], -90.0, 10.0, Anchor::MiddleBaseline, STEEL_BLUE);
        canvas.rich_text_rotated(r"$\sigma_3$ (-35°)", [210.0, 90.0], -35.0, 10.0, Anchor::StartTop, TERRACOTTA);
        canvas.finish()
    });
    assert!(svg.contains("rotate(45 "));
    assert!(svg.contains("rotate(-90 "));
    assert!(svg.contains("rotate(-35 "));
}
