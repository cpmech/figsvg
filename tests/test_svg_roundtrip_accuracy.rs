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
use figsvg::{linspace, Axes, Color, STEEL_BLUE, TERRACOTTA};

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
