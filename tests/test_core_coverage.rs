mod common;

use common::assert_deterministic;
use figsvg::{
    draw_mesh_2d, draw_mesh_2d_data, flow_arrow, flow_connect, flow_group_box, flow_node, Anchor, Axes, Canvas, Color, Fill, FlowShape, FlowStyle,
    Label, LineStyle, Marker, MarkerStyle, MeshStyle, PathBuilder, Rect, Stroke, Transform,
};

#[test]
fn test_style_parsers_aliases_and_validation_guards() {
    // All named color aliases and uppercase hex + invalid hex digits.
    for name in [
        "k",
        "white",
        "w",
        "steelblue",
        "slate",
        "crimson",
        "gray_light",
        "red",
        "r",
        "blue",
        "b",
        "green",
        "g",
        "gray",
        "grey",
        "orange",
        "purple",
        "cyan",
        "c",
        "magenta",
        "m",
        "yellow",
        "y",
        "navy",
        "teal",
        "brown",
        "  RED  ",
        "#ABCDEF",
        "#ABC",
    ] {
        assert!(Color::parse(name).is_ok(), "color `{name}` should parse");
    }
    assert!(Color::parse("#ggg").is_err());
    assert!(Color::parse("#12345z").is_err());

    // Fill::new clamping/NaN and From<Color>.
    assert_eq!(Fill::new(Color::BLACK, f64::NAN).opacity, 1.0);
    assert_eq!(Fill::new(Color::BLACK, -0.5).opacity, 0.0);
    assert_eq!(Fill::new(Color::BLACK, 1.5).opacity, 1.0);
    assert_eq!(Fill::from(Color::BLACK), Fill::solid(Color::BLACK));

    // LineStyle word aliases.
    for ls in ["solid", "dashed", "dotted", "dashdot", "dash-dot"] {
        assert!(LineStyle::parse(ls).is_ok(), "line style `{ls}` should parse");
    }

    // Stroke::with_opacity clamping/NaN.
    assert_eq!(Stroke::medium().with_opacity(f64::NAN).opacity, 1.0);
    assert_eq!(Stroke::medium().with_opacity(-0.5).opacity, 0.0);
    assert_eq!(Stroke::medium().with_opacity(2.0).opacity, 1.0);

    // Marker::parse aliases.
    for m in [
        "",
        "None",
        "circle",
        "square",
        "triangle_up",
        "triangle_down",
        "d",
        "diamond",
        "X",
        "cross",
        "plus",
        "star",
    ] {
        assert!(Marker::parse(m).is_ok(), "marker `{m}` should parse");
    }
}

