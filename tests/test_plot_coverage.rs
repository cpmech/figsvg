mod common;

use common::{assert_deterministic, assert_valid_svg};
use figsvg::annotate::{arrow_head, arrow_polyline, dimension_h, dimension_v, leader, load_arrow, support_fixed, support_roller, symmetry_line};
use figsvg::{
    sample_grid, Anchor, Axes, BarLabelPos, Canvas, Color, ColorbarPos, Colormap, CurveSeg, Figure, FillBetween, FrameSpines, HistStyle, Histogram,
    LegendPos, LinePlot, Marker, MarkerStyle, PathBuilder, RayEndpoint, Stroke, TickSpec, Transform, STEEL_BLUE, TERRACOTTA,
};

#[test]
fn test_axes_edge_guards_frames_origin_and_save() {
    assert_eq!(FrameSpines::default(), FrameSpines::boxed());

    // Exercise individual axis limits, invalid guards, custom frame spines, minor_grid(false),
    // empty grouped bars, tiny canvases, non-finite bar/ray/text/arrow inputs, and Axes::save.
    let svg = assert_deterministic(|| {
        let mut ax = Axes::default();
        ax.xmin(0.0)
            .xmax(5.0)
            .ymin(-1.0)
            .ymax(4.0)
            .xmin(f64::NAN)
            .margins(-0.1, f64::NAN)
            .font_sizes(0.0, -1.0, f64::NAN)
            .frame(false, true, false, true)
            .minor_grid(false);
        ax.bar_grouped(&[], &[("S", &[1.0])]);
        ax.bar_grouped(&["A"], &[]);
        ax.barh_grouped(&[], &[("S", &[1.0], STEEL_BLUE)], BarLabelPos::None, 0);
        ax.barh_grouped(&["A"], &[], BarLabelPos::None, 0);
        ax.bar(&[0.5, f64::NAN], &[1.5, f64::INFINITY]);
        ax.plot(&[0.0, 1.0, 2.0], &[f64::NAN, 1.0, f64::NAN]);
        ax.scatter(&[0.0, 1.0, 2.0, 3.0], &[0.0, 1.0, f64::NAN, 2.0]);
        ax.ray(1.0, 1.0, RayEndpoint::Coords(1.0, 1.0));
        ax.ray(1.0, 0.0, RayEndpoint::Coords(1.0, 2.0));
        ax.ray(0.0, 1.0, RayEndpoint::Coords(2.0, 1.0));
        ax.ray(1.0, 1.0, RayEndpoint::Slope(f64::NAN));
        ax.ray(50.0, 0.0, RayEndpoint::Slope(1.0));
        ax.text(1.0, 1.0, "a").font_size(0.0);
        ax.text(f64::NAN, 1.0, "skipped");
        ax.text(1.0, 1.0, "");
        ax.text(2.0, 2.0, "boxed").anchor(Anchor::MiddleBaseline).boxed();
        ax.text(2.0, 1.0, "st").anchor(Anchor::StartTop);
        ax.text(2.0, 3.0, "eb").anchor(Anchor::EndBottom);
        ax.ticks_x_labels(&[0.0], &[""]);
        ax.finish(300.0, 200.0)
    });
    assert!(svg.contains("boxed"));

    // Tiny canvases trigger early returns cleanly.
    let mut tiny = Axes::new();
    tiny.plot(&[0.0, 1.0], &[0.0, 1.0]);
    assert!(tiny.finish(1.0, 100.0).starts_with("<svg "));
    assert!(tiny.finish(100.0, 0.5).starts_with("<svg "));
    assert!(tiny.finish(8.0, 8.0).starts_with("<svg "));

    // Axes::save writes identical bytes.
    let tmp = std::env::temp_dir().join(format!("figsvg_axes_save_{}.svg", std::process::id()));
    tiny.save(&tmp, 220.0, 160.0).expect("save axes");
    let saved = std::fs::read_to_string(&tmp).expect("read axes");
    assert_eq!(saved, tiny.finish(220.0, 160.0));
    let _ = std::fs::remove_file(&tmp);

    // Log-scale edge cases: empty/non-positive fallback, inverted limits, bars/hists/arrows on log scale.
    let svg_log = assert_deterministic(|| {
        let mut fig = Figure::new(620.0, 240.0);
        fig.grid(1, 3);
        {
            let ax = fig.axes(0, 0);
            ax.log_x(true).log_y(true);
            ax.plot(&[-1.0, 0.0], &[-2.0, 0.0]);
            ax.annotate_arrow([-1.0, 1.0], [2.0, 2.0]);
            ax.bar(&[0.0, 1.0], &[0.0, 5.0]);
        }
        {
            let ax = fig.axes(0, 1);
            ax.log_x(true).log_y(true).xlim(10.0, 1.0).ylim(0.0, -1.0);
            ax.bar(&[0.0, 1.0], &[1.0, 2.0]).horizontal(true);
            ax.hist(&[1.0, 2.0, 3.0]).style(HistStyle::StepFilled).bins(3);
            ax.hist(&[1.0, 2.0, 3.0]).style(HistStyle::Step).bins(3);
        }
        {
            let ax = fig.axes(0, 2);
            ax.xlim(5.0, 2.0).ylim(3.0, 3.0);
            ax.plot(&[2.0, 5.0], &[3.0, 3.0]);
        }
        fig.finish()
    });
    assert!(svg_log.starts_with("<svg "));

    // Origin axes without explicit bounds + inward ticks + title + empty labels, plus invalid guards.
    let svg_orig = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.title("Origin Title")
            .origin_axes(0.0, 0.0)
            .origin_axes(f64::NAN, 0.0)
            .origin_x_bounds(2.0, 1.0)
            .origin_y_bounds(2.0, 1.0)
            .inward_ticks(true);
        ax.plot(&[-2.0, 2.0], &[-1.0, 1.0]);
        ax.finish(280.0, 200.0)
    });
    assert!(svg_orig.contains("Origin Title"));

    // Margin clamping + title + OutsideTop legend + horizontal negative/center bar labels + categorical explicit ticks.
    let svg_clamp = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.title("Very Tall Title")
            .labels("X\nLine 2", "Y Label")
            .ticks_x_labels(&[0.0, 1.0], &["Long\nMulti\nLine", "B"])
            .ticks_y_labels(&[0.0, 1.0], &["VeryLongYTickLabel", "Top"]);
        ax.plot(&[0.0, 1.0], &[0.0, 1.0]).label("Series");
        ax.legend(LegendPos::OutsideTop);
        ax.finish(100.0, 90.0)
    });
    assert!(svg_clamp.contains("Very Tall Title"));

    let svg_clamp_r = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.bar_labels(&["A", "B"], &[-5.0, 8.0])
            .horizontal(true)
            .value_labels(BarLabelPos::Center)
            .label("CenterBars");
        ax.bar_labels(&["A", "B"], &[-3.0, 4.0]).horizontal(true).value_labels(BarLabelPos::Edge);
        ax.ticks_y(TickSpec::None);
        ax.legend(LegendPos::OutsideRight);
        ax.finish(120.0, 100.0)
    });
    assert!(svg_clamp_r.contains("CenterBars"));

    let mut cat_v = Axes::new();
    cat_v.bar_labels(&["A", "B"], &[1.0, 2.0]);
    cat_v.ticks_x(TickSpec::None);
    assert!(cat_v.finish(220.0, 160.0).starts_with("<svg "));
}

