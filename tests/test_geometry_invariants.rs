mod common;

use std::sync::{Arc, Mutex};

use common::assert_deterministic;
use figsvg::{linspace, Axes, Color, DataMap, LegendPos, LineStyle, STEEL_BLUE};

fn capture_datamap(configure: impl Fn(&mut Axes)) -> (String, DataMap) {
    let slot: Arc<Mutex<Option<DataMap>>> = Arc::new(Mutex::new(None));
    let slot_clone = Arc::clone(&slot);
    let svg = assert_deterministic(|| {
        let mut ax = Axes::new();
        configure(&mut ax);
        let s = Arc::clone(&slot_clone);
        ax.draw_overlay(move |_, map| {
            if let Ok(mut guard) = s.lock() {
                *guard = Some(*map);
            }
        });
        ax.finish(420.0, 280.0)
    });
    let map = slot.lock().expect("lock").expect("overlay must capture DataMap");
    (svg, map)
}

#[test]
fn test_datamap_linear_log_inverted_and_equal_aspect_exactness() {
    // 1. Linear mapping exact corners and midpoint.
    let (_, map_lin) = capture_datamap(|ax| {
        ax.range(-2.0, 6.0, 10.0, 30.0);
        ax.plot(&[-2.0, 6.0], &[10.0, 30.0]);
    });
    let r = map_lin.plot_rect();
    assert_eq!(map_lin.xlim(), (-2.0, 6.0));
    assert_eq!(map_lin.ylim(), (10.0, 30.0));
    let p_ll = map_lin.to_px(-2.0, 10.0).expect("ll");
    let p_ur = map_lin.to_px(6.0, 30.0).expect("ur");
    let p_mid = map_lin.to_px(2.0, 20.0).expect("mid");
    assert!((p_ll[0] - r.left()).abs() < 1e-9 && (p_ll[1] - r.bottom()).abs() < 1e-9);
    assert!((p_ur[0] - r.right()).abs() < 1e-9 && (p_ur[1] - r.top()).abs() < 1e-9);
    assert!((p_mid[0] - (r.left() + r.right()) * 0.5).abs() < 1e-9);
    assert!((p_mid[1] - (r.top() + r.bottom()) * 0.5).abs() < 1e-9);
    assert!(map_lin.x_to_px(f64::NAN).is_none());
    assert!(map_lin.y_to_px(f64::INFINITY).is_none());

    // 2. Inverted X and Y swap corners exactly.
    let (_, map_inv) = capture_datamap(|ax| {
        ax.range(0.0, 10.0, 0.0, 20.0).invert_x(true).invert_y(true);
        ax.plot(&[0.0, 10.0], &[0.0, 20.0]);
    });
    let r = map_inv.plot_rect();
    let p_00 = map_inv.to_px(0.0, 0.0).expect("00");
    let p_11 = map_inv.to_px(10.0, 20.0).expect("11");
    assert!((p_00[0] - r.right()).abs() < 1e-9 && (p_00[1] - r.top()).abs() < 1e-9);
    assert!((p_11[0] - r.left()).abs() < 1e-9 && (p_11[1] - r.bottom()).abs() < 1e-9);

    // 3. Log-log scale maps geometric midpoints to exact pixel midpoints and rejects <= 0.
    let (_, map_log) = capture_datamap(|ax| {
        ax.range(1.0, 100.0, 1e-2, 1e2).log_x(true).log_y(true);
        ax.plot(&[1.0, 100.0], &[1e-2, 1e2]);
    });
    let r = map_log.plot_rect();
    let p_geo = map_log.to_px(10.0, 1.0).expect("geometric midpoint");
    assert!((p_geo[0] - (r.left() + r.right()) * 0.5).abs() < 1e-9);
    assert!((p_geo[1] - (r.top() + r.bottom()) * 0.5).abs() < 1e-9);
    assert!(map_log.x_to_px(0.0).is_none());
    assert!(map_log.x_to_px(-5.0).is_none());
    assert!(map_log.y_to_px(0.0).is_none());

    // 4. Equal-aspect axes enforce identical px-per-unit scale along X and Y.
    let (_, map_eq) = capture_datamap(|ax| {
        ax.range(0.0, 4.0, 0.0, 2.0).equal_axes(true);
        ax.plot(&[0.0, 4.0], &[0.0, 2.0]);
    });
    let p0 = map_eq.to_px(0.0, 0.0).expect("origin");
    let px1 = map_eq.to_px(1.0, 0.0).expect("unit x");
    let py1 = map_eq.to_px(0.0, 1.0).expect("unit y");
    let sx = (px1[0] - p0[0]).abs();
    let sy = (py1[1] - p0[1]).abs();
    assert!((sx - sy).abs() < 1e-6, "equal_axes violated: sx={sx}, sy={sy}");
}