#[test]
fn test_canvas_edge_guards_anchors_labels_paths_arcs_and_groups() {
    // Non-positive / NaN canvas dimensions clamp to 0.
    let bad_c = Canvas::new(-10.0, f64::NAN);
    assert_eq!(bad_c.width_px(), 0.0);
    assert_eq!(bad_c.height_px(), 0.0);

    // PathBuilder::default, is_empty, and invalid-input guards.
    let mut pb = PathBuilder::default();
    assert!(pb.is_empty());
    pb.move_to([f64::NAN, 0.0])
        .line_to([f64::INFINITY, 0.0])
        .quad_to([f64::NAN, 0.0], [1.0, 1.0])
        .cubic_to([0.0, 0.0], [f64::NAN, 0.0], [1.0, 1.0])
        .arc_to(-1.0, 5.0, 0.0, false, true, [10.0, 0.0])
        .arc_to(f64::NAN, 5.0, 0.0, false, true, [10.0, 0.0]);
    assert!(pb.is_empty());

    let svg = assert_deterministic(|| {
        let mut c = Canvas::new(260.0, 200.0);
        // Invalid strokes (Pair/Quad invalid, negative width, zero opacity) & zero-opacity / NaN fill.
        let bad_pair = Stroke::medium().with_style(LineStyle::Pair(-1.0, 2.0));
        let bad_pair_nan = Stroke::medium().with_style(LineStyle::Pair(f64::NAN, 1.0));
        let bad_quad = Stroke::medium().with_style(LineStyle::Quad(1.0, -2.0, 1.0, 1.0));
        let bad_quad_inf = Stroke::medium().with_style(LineStyle::Quad(1.0, 1.0, f64::INFINITY, 1.0));
        let neg_w = Stroke::medium().with_width(-1.0);
        let bad_fill = Fill {
            color: Color::BLACK,
            opacity: f64::NAN,
        };
        c.line([0.0, 0.0], [10.0, 0.0], &bad_pair);
        c.line([0.0, 0.0], [10.0, 0.0], &bad_pair_nan);
        c.line([0.0, 0.0], [10.0, 0.0], &bad_quad);
        c.line([0.0, 0.0], [10.0, 0.0], &bad_quad_inf);
        c.line([0.0, 0.0], [10.0, 0.0], &neg_w);
        c.line([0.0, 0.0], [10.0, 0.0], &Stroke::medium().with_opacity(0.0));

        // Primitive invalid-input early returns.
        c.polyline(&[[0.0, 0.0]], &Stroke::hairline());
        c.polyline(&[[0.0, 0.0], [f64::NAN, 0.0]], &Stroke::hairline());
        c.polygon(&[[0.0, 0.0], [1.0, 0.0]], &Stroke::hairline(), None);
        c.polygon(&[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], &Stroke::hairline(), Some(bad_fill));
        c.path("", &Stroke::hairline(), None);
        c.draw_path(&PathBuilder::new(), &Stroke::hairline(), None);
        c.rect(0.0, 0.0, -5.0, 10.0, &Stroke::hairline(), None);
        c.rect(0.0, 0.0, 10.0, 10.0, &Stroke::hairline(), Some(Color::BLACK.fill_alpha(0.0)));
        c.rounded_rect(0.0, 0.0, -1.0, 10.0, 2.0, &Stroke::hairline(), None);
        c.circle([0.0, 0.0], -1.0, &Stroke::hairline(), None);
        c.ellipse([0.0, 0.0], -2.0, 4.0, &Stroke::hairline(), None);

        // Arc edge cases: invalid radius, full 360 circle, zero span, negative sweep.
        c.arc([20.0, 20.0], 0.0, 0.0, 90.0, &Stroke::hairline());
        c.arc([20.0, 20.0], 10.0, 0.0, 360.0, &Stroke::hairline());
        c.arc([20.0, 20.0], 10.0, 45.0, 45.0, &Stroke::hairline());
        c.arc([20.0, 20.0], 10.0, 90.0, 0.0, &Stroke::hairline());

        // Marker edge guards.
        c.marker([10.0, 10.0], &MarkerStyle::filled(Marker::None, Color::BLACK));
        c.marker([f64::NAN, 10.0], &MarkerStyle::filled(Marker::Circle, Color::BLACK));
        let mut zero_m = MarkerStyle::filled(Marker::Circle, Color::BLACK);
        zero_m.size_px = 0.0;
        c.marker([10.0, 10.0], &zero_m);

        // Clip edge cases & foreign ClipId filtering.
        let _ = c.clip_circle([f64::NAN, 0.0], -5.0);
        let _ = c.clip_rect(50.0, 40.0, 10.0, 10.0);
        let _ = c.clip_rect(f64::NAN, 0.0, 10.0, 10.0);

        let mut foreign = Canvas::new(10.0, 10.0);
        let _ = foreign.clip_rect(0.0, 0.0, 5.0, 5.0);
        let _ = foreign.clip_rect(0.0, 0.0, 5.0, 5.0);
        let _ = foreign.clip_rect(0.0, 0.0, 5.0, 5.0);
        let foreign_clip = foreign.clip_rect(0.0, 0.0, 5.0, 5.0);
        c.group(None, Some(foreign_clip), |_| {});
        c.group(Some(Transform::translate(5.0, 10.0)), None, |inner| {
            inner.line([0.0, 0.0], [10.0, 0.0], &Stroke::hairline());
        });
        c.group(None, None, |inner| {
            inner.line([0.0, 5.0], [10.0, 5.0], &Stroke::hairline());
        });

        // Vertical anchors on plain text + text/rich_text/rich_text_rotated guards + deg == 0 fast path.
        c.text("top", [10.0, 30.0], 10.0, Anchor::StartTop, Color::BLACK);
        c.text("bot", [10.0, 50.0], 10.0, Anchor::StartBottom, Color::BLACK);
        c.text("skip", [f64::NAN, 0.0], 10.0, Anchor::StartBaseline, Color::BLACK);
        c.text("skip", [0.0, 0.0], 0.0, Anchor::StartBaseline, Color::BLACK);
        c.rich_text("", [0.0, 0.0], 10.0, Anchor::StartBaseline, Color::BLACK);
        c.rich_text("skip", [0.0, 0.0], -1.0, Anchor::StartBaseline, Color::BLACK);
        c.rich_text_rotated("", [0.0, 0.0], 45.0, 10.0, Anchor::StartBaseline, Color::BLACK);
        c.rich_text_rotated("skip", [0.0, 0.0], f64::NAN, 10.0, Anchor::StartBaseline, Color::BLACK);
        c.rich_text_rotated("flat", [10.0, 70.0], 0.0, 10.0, Anchor::StartBaseline, Color::BLACK);

        // Canvas::label with multi-line fragment across all horizontal/vertical anchor alignments + invalid guards.
        let lbl = Label {
            fragment: "<text x=\"0\" y=\"0\">a</text>\n<text x=\"0\" y=\"10\">b</text>".to_string(),
            width_px: 20.0,
            height_px: 10.0,
            depth_px: 4.0,
        };
        c.label(&lbl, [80.0, 80.0], Anchor::StartBaseline);
        c.label(&lbl, [80.0, 100.0], Anchor::MiddleTop);
        c.label(&lbl, [80.0, 120.0], Anchor::EndBottom);
        c.label(&lbl, [f64::NAN, 0.0], Anchor::StartBaseline);
        c.label(
            &Label {
                fragment: String::new(),
                width_px: 1.0,
                height_px: 1.0,
                depth_px: 0.0,
            },
            [10.0, 10.0],
            Anchor::StartBaseline,
        );

        // end_group on depth 0, begin_group(None), and unclosed group auto-closed on finish().
        c.end_group();
        c.begin_group(None);
        c.line([1.0, 1.0], [2.0, 2.0], &Stroke::hairline());
        c.finish()
    });
    assert!(svg.contains("dominant-baseline=\"hanging\""));
    assert!(svg.contains("dominant-baseline=\"text-after-edge\""));
    assert!(svg.contains("translate(5,10)"));
}

