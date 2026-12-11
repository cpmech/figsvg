//! Regression tests for bounds safety, RFC 8259 JSON, RFC 4180 CSV, XML 1.0 escaping,
//! multi-panel sharing, log-scale bars/histograms, contour edge cases, and CLI argument handling.

mod common;

use std::io::Write;
use std::process::{Command, Stdio};

use common::{assert_deterministic, assert_valid_svg};
use figsvg::annotate::{leader, support_fixed};
use figsvg::canvas::{Anchor, Canvas, PathBuilder};
use figsvg::diagram::{draw_mesh_2d, MeshStyle};
use figsvg::geom::{normalize, Rect};
use figsvg::math;
use figsvg::plot::contour::{ColorbarPos, ContourPlot};
use figsvg::plot::hist::HistStyle;
use figsvg::plot::legend::LegendPos;
use figsvg::plot::shapes::{CurveSeg, DataShape};
use figsvg::plot::ticks::{generate_ticks, Scale, TickSpec};
use figsvg::spec::{parse_csv, render_json, render_json_with_base, SPEC_SCHEMA};
use figsvg::style::{Color, Stroke, STEEL_BLUE, TERRACOTTA};
use figsvg::{Axes, Figure};

fn render_ax(ax: &Axes, w: f64, h: f64) -> String {
    let mut c = Canvas::new(w, h);
    ax.render_to(&mut c, Rect::new(0.0, 0.0, w, h));
    c.finish()
}

fn figsvg_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_figsvg"))
}

#[test]
fn hostile_bounds_and_nesting_guards_never_panic_or_oom() {
    // Huge support width caps hatch ticks instead of overflowing.
    let svg_support = assert_deterministic(|| {
        let mut c = Canvas::new(200.0, 200.0);
        support_fixed(&mut c, [100.0, 100.0], [0.0, -1.0], 1e100);
        c.finish()
    });
    assert!(svg_support.matches("<line ").count() <= 4100);

    // Extreme Figure grid dimensions, histogram bin counts, and 2D grid divisions clamp cleanly.
    let svg_clamped = assert_deterministic(|| {
        let mut fig = Figure::new(360.0, 240.0);
        fig.grid(1_000_000, 1_000_000);
        let ax = fig.axes(1_000_000, 1_000_000);
        ax.hist(&[1.0, 2.0, 3.0, 4.0]).bins(1_000_000);
        ax.grid_2d(0.0, 1.0, 0.0, 1.0, 1_000_000, 1_000_000);
        fig.axes_span(1_000_000..2_000_000, 1_000_000..2_000_000).plot(&[0.0, 1.0], &[0.0, 1.0]);
        fig.finish()
    });
    assert!(svg_clamped.contains("<svg "));

    // Deeply nested math brace groups return an explicit error instead of overflowing the stack.
    let deep = format!("{}{}", "{".repeat(60), "x".to_string() + &"}".repeat(60));
    assert!(math::label(&deep, 10.0).is_err());

    // Hostile large integers in JSON specs are safely clamped or rejected without panicking.
    let hostile_json = r#"{
        "width": 320,
        "height": 220,
        "grid": [1e9, 1],
        "panels": [{
            "row": 1e30,
            "col": 0,
            "row_span": 1e30,
            "col_span": 1,
            "ticks_x": 1e30,
            "series": [
                {"type": "hist", "values": [1, 2, 3], "bins": 1e30},
                {"type": "grid_2d", "xlim": [0, 1], "ylim": [0, 1], "nx": 1e20, "ny": 1e20}
            ]
        }]
    }"#;
    let svg = render_json(hostile_json).expect("hostile JSON numbers clamp safely");
    assert_valid_svg(&svg);
}