/// Extracts `(x, y)` coordinate pairs from `<polyline points="x1,y1 x2,y2 ..." .../>` matching `needle`.
fn extract_polyline_points(svg: &str, needle: &str) -> Vec<[f64; 2]> {
    let mut pts = Vec::new();
    for line in svg.lines() {
        if line.contains("<polyline ") && line.contains(needle) {
            if let Some(rest) = line.split("points=\"").nth(1) {
                if let Some(raw) = rest.split('"').next() {
                    for pair in raw.split_whitespace() {
                        let mut it = pair.split(',');
                        if let (Some(xs), Some(ys)) = (it.next(), it.next()) {
                            if let (Ok(x), Ok(y)) = (xs.parse::<f64>(), ys.parse::<f64>()) {
                                pts.push([x, y]);
                            }
                        }
                    }
                }
            }
        }
    }
    pts
}

#[test]
fn test_marching_squares_circle_level_set_accuracy_and_compound_bands() {
    let xs = linspace(-2.0, 2.0, 41);
    let ys = linspace(-2.0, 2.0, 41);
    let mut zs = Vec::with_capacity(xs.len() * ys.len());
    for &y in &ys {
        for &x in &xs {
            zs.push(x * x + y * y);
        }
    }

    // Highlight the analytic circle x^2 + y^2 = 1.0 (radius = 1.0) in terracotta so we can extract its points.
    let (svg, map) = capture_datamap(|ax| {
        ax.range(-2.0, 2.0, -2.0, 2.0).equal_axes(true);
        ax.contour(&xs, &ys, &zs)
            .levels(&[0.0, 0.5, 1.0, 2.0, 4.0, 8.0])
            .filled(true)
            .lines(true)
            .selected_level(1.0)
            .selected_style(Color::new(0xaa, 0x11, 0x22), 1.8, LineStyle::Solid)
            .colorbar(false);
    });

    // Filled contour must emit one compound `<path>` per active band (5 intervals here).
    let path_count = svg.matches("<path ").count();
    assert_eq!(path_count, 5, "expected 5 compound <path> bands, got {path_count}");

    // Extract the selected z = 1.0 isoline and map its pixels back to data coordinates.
    let px_pts = extract_polyline_points(&svg, "#aa1122");
    assert!(px_pts.len() >= 20, "circle contour should have >= 20 vertices, got {}", px_pts.len());

    let r = map.plot_rect();
    let (xmin, xmax) = map.xlim();
    let (ymin, ymax) = map.ylim();
    let mut quad_hits = [false; 4];
    for [px, py] in px_pts {
        let x = xmin + (px - r.left()) / r.width * (xmax - xmin);
        let y = ymax - (py - r.top()) / r.height * (ymax - ymin);
        let radius = (x * x + y * y).sqrt();
        assert!(
            (radius - 1.0).abs() < 0.02,
            "contour vertex ({x:.4}, {y:.4}) deviated from unit circle: r={radius:.4}"
        );
        let q = usize::from(x < 0.0) + 2 * usize::from(y < 0.0);
        quad_hits[q] = true;
    }
    assert!(
        quad_hits.iter().all(|&h| h),
        "unit circle isoline must visit all four quadrants: {quad_hits:?}"
    );
}

/// Finds the legend frame `<rect x="..." y="..." width="..." height="..." .../>` drawn with white fill.
fn extract_legend_rect(svg: &str) -> (f64, f64, f64, f64) {
    let parse_attr = |line: &str, name: &str| -> Option<f64> {
        let pat = format!("{name}=\"");
        let rest = line.split(&pat).nth(1)?;
        rest.split('"').next()?.parse::<f64>().ok()
    };
    for line in svg.lines().rev() {
        if line.contains("<rect ") && line.contains("fill=\"#ffffff\"") && line.contains("rx=") {
            if let (Some(x), Some(y), Some(w), Some(h)) = (
                parse_attr(line, "x"),
                parse_attr(line, "y"),
                parse_attr(line, "width"),
                parse_attr(line, "height"),
            ) {
                return (x, y, w, h);
            }
        }
    }
    panic!("legend frame <rect> not found in SVG");
}

