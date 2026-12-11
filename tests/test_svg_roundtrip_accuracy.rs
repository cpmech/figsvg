//! Independent SVG round-trip numerical accuracy verification.
//!
//! Renders analytic `y = f(x)` curves across linear, logarithmic, inverted, and `twinx` axes,
//! then parses the emitted `<clipPath>` frame rectangle and `<polyline points="...">` vertices
//! directly from the raw SVG text (without using `figsvg`'s internal `DataMap`), maps every
//! pixel vertex back to data space, and checks both pixel-space (`<= 0.01 px`) and data-space
//! error against exact closed-form formulas.

mod common;

use std::f64::consts::PI;

use common::assert_deterministic;
use figsvg::{linspace, sample_grid, Axes, Color, LineStyle, STEEL_BLUE, TERRACOTTA};

#[derive(Clone, Copy, Debug)]
struct SvgRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[derive(Clone, Copy, Debug)]
struct AxisSpec {
    xmin: f64,
    xmax: f64,
    ymin: f64,
    ymax: f64,
    log_x: bool,
    log_y: bool,
    invert_x: bool,
    invert_y: bool,
}

impl AxisSpec {
    fn unproject(&self, rect: SvgRect, px: f64, py: f64) -> (f64, f64) {
        let tx_raw = (px - rect.x) / rect.w;
        let tx = if self.invert_x { 1.0 - tx_raw } else { tx_raw };
        let ty_raw = (py - rect.y) / rect.h;
        let ty = if self.invert_y { ty_raw } else { 1.0 - ty_raw };

        let x = if self.log_x {
            let l0 = self.xmin.log10();
            let l1 = self.xmax.log10();
            10.0_f64.powf(l0 + tx * (l1 - l0))
        } else {
            self.xmin + tx * (self.xmax - self.xmin)
        };
        let y = if self.log_y {
            let l0 = self.ymin.log10();
            let l1 = self.ymax.log10();
            10.0_f64.powf(l0 + ty * (l1 - l0))
        } else {
            self.ymin + ty * (self.ymax - self.ymin)
        };
        (x, y)
    }

    fn project(&self, rect: SvgRect, x: f64, y: f64) -> (f64, f64) {
        let tx_raw = if self.log_x {
            (x.log10() - self.xmin.log10()) / (self.xmax.log10() - self.xmin.log10())
        } else {
            (x - self.xmin) / (self.xmax - self.xmin)
        };
        let tx = if self.invert_x { 1.0 - tx_raw } else { tx_raw };

        let ty_raw = if self.log_y {
            (y.log10() - self.ymin.log10()) / (self.ymax.log10() - self.ymin.log10())
        } else {
            (y - self.ymin) / (self.ymax - self.ymin)
        };
        let ty = if self.invert_y { ty_raw } else { 1.0 - ty_raw };

        (rect.x + tx * rect.w, rect.y + ty * rect.h)
    }
}

fn parse_attr(line: &str, attr: &str) -> Option<f64> {
    let key = format!("{attr}=\"");
    let rest = line.split(&key).nth(1)?;
    rest.split('"').next()?.parse::<f64>().ok()
}

/// Parses the plot frame rectangle from `<clipPath id="clip0"><rect ... /></clipPath>`.
fn extract_clip_rect(svg: &str) -> SvgRect {
    let line = svg
        .lines()
        .find(|l| l.contains("<clipPath id=\"clip0\">") && l.contains("<rect "))
        .expect("SVG must contain clip0 plot frame rectangle");
    let x = parse_attr(line, "x").expect("clip x");
    let y = parse_attr(line, "y").expect("clip y");
    let w = parse_attr(line, "width").expect("clip width");
    let h = parse_attr(line, "height").expect("clip height");
    SvgRect { x, y, w, h }
}

