mod common;

use std::sync::{Arc, Mutex};

use common::assert_deterministic;
use figsvg::spec::render_json;
use figsvg::{
    linspace, sample_grid, Anchor, Axes, Color, ColorbarPos, CurveSeg, Figure, LegendPos, LineStyle, MeshStyle, Stroke, TickSpec, FOREST,
    FOREST_TINT, OCHRE, STEEL_BLUE, STEEL_BLUE_TINT, TERRACOTTA, TERRACOTTA_TINT,
};

#[test]
fn test_twinx_secondary_y_axis_and_colored_labels() {
    let svg = assert_deterministic(|| {
        let x = linspace(0.0, 10.0, 21);
        let q: Vec<f64> = x.iter().map(|&v| 120.0 * (1.0 - (-0.35 * v).exp())).collect();
        let ev: Vec<f64> = x.iter().map(|&v| -0.02 * v + 0.004 * v * v).collect();

        let mut ax = Axes::new();
        ax.title("Triaxial Test with Twin-X")
            .xlabel(r"Axial strain $\varepsilon_a$ (%)")
            .xlabel_color(Color::new(0x22, 0x22, 0x22))
            .ylabel(r"Deviatoric stress $q$ (kPa)")
            .ylabel_color(STEEL_BLUE)
            .ylabel_twinx(r"Volumetric strain $\varepsilon_v$ (%)")
            .ylabel_twinx_color(TERRACOTTA)
            .ylim_twinx(-0.1, 0.25)
            .ticks_y_twinx(TickSpec::Auto)
            .grid(true);
        ax.plot(&x, &q).color(STEEL_BLUE).label("$q$");
        ax.plot_twinx(&x, &ev).color(TERRACOTTA).dashed().label(r"$\varepsilon_v$");
        ax.scatter_twinx(&[2.0, 6.0, 10.0], &[-0.024, 0.024, 0.2]).color(TERRACOTTA);
        ax.legend(LegendPos::UpperLeft);
        ax.finish(440.0, 280.0)
    });
    assert!(svg.contains(&STEEL_BLUE.to_hex()));
    assert!(svg.contains(&TERRACOTTA.to_hex()));
    assert!(svg.contains("Volumetric strain"));

    // Twin-x log scale, inverted, empty fallback, and degenerate limits.
    let svg_edge = assert_deterministic(|| {
        let mut fig = Figure::new(620.0, 220.0);
        fig.grid(1, 3);
        {
            let ax = fig.axes(0, 0);
            ax.ylabel_twinx("Empty lin");
            ax.plot(&[0.0, 1.0], &[0.0, 1.0]);
        }
        {
            let ax = fig.axes(0, 1);
            ax.ylabel_twinx("Log twinx").log_y_twinx(true).invert_y_twinx(true);
            ax.plot(&[0.0, 1.0], &[0.0, 1.0]);
            ax.plot_twinx(&[0.0, 1.0], &[-1.0, 0.0]);
            ax.ylim_twinx(10.0, 1.0);
        }
        {
            let ax = fig.axes(0, 2);
            ax.ylabel_twinx("Flat lin").ylim_twinx(5.0, 5.0);
            ax.plot(&[0.0, 1.0], &[0.0, 1.0]);
        }
        fig.finish()
    });
    assert!(svg_edge.contains("Log twinx"));
}

