//! Generates `assets/plot-sheet.svg`, a visual showcase of the pure-Rust plotting module.
//!
//! Run with `cargo run --example plot_sheet`.

use std::f64::consts::PI;
use std::path::Path;

use figsvg::annotate;
use figsvg::{
    linspace, Anchor, Color, Figure, LegendPos, Marker, RayEndpoint, Scale, Stroke, TitleAlign, FOREST, GRAY_MID, PLUM, STEEL_BLUE, TERRACOTTA,
};

fn main() -> std::io::Result<()> {
    let mut fig = Figure::new(720.0, 720.0);
    fig.grid(3, 2)
        .title(r"figsvg v2.1 — Pure-Rust Publication Plots")
        .panel_letters(true)
        .gaps(14.0, 16.0)
        .padding(10.0)
        .background(Some(Color::WHITE));

    // (a) Stress-strain curves with shaded uncertainty band, markers, and Best legend.
    {
        let eps = linspace(0.0, 0.15, 61);
        let sig_kin: Vec<f64> = eps.iter().map(|&e| 100.0 * (1.0 - (-22.0 * e).exp()) + 120.0 * e).collect();
        let sig_iso: Vec<f64> = eps.iter().map(|&e| 90.0 * (1.0 - (-18.0 * e).exp()) + 50.0 * e).collect();
        let sig_hi: Vec<f64> = sig_kin.iter().map(|&s| s + 7.5).collect();
        let sig_lo: Vec<f64> = sig_kin.iter().map(|&s| s - 7.5).collect();

        let ax = fig.axes(0, 0);
        ax.fill_between(&eps, &sig_hi, Some(&sig_lo))
            .color(STEEL_BLUE)
            .alpha(0.18)
            .label(r"$\pm 1\sigma$ band");
        ax.plot(&eps, &sig_kin)
            .color(STEEL_BLUE)
            .label("Kinematic")
            .marker(Marker::Circle)
            .marker_every(10)
            .marker_hollow(true);
        ax.plot(&eps, &sig_iso)
            .color(TERRACOTTA)
            .dashed()
            .label("Isotropic")
            .marker(Marker::Square)
            .marker_every(10);
        ax.title("Hardening response")
            .title_align(TitleAlign::Left)
            .grid_and_labels(r"Axial strain $\varepsilon_{zz}$", r"Axial stress $\sigma_{zz}$ (kPa)")
            .open_frame()
            .legend(LegendPos::Best);
    }

    // (b) Trigonometric curves with multiples-of-pi ticks and outside top legend.
    {
        let x = linspace(0.0, 2.0 * PI, 121);
        let y_sin: Vec<f64> = x.iter().map(|&v| v.sin()).collect();
        let y_cos: Vec<f64> = x.iter().map(|&v| v.cos()).collect();
        let y_damp: Vec<f64> = x.iter().map(|&v| (-0.25 * v).exp() * v.sin()).collect();

        let ax = fig.axes(0, 1);
        ax.cross(0.0, 0.0);
        ax.plot(&x, &y_sin).color(STEEL_BLUE).label(r"$\sin x$");
        ax.plot(&x, &y_cos).color(TERRACOTTA).dashed().label(r"$\cos x$");
        ax.plot(&x, &y_damp).color(FOREST).dash_dot().label(r"$e^{-x/4}\sin x$");
        ax.xlim(0.0, 2.0 * PI)
            .ylim(-1.15, 1.15)
            .ticks_x_pi(Some(3))
            .grid_and_labels(r"Angle $\theta$", r"Amplitude $u(\theta)$")
            .title("Harmonic waves")
            .legend(LegendPos::OutsideTop)
            .frame(false);
    }

    // (c) Log-log convergence plot with minor grid and reference slope ray.
    {
        let h: [f64; 6] = [0.5, 0.25, 0.125, 0.0625, 0.03125, 0.015625];
        let err_p1: Vec<f64> = h.iter().map(|&v| 0.8 * v.powi(2)).collect();
        let err_p2: Vec<f64> = h.iter().map(|&v| 0.4 * v.powi(3)).collect();

        let ax = fig.axes(1, 0);
        ax.log_x(true).log_y(true).minor_grid(true);
        ax.plot(&h, &err_p1)
            .color(STEEL_BLUE)
            .marker(Marker::Circle)
            .label(r"$P_1$ element ($O(h^2)$)");
        ax.plot(&h, &err_p2)
            .color(PLUM)
            .dashed()
            .marker(Marker::TriangleUp)
            .label(r"$P_2$ element ($O(h^3)$)");
        ax.title("Mesh convergence")
            .labels(r"Element size $h$", r"$L_2$ error $\|u - u_h\|$")
            .legend(LegendPos::LowerRight);
    }

    // (d) Equal-axes yield locus with octahedral principal-stress rosetta overlay.
    {
        let theta = linspace(0.0, 2.0 * PI, 129);
        let vm_x: Vec<f64> = theta.iter().map(|&a| 50.0 * a.cos()).collect();
        let vm_y: Vec<f64> = theta.iter().map(|&a| 50.0 * a.sin()).collect();
        // Rounded triangular Mohr-Coulomb-like deviatoric locus.
        let mc_x: Vec<f64> = theta.iter().map(|&a| 44.0 * (1.0 - 0.14 * (3.0 * a).sin()) * a.cos()).collect();
        let mc_y: Vec<f64> = theta.iter().map(|&a| 44.0 * (1.0 - 0.14 * (3.0 * a).sin()) * a.sin()).collect();

        let ax = fig.axes(1, 1);
        ax.equal_axes(true)
            .xlim(-82.0, 82.0)
            .ylim(-82.0, 82.0)
            .grid(true)
            .title("Octahedral deviatoric plane")
            .title_align(TitleAlign::Right)
            .labels(r"$\sigma_x^*$", r"$\sigma_y^*$");
        ax.ray(0.0, 0.0, RayEndpoint::Slope(0.0)).color(GRAY_MID).dotted();
        ax.plot(&vm_x, &vm_y).color(STEEL_BLUE).label("von Mises");
        ax.plot(&mc_x, &mc_y).color(TERRACOTTA).dashed().label("Mohr-Coulomb");
        ax.draw_overlay(|canvas, map| {
            let Some(origin) = map.to_px(0.0, 0.0) else {
                return;
            };
            let rays = [
                (90.0_f64, r"$\hat{\sigma}_1$"),
                (210.0, r"$\hat{\sigma}_2$"),
                (-30.0, r"$\hat{\sigma}_3$"),
            ];
            let axis_stroke = Stroke::hairline().with_color(GRAY_MID);
            for (deg, lbl) in rays {
                let rad = deg.to_radians();
                if let Some(tip) = map.to_px(62.0 * rad.cos(), 62.0 * rad.sin()) {
                    annotate::arrow_polyline(canvas, &[origin, tip], &axis_stroke);
                }
                if let Some(pos) = map.to_px(71.0 * rad.cos(), 71.0 * rad.sin()) {
                    canvas.rich_text(lbl, pos, 8.5, Anchor::MiddleBaseline, Color::BLACK);
                }
            }
        });
        ax.legend(LegendPos::OutsideTop).frame(false).font_size(8.5);
    }

    // (e) Symmetrical-log x-axis with linear region highlight (vspan) and left-aligned title.
    {
        let xs: [f64; 14] = [-0.2, -0.1, 0.0, 0.05, 0.1, 0.2, 0.5, 1.0, 3.0, 10.0, 30.0, 100.0, 300.0, 1000.0];
        let ys: Vec<f64> = xs.iter().map(|&x| (1.0 + x.abs()).ln() * if x < 0.0 { -1.0 } else { 1.0 }).collect();

        let ax = fig.axes_span(2..3, 0..2);
        ax.x_scale(Scale::Symlog {
            linthresh: 0.2,
            linscale: 1.15,
        })
        .xlim(-0.3, 1000.0)
        .grid(true)
        .title("Symmetrical-log scale with linear zone")
        .title_align(TitleAlign::Left)
        .labels(r"Control parameter $x$ (symlog)", r"Response $y$");
        ax.vspan(-0.2, 0.2).fill(STEEL_BLUE.fill_alpha(0.14)).label(r"Linear zone $|x| \le 0.2$");
        ax.vline(0.2).color(GRAY_MID).dashed();
        ax.plot(&xs, &ys)
            .color(TERRACOTTA)
            .marker(Marker::FilledCross)
            .zorder(3)
            .label("Symlog response");
        ax.legend(LegendPos::UpperLeft);
    }

    std::fs::create_dir_all("assets")?;
    fig.save(Path::new("assets/plot-sheet.svg"))?;
    println!("wrote assets/plot-sheet.svg");
    Ok(())
}
