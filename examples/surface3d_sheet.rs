//! Generates `assets/surface3d-sheet.svg`: visual reference sheet for `Surface3D`, `Axes3D`,
//! `Curve3D`, and `Triad3D` rendering.

use std::f64::consts::PI;
use std::path::Path;

use figsvg::plot::Colormap;
use figsvg::{Color, Figure, LineStyle, PLUM, STEEL_BLUE, TERRACOTTA};

fn principal(pc: f64, q: f64, theta: f64) -> [f64; 3] {
    let c = [theta.cos(), (theta - 2.0 * PI / 3.0).cos(), (theta + 2.0 * PI / 3.0).cos()];
    [pc + 2.0 * q / 3.0 * c[0], pc + 2.0 * q / 3.0 * c[1], pc + 2.0 * q / 3.0 * c[2]]
}

fn build_egg(nu: usize, nv: usize, m_fn: impl Fn(f64) -> f64) -> (Vec<Vec<f64>>, Vec<Vec<f64>>, Vec<Vec<f64>>) {
    let mut x = vec![vec![0.0; nv]; nu];
    let mut y = vec![vec![0.0; nv]; nu];
    let mut z = vec![vec![0.0; nv]; nu];
    for i in 0..nu {
        let pc = i as f64 / (nu - 1) as f64;
        for j in 0..nv {
            let theta = 2.0 * PI * j as f64 / (nv - 1) as f64;
            let q = m_fn(theta) * (pc * (1.0 - pc)).max(0.0).sqrt();
            let p = principal(pc, q, theta);
            x[i][j] = p[0];
            y[i][j] = p[1];
            z[i][j] = p[2];
        }
    }
    (x, y, z)
}

fn build_cone(nu: usize, nv: usize) -> (Vec<Vec<f64>>, Vec<Vec<f64>>, Vec<Vec<f64>>) {
    let mut x = vec![vec![0.0; nv]; nu];
    let mut y = vec![vec![0.0; nv]; nu];
    let mut z = vec![vec![0.0; nv]; nu];
    for i in 0..nu {
        let u = i as f64 / (nu - 1) as f64;
        let d = -2.2 + 3.2 * (1.0 - (0.5 * PI * u).cos());
        let r_base = ((1.0 - d) * 0.55).max(0.0);
        for j in 0..nv {
            let theta = 2.0 * PI * j as f64 / (nv - 1) as f64;
            let r = r_base * (1.0 - 0.14 * (3.0 * theta).cos());
            let s3 = 3.0_f64.sqrt();
            let s6 = 6.0_f64.sqrt();
            let s2 = 2.0_f64.sqrt();
            let ct = theta.cos();
            let st = theta.sin();
            x[i][j] = d / s3 + r * (2.0 / s6) * ct;
            y[i][j] = d / s3 - r * (ct / s6 - st / s2);
            z[i][j] = d / s3 - r * (ct / s6 + st / s2);
        }
    }
    (x, y, z)
}

fn build_height_field(n: usize) -> (Vec<Vec<f64>>, Vec<Vec<f64>>, Vec<Vec<f64>>) {
    let mut x = vec![vec![0.0; n]; n];
    let mut y = vec![vec![0.0; n]; n];
    let mut z = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..n {
            let xi = i as f64 / (n - 1) as f64;
            let yj = j as f64 / (n - 1) as f64;
            x[i][j] = xi;
            y[i][j] = yj;
            z[i][j] = 10.0 * (-((xi - 0.5).powi(2) + (yj - 0.5).powi(2))).exp();
        }
    }
    (x, y, z)
}

fn main() {
    let (xm, ym, zm) = build_egg(30, 44, |_| 1.25);
    let (xs, ys, zs) = build_egg(30, 44, |th| 1.25 * (1.0 - 0.16 * (3.0 * th).cos()));
    let (xc, yc, zc) = build_cone(30, 48);
    let (xh, yh, zh) = build_height_field(25);

    let mut fig = Figure::new(660.0, 480.0);
    fig.grid(2, 2).gaps(8.0, 8.0).panel_letters(true);

    {
        let ax = fig.axes_3d(0, 0);
        ax.surface(&xm, &ym, &zm).color(TERRACOTTA);
        ax.curve(&[0.0, 1.08], &[0.0, 1.08], &[0.0, 1.08])
            .color(Color::BLACK)
            .width(0.9)
            .style(LineStyle::Dashed);
        ax.triad([0.0, 0.0, 0.0], 0.30)
            .labels(r"$\hat{\sigma}_1$", r"$\hat{\sigma}_2$", r"$\hat{\sigma}_3$");
        ax.camera(48.0, 45.0)
            .range_3d(-0.05, 1.05, -0.05, 1.05, -0.05, 1.05)
            .title("Ellipsoid + hydrostatic axis");
    }

    {
        let ax = fig.axes_3d(0, 1);
        ax.surface(&xs, &ys, &zs).color(STEEL_BLUE);
        ax.triad([0.0, 0.0, 0.0], 0.30)
            .labels(r"$\hat{\sigma}_{c1}$", r"$\hat{\sigma}_{c2}$", r"$\hat{\sigma}_{c3}$");
        ax.camera(48.0, 45.0)
            .range_3d(-0.05, 1.05, -0.05, 1.05, -0.05, 1.05)
            .title("Lode-dependent surface");
    }

    {
        let ax = fig.axes_3d(1, 0);
        ax.surface(&xc, &yc, &zc).color(PLUM);
        ax.triad([1.1, -1.7, -1.7], 0.9)
            .labels(r"$\hat{\sigma}_1$", r"$\hat{\sigma}_2$", r"$\hat{\sigma}_3$");
        ax.camera(18.0, -58.0).title("Open rounded cone");
    }

    {
        let ax = fig.axes_3d(1, 1);
        ax.surface(&xh, &yh, &zh).colormap(Colormap::Terrain).z_range(0.0, 10.0);
        ax.box_aspect([1.0, 1.0, 0.9]);
        ax.show_box(true);
        ax.labels("$x$", "$y$", "$z$");
        ax.tick_font_size(7.5);
        ax.camera(30.0, 210.0).title("Height map + box");
    }

    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/surface3d-sheet.svg");
    if let Err(err) = fig.save(&out) {
        eprintln!("failed to write {}: {}", out.display(), err);
        std::process::exit(1);
    }
}