#[test]
fn test_legend_best_avoids_clustered_data_and_stays_inside_plot_box() {
    // Cluster data densely in upper-right corner [0.65..1.0] x [0.65..1.0].
    let (svg_ur, map_ur) = capture_datamap(|ax| {
        ax.range(0.0, 1.0, 0.0, 1.0);
        let xs: Vec<f64> = (0..25).map(|i| 0.65 + 0.35 * (i as f64 / 24.0)).collect();
        let ys: Vec<f64> = (0..25).map(|i| 0.65 + 0.35 * ((i % 5) as f64 / 4.0)).collect();
        ax.plot(&xs, &ys).color(STEEL_BLUE).label("upper-right cluster");
        ax.legend(LegendPos::Best);
    });
    let (lx, ly, lw, lh) = extract_legend_rect(&svg_ur);
    let pr = map_ur.plot_rect();
    // Legend must stay strictly inside the plot box.
    assert!(lx >= pr.left() && lx + lw <= pr.right() + 0.5);
    assert!(ly >= pr.top() && ly + lh <= pr.bottom() + 0.5);
    // Legend center must NOT be in the occupied upper-right quadrant.
    let cx = lx + lw * 0.5;
    let cy = ly + lh * 0.5;
    let in_upper_right = cx > pr.center()[0] && cy < pr.center()[1];
    assert!(!in_upper_right, "LegendPos::Best placed legend on top of upper-right data cluster");

    // Cluster data densely in lower-left corner [0.0..0.35] x [0.0..0.35].
    let (svg_ll, map_ll) = capture_datamap(|ax| {
        ax.range(0.0, 1.0, 0.0, 1.0);
        let xs: Vec<f64> = (0..25).map(|i| 0.35 * (i as f64 / 24.0)).collect();
        let ys: Vec<f64> = (0..25).map(|i| 0.35 * ((i % 5) as f64 / 4.0)).collect();
        ax.plot(&xs, &ys).color(STEEL_BLUE).label("lower-left cluster");
        ax.legend(LegendPos::Best);
    });
    let (lx2, ly2, lw2, lh2) = extract_legend_rect(&svg_ll);
    let pr2 = map_ll.plot_rect();
    let cx2 = lx2 + lw2 * 0.5;
    let cy2 = ly2 + lh2 * 0.5;
    let in_lower_left = cx2 < pr2.center()[0] && cy2 > pr2.center()[1];
    assert!(!in_lower_left, "LegendPos::Best placed legend on top of lower-left data cluster");
}

#[test]
fn test_slope_icon_hypotenuse_matches_log_log_visual_slope() {
    // On log-log axes, y = x^2 has exact slope 2 in log10 space.
    let (svg, map) = capture_datamap(|ax| {
        ax.range(0.01, 1.0, 1e-4, 1.0).log_x(true).log_y(true);
        let h = [0.01_f64, 0.1, 1.0];
        let e: Vec<f64> = h.iter().map(|&v| v * v).collect();
        ax.plot(&h, &e).color(STEEL_BLUE);
        ax.slope_icon(2.0, 0.1, 0.01).above(false);
    });

    // Find the slope triangle `<polygon points="x0,y0 x1,y1 x2,y2" .../>`.
    let poly_line = svg
        .lines()
        .find(|l| l.contains("<polygon ") && l.contains("points=\""))
        .expect("slope icon polygon must exist");
    let raw = poly_line.split("points=\"").nth(1).expect("pts").split('"').next().expect("pts end");
    let verts: Vec<[f64; 2]> = raw
        .split_whitespace()
        .map(|p| {
            let mut it = p.split(',');
            [it.next().unwrap().parse().unwrap(), it.next().unwrap().parse().unwrap()]
        })
        .collect();
    assert_eq!(verts.len(), 3, "slope icon must be a triangle");

    // Identify the two non-right-angle hypotenuse vertices (largest dx and dy simultaneously).
    let mut max_diag = 0.0_f64;
    let mut hyp_slope = 0.0_f64;
    for i in 0..3 {
        for j in (i + 1)..3 {
            let dx = verts[j][0] - verts[i][0];
            let dy = verts[j][1] - verts[i][1];
            if dx.abs() > 1.0 && dy.abs() > 1.0 {
                let len = dx.hypot(dy);
                if len > max_diag {
                    max_diag = len;
                    hyp_slope = dy / dx;
                }
            }
        }
    }
    let p_a = map.to_px(0.01, 1e-4).expect("pa");
    let p_b = map.to_px(1.0, 1.0).expect("pb");
    let expected_px_slope = (p_b[1] - p_a[1]) / (p_b[0] - p_a[0]);
    assert!(
        (hyp_slope - expected_px_slope).abs() < 1e-2,
        "slope icon hypotenuse visual slope {hyp_slope:.4} != expected {expected_px_slope:.4}"
    );
}
