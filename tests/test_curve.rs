mod common;

use common::assert_deterministic;
use figsvg::{Axes, Color, LegendPos, LinePlot, LineStyle, Marker, RayEndpoint, FOREST, OCHRE, PLUM, STEEL_BLUE, TERRACOTTA};

#[test]
fn test_curve_styles_markers_and_rays() {
    let svg = assert_deterministic(|| {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        let y = [1.0, 1.414, 1.732, 2.0, 2.236, 2.449, 2.646, 2.828, 3.0, 3.162];
        let y2 = [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 3.5, 3.5, 3.5, 3.5];

        let mut ax = Axes::new();
        let mut c1 = LinePlot::new(&x, &y);
        c1.label("dashed+markers")
            .color_str("#cd0000")
            .alpha(0.7)
            .dashed()
            .width(2.0)
            .marker(Marker::Diamond)
            .marker_size(7.0)
            .marker_every(2)
            .marker_fill(STEEL_BLUE)
            .marker_edge_color(OCHRE)
            .marker_edge_width(1.2);
        ax.add_line(c1);

        ax.scatter(&x, &y2)
            .label("hollow scatter")
            .color(FOREST)
            .marker(Marker::Circle)
            .marker_hollow(true)
            .marker_size(6.5);

        ax.plot(&x, &x)
            .label("dash-dot")
            .color(PLUM)
            .dash_dot()
            .marker(Marker::TriangleUp)
            .marker_count(4);

        // Exercise all four RayEndpoint variants.
        ax.ray(2.0, 0.0, RayEndpoint::Coords(8.0, 0.5))
            .color(OCHRE)
            .width(1.1)
            .label("ray coords");
        ax.ray(2.0, 0.0, RayEndpoint::Slope(0.2)).color(TERRACOTTA).dotted();
        ax.ray(2.0, 0.0, RayEndpoint::Horizontal).color(STEEL_BLUE).dashed();
        ax.ray(2.0, 0.0, RayEndpoint::Vertical).color(Color::BLACK).solid();

        ax.grid_labels_legend("$x$", "$y$");
        ax.finish(420.0, 280.0)
    });
    assert!(svg.contains("<polyline "));
    assert!(svg.contains("stroke-dasharray="));
    assert!(svg.contains("dashed+markers"));
    assert!(svg.contains("hollow scatter"));
}

#[test]
fn test_curve_all_marker_shapes_unclipped_and_nan_gaps() {
    let svg = assert_deterministic(|| {
        let mut ax = Axes::new();
        let shapes = [
            Marker::Circle,
            Marker::Square,
            Marker::TriangleUp,
            Marker::TriangleDown,
            Marker::Diamond,
            Marker::Plus,
            Marker::Cross,
        ];
        for (i, &shape) in shapes.iter().enumerate() {
            let y0 = i as f64 + 1.0;
            ax.plot(&[0.0, 1.0, 2.0], &[y0, y0 + 0.3, y0])
                .marker(shape)
                .marker_hollow(i % 2 == 1)
                .stop_clip(i == 0)
                .style(if i % 2 == 0 { LineStyle::Solid } else { LineStyle::Dotted });
        }
        // NaN gap splits polyline into two segments.
        ax.plot(&[0.0, 0.5, 1.0, 1.5, 2.0], &[0.2, 0.4, f64::NAN, 0.4, 0.2]).color(TERRACOTTA);
        ax.cross(1.0, 4.0);
        ax.hline(0.0).dashed().color(Color::BLACK);
        ax.vline(1.0).dotted().color(Color::BLACK);
        ax.legend(LegendPos::Best);
        ax.finish(380.0, 260.0)
    });
    assert!(svg.contains("<circle "));
    assert!(svg.contains("<polygon "));
    assert!(svg.contains("<rect "));
}