#[test]
fn test_series_hist_legend_contour_figure_colormap_and_slope_guards() {
    // Series & FillBetween & RefLine guards.
    let svg_series = assert_deterministic(|| {
        let mut ax = Axes::new();
        let mut lp = LinePlot::new(&[0.0, 1.0, 2.0], &[1.0, 2.0, 3.0]);
        lp.dashed()
            .solid()
            .dotted()
            .color_str("not-a-color")
            .width(-1.0)
            .alpha(f64::NAN)
            .marker_size(0.0)
            .marker_count(20)
            .marker_edge_width(-1.0);
        ax.add_line(lp);

        let mut fb = FillBetween::new(&[0.0, 1.0, 2.0], &[f64::NAN, 1.0, 2.0], Some(&[0.5, 0.5, 0.5]));
        fb.edge(Stroke::hairline().with_color(STEEL_BLUE))
            .alpha(f64::NAN)
            .interpolate(false)
            .where_fn(|_, a, b| a > b);
        ax.add_fill_between(fb);
        ax.fill_between(&[1.0], &[2.0], None);

        ax.hline(1.0).alpha(0.5).width(-1.0);
        ax.legend(LegendPos::CenterRight);
        ax.finish(300.0, 200.0)
    });
    assert!(svg_series.starts_with("<svg "));

    // LegendPos::CenterLeft + Histogram::labels/stacked + empty Bar bin.
    let svg_hl = assert_deterministic(|| {
        let mut ax = Axes::new();
        let mut h = Histogram::multi(&[&[0.0, 10.0], &[1.0, 9.0]], &[]);
        h.labels(&["S1", "S2"]).stacked(true).stacked(false).bins(5);
        ax.add_hist(h);
        ax.legend(LegendPos::CenterLeft);
        ax.finish(300.0, 200.0)
    });
    assert!(svg_hl.contains("S1"));

    // Contour edge cases: grid over filled contour, NaN grid cell, degenerate grid, out-of-bounds tri + show_mesh,
    // steep ramp dense inline labels, and crowded 12-level colorbar on short height.
    let svg_c = assert_deterministic(|| {
        let mut fig = Figure::new(660.0, 200.0);
        fig.grid(1, 3);
        {
            let ax = fig.axes(0, 0);
            ax.grid(true);
            let xs = [0.0, 1.0, 2.0];
            let ys = [0.0, 1.0, 2.0];
            let zs = [0.0, 1.0, 2.0, 1.0, f64::NAN, 3.0, 2.0, 3.0, 4.0];
            ax.contour(&xs, &ys, &zs).filled(true).show_mesh(true);
            ax.contour(&[0.0], &[0.0, 1.0], &[0.0, 1.0]).levels(&[0.0, 1.0]);
        }
        {
            let ax = fig.axes(0, 1);
            let xs = [0.0, 1.0, 1.0, 0.0];
            let ys = [0.0, 0.0, 1.0, 1.0];
            let zs = [0.0, 1.0, 2.0, f64::NAN];
            ax.contour_tri(&xs, &ys, &zs, &[[0, 1, 2], [0, 1, 99], [0, 2, 3]])
                .show_mesh(true)
                .colorbar(false);
        }
        {
            let ax = fig.axes(0, 2);
            let xs = [0.0, 1.0, 2.0, 3.0];
            let ys = [0.0, 1.0, 2.0, 3.0];
            let mut zs = Vec::new();
            for &y in &ys {
                for &x in &xs {
                    zs.push(2.0 * x + 2.0 * y);
                }
            }
            ax.contour(&xs, &ys, &zs)
                .levels(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0])
                .inline_labels(true)
                .colorbar(true);
        }
        fig.finish()
    });
    assert!(svg_c.contains("<path "));

    // Figure edge guards: non-positive dims, invalid ratios/gaps/padding, auto-expanding axes/axes_span, repeat lookup, save.
    let mut fig = Figure::new(-10.0, f64::NAN);
    fig.col_ratios(&[0.0, -1.0])
        .row_ratios(&[f64::NAN, 2.0])
        .gaps(-5.0, f64::NAN)
        .padding(-2.0);
    fig.axes(1, 2).plot(&[0.0, 1.0], &[0.0, 1.0]);
    fig.axes(1, 2).plot(&[0.0, 1.0], &[1.0, 0.0]);
    fig.axes_span(0..2, 0..3);
    fig.axes_span(0..2, 0..3).title("Span");
    let fig_tmp = std::env::temp_dir().join(format!("figsvg_fig_save_{}.svg", std::process::id()));
    fig.save(&fig_tmp).expect("save figure");
    let _ = std::fs::remove_file(&fig_tmp);

    // Colormap parse arms and sample edge cases.
    for name in [
        "cividis",
        "inferno",
        "terrain",
        "blues",
        "blue",
        "bwr",
        "seismic",
        "diverging",
        "gray",
        "grey",
        "grays",
    ] {
        assert!(Colormap::parse(name).is_ok(), "colormap `{name}` failed");
    }
    assert_eq!(Colormap::CoolWarm.sample(f64::NAN), Colormap::CoolWarm.sample(0.5));
    assert_eq!(Colormap::Custom(vec![]).sample(0.5), Color::BLACK);
    assert_eq!(Colormap::Custom(vec![TERRACOTTA]).sample(0.5), TERRACOTTA);

    // SlopeIcon invalid guards & unmappable/zero-dpx early returns.
    let svg_slope = assert_deterministic(|| {
        let mut fig = Figure::new(480.0, 200.0);
        fig.grid(1, 2);
        {
            let ax = fig.axes(0, 0);
            ax.log_x(true).log_y(true).range(1.0, 100.0, 1.0, 100.0);
            ax.slope_icon(f64::NAN, 10.0, 10.0).length(0.01).length(0.8).offset_px(f64::NAN);
            ax.slope_icon(1.0, -1.0, 10.0);
            ax.slope_icon(400.0, 10.0, 10.0);
        }
        {
            let ax = fig.axes(0, 1);
            ax.xlim(1e17, 2e17).ylim(0.0, 10.0);
            ax.slope_icon(1.0, 1.5e17, 5.0);
        }
        fig.finish()
    });
    assert!(svg_slope.starts_with("<svg "));
}