#[test]
fn render_json_disallows_filesystem_csv_while_render_json_with_base_allows_it() {
    let dir = std::env::temp_dir().join(format!("figsvg_csv_policy_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let csv_path = dir.join("sample.csv");
    std::fs::write(&csv_path, "x,y\n0,1\n1,3\n2,5\n").expect("write csv");

    let spec = r#"{
        "width": 300,
        "height": 200,
        "series": [{"type": "line", "csv": "sample.csv", "x_col": "x", "y_col": "y"}]
    }"#;

    let err = render_json(spec).expect_err("render_json must not access the filesystem");
    assert!(err.contains("csv"));

    let svg = render_json_with_base(spec, Some(&dir)).expect("render_json_with_base reads csv");
    assert_valid_svg(&svg);
    assert!(svg.contains("<polyline "));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn xml_illegal_control_characters_are_stripped_from_svg_output() {
    let svg = assert_deterministic(|| {
        let mut c = Canvas::new(240.0, 120.0);
        c.text(
            "A\u{0000}B\u{0008}C\u{000C}D\u{FFFE}E\u{FFFF}F\tG",
            [20.0, 60.0],
            10.0,
            Anchor::StartBaseline,
            Color::BLACK,
        );
        c.finish()
    });
    assert!(!svg.contains('\u{0000}'));
    assert!(!svg.contains('\u{0008}'));
    assert!(!svg.contains('\u{000C}'));
    assert!(!svg.contains('\u{FFFE}'));
    assert!(!svg.contains('\u{FFFF}'));
    assert!(svg.contains("ABCDEF\tG"));

    // Verify librsvg parses the sanitized SVG without XML errors when installed.
    if let Ok(mut child) = Command::new("rsvg-convert")
        .args(["--format=png"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(svg.as_bytes());
        }
        let out = child.wait_with_output().expect("rsvg-convert");
        assert!(out.status.success(), "rsvg stderr: {}", String::from_utf8_lossy(&out.stderr));
    }
}

#[test]
fn figure_share_x_share_y_and_shared_colorbar_unify_limits_and_levels() {
    // Stacked panels with different x-ranges unify x-limits under share_x(true).
    let svg_xy = assert_deterministic(|| {
        let mut fig = Figure::new(560.0, 480.0);
        fig.grid(2, 2).share_x(true).share_y(true).align_labels(true);
        fig.axes(0, 0).margins(0.0, 0.0).plot(&[0.0, 2.0], &[0.0, 10.0]);
        fig.axes(0, 1).margins(0.0, 0.0).plot(&[0.0, 5.0], &[0.0, 50.0]);
        fig.axes(1, 0).margins(0.0, 0.0).plot(&[0.0, 10.0], &[0.0, 2.0]);
        fig.axes(1, 1).margins(0.0, 0.0).plot(&[0.0, 20.0], &[0.0, 4.0]);
        fig.finish()
    });
    // Bottom-left panel (col 0) adopts col 0's shared x-range [0, 10]; top-left adopts row 0's y-range [0, 50].
    assert!(svg_xy.contains(">50</text>"));
    assert!(svg_xy.contains(">20</text>"));

    // Shared colorbar unifies auto contour levels across panels with different z ranges.
    let svg_cb = assert_deterministic(|| {
        let mut fig = Figure::new(560.0, 260.0);
        fig.grid(1, 2).shared_colorbar(ColorbarPos::Right);
        let xs = [0.0, 1.0, 2.0];
        let ys = [0.0, 1.0, 2.0];
        let z_low = [0.0, 0.5, 1.0, 0.5, 1.0, 1.5, 1.0, 1.5, 2.0];
        let z_high = [2.0, 4.0, 6.0, 4.0, 6.0, 8.0, 6.0, 8.0, 10.0];
        fig.axes(0, 0).contour(&xs, &ys, &z_low).colorbar(true).colorbar_label("$u$");
        fig.axes(0, 1).contour(&xs, &ys, &z_high).colorbar(true);
        fig.finish()
    });
    assert!(svg_cb.contains(">10</text>"));
    assert!(svg_cb.contains(">0</text>"));
}

#[test]
fn top_colorbar_does_not_overlap_panel_title() {
    let xs = [0.0, 1.0, 2.0];
    let ys = [0.0, 1.0, 2.0];
    let zs = [0.0, 1.0, 2.0, 1.0, 2.0, 3.0, 2.0, 3.0, 4.0];

    let svg = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.title("TopColorbarTitle").xlabel("$x$").ylabel("$y$");
        ax.contour(&xs, &ys, &zs)
            .colorbar(true)
            .colorbar_pos(ColorbarPos::Top)
            .colorbar_label("$f$");
        ax.legend(LegendPos::OutsideTop);
        render_ax(&ax, 360.0, 280.0)
    });

    // Extract title text y coordinate and verify it sits above every colorbar rect.
    let title_marker = ">TopColorbarTitle</text>";
    let title_pos = svg.find(title_marker).expect("title present");
    let line_start = svg[..title_pos].rfind("<text ").expect("text start");
    let tag = &svg[line_start..title_pos];
    let y_attr = tag.split("y=\"").nth(1).and_then(|s| s.split('"').next()).expect("y attr");
    let title_y: f64 = y_attr.parse().expect("finite title y");
    assert!(title_y > 0.0 && title_y < 40.0, "expected title near top, got y={title_y}");

    // Ensure colorbar band rects sit below title_y.
    let mut found_band = false;
    for chunk in svg.split("<rect ").skip(1) {
        if chunk.contains("height=\"9.5\"") {
            let ry: f64 = chunk
                .split("y=\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
                .expect("rect y")
                .parse()
                .expect("finite rect y");
            assert!(ry > title_y, "top colorbar y={ry} must lie below title baseline y={title_y}");
            found_band = true;
        }
    }
    assert!(found_band, "expected horizontal top colorbar rects");
}

#[test]
fn subnormal_vectors_normalize_cleanly_without_nan_or_inf() {
    let unit = normalize([1e-310, 0.0]);
    assert!((unit[0] - 1.0).abs() < 1e-12 && unit[1].abs() < 1e-12);
    let unit2 = normalize([0.0, -1e-315]);
    assert!(unit2[0].abs() < 1e-12 && (unit2[1] + 1.0).abs() < 1e-12);
    let fallback = normalize([f64::NAN, 1.0]);
    assert_eq!(fallback, [1.0, 0.0]);

    let svg = assert_deterministic(|| {
        let mut c = Canvas::new(200.0, 200.0);
        support_fixed(&mut c, [100.0, 100.0], [1e-310, 0.0], 30.0);
        leader(&mut c, [50.0, 50.0], [50.0 + 1e-310, 50.0], "tiny");
        c.finish()
    });
    assert!(svg.contains("<line "));
}

#[test]
fn small_magnitude_contours_and_single_level_isolines_render() {
    let xs = [0.0, 1.0, 2.0];
    let ys = [0.0, 1.0, 2.0];
    let zs: Vec<f64> = [0.0, 1.0, 2.0, 1.0, 2.0, 3.0, 2.0, 3.0, 4.0].iter().map(|v| v * 1e-18).collect();

    // Small-magnitude 1e-18 contour with scientific colorbar produces non-zero scientific labels.
    let svg_small = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.contour(&xs, &ys, &zs).colorbar(true).colorbar_scientific(true).colorbar_decimals(1);
        render_ax(&ax, 360.0, 260.0)
    });
    assert!(svg_small.contains("10"));
    assert!(svg_small.contains("-18") || svg_small.contains("−18"));

    // Single-level isoline without filled bands renders a polyline instead of returning early.
    let z_unit = [-1.0, 0.0, 1.0, -1.0, 0.0, 1.0, -1.0, 0.0, 1.0];
    let svg_single = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.contour(&xs, &ys, &z_unit).filled(false).lines(true).levels(&[0.0]);
        render_ax(&ax, 300.0, 220.0)
    });
    assert!(svg_single.contains("<polyline "));

    // ContourPlot::from_grid rejects mismatched grid gracefully without panicking.
    let bad = ContourPlot::from_grid(&[0.0, 1.0], &[0.0, 1.0], &[0.0]);
    let mut ax = Axes::new();
    ax.add_contour(bad);
    assert_valid_svg(&render_ax(&ax, 240.0, 180.0));
}

