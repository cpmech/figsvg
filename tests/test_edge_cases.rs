mod common;

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use common::assert_deterministic;
use figsvg::{
    draw_mesh_2d, flow_arrow, flow_node, Axes, Canvas, Color, Figure, FlowStyle, LegendPos, Marker, MeshStyle, FOREST, FOREST_TINT, STEEL_BLUE,
    TERRACOTTA,
};

/// Renders an axes panel and returns its resolved `(xlim, ylim)` captured from the overlay.
fn capture_limits(build: impl FnOnce(&mut Axes)) -> ((f64, f64), (f64, f64)) {
    let captured: Arc<Mutex<Option<((f64, f64), (f64, f64))>>> = Arc::new(Mutex::new(None));
    let slot = Arc::clone(&captured);
    let mut ax = Axes::new();
    build(&mut ax);
    ax.draw_overlay(move |_, map| {
        if let Ok(mut guard) = slot.lock() {
            *guard = Some((map.xlim(), map.ylim()));
        }
    });
    let svg = ax.finish(420.0, 300.0);
    assert!(svg.starts_with("<svg "));
    let limits = captured.lock().expect("limit capture lock").expect("overlay must run");
    limits
}

#[test]
fn tiny_and_constant_data_auto_range_tightly() {
    // Tiny nonzero span: pad the actual span instead of falling back to [-1, 1].
    let (_, (ymin, ymax)) = capture_limits(|ax| {
        ax.plot(&[0.0, 1.0], &[0.0, 1e-16]);
    });
    assert!(ymax < 1e-15, "ymax {ymax} must stay tiny");
    assert!(ymin > -1e-15, "ymin {ymin} must stay tiny");
    assert!(ymin <= 0.0, "ymin {ymin} must not exceed the data minimum");
    assert!(ymax >= 1e-16, "ymax {ymax} must cover the data maximum");

    // Constant nonzero data: expand by ten percent on each side.
    let (_, (ymin, ymax)) = capture_limits(|ax| {
        ax.plot(&[0.0, 1.0, 2.0], &[5.0, 5.0, 5.0]);
    });
    assert!((ymin - 4.5).abs() <= 1e-12, "ymin {ymin}");
    assert!((ymax - 5.5).abs() <= 1e-12, "ymax {ymax}");

    // Constant zero: keep the unit fallback.
    let (_, (ymin, ymax)) = capture_limits(|ax| {
        ax.plot(&[0.0, 1.0, 2.0], &[0.0, 0.0, 0.0]);
    });
    assert!((ymin + 1.0).abs() <= 1e-12, "ymin {ymin}");
    assert!((ymax - 1.0).abs() <= 1e-12, "ymax {ymax}");
}

#[test]
fn impossible_explicit_limits_swap_or_expand() {
    let ((xmin, xmax), _) = capture_limits(|ax| {
        ax.plot(&[0.0, 1.0], &[0.0, 1.0]);
        ax.xlim(5.0, 5.0);
    });
    assert!((xmin - 4.5).abs() <= 1e-12, "xmin {xmin}");
    assert!((xmax - 5.5).abs() <= 1e-12, "xmax {xmax}");

    let (_, (ymin, ymax)) = capture_limits(|ax| {
        ax.plot(&[0.0, 1.0], &[0.0, 3.0]);
        ax.ylim(2.0, 1.0);
    });
    assert!((ymin - 1.0).abs() <= 1e-12, "ymin {ymin}");
    assert!((ymax - 2.0).abs() <= 1e-12, "ymax {ymax}");

    let (_, (ymin, ymax)) = capture_limits(|ax| {
        ax.plot(&[0.0, 1.0], &[1.0, 10.0]);
        ax.log_y(true).ylim(0.0, 0.0);
    });
    assert!((ymin - 5e-7).abs() <= 5e-7 * 1e-9, "ymin {ymin}");
    assert!((ymax - 2e-6).abs() <= 2e-6 * 1e-9, "ymax {ymax}");
}