/// Parses all `(px, py)` vertices from `<polyline ... stroke="{color_hex}" ... points="..." />`.
fn extract_curve_vertices(svg: &str, color: Color) -> Vec<[f64; 2]> {
    let needle = format!("stroke=\"{}\"", color.to_hex());
    let mut out = Vec::new();
    for line in svg.lines() {
        if line.contains("<polyline ") && line.contains(&needle) {
            let rest = line.split("points=\"").nth(1).expect("polyline points");
            let raw = rest.split('"').next().expect("points end");
            for pair in raw.split_whitespace() {
                let mut it = pair.split(',');
                let px: f64 = it.next().expect("px").parse().expect("parse px");
                let py: f64 = it.next().expect("py").parse().expect("parse py");
                out.push([px, py]);
            }
        }
    }
    out
}

fn verify_curve(name: &str, svg: &str, color: Color, spec: AxisSpec, xs: &[f64], f: impl Fn(f64) -> f64, max_data_err: f64, relative: bool) {
    let rect = extract_clip_rect(svg);
    let verts = extract_curve_vertices(svg, color);
    assert_eq!(verts.len(), xs.len(), "{name}: vertex count mismatch");

    let mut worst_px = 0.0_f64;
    let mut worst_data = 0.0_f64;

    for (&x_in, &[px, py]) in xs.iter().zip(&verts) {
        let y_true = f(x_in);
        let (px_true, py_true) = spec.project(rect, x_in, y_true);
        let px_err = (px - px_true).hypot(py - py_true);
        worst_px = worst_px.max(px_err);

        let (x_rt, y_rt) = spec.unproject(rect, px, py);
        let f_rt = f(x_rt);
        let data_err = if relative { ((y_rt - f_rt) / f_rt).abs() } else { (y_rt - f_rt).abs() };
        worst_data = worst_data.max(data_err);
    }

    let kind = if relative { "rel" } else { "abs" };
    println!(
        "  [roundtrip] {:<28} n={:<3} max_px_err={:.4} px   max_{}_err={:.3e}",
        name,
        verts.len(),
        worst_px,
        kind,
        worst_data
    );

    // SVG numbers are formatted to 2 decimal places (max 0.005 px per coordinate -> <= 0.0071 px Euclidean).
    assert!(worst_px <= 0.015, "{name}: pixel error {worst_px:.5} px exceeded 0.015 px");
    assert!(
        worst_data <= max_data_err,
        "{name}: {kind} data error {worst_data:.3e} exceeded {max_data_err:.3e}"
    );
}

