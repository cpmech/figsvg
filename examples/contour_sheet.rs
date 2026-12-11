//! Generates `assets/contour-sheet.svg`, a 2x2 showcase of 2D rectilinear and triangulated contours.

use std::path::Path;

use figsvg::geom::sample_grid;
use figsvg::plot::{Colormap, Figure, LegendPos};
use figsvg::style::{Color, Stroke, TERRACOTTA};
use figsvg::Anchor;

fn build_disk_triangulation(n_rings: usize, n_sec: usize) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<[usize; 3]>) {
    let mut xs = vec![0.0];
    let mut ys = vec![0.0];
    for r_i in 1..=n_rings {
        let r = r_i as f64 / n_rings as f64;
        for s in 0..n_sec {
            let th = 2.0 * std::f64::consts::PI * s as f64 / n_sec as f64;
            xs.push(r * th.cos());
            ys.push(r * th.sin());
        }
    }
    let mut tris = Vec::new();
    for s in 0..n_sec {
        let s_next = (s + 1) % n_sec;
        tris.push([0, 1 + s, 1 + s_next]);
    }
    for r_i in 1..n_rings {
        let base_in = 1 + (r_i - 1) * n_sec;
        let base_out = 1 + r_i * n_sec;
        for s in 0..n_sec {
            let s_next = (s + 1) % n_sec;
            let a = base_in + s;
            let b = base_in + s_next;
            let c = base_out + s_next;
            let d = base_out + s;
            tris.push([a, d, c]);
            tris.push([a, c, b]);
        }
    }
    let zs: Vec<f64> = xs
        .iter()
        .zip(ys.iter())
        .map(|(&x, &y)| (1.0 - (x * x + y * y)) + 0.35 * x * (1.0 - y * y))
        .collect();
    (xs, ys, zs, tris)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut fig = Figure::new(840.0, 660.0);
    fig.grid(3, 2)
        .row_ratios(&[1.0, 1.0, 0.08])
        .panel_letters(true)
        .gaps(20.0, 22.0)
        .padding(12.0)
        .title("2D Contour Plots and Triangulated Fields");

    // (a) Hyperbolic saddle with CoolWarm, highlighted zero contour, inline labels, and colorbar.
    {
        let (xs, ys, zs) = sample_grid(-1.5, 1.5, -1.5, 1.5, 37, 37, |x, y| x * x - y * y);
        let ax = fig.axes(0, 0);
        ax.title(r"Saddle Field $f(x,y) = x^2 - y^2$")
            .xlabel("$x$")
            .ylabel("$y$")
            .equal_axes(true);
        ax.contour(&xs, &ys, &zs)
            .num_levels(11)
            .colormap(Colormap::CoolWarm)
            .selected_level(0.0)
            .inline_labels(true)
            .colorbar(true)
            .colorbar_label("$f$");
    }

    // (b) Smooth bimodal potential with Viridis colormap.
    {
        let (xs, ys, zs) = sample_grid(-2.0, 2.0, -1.6, 1.6, 42, 36, |x, y| {
            let p1 = (-((x + 0.7).powi(2) + (y - 0.3).powi(2)) * 1.4).exp();
            let p2 = 0.85 * (-((x - 0.8).powi(2) + (y + 0.4).powi(2)) * 1.8).exp();
            p1 + p2
        });
        let ax = fig.axes(0, 1);
        ax.title("Bimodal Potential (Viridis)").xlabel("$x$").ylabel("$y$").equal_axes(true);
        ax.contour(&xs, &ys, &zs)
            .num_levels(10)
            .colormap(Colormap::Viridis)
            .lines(true)
            .colorbar(true)
            .colorbar_label(r"$\phi$");
    }

    // (c) Unstructured FEM disk triangulation with visible mesh wireframe.
    {
        let (xs, ys, zs, tris) = build_disk_triangulation(5, 18);
        let ax = fig.axes(1, 0);
        ax.title("Unstructured FEM Disk Mesh")
            .xlabel("$x / R$")
            .ylabel("$y / R$")
            .equal_axes(true);
        ax.contour_tri(&xs, &ys, &zs, &tris)
            .num_levels(9)
            .colormap(Colormap::Terrain)
            .show_mesh(true)
            .lines(true)
            .colorbar(true)
            .colorbar_label("$u_h$");
    }

    // (d) Monochrome Greys contour + overlaid analytical yield curve.
    {
        let (xs, ys, zs) = sample_grid(-1.8, 1.8, -1.8, 1.8, 40, 40, |x, y| (x * x - x * y + y * y).sqrt());
        let ax = fig.axes(1, 1);
        ax.title("Von Mises Equivalent Stress")
            .xlabel(r"$\sigma_1 / \sigma_y$")
            .ylabel(r"$\sigma_2 / \sigma_y$")
            .equal_axes(true)
            .xlim(-1.8, 1.8)
            .ylim(-1.8, 1.8);
        ax.contour(&xs, &ys, &zs)
            .num_levels(9)
            .colormap(Colormap::Greys)
            .lines(true)
            .colorbar(true)
            .colorbar_label(r"$\sigma_{\mathrm{eq}} / \sigma_y$");
        // Analytical von Mises yield ellipse: x^2 - xy + y^2 = 1.
        let n = 180;
        let mut ex = Vec::with_capacity(n + 1);
        let mut ey = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let t = 2.0 * std::f64::consts::PI * i as f64 / n as f64;
            let u = 2.0_f64.sqrt() * t.cos();
            let v = (2.0_f64 / 3.0).sqrt() * t.sin();
            ex.push((u + v) * 0.5_f64.sqrt());
            ey.push((u - v) * 0.5_f64.sqrt());
        }
        ax.plot(&ex, &ey)
            .color(TERRACOTTA)
            .width(2.2)
            .label(r"Yield ($\sigma_{\mathrm{eq}} = \sigma_y$)");
        ax.cross(0.0, 0.0);
        ax.legend(LegendPos::UpperLeft);
    }

    // Bottom YlOrRd colormap strip.
    fig.overlay(|canvas| {
        let x0 = 96.0;
        let y0 = 626.0;
        let w = 660.0;
        let h = 14.0;
        let steps = 48usize;
        let sw = w / steps as f64;
        for i in 0..steps {
            let t = i as f64 / (steps - 1) as f64;
            let c = Colormap::YlOrRd.sample(t);
            canvas.rect(x0 + i as f64 * sw, y0, sw + 0.3, h, &Stroke::none(), Some(c.fill()));
        }
        canvas.rect(x0, y0, w, h, &Stroke::hairline(), None);
        canvas.text("YlOrRd", [x0 - 8.0, y0 + 10.5], 9.0, Anchor::EndBaseline, Color::BLACK);
    });

    std::fs::create_dir_all("assets")?;
    fig.save(Path::new("assets/contour-sheet.svg"))?;
    Ok(())
}