/// Returns the opening tags of every element named `name`.
fn element_tags<'a>(svg: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name} ");
    let mut tags = Vec::new();
    let mut offset = 0;
    while let Some(found) = svg[offset..].find(&open) {
        let start = offset + found;
        let Some(end) = svg[start..].find('>') else {
            break;
        };
        tags.push(&svg[start..start + end + 1]);
        offset = start + end + 1;
    }
    tags
}

/// Returns the value of attribute `name` in an SVG opening tag.
fn attr_value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let pattern = format!(" {name}=\"");
    let start = tag.find(&pattern)? + pattern.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

#[test]
fn builder_guards_reject_non_finite_inputs_and_keep_defaults() {
    let svg = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.title("Guard branches")
            .xlabel_pad(f64::NAN)
            .ylabel_pad(f64::NAN)
            .ticks_x_rotation(f64::NAN)
            .ticks_y_rotation(f64::NAN)
            .ticks_x_font_size(0.0)
            .ticks_y_font_size(f64::NAN)
            .xlabel_font_size(-1.0)
            .ylabel_font_size(f64::NAN)
            .plot_background(Some(Color::WHITE));
        ax.text(0.25, 0.25, "box")
            .rotation(f64::NAN)
            .box_radius(f64::NAN)
            .box_pad(f64::NAN, f64::NAN);
        ax.text(0.5, 0.5, "partial").box_pad(3.0, f64::NAN);
        ax.bar(&[0.5], &[2.001])
            .value_labels(BarLabelPos::Edge)
            .alpha(f64::NAN)
            .bar_width(f64::NAN);
        let mut empty = Histogram::multi(&[], &[]);
        empty.label("ignored").bins(2).density(true);
        ax.add_hist(empty);
        ax.hist(&[0.1, 0.2, 0.3]).range(0.0, 1.0).bins(2);
        ax.finish(320.0, 220.0)
    });
    // `2.001` is formatted with two decimals, trimmed to `2`, through the trailing-dot branch.
    assert!(svg.contains(">2</text>"), "edge value label missing: {svg}");
    assert!(svg.contains("partial"));
}