#[test]
fn large_value_formatting_scientific_rollover_and_extreme_log_ticks_are_clean() {
    // Bar labels and slope icons format values >= 1e15 scientifically instead of saturating to i64::MAX.
    let svg_big = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.bar_labels(&["Huge"], &[1e20]).value_labels(figsvg::BarLabelPos::Edge);
        ax.slope_icon(1e20, 0.0, 5e19).length_px(24.0);
        render_ax(&ax, 320.0, 240.0)
    });
    assert!(!svg_big.contains("9223372036854775807"));

    // Log ticks near f64::MAX never produce non-finite tick positions or labels.
    let ts = generate_ticks(1e305, 1e308, Scale::Log10, &TickSpec::Auto, 200.0, false);
    assert!(ts.major.iter().all(|t| t.value.is_finite() && !t.label.contains("inf")));
    assert!(ts.minor.iter().all(|v| v.is_finite()));
}

#[test]
fn slope_icon_handles_inverted_axes_and_pixel_length() {
    let svg = assert_deterministic(|| {
        let mut fig = Figure::new(560.0, 240.0);
        fig.grid(1, 2);
        {
            let ax = fig.axes(0, 0);
            ax.invert_x(true).xlim(0.0, 10.0).ylim(0.0, 10.0);
            ax.plot(&[0.0, 10.0], &[0.0, 10.0]);
            ax.slope_icon(1.0, 5.0, 5.0).above(true).length_px(28.0);
        }
        {
            let ax = fig.axes(0, 1);
            ax.invert_y(true).xlim(0.0, 10.0).ylim(0.0, 10.0);
            ax.plot(&[0.0, 10.0], &[0.0, 10.0]);
            ax.slope_icon(1.0, 5.0, 5.0).above(false).length_px(28.0);
        }
        fig.finish()
    });
    assert_eq!(svg.matches("<polygon ").count(), 2);
}