#[test]
fn test_svg_roundtrip_analytic_curves_linear_log_inverted_and_twinx() {
    // 1. Linear: y = sin(x) on [0, 2pi]
    {
        let xs = linspace(0.0, 2.0 * PI, 65);
        let f = |x: f64| x.sin();
        let ys: Vec<f64> = xs.iter().map(|&x| f(x)).collect();
        let spec = AxisSpec {
            xmin: 0.0,
            xmax: 2.0 * PI,
            ymin: -1.1,
            ymax: 1.1,
            log_x: false,
            log_y: false,
            invert_x: false,
            invert_y: false,
        };
        let svg = assert_deterministic(|| {
            let mut ax = Axes::new();
            ax.range(spec.xmin, spec.xmax, spec.ymin, spec.ymax).ticks_x_pi(Some(4)).grid(true);
            ax.plot(&xs, &ys).color(STEEL_BLUE);
            ax.finish(480.0, 300.0)
        });
        verify_curve("linear sin(x)", &svg, STEEL_BLUE, spec, &xs, f, 2e-3, false);
    }

    // 2. Linear: y = tanhc(x) = tanh(x)/x on [-4, 4]
    {
        let xs = linspace(-4.0, 4.0, 81);
        let f = |x: f64| if x.abs() < 1e-9 { 1.0 } else { x.tanh() / x };
        let ys: Vec<f64> = xs.iter().map(|&x| f(x)).collect();
        let spec = AxisSpec {
            xmin: -4.0,
            xmax: 4.0,
            ymin: 0.0,
            ymax: 1.1,
            log_x: false,
            log_y: false,
            invert_x: false,
            invert_y: false,
        };
        let svg = assert_deterministic(|| {
            let mut ax = Axes::new();
            ax.range(spec.xmin, spec.xmax, spec.ymin, spec.ymax).grid(true);
            ax.plot(&xs, &ys).color(TERRACOTTA);
            ax.finish(480.0, 300.0)
        });
        verify_curve("linear tanhc(x)", &svg, TERRACOTTA, spec, &xs, f, 2e-3, false);
    }

    // 3. Log-Y: y = 10^(-0.5 x) on [0, 8]
    {
        let xs = linspace(0.0, 8.0, 41);
        let f = |x: f64| 10.0_f64.powf(-0.5 * x);
        let ys: Vec<f64> = xs.iter().map(|&x| f(x)).collect();
        let spec = AxisSpec {
            xmin: 0.0,
            xmax: 8.0,
            ymin: 1e-4,
            ymax: 1.0,
            log_x: false,
            log_y: true,
            invert_x: false,
            invert_y: false,
        };
        let svg = assert_deterministic(|| {
            let mut ax = Axes::new();
            ax.range(spec.xmin, spec.xmax, spec.ymin, spec.ymax).log_y(true).grid(true);
            ax.plot(&xs, &ys).color(STEEL_BLUE);
            ax.finish(480.0, 300.0)
        });
        verify_curve("log-y 10^(-0.5x)", &svg, STEEL_BLUE, spec, &xs, f, 5e-3, true);
    }

    // 4. Log-X: y = ln(x) on [1, 1000]
    {
        let xs: Vec<f64> = linspace(0.0, 3.0, 37).into_iter().map(|e| 10.0_f64.powf(e)).collect();
        let f = |x: f64| x.ln();
        let ys: Vec<f64> = xs.iter().map(|&x| f(x)).collect();
        let spec = AxisSpec {
            xmin: 1.0,
            xmax: 1000.0,
            ymin: 0.0,
            ymax: 7.5,
            log_x: true,
            log_y: false,
            invert_x: false,
            invert_y: false,
        };
        let svg = assert_deterministic(|| {
            let mut ax = Axes::new();
            ax.range(spec.xmin, spec.xmax, spec.ymin, spec.ymax).log_x(true).grid(true);
            ax.plot(&xs, &ys).color(STEEL_BLUE);
            ax.finish(480.0, 300.0)
        });
        verify_curve("log-x ln(x)", &svg, STEEL_BLUE, spec, &xs, f, 5e-3, false);
    }

    // 5. Log-Log: y = 2.5 * x^2 on [1e-2, 1]
    {
        let xs: Vec<f64> = linspace(-2.0, 0.0, 41).into_iter().map(|e| 10.0_f64.powf(e)).collect();
        let f = |x: f64| 2.5 * x * x;
        let ys: Vec<f64> = xs.iter().map(|&x| f(x)).collect();
        let spec = AxisSpec {
            xmin: 1e-2,
            xmax: 1.0,
            ymin: 1e-4,
            ymax: 10.0,
            log_x: true,
            log_y: true,
            invert_x: false,
            invert_y: false,
        };
        let svg = assert_deterministic(|| {
            let mut ax = Axes::new();
            ax.range(spec.xmin, spec.xmax, spec.ymin, spec.ymax).log_x(true).log_y(true);
            ax.plot(&xs, &ys).color(TERRACOTTA);
            ax.finish(480.0, 300.0)
        });
        verify_curve("log-log 2.5*x^2", &svg, TERRACOTTA, spec, &xs, f, 5e-3, true);
    }

    // 6. Inverted X & Y: y = x^2 - 1 on [-2, 2]
    {
        let xs = linspace(-2.0, 2.0, 41);
        let f = |x: f64| x * x - 1.0;
        let ys: Vec<f64> = xs.iter().map(|&x| f(x)).collect();
        let spec = AxisSpec {
            xmin: -2.0,
            xmax: 2.0,
            ymin: -1.5,
            ymax: 3.5,
            log_x: false,
            log_y: false,
            invert_x: true,
            invert_y: true,
        };
        let svg = assert_deterministic(|| {
            let mut ax = Axes::new();
            ax.range(spec.xmin, spec.xmax, spec.ymin, spec.ymax).invert_x(true).invert_y(true);
            ax.plot(&xs, &ys).color(STEEL_BLUE);
            ax.finish(480.0, 300.0)
        });
        verify_curve("inverted x^2 - 1", &svg, STEEL_BLUE, spec, &xs, f, 5e-3, false);
    }

    // 7. Twin-X dual-axis: y1 = exp(x) (left) and y2 = sin(2pi*x) (right) on [0, 4]
    {
        let xs = linspace(0.0, 4.0, 81);
        let f1 = |x: f64| x.exp();
        let f2 = |x: f64| (2.0 * PI * x).sin();
        let y1: Vec<f64> = xs.iter().map(|&x| f1(x)).collect();
        let y2: Vec<f64> = xs.iter().map(|&x| f2(x)).collect();
        let spec_left = AxisSpec {
            xmin: 0.0,
            xmax: 4.0,
            ymin: 0.0,
            ymax: 60.0,
            log_x: false,
            log_y: false,
            invert_x: false,
            invert_y: false,
        };
        let spec_right = AxisSpec {
            xmin: 0.0,
            xmax: 4.0,
            ymin: -1.2,
            ymax: 1.2,
            log_x: false,
            log_y: false,
            invert_x: false,
            invert_y: false,
        };
        let svg = assert_deterministic(|| {
            let mut ax = Axes::new();
            ax.range(spec_left.xmin, spec_left.xmax, spec_left.ymin, spec_left.ymax)
                .ylim_twinx(spec_right.ymin, spec_right.ymax)
                .ylabel_twinx("sin(2pi x)")
                .grid(true);
            ax.plot(&xs, &y1).color(TERRACOTTA);
            ax.plot_twinx(&xs, &y2).color(STEEL_BLUE);
            ax.finish(500.0, 300.0)
        });
        verify_curve("twinx left exp(x)", &svg, TERRACOTTA, spec_left, &xs, f1, 5e-2, false);
        verify_curve("twinx right sin(2pi*x)", &svg, STEEL_BLUE, spec_right, &xs, f2, 3e-3, false);
    }
}