#[test]
fn log_scales_twinx_equal_limits_and_degenerate_contours_render() {
    let svg = assert_deterministic(|| {
        let mut fig = Figure::new(720.0, 260.0);
        fig.grid(1, 3);

        {
            let ax = fig.axes(0, 0);
            ax.plot_twinx(&[0.0, 1.0], &[1.0, 1.0]).label("secondary").twinx(true);
            ax.ylim_twinx(1.0, 1.0).log_y_twinx(true).ticks_y_twinx(TickSpec::Count(2));
            ax.legend(LegendPos::UpperLeft);
        }

        {
            let ax = fig.axes(0, 1);
            ax.log_x(true).log_y(true).xlim(5.0, 5.0).ylim(2.0, 2.0);
            // Horizontal bars whose log-scale tips are non-positive take the skip branch.
            ax.bar(&[0.0], &[-1.0]).horizontal(true).errors(&[0.5]).value_labels(BarLabelPos::Center);
            // An empty bin on a log y-axis leaves `h_bin == 0`.
            ax.hist(&[1.0, 100.0]).bins(8).style(figsvg::HistStyle::Step);
        }

        {
            let ax = fig.axes(0, 2);
            // A contour with no finite spatial bounds contributes no range.
            ax.contour(&[], &[], &[]).filled(true).colorbar(true);
            ax.log_x(true);
            ax.log_y(true);
            // Shape bounds straddle zero on a log axis, so only the positive edge is accepted.
            ax.circle_data([-2.0, 0.5], 3.0).color(TERRACOTTA);
            ax.polycurve_data(&[
                CurveSeg::MoveTo([f64::NAN, 0.0]),
                CurveSeg::LineTo([f64::NAN, 0.0]),
                CurveSeg::QuadTo([f64::NAN, 0.0], [f64::NAN, 0.0]),
                CurveSeg::CubicTo([f64::NAN, 0.0], [f64::NAN, 0.0], [f64::NAN, 0.0]),
            ]);
            ax.ellipse_data([f64::NAN, 0.0], 0.2, 0.1);
            ax.arc_data([f64::MAX, 0.0], f64::MAX, 0.0, 90.0);
            ax.rect_data(f64::NAN, 0.0, 1.0, 1.0);
        }
        fig.finish()
    });
    assert!(svg.contains("secondary"));
}