#[test]
fn log_scale_bars_and_histograms_render_valid_geometry() {
    // Vertical and horizontal bar charts on log axes emit rects.
    let svg_bars = assert_deterministic(|| {
        let mut fig = Figure::new(560.0, 240.0);
        fig.grid(1, 2);
        {
            let ax = fig.axes(0, 0);
            ax.log_y(true);
            ax.bar_labels(&["A", "B", "C"], &[1.0, 10.0, 100.0]);
        }
        {
            let ax = fig.axes(0, 1);
            ax.log_x(true);
            ax.bar_labels(&["A", "B", "C"], &[1.0, 10.0, 100.0]).horizontal(true);
        }
        fig.finish()
    });
    assert!(svg_bars.matches("<rect ").count() >= 6);

    // All four histogram styles on log_y render cleanly.
    let samples = [1.0, 1.2, 2.0, 2.1, 2.2, 2.3, 3.0, 3.5, 4.0];
    let svg_hists = assert_deterministic(|| {
        let mut fig = Figure::new(600.0, 400.0);
        fig.grid(2, 2);
        for (idx, style) in [HistStyle::Bar, HistStyle::BarStacked, HistStyle::Step, HistStyle::StepFilled]
            .into_iter()
            .enumerate()
        {
            let ax = fig.subplot(idx);
            ax.log_y(true);
            ax.hist_multi(&[&samples, &[1.5, 2.5, 3.5]], &["a", "b"]).bins(4).style(style);
        }
        fig.finish()
    });
    assert!(svg_hists.contains("<rect "));
    assert!(svg_hists.contains("<polyline "));
    assert!(svg_hists.contains("<polygon "));
}

#[test]
fn json_rfc8259_schema_validity_and_csv_rfc4180_edge_cases() {
    // SPEC_SCHEMA itself must render cleanly via render_json.
    let schema_svg = render_json(SPEC_SCHEMA).expect("SPEC_SCHEMA must render cleanly");
    assert_valid_svg(&schema_svg);

    // UTF-16 surrogate pair decodes into the exact supplementary Unicode scalar (U+1D70E = '𝜎').
    let surrogate_spec = r#"{
        "width": 260,
        "height": 180,
        "title": "\uD835\uDF0E",
        "series": [{"type": "line", "x": [0, 1], "y": [0, 1]}]
    }"#;
    let svg_surrogate = render_json(surrogate_spec).expect("valid surrogate pair decodes");
    assert!(svg_surrogate.contains('\u{1D70E}'));

    // RFC 8259 rejections: lone surrogates, raw control characters, leading zeros, trailing dot, overflow.
    for invalid in [
        r#"{"title": "\uD835"}"#,
        r#"{"title": "\uD835\u0041"}"#,
        r#"{"title": "\uDF0E"}"#,
        "{\"title\": \"line1\nline2\"}",
        r#"{"width": 01}"#,
        r#"{"width": -01}"#,
        r#"{"width": 1.}"#,
        r#"{"width": 1e}"#,
        r#"{"width": 1e500}"#,
    ] {
        assert!(render_json(invalid).is_err(), "expected invalid JSON to error: {invalid}");
    }

    // RFC 4180 CSV: UTF-8 BOM, quoted commas, escaped quotes "", semicolon inside quotes, nan/inf headers.
    let bom_csv = "\u{feff}\"x, [m]\",\"stress \"\"max\"\"\",y\n0.0,10.0,1.0\n1.0,20.0,2.0\n";
    let table = parse_csv(bom_csv).expect("BOM and quoted CSV parses");
    assert_eq!(table.headers, vec!["x, [m]", "stress \"max\"", "y"]);
    assert_eq!(table.column("x, [m]").expect("col"), vec![0.0, 1.0]);
    assert_eq!(table.column("stress \"max\"").expect("col"), vec![10.0, 20.0]);

    let semi_csv = "\"a,b\";c\n1;2\n3;4\n";
    let t_semi = parse_csv(semi_csv).expect("semicolon outside quotes detected");
    assert_eq!(t_semi.headers, vec!["a,b", "c"]);
    assert_eq!(t_semi.column("c").expect("c"), vec![2.0, 4.0]);

    // Header cell literally named "inf" or "nan" is treated as a header, not finite numeric data.
    let nan_hdr = "inf,nan\n1.0,2.0\n";
    let t_nan = parse_csv(nan_hdr).expect("inf/nan header row recognized");
    assert_eq!(t_nan.headers, vec!["inf", "nan"]);
    assert_eq!(t_nan.column("inf").expect("inf"), vec![1.0]);
}