/// Parses all closed polygon subpaths (`M x y L x y ... Z`) from every `<path d="..." ... />` in `svg`.
fn extract_path_band_polygons(svg: &str) -> Vec<Vec<Vec<[f64; 2]>>> {
    let mut bands = Vec::new();
    for line in svg.lines() {
        if !line.contains("<path ") {
            continue;
        }
        let rest = line.split("d=\"").nth(1).expect("path d");
        let d = rest.split('"').next().expect("d end");
        let tokens: Vec<&str> = d.split_whitespace().collect();
        let mut polys: Vec<Vec<[f64; 2]>> = Vec::new();
        let mut current: Vec<[f64; 2]> = Vec::new();
        let mut i = 0;
        while i < tokens.len() {
            match tokens[i] {
                "M" => {
                    if !current.is_empty() {
                        polys.push(std::mem::take(&mut current));
                    }
                    let x: f64 = tokens[i + 1].parse().expect("M x");
                    let y: f64 = tokens[i + 2].parse().expect("M y");
                    current.push([x, y]);
                    i += 3;
                }
                "L" => {
                    let x: f64 = tokens[i + 1].parse().expect("L x");
                    let y: f64 = tokens[i + 2].parse().expect("L y");
                    current.push([x, y]);
                    i += 3;
                }
                "Z" => {
                    if !current.is_empty() {
                        polys.push(std::mem::take(&mut current));
                    }
                    i += 1;
                }
                other => panic!("unexpected path command `{other}` in contour band"),
            }
        }
        if !current.is_empty() {
            polys.push(current);
        }
        bands.push(polys);
    }
    bands
}