#[test]
fn grid_ref_lines_origin_axes_and_fill_polygon_guards_render() {
    let svg = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.xlim(0.0, 4.0)
            .ylim(0.0, 4.0)
            .grid(true)
            .minor_grid(true)
            .ticks_x(TickSpec::Step {
                major: 2.0,
                minor: Some(1.0),
                decimals: None,
            })
            .ticks_y(TickSpec::Step {
                major: 1.0,
                minor: Some(0.5),
                decimals: None,
            })
            .origin_axes(0.0, 0.0)
            .origin_x_bounds(0.0, 4.0)
            .origin_y_bounds(0.0, 4.0)
            .inward_ticks(true)
            .ticks_x_rotation(-30.0)
            .ticks_y_rotation(20.0)
            .xlabel("x")
            .ylabel("y");
        ax.plot(&[0.1, 2.0, 3.9], &[0.2, 2.0, 3.8]);
        ax.hline(f64::NAN);
        ax.vline(f64::NAN);
        ax.ray(f64::NAN, 0.0, RayEndpoint::Horizontal);
        ax.ray(0.0, f64::NAN, RayEndpoint::Vertical);
        ax.ray(0.0, 0.0, RayEndpoint::Coords(f64::NAN, f64::NAN));
        ax.ray(0.0, 0.0, RayEndpoint::Slope(1.0));
        let mut fb = FillBetween::new(&[0.0, 1.0, 2.0], &[1.0, 1.0, 1.0], None);
        fb.where_fn(|x, _, _| x == 0.0);
        ax.add_fill_between(fb);
        ax.finish(360.0, 260.0)
    });
    assert_valid_svg(&svg);
    assert!(svg.contains(">x</text>"));
}

#[test]
fn data_shapes_draw_circles_ellipses_arcs_rects_and_polycurves() {
    let svg = assert_deterministic(|| {
        let mut ax = Axes::new();
        // A wide, short panel turns a data circle into a pixel ellipse.
        ax.circle_data([2.0, 2.0], 0.8).color(TERRACOTTA);
        ax.ellipse_data([4.0, 2.0], 1.0, 0.4).color(TERRACOTTA);
        ax.arc_data([1.0, 1.0], 0.7, 0.0, 270.0).color(TERRACOTTA);
        ax.rect_data(0.2, 0.2, 1.0, 0.5).color(TERRACOTTA);
        ax.polycurve_data(&[
            CurveSeg::MoveTo([0.0, 0.0]),
            CurveSeg::LineTo([1.0, 0.0]),
            CurveSeg::QuadTo([1.5, 0.5], [0.5, 1.0]),
            CurveSeg::CubicTo([0.4, 1.2], [0.2, 1.2], [0.0, 1.0]),
            CurveSeg::Close,
        ])
        .color(TERRACOTTA);
        ax.arrow_data([0.0, 0.0], [1.0, 1.0]).color(Color::BLACK);
        ax.arrow_data([1.0, 0.0], [0.0, 1.0]).double_headed(true).color(Color::BLACK);
        ax.arrow_data([f64::NAN, 0.0], [0.0, 1.0]);
        ax.circle_data([0.5, 0.5], 0.2)
            .width(f64::NAN)
            .double_headed(true)
            .show_cell_ids(true)
            .show_node_ids(true);
        ax.finish(480.0, 200.0)
    });
    assert!(svg.contains("<ellipse "), "expected the stretched circle and explicit ellipse");
    assert!(svg.contains("<rect "), "expected the data rectangle");
    assert!(svg.contains("<path "), "expected the polycurve");
}