#[test]
fn test_multipanel_align_labels_share_axes_and_rotated_ticks() {
    // Capture left edge of both stacked panels to verify Figure::align_labels aligns them exactly.
    let lefts: Arc<Mutex<Vec<f64>>> = Arc::new(Mutex::new(Vec::new()));
    let svg = assert_deterministic(|| {
        let mut fig = Figure::new(420.0, 380.0);
        fig.grid(2, 2)
            .title("Aligned & Shared Grid")
            .title_font_size(13.0)
            .title_x(0.5)
            .panel_letters(true)
            .align_labels(true)
            .share_x(true)
            .share_y(true);

        // Top-left: narrow y-tick labels (0..1)
        {
            let ax = fig.axes(0, 0);
            ax.labels("Time (s)", "$u$").grid(true);
            ax.plot(&[0.0, 1.0, 2.0], &[0.0, 0.5, 1.0]).color(STEEL_BLUE);
            let slot = Arc::clone(&lefts);
            ax.draw_overlay(move |_, map| {
                if let Ok(mut g) = slot.lock() {
                    g.push(map.plot_rect().left());
                }
            });
        }
        // Bottom-left: wide y-tick labels (0..100000) + rotated x-ticks + custom pads/fonts
        {
            let ax = fig.axes(1, 0);
            ax.labels("Category", "$F$ (N)")
                .xlabel_pad(3.0)
                .ylabel_pad(2.0)
                .ticks_x_rotation(-45.0)
                .ticks_y_rotation(-15.0)
                .ticks_x_font_size(8.0)
                .ticks_y_font_size(8.0)
                .xlabel_font_size(10.0)
                .ylabel_font_size(10.0)
                .ticks_x_labels(&[0.0, 1.0, 2.0], &["Alpha", "Beta", "Gamma"]);
            ax.plot(&[0.0, 1.0, 2.0], &[0.0, 50000.0, 100000.0]).color(TERRACOTTA);
            let slot = Arc::clone(&lefts);
            ax.draw_overlay(move |_, map| {
                if let Ok(mut g) = slot.lock() {
                    g.push(map.plot_rect().left());
                }
            });
        }
        // Top-right & bottom-right: share_y suppresses y ticks/labels on col 1; positive x rotation.
        {
            let ax = fig.axes(0, 1);
            ax.labels("Time (s)", "$v$").plot(&[0.0, 1.0], &[0.0, 2.0]);
        }
        {
            let ax = fig.axes(1, 1);
            ax.labels("Phase", "$w$").ticks_x_rotation(35.0);
            ax.plot(&[0.0, 1.0], &[0.0, 3.0]);
        }
        fig.finish()
    });
    assert!(svg.contains("Aligned &amp; Shared Grid"));
    assert!(svg.contains("rotate(-45"));
    assert!(svg.contains("rotate(35"));
    let captured = lefts.lock().expect("lock");
    // assert_deterministic runs twice -> last 2 entries are top-left & bottom-left of final run.
    let n = captured.len();
    assert!(n >= 2);
    assert!(
        (captured[n - 2] - captured[n - 1]).abs() < 1e-6,
        "align_labels did not align column 0 left edges: {} vs {}",
        captured[n - 2],
        captured[n - 1]
    );

    // Explicit hide_xticks and hide_yticks keep frame spines intact without tick labels.
    let svg_hide = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.hide_xticks(true).hide_yticks(true);
        ax.plot(&[0.0, 1.0], &[0.0, 1.0]);
        ax.finish(240.0, 180.0)
    });
    assert!(svg_hide.contains("<line "));
    assert!(!svg_hide.contains("<text "));
}

#[test]
fn test_contour_colorbar_positions_formatting_colors_and_shared_colorbar() {
    for (s, expected) in [
        ("right", ColorbarPos::Right),
        ("bottom", ColorbarPos::Bottom),
        ("top", ColorbarPos::Top),
        ("left", ColorbarPos::Left),
    ] {
        assert_eq!(ColorbarPos::parse(s).expect("pos"), expected);
    }
    assert!(ColorbarPos::parse("center").is_err());

    let (xs, ys, zs) = sample_grid(-1.0, 1.0, -1.0, 1.0, 9, 9, |x, y| 1e-3 * (x * x - y * y));

    // Per-panel colorbars in all 4 positions with discrete colors, scientific/decimal format, and line styling.
    let svg_pos = assert_deterministic(|| {
        let mut fig = Figure::new(720.0, 520.0);
        fig.grid(2, 2);
        let configs = [
            (0, 0, ColorbarPos::Right, true, None),
            (0, 1, ColorbarPos::Bottom, false, Some(2)),
            (1, 0, ColorbarPos::Top, false, Some(1)),
            (1, 1, ColorbarPos::Left, true, Some(1)),
        ];
        for (r, c, pos, sci, dec) in configs {
            let ax = fig.axes(r, c);
            ax.title("Contour").labels("$x$", "$y$");
            let cp = ax.contour(&xs, &ys, &zs);
            cp.levels(&[-1e-3, -5e-4, 0.0, 5e-4, 1e-3])
                .colors(&[STEEL_BLUE, STEEL_BLUE_TINT, TERRACOTTA_TINT, TERRACOTTA])
                .line_style(LineStyle::Dashed)
                .line_width(0.8)
                .line_alpha(0.8)
                .inline_labels(true)
                .label_font_size(7.5)
                .colorbar(true)
                .colorbar_pos(pos)
                .colorbar_label("$f$")
                .colorbar_scientific(sci);
            if let Some(d) = dec {
                cp.colorbar_decimals(d);
            }
        }
        fig.finish()
    });
    assert!(svg_pos.contains("×"));

    // Figure::shared_colorbar in all 4 positions.
    for pos in [ColorbarPos::Right, ColorbarPos::Bottom, ColorbarPos::Top, ColorbarPos::Left] {
        let svg_shared = assert_deterministic(|| {
            let mut fig = Figure::new(560.0, 260.0);
            fig.grid(1, 2).shared_colorbar(pos);
            for col in 0..2 {
                let ax = fig.axes(0, col);
                ax.contour(&xs, &ys, &zs).colorbar(true).colorbar_label(r"$\phi$");
            }
            fig.finish()
        });
        assert!(svg_shared.contains("ϕ"));
    }
}