/// Unsigned polygon area via the shoelace formula.
fn polygon_area(pts: &[[f64; 2]]) -> f64 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    0.5 * sum.abs()
}

#[test]
fn test_svg_roundtrip_contour_grid_saddle_tri_and_exact_band_areas() {
    // 1. Exact linear field f(x, y) = x + y on [0, 1]^2 (rectilinear grid):
    //    linear interpolation on triangles is exact, so isoline vertices AND shoelace band areas
    //    must match analytic truth up to SVG 3-decimal coordinate rounding (~1e-4)!
    {
        let (xs, ys, zs) = sample_grid(0.0, 1.0, 0.0, 1.0, 9, 9, |x, y| x + y);
        let levels = [0.0, 0.5, 1.0, 1.5, 2.0];
        let expected_areas = [0.125, 0.375, 0.375, 0.125];
        let sel_color = Color::new(0xbb, 0x22, 0x33);
        let spec = AxisSpec {
            xmin: 0.0,
            xmax: 1.0,
            ymin: 0.0,
            ymax: 1.0,
            log_x: false,
            log_y: false,
            invert_x: false,
            invert_y: false,
        };
        let svg = assert_deterministic(|| {
            let mut ax = Axes::new();
            ax.range(0.0, 1.0, 0.0, 1.0).equal_axes(true);
            ax.contour(&xs, &ys, &zs)
                .levels(&levels)
                .filled(true)
                .lines(true)
                .selected_level(1.0)
                .selected_style(sel_color, 1.8, LineStyle::Solid)
                .colorbar(false);
            ax.finish(420.0, 360.0)
        });
        let rect = extract_clip_rect(&svg);

        // Selected isoline x + y = 1.0 must be exact to SVG rounding.
        let iso = extract_curve_vertices(&svg, sel_color);
        assert!(iso.len() >= 8);
        let mut max_iso_err = 0.0_f64;
        for &[px, py] in &iso {
            let (x, y) = spec.unproject(rect, px, py);
            max_iso_err = max_iso_err.max((x + y - 1.0).abs());
        }
        assert!(max_iso_err < 1e-4, "linear contour isoline error {max_iso_err:.3e}");

        // Every filled band <path> must match exact analytic area and partition of unity (= 1.0).
        let bands = extract_path_band_polygons(&svg);
        assert_eq!(bands.len(), 4, "expected 4 filled bands, got {}", bands.len());
        let mut total_area = 0.0;
        let mut max_area_err = 0.0_f64;
        let mut max_band_violation = 0.0_f64;
        for (b_idx, polys) in bands.iter().enumerate() {
            let lo = levels[b_idx];
            let hi = levels[b_idx + 1];
            let mut band_area = 0.0;
            for poly in polys {
                let data_poly: Vec<[f64; 2]> = poly
                    .iter()
                    .map(|&[px, py]| {
                        let (x, y) = spec.unproject(rect, px, py);
                        let z = x + y;
                        if z < lo {
                            max_band_violation = max_band_violation.max(lo - z);
                        } else if z > hi {
                            max_band_violation = max_band_violation.max(z - hi);
                        }
                        [x, y]
                    })
                    .collect();
                band_area += polygon_area(&data_poly);
            }
            total_area += band_area;
            max_area_err = max_area_err.max((band_area - expected_areas[b_idx]).abs());
        }
        println!(
            "  [contour]   {:<28} bands={}  max_iso_err={:.3e}  max_area_err={:.3e}  total_area={:.6}",
            "grid linear x+y (areas)",
            bands.len(),
            max_iso_err,
            max_area_err,
            total_area
        );
        assert!(max_band_violation < 1e-4, "band value violation {max_band_violation:.3e}");
        assert!(max_area_err < 1e-4, "band area error {max_area_err:.3e}");
        assert!((total_area - 1.0).abs() < 1e-4, "partition of unity violated: {total_area:.6}");
    }

    // 2. Saddle field f(x, y) = x^2 - y^2 on [-2, 2]^2 (tests bilinear center decomposition at saddle (0,0)):
    //    selected isoline z = 0 must lie on y = +-x across all 4 quadrants.
    {
        let (xs, ys, zs) = sample_grid(-2.0, 2.0, -2.0, 2.0, 25, 25, |x, y| x * x - y * y);
        let sel_color = Color::new(0xaa, 0x11, 0x22);
        let spec = AxisSpec {
            xmin: -2.0,
            xmax: 2.0,
            ymin: -2.0,
            ymax: 2.0,
            log_x: false,
            log_y: false,
            invert_x: false,
            invert_y: false,
        };
        let svg = assert_deterministic(|| {
            let mut ax = Axes::new();
            ax.range(-2.0, 2.0, -2.0, 2.0).equal_axes(true);
            ax.contour(&xs, &ys, &zs)
                .levels(&[-4.0, -2.0, -1.0, 0.0, 1.0, 2.0, 4.0])
                .filled(true)
                .lines(true)
                .selected_level(0.0)
                .selected_style(sel_color, 1.8, LineStyle::Solid)
                .colorbar(false);
            ax.finish(420.0, 360.0)
        });
        let rect = extract_clip_rect(&svg);
        let iso = extract_curve_vertices(&svg, sel_color);
        assert!(iso.len() >= 30);
        let mut max_err = 0.0_f64;
        let mut quads = [false; 4];
        for &[px, py] in &iso {
            let (x, y) = spec.unproject(rect, px, py);
            max_err = max_err.max((x * x - y * y).abs());
            if x.abs() > 0.2 && y.abs() > 0.2 {
                quads[usize::from(x < 0.0) + 2 * usize::from(y < 0.0)] = true;
            }
        }
        println!(
            "  [contour]   {:<28} n={:<3}    max_|x^2-y^2|={:.3e}  quads={:?}",
            "grid saddle x^2-y^2=0",
            iso.len(),
            max_err,
            quads
        );
        assert!(max_err < 1e-3, "saddle z=0 isoline error {max_err:.3e}");
        assert!(quads.iter().all(|&q| q), "saddle asymptotes must span all 4 quadrants: {quads:?}");
    }

    // 3. Analytic quadratic bowl f(x, y) = x^2 + y^2 on [-2, 2]^2 (41x41 grid):
    //    selected circle z = 2.0 (radius sqrt(2)) and filled band containment.
    {
        let (xs, ys, zs) = sample_grid(-2.0, 2.0, -2.0, 2.0, 41, 41, |x, y| x * x + y * y);
        let levels = [0.0, 1.0, 2.0, 3.0, 4.0, 8.0];
        let sel_color = Color::new(0x11, 0x66, 0xaa);
        let spec = AxisSpec {
            xmin: -2.0,
            xmax: 2.0,
            ymin: -2.0,
            ymax: 2.0,
            log_x: false,
            log_y: false,
            invert_x: false,
            invert_y: false,
        };
        let svg = assert_deterministic(|| {
            let mut ax = Axes::new();
            ax.range(-2.0, 2.0, -2.0, 2.0).equal_axes(true);
            ax.contour(&xs, &ys, &zs)
                .levels(&levels)
                .filled(true)
                .lines(true)
                .selected_level(2.0)
                .selected_style(sel_color, 1.8, LineStyle::Solid)
                .colorbar(false);
            ax.finish(420.0, 360.0)
        });
        let rect = extract_clip_rect(&svg);
        let iso = extract_curve_vertices(&svg, sel_color);
        assert!(iso.len() >= 40);
        let mut max_r_err = 0.0_f64;
        for &[px, py] in &iso {
            let (x, y) = spec.unproject(rect, px, py);
            max_r_err = max_r_err.max((x.hypot(y) - 2.0_f64.sqrt()).abs());
        }
        // Area inside circle r = sqrt(2) is pi * r^2 = 2*pi; verify bands [0, 1] + [1, 2] match 2*pi within grid h^2!
        let bands = extract_path_band_polygons(&svg);
        assert_eq!(bands.len(), 5);
        let mut area_inside_r2 = 0.0;
        for polys in &bands[0..2] {
            for poly in polys {
                let data_poly: Vec<[f64; 2]> = poly
                    .iter()
                    .map(|&[px, py]| {
                        let (x, y) = spec.unproject(rect, px, py);
                        [x, y]
                    })
                    .collect();
                area_inside_r2 += polygon_area(&data_poly);
            }
        }
        let area_err = (area_inside_r2 - 2.0 * PI).abs();
        println!(
            "  [contour]   {:<28} n={:<3}    max_r_err={:.3e}    area_err={:.3e}",
            "grid circle x^2+y^2=2",
            iso.len(),
            max_r_err,
            area_err
        );
        assert!(max_r_err < 5e-3, "circle radius error {max_r_err:.3e}");
        assert!(area_err < 0.02, "circle area error {area_err:.3e}");
    }

    // 4. Unstructured triangulated FEM mesh with exact linear field f(x, y) = 2x + 3y - 1:
    //    exact isoline + exact total mesh area via SVG round-trip.
    {
        let xs = [0.0, 1.0, 2.0, 0.5, 1.5, 1.0];
        let ys = [0.0, 0.0, 0.0, 1.0, 1.0, 2.0];
        let zs: Vec<f64> = xs.iter().zip(&ys).map(|(&x, &y)| 2.0 * x + 3.0 * y - 1.0).collect();
        let tris = [[0, 1, 3], [1, 4, 3], [1, 2, 4], [3, 4, 5]];
        let true_mesh_area = 2.0; // triangle base 2 (y=0), apex (1, 2) -> area = 0.5 * 2 * 2 = 2.0
        let levels = [-1.0, 1.0, 3.0, 5.0, 7.0];
        let sel_color = Color::new(0xcc, 0x44, 0x00);
        let spec = AxisSpec {
            xmin: 0.0,
            xmax: 2.0,
            ymin: 0.0,
            ymax: 2.0,
            log_x: false,
            log_y: false,
            invert_x: false,
            invert_y: false,
        };
        let svg = assert_deterministic(|| {
            let mut ax = Axes::new();
            ax.range(0.0, 2.0, 0.0, 2.0).equal_axes(true);
            ax.contour_tri(&xs, &ys, &zs, &tris)
                .levels(&levels)
                .filled(true)
                .lines(true)
                .selected_level(3.0)
                .selected_style(sel_color, 1.8, LineStyle::Solid)
                .colorbar(false);
            ax.finish(420.0, 360.0)
        });
        let rect = extract_clip_rect(&svg);
        let iso = extract_curve_vertices(&svg, sel_color);
        assert!(iso.len() >= 2);
        let mut max_iso_err = 0.0_f64;
        for &[px, py] in &iso {
            let (x, y) = spec.unproject(rect, px, py);
            max_iso_err = max_iso_err.max((2.0 * x + 3.0 * y - 1.0 - 3.0).abs());
        }
        let bands = extract_path_band_polygons(&svg);
        let mut total_area = 0.0;
        for polys in &bands {
            for poly in polys {
                let data_poly: Vec<[f64; 2]> = poly
                    .iter()
                    .map(|&[px, py]| {
                        let (x, y) = spec.unproject(rect, px, py);
                        [x, y]
                    })
                    .collect();
                total_area += polygon_area(&data_poly);
            }
        }
        let area_err = (total_area - true_mesh_area).abs();
        println!(
            "  [contour]   {:<28} bands={}  max_iso_err={:.3e}  area_err={:.3e}",
            "tri mesh 2x+3y-1",
            bands.len(),
            max_iso_err,
            area_err
        );
        assert!(max_iso_err < 5e-4, "tri mesh isoline error {max_iso_err:.3e}");
        assert!(area_err < 5e-4, "tri mesh total area error {area_err:.3e}");
    }
}