#[test]
fn api_polish_shapes_mesh_style_arcs_paths_barred_math_and_insets() {
    // DataShape public constructors, PartialEq, and Axes::add_shape.
    let mut s1 = DataShape::circle([0.5, 0.5], 0.25);
    s1.color(STEEL_BLUE);
    let mut s2 = DataShape::circle([0.5, 0.5], 0.25);
    s2.color(STEEL_BLUE);
    assert_eq!(s1, s2);
    let curve = DataShape::polycurve(&[
        CurveSeg::MoveTo([0.0, 0.0]),
        CurveSeg::LineTo([0.5, 0.5]),
        CurveSeg::QuadTo([0.75, 0.0], [1.0, 0.5]),
        CurveSeg::Close,
    ]);
    let svg_shapes = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.xlim(0.0, 1.0).ylim(0.0, 1.0);
        ax.add_shape(s1.clone())
            .add_shape(curve.clone())
            .add_shape(DataShape::rect(0.1, 0.1, 0.2, 0.2))
            .add_shape(DataShape::arc([0.5, 0.5], 0.3, 0.0, 180.0))
            .add_shape(DataShape::polyline(&[[0.0, 0.2], [0.4, 0.8]]))
            .add_shape(DataShape::polygon(&[[0.6, 0.1], [0.9, 0.1], [0.75, 0.4]]));
        render_ax(&ax, 300.0, 240.0)
    });
    assert!(svg_shapes.contains("<ellipse "));
    assert!(svg_shapes.contains("<path "));

    // MeshStyle builders + collapsed degenerate quad [0, 1, 2, 2] skips self-edge without artifacts.
    let svg_mesh = assert_deterministic(|| {
        let mut c = Canvas::new(240.0, 180.0);
        let style = MeshStyle::new()
            .show_nodes(true)
            .show_node_ids(true)
            .show_cell_ids(true)
            .node_radius(2.5)
            .node_color(TERRACOTTA)
            .id_font_size(8.0);
        let nodes = [[20.0, 150.0], [200.0, 150.0], [110.0, 30.0]];
        draw_mesh_2d(&mut c, &nodes, &[&[0, 1, 2, 2], &[0, 1]], &style);
        c.finish()
    });
    assert!(svg_mesh.contains("r=\"2.5\""));
    assert!(svg_mesh.contains(">0</text>"));

    // Near-360-degree arc falls back to <circle> instead of vanishing; PathBuilder ignores commands before move_to.
    let svg_arc = assert_deterministic(|| {
        let mut c = Canvas::new(200.0, 200.0);
        c.arc([100.0, 100.0], 40.0, 0.0, 359.9999, &Stroke::medium());
        let mut pb = PathBuilder::new();
        pb.line_to([10.0, 10.0])
            .quad_to([1.0, 1.0], [2.0, 2.0])
            .cubic_to([1.0, 1.0], [2.0, 2.0], [3.0, 3.0])
            .arc_to(5.0, 5.0, 0.0, false, false, [4.0, 4.0])
            .close();
        assert!(pb.finish().is_empty());
        c.finish()
    });
    assert!(svg_arc.contains("<circle "));

    // Barred accents inside \sqrt reject nested accents and multi-character bases.
    assert!(math::label(r"\sqrt{\hat{\bar{x}}}", 10.0).is_err());
    assert!(math::label(r"\sqrt{\bar{ab}}", 10.0).is_err());
    assert!(math::label(r"\sqrt{\hat{x}}", 10.0).is_ok());

    // Non-finite InsetSpec coordinates clamp cleanly to safe defaults, and hidden-tick insets respect hide_xticks/yticks.
    let svg_inset = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.plot(&[0.0, 1.0], &[0.0, 1.0]);
        let inset = ax.inset(f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::NAN);
        inset.axes_mut().hide_xticks(true).hide_yticks(true).plot(&[0.0, 1.0], &[0.0, 1.0]);
        render_ax(&ax, 320.0, 240.0)
    });
    assert!(svg_inset.contains("<rect "));
}