#[test]
fn test_diagram_edge_branches_and_defaults() {
    assert_eq!(FlowShape::default(), FlowShape::RoundedRect);
    let def_style = FlowStyle::default();
    assert_eq!(def_style.shape, FlowShape::RoundedRect);

    let svg = assert_deterministic(|| {
        let mut c = Canvas::new(260.0, 180.0);
        // Mesh wireframe (element_fill None, boundary_stroke None, show_nodes false) + cell.len() < 3
        // + show_cell_ids skipping empty / out-of-range cells.
        let nodes = [[10.0, 10.0], [60.0, 10.0], [35.0, 50.0]];
        let short_cell: &[usize] = &[0, 1];
        let empty_cell: &[usize] = &[];
        let oob_cell: &[usize] = &[0, 1, 99];
        let good_cell: &[usize] = &[0, 1, 2];
        let style = MeshStyle::new()
            .element_fill(None)
            .boundary_stroke(None)
            .show_nodes(false)
            .show_cell_ids(true);
        draw_mesh_2d(&mut c, &nodes, &[short_cell, empty_cell, oob_cell, good_cell], &style);

        // Flowchart edge cases: empty text, multi-line text, node.left(), flow_connect None/empty,
        // horizontal labeled flow_arrow, empty-label flow_arrow, empty-title flow_group_box.
        flow_group_box(&mut c, Rect::new(80.0, 10.0, 170.0, 160.0), "");
        let n1 = flow_node(&mut c, [130.0, 50.0], 70.0, 26.0, "", &def_style);
        let n2 = flow_node(&mut c, [210.0, 110.0], 70.0, 32.0, "Line 1\nLine 2", &FlowStyle::step());
        flow_arrow(&mut c, n1.right(), [210.0, 50.0], Some("next"));
        flow_arrow(&mut c, n1.left(), [85.0, 50.0], Some(""));
        flow_connect(&mut c, &[n1.bottom(), n2.left()], &Stroke::medium(), None);
        flow_connect(
            &mut c,
            &[n2.bottom(), [210.0, 160.0]],
            &Stroke::medium(),
            Some(("", [215.0, 150.0], Anchor::StartBaseline)),
        );
        c.finish()
    });
    assert!(svg.contains("Line 1") && svg.contains("Line 2") && svg.contains("next"));

    // draw_mesh_2d_data with unmappable node on log scale (pushes [NaN, NaN]).
    let svg_log = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.log_x(true).range(1.0, 10.0, 0.0, 10.0);
        ax.draw_overlay(|canvas, map| {
            let pts = [[-1.0, 0.0], [2.0, 0.0], [5.0, 5.0]];
            let c0: &[usize] = &[0, 1, 2];
            draw_mesh_2d_data(canvas, map, &pts, &[c0], &MeshStyle::default());
        });
        ax.finish(220.0, 160.0)
    });
    assert!(svg_log.starts_with("<svg "));
}