#[test]
fn constant_field_colorbar_label_renders_for_all_four_positions() {
    let (xs, ys, zs) = sample_grid(0.0, 1.0, 0.0, 1.0, 9, 9, |_, _| 42.0);
    for pos in [ColorbarPos::Right, ColorbarPos::Left, ColorbarPos::Bottom, ColorbarPos::Top] {
        let mut ax = Axes::new();
        ax.contour(&xs, &ys, &zs)
            .filled(true)
            .lines(false)
            .colorbar(true)
            .colorbar_pos(pos)
            .colorbar_label("$c$")
            .colorbar_decimals(0)
            .line_width(f64::NAN)
            .label_font_size(f64::NAN);
        let svg = ax.finish(460.0, 340.0);
        assert_valid_svg(&svg);

        let vertical = matches!(pos, ColorbarPos::Right | ColorbarPos::Left);
        let mut bands = 0;
        for tag in element_tags(&svg, "rect") {
            let filled = attr_value(tag, "fill").is_some_and(|fill| fill != "none");
            let matches_bar = if vertical {
                attr_value(tag, "width") == Some("9.5")
            } else {
                attr_value(tag, "height") == Some("9.5")
            };
            if filled && matches_bar {
                bands += 1;
            }
        }
        assert_eq!(bands, 1, "expected one colorbar band for {pos:?}");

        let labels = element_tags(&svg, "text")
            .iter()
            .filter(|tag| attr_value(tag, "font-size").is_some_and(|size| size == "9"))
            .count();
        assert!(labels >= 2, "expected the numeric tick and the colorbar label for {pos:?}");
        assert!(svg.contains("font-style=\"italic\">c</tspan>"), "colorbar label text missing for {pos:?}");
        assert!(svg.contains(">42</text>"), "constant tick label missing for {pos:?}");
    }
}

#[test]
fn regular_colorbar_labels_and_crowded_ticks_render_on_every_side() {
    let (xs, ys, zs) = sample_grid(0.0, 1.0, 0.0, 1.0, 7, 7, |x, y| x + 2.0 * y);
    let levels: Vec<f64> = (0..=10).map(|k| k as f64 * 0.4).collect();
    for pos in [ColorbarPos::Right, ColorbarPos::Left, ColorbarPos::Bottom, ColorbarPos::Top] {
        let mut ax = Axes::new();
        ax.contour(&xs, &ys, &zs)
            .levels(&levels)
            .filled(true)
            .lines(false)
            .colorbar(true)
            .colorbar_pos(pos)
            .colorbar_label("$g$")
            .colorbar_decimals(1);
        let svg = ax.finish(360.0, 150.0);
        assert_valid_svg(&svg);
        assert!(
            svg.contains("font-style=\"italic\">g</tspan>"),
            "regular colorbar label missing for {pos:?}"
        );

        let mut unlabeled = Axes::new();
        unlabeled
            .contour(&xs, &ys, &zs)
            .levels(&levels)
            .filled(true)
            .lines(false)
            .colorbar(true)
            .colorbar_pos(pos);
        assert_valid_svg(&unlabeled.finish(360.0, 150.0));
    }
}