#[test]
fn cli_help_flags_stdin_csv_and_validation_work() {
    // Subcommand --help prints usage and succeeds.
    for args in [&["render", "--help"][..], &["plot", "-h"][..]] {
        let out = figsvg_bin().args(args).output().expect("run help");
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stdout).contains("USAGE:"));
    }

    // Unknown option on render is rejected instead of treated as a filename.
    let bad_render = figsvg_bin().args(["render", "--unknown-flag"]).output().expect("run bad render");
    assert!(!bad_render.status.success());
    assert!(String::from_utf8_lossy(&bad_render.stderr).contains("unknown option"));

    // Plot accepts flags before the CSV path and "-" for stdin CSV.
    let mut child = figsvg_bin()
        .args(["plot", "--grid", "--width", "340", "--height", "220", "--x", "0", "--y", "1", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn plot stdin");
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(b"x,y\n0,0\n1,2\n2,4\n").expect("write csv stdin");
    }
    let out = child.wait_with_output().expect("wait plot stdin");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let svg = String::from_utf8(out.stdout).expect("utf8");
    assert_valid_svg(&svg);
    assert!(svg.contains("<polyline "));

    // Reject empty --y, non-positive --width / --height, and extra positional arguments.
    for bad_args in [
        &["plot", "--y", "", "-"][..],
        &["plot", "--y", " , ", "-"][..],
        &["plot", "--width", "-10", "-"][..],
        &["plot", "--height", "0", "-"][..],
        &["plot", "--width", "nan", "-"][..],
        &["plot", "a.csv", "b.csv"][..],
    ] {
        let out = figsvg_bin().args(bad_args).output().expect("run invalid plot");
        assert!(!out.status.success(), "expected failure for {bad_args:?}");
    }
}