#[test]
fn test_degenerate_and_empty_inputs_never_panic_or_emit_nan() {
    let svg = assert_deterministic(|| {
        let mut fig = Figure::new(720.0, 520.0);
        fig.grid(2, 3);

        // (0,0) Empty line and scatter series.
        {
            let ax = fig.axes(0, 0);
            ax.title("Empty series").grid(true);
            ax.plot(&[], &[]).label("empty");
            ax.scatter(&[], &[]);
            ax.legend(LegendPos::Best);
        }

        // (0,1) Single-point and constant-value series.
        {
            let ax = fig.axes(0, 1);
            ax.title("Single & constant").grid(true);
            ax.plot(&[3.0], &[7.0]).marker(Marker::Circle).label("one");
            ax.plot(&[1.0, 2.0, 3.0], &[5.0, 5.0, 5.0]).label("flat");
            ax.legend(LegendPos::UpperRight);
        }

        // (0,2) All-NaN and mixed non-finite data with log scales.
        {
            let ax = fig.axes(0, 2);
            ax.title("Non-finite & log").log_x(true).log_y(true);
            ax.plot(
                &[f64::NAN, -1.0, 0.0, 1.0, f64::INFINITY],
                &[f64::NAN, -2.0, 0.0, 10.0, f64::NEG_INFINITY],
            );
            ax.fill_between(&[f64::NAN, 1.0], &[1.0, f64::NAN], None);
        }

        // (1,0) Empty and single-value histogram.
        {
            let ax = fig.axes(1, 0);
            ax.title("Degenerate hist");
            ax.hist(&[]).bins(5);
            ax.hist(&[4.2, 4.2, 4.2]).bins(4).density(true);
        }

        // (1,1) Empty bar plot and zero-value bars.
        {
            let ax = fig.axes(1, 1);
            ax.title("Zero bars");
            ax.bar(&[], &[]);
            ax.bar_labels(&["A", "B"], &[0.0, 0.0]).errors(&[0.0, 0.0]);
        }

        // (1,2) Constant-value contour field (min == max).
        {
            let ax = fig.axes(1, 2);
            ax.title("Flat contour");
            let xs = [0.0, 1.0, 2.0];
            let ys = [0.0, 1.0, 2.0];
            let zs = [3.5; 9];
            ax.contour(&xs, &ys, &zs).filled(true).lines(true).colorbar(true);
        }

        fig.finish()
    });
    assert!(svg.contains("Empty series"));
    assert!(svg.contains("Flat contour"));

    // Degenerate mesh on raw Canvas (empty nodes/cells and out-of-range cell index).
    let mesh_svg = assert_deterministic(|| {
        let mut c = Canvas::new(200.0, 120.0);
        let empty_cells: &[&[usize]] = &[];
        draw_mesh_2d(&mut c, &[], empty_cells, &MeshStyle::default());
        let pts = [[10.0, 10.0], [50.0, 10.0]];
        let bad: &[usize] = &[0, 1, 99];
        draw_mesh_2d(&mut c, &pts, &[bad], &MeshStyle::default());
        c.finish()
    });
    assert!(mesh_svg.starts_with("<svg "));
}

#[test]
fn test_rsvg_convert_rasterizes_composite_figure_when_available() {
    let available = Command::new("rsvg-convert")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !available {
        return;
    }

    let svg = assert_deterministic(|| {
        let mut fig = Figure::new(720.0, 480.0);
        fig.grid(2, 2)
            .title(r"Composite Verification: $\hat{\sigma}_1^\star$ & $\|\mathbf{C}_{\mathrm{ep}}^{\mathrm{alg}}\|_F$")
            .panel_letters(true)
            .background(Some(Color::WHITE));

        // Panel (0,0): Curves + inset + slope icon.
        {
            let ax = fig.axes(0, 0);
            ax.title("Curves & Inset").labels("$x$", "$y$").grid(true);
            ax.plot(&[0.0, 1.0, 2.0, 3.0], &[0.0, 1.0, 4.0, 9.0])
                .color(STEEL_BLUE)
                .marker(Marker::Circle)
                .label("$x^2$");
            ax.slope_icon(2.0, 1.0, 1.0).above(false);
            let inset = ax.inset(0.12, 0.52, 0.36, 0.36);
            inset.axes_mut().range(0.5, 1.5, 0.25, 2.25);
            inset.axes_mut().plot(&[0.5, 1.0, 1.5], &[0.25, 1.0, 2.25]).color(TERRACOTTA);
            ax.legend(LegendPos::LowerRight);
        }

        // Panel (0,1): Bars + errors.
        {
            let ax = fig.axes(0, 1);
            ax.title("Bars").grid(true);
            ax.bar_labels(&["A", "B", "C"], &[4.0, 7.5, 5.2])
                .errors(&[0.4, 0.6, 0.5])
                .color(FOREST)
                .value_labels(figsvg::BarLabelPos::Edge);
        }

        // Panel (1,0): Filled contour + colorbar.
        {
            let ax = fig.axes(1, 0);
            ax.title("Contour").equal_axes(true);
            let xs = [-1.0, 0.0, 1.0];
            let ys = [-1.0, 0.0, 1.0];
            let zs = [0.0, 0.5, 1.0, 0.5, 1.0, 0.5, 1.0, 0.5, 0.0];
            ax.contour(&xs, &ys, &zs).filled(true).lines(true).colorbar(true);
        }

        // Panel (1,1): Flowchart overlay inside hidden axes.
        {
            let ax = fig.axes(1, 1);
            ax.title("Flow").hide_axes(true).range(0.0, 10.0, 0.0, 10.0);
            ax.draw_overlay(|c, map| {
                let p1 = map.to_px(5.0, 7.5).unwrap_or([0.0, 0.0]);
                let p2 = map.to_px(5.0, 2.5).unwrap_or([0.0, 0.0]);
                let a = flow_node(c, p1, 80.0, 24.0, "Input", &FlowStyle::terminator(FOREST_TINT, FOREST));
                let b = flow_node(c, p2, 80.0, 24.0, "Output", &FlowStyle::step());
                flow_arrow(c, a.bottom(), b.top(), Some("ok"));
            });
        }

        fig.finish()
    });

    let mut child = Command::new("rsvg-convert")
        .args(["--format=png", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rsvg-convert");
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(svg.as_bytes()).expect("pipe svg to rsvg-convert");
    }
    let out = child.wait_with_output().expect("wait rsvg-convert");
    assert!(
        out.status.success(),
        "rsvg-convert rejected generated SVG: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // PNG magic header bytes.
    assert!(out.stdout.starts_with(b"\x89PNG\r\n\x1a\n"), "rsvg-convert did not output a valid PNG");
}
