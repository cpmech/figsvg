mod common;

use common::assert_deterministic;
use figsvg::{
    flow_node, Axes, BarPlot, Canvas, Color, Colormap, FillBetween, FlowStyle, FrameSpines, LegendPos, LinePlot, LineStyle, Marker, Stroke,
    Transform, FOREST, FOREST_TINT, OCHRE, STEEL_BLUE, TERRACOTTA,
};

#[test]
fn test_canvas_transform_groups_and_diagram_tinted_helpers() {
    let svg = assert_deterministic(|| {
        let mut c = Canvas::new(300.0, 200.0);
        // Exercise Transform::translate_rotate_scale, rotate, scale, and begin_group/end_group.
        c.begin_group(Some("layer-a"));
        c.group(
            Some(Transform::translate_rotate_scale(150.0, 100.0, 15.0, 0.0, 0.0, 1.2)),
            None,
            |inner| {
                inner.line([-20.0, 0.0], [20.0, 0.0], &Stroke::medium().with_style(LineStyle::Pair(6.0, 2.0)));
                inner.line(
                    [0.0, -20.0],
                    [0.0, 20.0],
                    &Stroke::medium().with_style(LineStyle::Quad(6.0, 2.0, 2.0, 2.0)),
                );
            },
        );
        c.group(Some(Transform::rotate(30.0, 50.0, 50.0)), None, |inner| {
            inner.line([40.0, 50.0], [60.0, 50.0], &Stroke::hairline());
        });
        c.group(Some(Transform::scale(1.0)), None, |inner| {
            inner.line([10.0, 10.0], [20.0, 10.0], &Stroke::hairline());
        });
        c.end_group();

        // Exercise FlowStyle::tinted.
        let style = FlowStyle::tinted(FOREST_TINT, FOREST);
        flow_node(&mut c, [150.0, 150.0], 90.0, 26.0, "Tinted", &style);
        c.finish()
    });
    assert!(svg.contains("id=\"layer-a\""));
    assert!(svg.contains("rotate(15 0 0)"));
    assert!(svg.contains("Tinted"));
}

#[test]
fn test_axes_bar_contour_series_and_style_builder_methods() {
    // Style parsers & validation helpers.
    assert!(Color::parse("#123456").is_ok());
    assert!(Color::parse("#abc").is_ok());
    assert!(Color::parse("steel_blue").is_ok());
    assert!(Color::parse("not-a-color").is_err());
    assert!(LineStyle::parse("-").is_ok());
    assert!(LineStyle::parse("--").is_ok());
    assert!(LineStyle::parse(":").is_ok());
    assert!(LineStyle::parse("-.").is_ok());
    assert!(LineStyle::parse("???").is_err());
    assert!(Marker::parse("o").is_ok());
    assert!(Marker::parse("none").is_ok());
    assert!(Marker::parse("???").is_err());
    assert!(Colormap::parse("viridis").is_ok());
    assert!(Colormap::parse("???").is_err());
    assert_eq!(
        FrameSpines::none(),
        FrameSpines {
            left: false,
            right: false,
            bottom: false,
            top: false,
        }
    );

    // Exercise Axes::grid_and_labels, margins, grid_stroke, ticks_y_pi, no_legend,
    // BarPlot::from_categories, ContourPlot::line_color, LinePlot::no_line, FillBetween::interpolate.
    let svg = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.grid_and_labels("$x$", "$y$")
            .margins(0.08, 0.08)
            .grid_stroke(Stroke::hairline().with_color(Color::new(0xdd, 0xdd, 0xdd)))
            .ticks_y_pi(Some(2));

        let mut lp = LinePlot::new(&[0.0, 1.0, 2.0], &[0.5, 1.5, 2.5]);
        lp.no_line().marker(Marker::Circle).color(STEEL_BLUE).label("pts");
        ax.add_line(lp);

        let mut fb = FillBetween::new(&[0.0, 1.0, 2.0], &[0.2, 1.8, 0.4], Some(&[1.0, 1.0, 1.0]));
        fb.interpolate(true).color(TERRACOTTA).alpha(0.25).where_fn(|_, a, b| a >= b);
        ax.add_fill_between(fb);

        ax.legend(LegendPos::UpperRight);
        ax.no_legend();
        ax.finish(360.0, 240.0)
    });
    assert!(svg.contains("π"));

    let svg_bar = assert_deterministic(|| {
        let mut ax = Axes::new();
        let mut bp = BarPlot::from_categories(&["X", "Y"], &[3.0, 5.0]);
        bp.errors(&[0.5, 0.8]).color(OCHRE);
        ax.add_bar(bp);
        ax.finish(320.0, 220.0)
    });
    assert!(svg_bar.contains(">X</text>"));

    let svg_contour = assert_deterministic(|| {
        let mut ax = Axes::new();
        let xs = [0.0, 1.0, 2.0];
        let ys = [0.0, 1.0, 2.0];
        let zs = [0.0, 1.0, 2.0, 1.0, 2.0, 3.0, 2.0, 3.0, 4.0];
        ax.contour(&xs, &ys, &zs)
            .filled(false)
            .lines(true)
            .line_color(Color::new(0x11, 0x22, 0x33))
            .colorbar(false);
        ax.finish(320.0, 220.0)
    });
    assert!(svg_contour.contains("#112233"));
}