#[test]
fn test_data_space_shapes_polycurves_grids_meshes_and_rotated_plot_text() {
    // Equal-axes panel with Mohr-like circle (<circle>), arc, rect, polygon, polyline, Bezier polycurve,
    // arrows (single & double-headed), grid_2d, mesh_2d, unclipped shape, and rotated/styled PlotText.
    let svg = assert_deterministic(|| {
        let mut fig = Figure::new(720.0, 340.0);
        fig.grid(1, 2);

        {
            let ax = fig.axes(0, 0);
            ax.title("Mohr & Geometry").equal_axes(true).grid(true);
            ax.circle_data([2.0, 0.0], 1.5)
                .color(STEEL_BLUE)
                .width(1.6)
                .fill_alpha(STEEL_BLUE_TINT, 0.45)
                .label("Mohr circle");
            ax.arc_data([2.0, 0.0], 1.8, 0.0, 120.0).color(TERRACOTTA).dashed();
            ax.rect_data(-0.5, -1.2, 1.0, 0.8).color(FOREST).fill(FOREST_TINT).label("Zone");
            ax.polygon_data(&[[3.6, -0.5], [4.4, -0.5], [4.0, 0.5]])
                .stroke(Stroke::medium().with_color(OCHRE))
                .no_fill()
                .dotted()
                .label("Tri");
            ax.polyline_data(&[[-0.5, 1.5], [1.0, 1.8], [2.5, 1.5]]).color(Color::BLACK);
            ax.polycurve_data(&[
                CurveSeg::MoveTo([0.0, -1.6]),
                CurveSeg::LineTo([1.0, -1.8]),
                CurveSeg::QuadTo([2.0, -2.2], [3.0, -1.6]),
                CurveSeg::CubicTo([3.4, -1.2], [3.6, -1.8], [4.2, -1.4]),
                CurveSeg::Close,
            ])
            .color(TERRACOTTA)
            .fill_alpha(TERRACOTTA_TINT, 0.3);
            ax.arrow_data([0.5, 0.0], [2.0, 1.2]).color(Color::BLACK);
            ax.arrow_data([2.0, 0.0], [3.5, 0.0])
                .color(STEEL_BLUE)
                .double_headed(true)
                .stop_clip(true);

            // Rotated & custom-boxed PlotText (sharp corners, rounded, custom alpha/pad, unboxed rotated).
            ax.text(2.0, 0.0, "Rotated Box")
                .rotation(-25.0)
                .box_alpha(0.85)
                .box_radius(0.0)
                .box_pad(6.0, 4.0)
                .box_border(Stroke::hairline().with_color(STEEL_BLUE));
            ax.text(0.5, 1.0, "Pill\nNote").rotation(15.0).box_radius(8.0);
            ax.text(3.0, 1.3, "Angled").rotation(-35.0).anchor(Anchor::StartBaseline);

            ax.legend(LegendPos::UpperRight);
        }

        {
            let ax = fig.axes(0, 1);
            ax.title("Grid, Mesh & Ellipse");
            ax.grid_2d(0.0, 4.0, 0.0, 2.0, 2, 2)
                .color(STEEL_BLUE)
                .fill_alpha(STEEL_BLUE_TINT, 0.2)
                .show_cell_ids(true)
                .show_node_ids(true);
            let nodes = [[4.5, 0.0], [6.5, 0.0], [6.5, 2.0], [4.5, 2.0]];
            let c0: &[usize] = &[0, 1, 2];
            let c1: &[usize] = &[0, 2, 3];
            ax.mesh_2d(&nodes, &[c0, c1], MeshStyle::new().show_cell_ids(true));
            // Non-equal axes renders circle_data as <ellipse> + explicit ellipse_data.
            ax.circle_data([2.0, 1.0], 0.4).color(TERRACOTTA);
            ax.ellipse_data([5.5, 1.0], 0.6, 0.3).color(FOREST);
            // Degenerate shape guards (never panic, emit nothing).
            ax.circle_data([0.0, 0.0], -1.0);
            ax.ellipse_data([0.0, 0.0], 0.0, 1.0);
            ax.arc_data([0.0, 0.0], 1.0, 30.0, 30.0);
            ax.arc_data([0.0, 0.0], -1.0, 0.0, 90.0);
            ax.grid_2d(f64::NAN, 1.0, 0.0, 1.0, 2, 2);
        }

        fig.finish()
    });
    assert!(svg.contains("<circle "));
    assert!(svg.contains("<ellipse "));
    assert!(svg.contains("<path "));
    assert!(svg.contains("Mohr circle"));
    assert!(svg.contains("Rotated Box"));
    assert!(svg.contains("rotate(-25"));
}

