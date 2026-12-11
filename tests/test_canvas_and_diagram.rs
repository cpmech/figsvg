mod common;

use common::assert_deterministic;
use figsvg::{
    annotate, draw_mesh_2d, draw_mesh_2d_data, flow_arrow, flow_connect, flow_group_box, flow_node, Anchor, Axes, Canvas, Color, FlowShape,
    FlowStyle, LineStyle, Marker, MarkerStyle, MeshStyle, PathBuilder, Rect, Stroke, Transform, FOREST, FOREST_TINT, GRAY_MID, OCHRE, STEEL_BLUE,
    STEEL_BLUE_TINT, TERRACOTTA, TERRACOTTA_TINT,
};

#[test]
fn test_canvas_2d_primitives_paths_and_markers() {
    let svg = assert_deterministic(|| {
        let mut c = Canvas::new(320.0, 220.0);
        c.set_background(Some(Color::WHITE));
        assert_eq!(c.width_px(), 320.0);
        assert_eq!(c.height_px(), 220.0);

        // Rect, rounded rect, circle, ellipse, arc.
        c.rect(10.0, 10.0, 60.0, 40.0, &Stroke::medium(), Some(STEEL_BLUE_TINT.fill()));
        c.rounded_rect(
            85.0,
            10.0,
            60.0,
            40.0,
            8.0,
            &Stroke::heavy().with_color(TERRACOTTA),
            Some(TERRACOTTA_TINT.fill()),
        );
        c.circle([190.0, 30.0], 18.0, &Stroke::medium(), Some(FOREST_TINT.fill()));
        c.ellipse([265.0, 30.0], 30.0, 16.0, &Stroke::medium().with_color(FOREST), None);
        c.arc([40.0, 105.0], 22.0, 0.0, 210.0, &Stroke::curve(STEEL_BLUE));

        // PathBuilder: move, line, quad_to, cubic_to, arc_to, close.
        let mut pb = PathBuilder::new();
        pb.move_to([90.0, 120.0])
            .line_to([130.0, 90.0])
            .quad_to([160.0, 70.0], [185.0, 115.0])
            .cubic_to([205.0, 140.0], [235.0, 80.0], [260.0, 110.0])
            .arc_to(18.0, 18.0, 0.0, false, true, [295.0, 110.0])
            .close();
        c.path(&pb.finish(), &Stroke::medium().with_color(OCHRE), Some(OCHRE.fill_alpha(0.2)));

        // Clip and transformed group.
        let clip = c.clip_circle([60.0, 175.0], 26.0);
        c.group(Some(Transform::translate_scale(60.0, 175.0, 1.5)), Some(clip), |inner| {
            inner.line([-12.0, 0.0], [12.0, 0.0], &Stroke::hairline());
            inner.line([0.0, -12.0], [0.0, 12.0], &Stroke::hairline());
        });

        // All markers.
        for (i, m) in [
            Marker::Circle,
            Marker::Square,
            Marker::TriangleUp,
            Marker::TriangleDown,
            Marker::Diamond,
            Marker::Plus,
            Marker::Cross,
        ]
        .iter()
        .enumerate()
        {
            let ms = if i % 2 == 0 {
                MarkerStyle::filled(*m, STEEL_BLUE)
            } else {
                MarkerStyle::hollow(*m, TERRACOTTA)
            };
            c.marker([120.0 + i as f64 * 24.0, 175.0], &ms);
        }

        // Annotations.
        annotate::support_fixed(&mut c, [28.0, 175.0], [-1.0, 0.0], 26.0);
        annotate::support_roller(&mut c, [290.0, 195.0], [0.0, 1.0], 5.0);
        annotate::dimension_h(&mut c, 120.0, 260.0, 195.0, 16.0, "L");
        annotate::leader(&mut c, [190.0, 30.0], [218.0, 14.0], "R");

        c.finish()
    });
    assert!(svg.contains("<ellipse "));
    assert!(svg.contains("<path "));
    assert!(svg.contains("<clipPath "));
    assert!(svg.contains("<circle "));
}

#[test]
fn test_diagram_mesh_2d_and_flowcharts() {
    let svg = assert_deterministic(|| {
        let mut c = Canvas::new(420.0, 240.0);
        // 2x1 quad mesh on the left.
        let nodes = [[20.0, 40.0], [90.0, 40.0], [160.0, 40.0], [20.0, 110.0], [90.0, 110.0], [160.0, 110.0]];
        let q0: &[usize] = &[0, 1, 4, 3];
        let q1: &[usize] = &[1, 2, 5, 4];
        let style = MeshStyle::new()
            .element_fill(Some(STEEL_BLUE_TINT.fill()))
            .edge_stroke(Stroke::hairline().with_color(STEEL_BLUE))
            .boundary_stroke(Some(Stroke::heavy()))
            .show_nodes(true)
            .show_node_ids(true)
            .show_cell_ids(true);
        draw_mesh_2d(&mut c, &nodes, &[q0, q1], &style);

        // Flowchart on the right covering all 4 FlowShape variants.
        flow_group_box(&mut c, Rect::new(200.0, 16.0, 206.0, 208.0), "Solver");
        let n1 = flow_node(
            &mut c,
            [303.0, 46.0],
            110.0,
            22.0,
            "Start",
            &FlowStyle::terminator(STEEL_BLUE_TINT, STEEL_BLUE),
        );
        let mut rect_style = FlowStyle::step();
        rect_style.shape = FlowShape::Rect;
        let n2 = flow_node(&mut c, [303.0, 96.0], 120.0, 24.0, r"Compute $r$", &rect_style);
        let n3 = flow_node(
            &mut c,
            [303.0, 152.0],
            116.0,
            38.0,
            r"$\|r\| \le \mathrm{tol}$?",
            &FlowStyle::decision(TERRACOTTA_TINT, TERRACOTTA),
        );
        let n4 = flow_node(&mut c, [303.0, 204.0], 100.0, 20.0, "Done", &FlowStyle::terminator(FOREST_TINT, FOREST));

        flow_arrow(&mut c, n1.bottom(), n2.top(), None);
        flow_arrow(&mut c, n2.bottom(), n3.top(), None);
        flow_arrow(&mut c, n3.bottom(), n4.top(), Some("Yes"));
        flow_connect(
            &mut c,
            &[n3.right(), [388.0, n3.center()[1]], [388.0, n2.center()[1]], n2.right()],
            &Stroke::medium().with_color(GRAY_MID).with_style(LineStyle::Solid),
            Some(("No", [392.0, 124.0], Anchor::StartBaseline)),
        );
        c.finish()
    });
    assert!(svg.contains("Start") && svg.contains("Done") && svg.contains("Solver"));

    // Also test `draw_mesh_2d_data` inside an `Axes::draw_overlay`.
    let svg_ax = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.range(0.0, 2.0, 0.0, 1.0).equal_axes(true);
        ax.draw_overlay(|canvas, map| {
            let pts = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
            let c0: &[usize] = &[0, 1, 2];
            let c1: &[usize] = &[0, 2, 3];
            draw_mesh_2d_data(canvas, map, &pts, &[c0, c1], &MeshStyle::default());
        });
        ax.finish(280.0, 200.0)
    });
    assert!(svg_ax.contains("<polygon "));
}
