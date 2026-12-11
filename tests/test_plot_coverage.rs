mod common;

use common::assert_deterministic;
use figsvg::{
    Anchor, Axes, BarLabelPos, Color, Colormap, Figure, FillBetween, FrameSpines, HistStyle, Histogram, LegendPos, LinePlot, RayEndpoint, Stroke,
    TickSpec, STEEL_BLUE, TERRACOTTA,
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