#[test]
fn test_spec_tier1_and_text_extensions() {
    let spec = r##"{
        "width": 640,
        "height": 300,
        "grid": [1, 2],
        "title": "Tier 1 Spec",
        "title_font_size": 12.5,
        "title_x": 0.5,
        "align_labels": true,
        "share_x": false,
        "share_y": false,
        "shared_colorbar": "right",
        "panels": [
            {
                "row": 0,
                "col": 0,
                "xlabel": "$x$",
                "ylabel": "$y_1$",
                "xlabel_color": "black",
                "ylabel_color": "steel_blue",
                "xlabel_pad": 2.0,
                "ylabel_pad": 2.0,
                "ylabel_twinx": "$y_2$",
                "ylabel_twinx_color": "terracotta",
                "ylim_twinx": [0, 10],
                "log_y_twinx": false,
                "invert_y_twinx": false,
                "ticks_x_rotation": -30,
                "ticks_y_rotation": 0,
                "hide_xticks": false,
                "hide_yticks": false,
                "series": [
                    {"type": "line", "x": [0, 1, 2], "y": [0, 2, 4], "color": "steel_blue"},
                    {"type": "line", "x": [0, 1, 2], "y": [1, 5, 9], "color": "terracotta", "twinx": true},
                    {"type": "text", "x": 1.0, "y": 2.0, "text": "Note", "font_size": 9, "color": "black", "rotation": -15, "boxed": true, "box_alpha": 0.9, "box_radius": 2.0},
                    {"type": "circle", "cx": 1.0, "cy": 2.0, "r": 0.3, "color": "forest", "width": 1.2, "style": "--", "fill": "forest", "fill_alpha": 0.2, "label": "C"},
                    {"type": "rect", "x": 0.2, "y": 0.2, "width": 0.4, "height": 0.4, "color": "ochre"},
                    {"type": "grid_2d", "xlim": [0, 2], "ylim": [0, 4], "nx": 2, "ny": 2, "show_cell_ids": true, "show_node_ids": true, "color": "gray_light"}
                ]
            },
            {
                "row": 0,
                "col": 1,
                "series": [
                    {
                        "type": "contour",
                        "xs": [0, 1, 2],
                        "ys": [0, 1, 2],
                        "zs": [0, 1, 2, 1, 2, 3, 2, 3, 4],
                        "colors": ["steel_blue", "ochre", "terracotta"],
                        "line_style": ":",
                        "line_width": 0.8,
                        "line_alpha": 0.9,
                        "label_font_size": 8.0,
                        "colorbar": true,
                        "colorbar_pos": "right",
                        "colorbar_decimals": 1,
                        "colorbar_scientific": false,
                        "colorbar_label": "$z$"
                    }
                ]
            }
        ]
    }"##;
    let svg = assert_deterministic(|| render_json(spec).expect("tier1 spec"));
    assert!(svg.contains("Tier 1 Spec"));
    assert!(svg.contains("Note"));

    for bad in [
        r#"{"shared_colorbar": "bad"}"#,
        r#"{"xlabel_color": "bad"}"#,
        r#"{"ylabel_color": "bad"}"#,
        r#"{"ylabel_twinx_color": "bad"}"#,
        r#"{"series": [{"type": "text"}]}"#,
        r#"{"series": [{"type": "circle"}]}"#,
        r#"{"series": [{"type": "rect"}]}"#,
        r#"{"series": [{"type": "grid_2d"}]}"#,
        r#"{"series": [{"type": "contour", "xs": [0,1], "ys": [0,1], "zs": [0,1,1,2], "colorbar_pos": "bad"}]}"#,
    ] {
        assert!(render_json(bad).is_err(), "expected err for `{bad}`");
    }
}