#[test]
fn constant_field_with_explicit_colors_uses_the_first_swatch() {
    let (xs, ys, zs) = sample_grid(0.0, 1.0, 0.0, 1.0, 7, 7, |_, _| -3.0);
    let mut ax = Axes::new();
    ax.contour(&xs, &ys, &zs)
        .filled(true)
        .lines(false)
        .colorbar(true)
        .colors(&[TERRACOTTA])
        .fill_alpha(0.5);
    let svg = ax.finish(380.0, 260.0);
    assert!(svg.contains(&TERRACOTTA.to_hex()), "explicit constant color missing");
    let filled = element_tags(&svg, "rect")
        .iter()
        .filter(|tag| attr_value(tag, "fill") == Some(TERRACOTTA.to_hex().as_str()))
        .count();
    assert_eq!(filled, 1, "expected exactly the colorbar band to use the explicit color");
}

#[test]
fn legend_best_position_and_marker_none_are_safe() {
    let svg = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.plot(&[0.0, 1.0], &[0.0, 1.0]).label("data").marker(Marker::None);
        ax.legend(LegendPos::Best).title("Legend");
        ax.finish(300.0, 200.0)
    });
    assert!(svg.contains("Legend"));
    assert!(svg.contains("data"));
}

#[test]
fn annotation_guards_and_short_arrows_are_safe() {
    let mut canvas = Canvas::new(220.0, 160.0);
    let stroke = Stroke::medium().with_color(Color::BLACK);
    // Non-finite tips and directions draw nothing.
    arrow_head(&mut canvas, [f64::NAN, 0.0], [1.0, 0.0], &stroke);
    arrow_head(&mut canvas, [10.0, 10.0], [0.0, 0.0], &stroke);
    load_arrow(&mut canvas, [f64::NAN, 0.0], [1.0, 0.0], 20.0, &stroke);
    load_arrow(&mut canvas, [20.0, 20.0], [0.0, 0.0], 20.0, &stroke);
    // A shaft no longer than the head, and a two-point polyline whose last segment is short.
    load_arrow(&mut canvas, [30.0, 30.0], [1.0, 0.0], 1.0, &stroke);
    load_arrow(&mut canvas, [40.0, 30.0], [1.0, 0.0], f64::NAN, &stroke);
    arrow_polyline(&mut canvas, &[[10.0, 50.0], [12.0, 50.0]], &stroke);
    arrow_polyline(&mut canvas, &[[10.0, 60.0], [40.0, 60.0], [70.0, 60.0]], &stroke);
    // Zero-length and reversed dimensions.
    dimension_h(&mut canvas, 150.0, 50.0, 80.0, -8.0, "L");
    dimension_v(&mut canvas, 120.0, 40.0, 100.0, 6.0, "H");
    // Degenerate supports, symmetry lines, and leaders.
    support_fixed(&mut canvas, [30.0, 120.0], [0.0, -1.0], 1.0);
    support_roller(&mut canvas, [60.0, 120.0], [0.0, 1.0], 0.0);
    symmetry_line(&mut canvas, [10.0, 10.0], [10.0, 10.0]);
    leader(&mut canvas, [10.0, 10.0], [10.0, 10.0], "none");
    let svg = canvas.finish();
    assert_valid_svg(&svg);
    assert!(svg.contains(">L</text>"));
    assert!(svg.contains(">H</text>"));
    // The two short arrow tests still draw filled heads.
    assert!(element_tags(&svg, "polygon").len() >= 2);
}

#[test]
fn figure_guard_branches_and_span_without_growth_render() {
    let mut fig = Figure::new(300.0, 200.0);
    fig.title_font_size(0.0).title_x(f64::NAN);
    fig.grid(2, 2);
    fig.axes_span(0..1, 0..1).plot(&[0.0, 1.0], &[0.0, 1.0]);
    fig.axes_span(0..1, 0..3).plot(&[0.0, 1.0], &[0.0, 1.0]);
    fig.axes_span(0..2, 0..2).plot(&[0.0, 1.0], &[1.0, 0.0]);
    let svg = fig.finish();
    assert_valid_svg(&svg);
    assert_eq!(element_tags(&svg, "svg").len(), 1);
}

