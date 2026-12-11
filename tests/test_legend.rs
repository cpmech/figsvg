mod common;

use common::assert_deterministic;
use figsvg::{Axes, Color, LegendPos, Marker, Stroke, FOREST, STEEL_BLUE, TERRACOTTA};

#[test]
fn test_legend_outside_top_multicolumn_frameless() {
    let svg = assert_deterministic(|| {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        let y = [1.0, 1.414, 1.732, 2.0, 2.236, 2.449, 2.645, 2.828, 3.0, 3.162];
        let y2 = [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 3.5, 3.5, 3.5, 3.5];

        let mut ax = Axes::new();
        ax.plot(&x, &y).color(STEEL_BLUE).label("my-curve");
        ax.plot(&x, &y2).color(TERRACOTTA).dashed().label("another-curve");
        ax.legend(LegendPos::OutsideTop).font_size(9.5).handle_len(22.0).num_col(2).frame(false);
        ax.finish(380.0, 260.0)
    });
    assert!(svg.contains("my-curve"));
    assert!(svg.contains("another-curve"));
}

#[test]
fn test_legend_all_positions_and_custom_styling() {
    let positions = [
        LegendPos::Best,
        LegendPos::UpperRight,
        LegendPos::UpperLeft,
        LegendPos::LowerRight,
        LegendPos::LowerLeft,
        LegendPos::OutsideTop,
        LegendPos::OutsideBottom,
        LegendPos::OutsideRight,
    ];
    for pos in positions {
        let svg = assert_deterministic(|| {
            let mut ax = Axes::new();
            ax.plot(&[0.0, 1.0, 2.0], &[0.0, 1.0, 2.0])
                .color(STEEL_BLUE)
                .marker(Marker::Circle)
                .label("line");
            ax.scatter(&[0.5, 1.5], &[1.2, 0.4])
                .color(TERRACOTTA)
                .marker(Marker::Diamond)
                .label("scatter");
            ax.hline(1.0).color(FOREST).dashed().label("ref");
            ax.legend(pos)
                .title("Series")
                .background(Color::WHITE.fill_alpha(0.9))
                .border(Stroke::hairline().with_color(Color::BLACK));
            ax.finish(400.0, 260.0)
        });
        assert!(svg.contains("Series"));
        assert!(svg.contains("line"));
        assert!(svg.contains("scatter"));
        assert!(svg.contains("ref"));
    }
}