#[test]
fn degenerate_shapes_contour_shared_levels_and_parser_branches() {
    // Exercise DataShape builders, degenerate guards, equal-aspect circle, arrow, ellipse, mesh, and legend swatches.
    let svg_shapes = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.equal_axes(true).xlim(0.0, 1.0).ylim(0.0, 1.0).legend(LegendPos::UpperRight);

        let mut c = DataShape::circle([0.5, 0.5], 0.2);
        c.stroke(Stroke::medium())
            .dotted()
            .fill(STEEL_BLUE)
            .no_fill()
            .label("circle")
            .stop_clip(true);
        ax.add_shape(c);

        let mut e = DataShape::ellipse([0.5, 0.5], 0.3, 0.15);
        e.dashed().fill_alpha(TERRACOTTA, 0.2).label("ellipse");
        ax.add_shape(e);

        let mut arr = DataShape::arrow([0.1, 0.1], [0.9, 0.9]);
        arr.double_headed(true).color(STEEL_BLUE);
        ax.add_shape(arr);

        ax.add_shape(DataShape::mesh_2d(
            &[[0.1, 0.1], [0.4, 0.1], [0.25, 0.4]],
            &[&[0, 1, 2]],
            MeshStyle::new(),
        ));

        // Degenerate shapes return cleanly without emitting NaN or panicking.
        ax.add_shape(DataShape::circle([0.5, 0.5], -1.0));
        ax.add_shape(DataShape::ellipse([0.5, 0.5], 0.0, 0.2));
        ax.add_shape(DataShape::arc([0.5, 0.5], -1.0, 0.0, 90.0));
        ax.add_shape(DataShape::arc([0.5, 0.5], 0.2, 45.0, 45.0));
        ax.add_shape(DataShape::grid_2d(1.0, 1.0, 0.0, 1.0, 2, 2));
        render_ax(&ax, 300.0, 300.0)
    });
    assert!(svg_shapes.contains("<circle "));
    assert!(svg_shapes.contains("<ellipse "));

    // Shared colorbar across all four sides, explicit primary levels, and scientific rollover.
    let xs = [0.0, 1.0, 2.0];
    let ys = [0.0, 1.0, 2.0];
    let zs = [0.0, 5.0, 9.999, 2.0, 5.0, 8.0, 0.0, 4.0, 9.999];
    for pos in [ColorbarPos::Left, ColorbarPos::Top, ColorbarPos::Bottom] {
        let svg_cb = assert_deterministic(|| {
            let mut fig = Figure::new(420.0, 300.0);
            fig.grid(1, 2).shared_colorbar(pos);
            fig.axes(0, 0)
                .contour(&xs, &ys, &zs)
                .levels(&[0.0, 5.0, 9.999])
                .colorbar(true)
                .colorbar_scientific(true)
                .colorbar_decimals(1)
                .colorbar_label("$z$");
            fig.axes(0, 1).contour(&xs, &ys, &zs).colorbar(true);
            fig.finish()
        });
        assert!(svg_cb.contains("<svg "));
    }

    // Shared colorbar fallback when all contour fields are flat (no valid span).
    let flat = [1.0; 9];
    let svg_flat = assert_deterministic(|| {
        let mut fig = Figure::new(360.0, 220.0);
        fig.grid(1, 2).shared_colorbar(ColorbarPos::Right);
        fig.axes(0, 0).contour(&xs, &ys, &flat).colorbar(true);
        fig.axes(0, 1).contour(&xs, &ys, &flat).colorbar(true);
        fig.finish()
    });
    assert!(svg_flat.contains("<svg "));

    // Additional RFC 8259 JSON number/string cases and RFC 4180 tab-delimited CSV.
    let ok_nums = r#"{
        "width": 3.2e+2,
        "height": 2200e-1,
        "panels": [{"row": 0, "col": 0, "row_span": 2, "col_span": 1, "series": [{"type": "line", "x": [-0, 1.5], "y": [0, 2]}]}]
    }"#;
    assert_valid_svg(&render_json(ok_nums).expect("valid exponents and -0"));
    assert!(render_json(r#"{"width": -}"#).is_err());

    let tsv = "a\tb\n1.0\t2.0\n3.0\t4.0\n";
    let t_tsv = parse_csv(tsv).expect("tab delimited csv");
    assert_eq!(t_tsv.column("b").expect("col b"), vec![2.0, 4.0]);

    let single_col = "x\n1.0\n2.0\n";
    let t_one = parse_csv(single_col).expect("single column csv");
    assert_eq!(t_one.column("x").expect("col x"), vec![1.0, 2.0]);
}

#[test]
fn isolines_at_1e12_offset_preserve_exact_nodal_geometry() {
    use figsvg::geom::sample_grid;

    let (xs, ys, zs) = sample_grid(0.0, 1.0, 0.0, 1.0, 9, 9, |x, _| 1e12 + x);
    let svg = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.range(0.0, 1.0, 0.0, 1.0);
        ax.contour(&xs, &ys, &zs).levels(&[1e12 + 0.5]).filled(false).lines(true);
        ax.finish(500.0, 380.0)
    });

    // Extract clip rect and verify the isoline polyline lies at x = 0.5000 +/- 1e-4.
    let clip_pos = svg.find("<clipPath id=\"clip0\">").expect("clip0");
    let clip_rect = &svg[clip_pos..svg[clip_pos..].find("</clipPath>").expect("end") + clip_pos];
    let rx: f64 = clip_rect
        .split("x=\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .expect("rx")
        .parse()
        .expect("rx f64");
    let rw: f64 = clip_rect
        .split("width=\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .expect("rw")
        .parse()
        .expect("rw f64");

    let poly_start = svg.find("<polyline points=\"").expect("isoline polyline");
    let pts_str = &svg[poly_start + "<polyline points=\"".len()..];
    let pts_str = &pts_str[..pts_str.find('"').expect("end points")];
    let mut count = 0usize;
    for tok in pts_str.split_whitespace() {
        let px: f64 = tok.split(',').next().expect("px").parse().expect("px f64");
        let x_data = (px - rx) / rw;
        assert!((x_data - 0.5).abs() < 1e-4, "expected nodal isoline at x=0.5, got x={x_data}");
        count += 1;
    }
    assert!(count >= 2, "expected at least 2 isoline vertices");
}

#[test]
fn share_x_and_share_y_preserve_labels_beside_spanning_panels() {
    // 2x2 grid with a bottom spanning panel: single-cell top panels must keep their x-labels and x-ticks.
    let svg_x = assert_deterministic(|| {
        let mut fig = Figure::new(600.0, 440.0);
        fig.grid(2, 2).share_x(true).align_labels(true);
        fig.axes(0, 0).xlabel("top-left-x").plot(&[0.0, 10.0], &[0.0, 1.0]);
        fig.axes(0, 1).xlabel("top-right-x").plot(&[0.0, 5.0], &[0.0, 1.0]);
        fig.axes_span(1..2, 0..2).xlabel("bottom-span-x").plot(&[0.0, 100.0], &[0.0, 1.0]);
        fig.finish()
    });
    assert!(svg_x.contains(">top-left-x</text>"));
    assert!(svg_x.contains(">top-right-x</text>"));
    assert!(svg_x.contains(">bottom-span-x</text>"));

    // 2x2 grid with a left spanning panel: single-cell right panels must keep their y-labels and y-ticks.
    let svg_y = assert_deterministic(|| {
        let mut fig = Figure::new(600.0, 440.0);
        fig.grid(2, 2).share_y(true).align_labels(true);
        fig.axes_span(0..2, 0..1).ylabel("left-span-y").plot(&[0.0, 1.0], &[0.0, 100.0]);
        fig.axes(0, 1).ylabel("top-right-y").plot(&[0.0, 1.0], &[0.0, 10.0]);
        fig.axes(1, 1).ylabel("bot-right-y").plot(&[0.0, 1.0], &[0.0, 5.0]);
        fig.finish()
    });
    assert!(svg_y.contains(">left-span-y</text>"));
    assert!(svg_y.contains(">top-right-y</text>"));
    assert!(svg_y.contains(">bot-right-y</text>"));
}

#[test]
fn constant_colorbar_honors_overrides_and_shared_all_constant_panels() {
    use figsvg::geom::sample_grid;

    let (xs, ys, zc) = sample_grid(0.0, 1.0, 0.0, 1.0, 5, 5, |_, _| 42.0);

    // Explicit colorbar_decimals(2) on a constant field must print "42.00".
    let svg_dec = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.range(0.0, 1.0, 0.0, 1.0);
        ax.contour(&xs, &ys, &zc).filled(true).colorbar(true).colorbar_decimals(2);
        ax.finish(460.0, 320.0)
    });
    assert!(svg_dec.contains(">42.00</text>"));

    // Explicit colorbar_scientific(true) on a constant field must print 4.2 x 10^1.
    let svg_sci = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.range(0.0, 1.0, 0.0, 1.0);
        ax.contour(&xs, &ys, &zc).filled(true).colorbar(true).colorbar_scientific(true);
        ax.finish(460.0, 320.0)
    });
    assert!(svg_sci.contains("4.2") && svg_sci.contains("10"));

    // Shared colorbar with all constant panels draws one shared constant colorbar band and one "42" label.
    let svg_shared = assert_deterministic(|| {
        let mut fig = Figure::new(640.0, 300.0);
        fig.grid(1, 2).shared_colorbar(ColorbarPos::Right);
        fig.axes(0, 0)
            .range(0.0, 1.0, 0.0, 1.0)
            .contour(&xs, &ys, &zc)
            .filled(true)
            .colorbar(true);
        fig.axes(0, 1)
            .range(0.0, 1.0, 0.0, 1.0)
            .contour(&xs, &ys, &zc)
            .filled(true)
            .colorbar(true);
        fig.finish()
    });
    assert!(svg_shared.contains(">42</text>"));
    let cb_bands = svg_shared
        .split("<rect ")
        .skip(1)
        .filter(|chunk| chunk.contains("width=\"9.5\"") && !chunk.contains("fill=\"none\""))
        .count();
    assert_eq!(cb_bands, 1, "expected 1 shared constant colorbar band");
}

#[test]
fn scientific_fallback_avoids_float_noise_and_extreme_span_renders() {
    // 1e10 + 0.1*x must fall back cleanly to 1-decimal fixed labels without IEEE-754 noise.
    let ts = generate_ticks(
        1e10,
        1e10 + 0.5,
        Scale::Linear,
        &TickSpec::Step {
            major: 0.1,
            minor: None,
            decimals: None,
        },
        300.0,
        true,
    );
    let labels: Vec<&str> = ts.major.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(
        labels,
        vec![
            "10000000000",
            "10000000000.1",
            "10000000000.2",
            "10000000000.3",
            "10000000000.4",
            "10000000000.5"
        ]
    );

    // Extreme [-1e308, 1e308] range must not overflow pad_range, linear_auto_ticks, or axis_fraction.
    let svg_extreme = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.plot(&[0.0, 1.0], &[-1e308, 1e308]);
        ax.finish(480.0, 320.0)
    });
    assert!(svg_extreme.contains("<polyline "), "extreme [-1e308, 1e308] curve must render");
    assert!(svg_extreme.contains("308"), "extreme [-1e308, 1e308] y ticks must render");
}