#[test]
fn canvas_label_group_transform_and_path_builder_branches() {
    let mut canvas = Canvas::new(200.0, 120.0);
    let label = figsvg::Label {
        fragment: "<text x=\"0\" y=\"0\">L</text>".to_string(),
        width_px: 10.0,
        height_px: 7.0,
        depth_px: 2.0,
    };
    canvas.label(&label, [10.0, 20.0], Anchor::StartBaseline);
    canvas.label(&label, [10.0, 20.0], Anchor::MiddleTop);
    canvas.label(&label, [10.0, 20.0], Anchor::EndBottom);
    canvas.label(
        &figsvg::Label {
            fragment: String::new(),
            width_px: 0.0,
            height_px: 0.0,
            depth_px: 0.0,
        },
        [0.0, 0.0],
        Anchor::StartBaseline,
    );
    canvas.label(
        &figsvg::Label {
            fragment: "x".to_string(),
            width_px: f64::NAN,
            height_px: 1.0,
            depth_px: 1.0,
        },
        [0.0, 0.0],
        Anchor::StartBaseline,
    );

    let mut empty = PathBuilder::new();
    empty
        .line_to([1.0, 1.0])
        .quad_to([2.0, 2.0], [3.0, 3.0])
        .cubic_to([1.0, 2.0], [2.0, 3.0], [3.0, 4.0])
        .arc_to(1.0, 1.0, 0.0, false, true, [4.0, 4.0])
        .close();
    assert!(empty.is_empty());
    empty
        .move_to([0.0, 0.0])
        .line_to([1.0, 1.0])
        .quad_to([2.0, 2.0], [3.0, 3.0])
        .cubic_to([1.0, 2.0], [2.0, 3.0], [3.0, 4.0])
        .arc_to(1.0, 1.0, 0.0, false, true, [4.0, 4.0])
        .close();
    assert!(!empty.is_empty());
    canvas.path(&empty.finish(), &Stroke::hairline(), None);

    canvas.rounded_rect(10.0, 10.0, 20.0, 10.0, 0.0, &Stroke::hairline(), None);
    canvas.rounded_rect(10.0, 10.0, 20.0, 10.0, 3.0, &Stroke::hairline(), None);
    canvas.group(None, None, |c| c.text("plain", [5.0, 5.0], 8.0, Anchor::StartBaseline, Color::BLACK));
    canvas.group(Some(Transform::scale(2.0)), None, |c| {
        c.circle([1.0, 1.0], 1.0, &Stroke::hairline(), None)
    });
    let clip = canvas.clip_rect(0.0, 0.0, 30.0, 30.0);
    canvas.group(None, Some(clip), |c| c.rect(1.0, 1.0, 2.0, 2.0, &Stroke::hairline(), None));
    canvas.group(Some(Transform::translate_rotate_scale(1.0, 2.0, 15.0, 0.0, 0.0, 1.5)), Some(clip), |c| {
        c.line([0.0, 0.0], [1.0, 1.0], &Stroke::hairline())
    });
    assert_eq!(canvas.width_px(), 200.0);
    assert_eq!(canvas.height_px(), 120.0);
    let svg = canvas.finish();
    assert_valid_svg(&svg);
    assert!(svg.contains("translate(10 20)"));
}

#[test]
fn marker_none_style_draws_no_marker() {
    let mut canvas = Canvas::new(120.0, 90.0);
    canvas.marker([20.0, 20.0], &MarkerStyle::filled(Marker::None, Color::BLACK));
    for (i, shape) in [
        Marker::Circle,
        Marker::Square,
        Marker::TriangleUp,
        Marker::TriangleDown,
        Marker::Diamond,
        Marker::Cross,
        Marker::Plus,
        Marker::Star,
    ]
    .into_iter()
    .enumerate()
    {
        let at = [15.0 + 12.0 * i as f64, 50.0];
        canvas.marker(at, &MarkerStyle::filled(shape, Color::BLACK));
    }
    canvas.rich_text("kept", [10.0, 80.0], 10.0, Anchor::StartBaseline, Color::BLACK);
    let svg = canvas.finish();
    assert!(svg.contains("kept"));
    assert!(svg.matches("<circle ").count() >= 1);
    assert!(svg.matches("<polygon ").count() >= 4);
}
