//! Generates `assets/diagram-sheet.svg`, a 2x2 showcase of slope icons, inset zooms, 2D FEM meshes, and flowcharts.

use std::path::Path;

use figsvg::annotate;
use figsvg::canvas::Anchor;
use figsvg::diagram::{draw_mesh_2d, flow_arrow, flow_connect, flow_group_box, flow_node, FlowStyle, MeshStyle};
use figsvg::geom::{linspace, Rect};
use figsvg::plot::{Figure, LegendPos};
use figsvg::style::{LineStyle, Marker, Stroke, FOREST, FOREST_TINT, GRAY_MID, OCHRE, STEEL_BLUE, STEEL_BLUE_TINT, TERRACOTTA, TERRACOTTA_TINT};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut fig = Figure::new(860.0, 620.0);
    fig.grid(2, 2)
        .panel_letters(true)
        .gaps(18.0, 22.0)
        .padding(12.0)
        .title("Convergence Slopes, Insets, 2D Meshes, and Flowcharts");

    // (a) Log-log convergence plot with SlopeIcon rate triangles.
    {
        let ax = fig.axes(0, 0);
        let h: [f64; 6] = [0.5, 0.25, 0.125, 0.0625, 0.03125, 0.015625];
        let err_p1: Vec<f64> = h.iter().map(|&v| 0.7 * v.powi(2)).collect();
        let err_p2: Vec<f64> = h.iter().map(|&v| 0.35 * v.powi(3)).collect();
        ax.title("FEM Convergence Rates")
            .xlabel("Element size $h$")
            .ylabel(r"$\|u - u_h\|_{L^2}$")
            .log_x(true)
            .log_y(true)
            .grid(true)
            .open_frame();
        ax.plot(&h, &err_p1).color(STEEL_BLUE).marker(Marker::Circle).label("$P_1$ elements");
        ax.plot(&h, &err_p2)
            .color(TERRACOTTA)
            .dashed()
            .marker(Marker::Square)
            .marker_hollow(true)
            .label("$P_2$ elements");
        ax.slope_icon(2.0, 0.12, 0.7 * 0.12_f64.powi(2)).above(true).length(0.11).offset_px(8.0);
        ax.slope_icon(3.0, 0.12, 0.35 * 0.12_f64.powi(3)).above(false).length(0.11).offset_px(8.0);
        ax.legend(LegendPos::LowerRight);
    }

    // (b) Localized resonance peak with magnified InsetSpec zoom box.
    {
        let ax = fig.axes(0, 1);
        let x = linspace(0.0, 10.0, 320);
        let y: Vec<f64> = x
            .iter()
            .map(|&t| 0.25 * (0.6 * t).sin() + 1.8 / (1.0 + ((t - 3.4) / 0.22).powi(2)))
            .collect();
        let y_env: Vec<f64> = x
            .iter()
            .map(|&t| 0.25 * (0.6 * t).sin() + 1.55 / (1.0 + ((t - 3.4) / 0.28).powi(2)))
            .collect();
        ax.title("Resonance Peak with Magnified Inset")
            .xlabel(r"Frequency ratio $\omega / \omega_0$")
            .ylabel("Amplitude $A$")
            .grid(true)
            .open_frame()
            .ylim(-0.4, 2.35);
        ax.plot(&x, &y).color(STEEL_BLUE).label("Undamped");
        ax.plot(&x, &y_env).color(TERRACOTTA).dashed().label("Damped");
        ax.legend(LegendPos::LowerRight);

        let inset = ax.inset(0.50, 0.44, 0.46, 0.48);
        inset.axes_mut().xlim(2.95, 3.85).ylim(0.85, 2.15).grid(true);
        inset.axes_mut().plot(&x, &y).color(STEEL_BLUE);
        inset.axes_mut().plot(&x, &y_env).color(TERRACOTTA).dashed();
    }

    // (c) 2D FEM cantilever mesh with fixed support, tip load, and dimension annotations.
    {
        let ax = fig.axes(1, 0);
        ax.title("Cantilever Mesh & Boundary Conditions")
            .hide_axes(true)
            .xlim(0.0, 1.0)
            .ylim(0.0, 1.0);
        ax.draw_overlay(|canvas, map| {
            let pr = map.plot_rect();
            let x0 = pr.left() + 30.0;
            let y0 = pr.top() + 56.0;
            let nx = 4usize;
            let ny = 2usize;
            let dx = (pr.width - 82.0) / nx as f64;
            let dy = (pr.height - 108.0) / ny as f64;

            let mut nodes = Vec::new();
            for j in 0..=ny {
                for i in 0..=nx {
                    nodes.push([x0 + i as f64 * dx, y0 + j as f64 * dy]);
                }
            }
            let mut quad_store: Vec<[usize; 4]> = Vec::new();
            for j in 0..ny {
                for i in 0..nx {
                    let a = j * (nx + 1) + i;
                    let b = a + 1;
                    let c = a + (nx + 1) + 1;
                    let d = a + (nx + 1);
                    quad_store.push([a, b, c, d]);
                }
            }
            let cells: Vec<&[usize]> = quad_store.iter().map(|q| q.as_slice()).collect();
            let style = MeshStyle::new().show_node_ids(true).show_cell_ids(true);
            draw_mesh_2d(canvas, &nodes, &cells, &style);

            // Fixed support along left boundary.
            let h_beam = ny as f64 * dy;
            annotate::support_fixed(canvas, [x0, y0 + h_beam * 0.5], [-1.0, 0.0], h_beam + 12.0);
            // Tip point load at top-right corner.
            let tip = [x0 + nx as f64 * dx, y0];
            let load_stroke = Stroke::heavy().with_color(TERRACOTTA);
            annotate::load_arrow(canvas, [tip[0], tip[1] - 2.0], [0.0, 1.0], 34.0, &load_stroke);
            canvas.rich_text("$P$", [tip[0] + 10.0, tip[1] - 20.0], 11.0, Anchor::StartBaseline, TERRACOTTA);

            // Dimensions.
            let y_bot = y0 + h_beam;
            annotate::dimension_h(canvas, x0, x0 + nx as f64 * dx, y_bot, 26.0, "L = 4.0 m");
            annotate::dimension_v(canvas, y0, y_bot, x0 + nx as f64 * dx, 30.0, "H");
        });
    }

    // (d) Publication Newton-Raphson algorithm flowchart with math equations.
    {
        let ax = fig.axes(1, 1);
        ax.title("Newton-Raphson Nonlinear Solver").hide_axes(true).xlim(0.0, 1.0).ylim(0.0, 1.0);
        ax.draw_overlay(|canvas, map| {
            let pr = map.plot_rect();
            let cx = pr.center()[0] - 42.0;
            let top = pr.top() + 18.0;

            flow_group_box(canvas, Rect::new(pr.left() + 8.0, top + 28.0, pr.width - 16.0, 128.0), "Iteration loop");

            let start = flow_node(
                canvas,
                [cx, top + 6.0],
                136.0,
                22.0,
                r"Initialize $u_0$, $k = 0$",
                &FlowStyle::terminator(STEEL_BLUE_TINT, STEEL_BLUE),
            );
            let assemble = flow_node(
                canvas,
                [cx, top + 62.0],
                164.0,
                28.0,
                r"Assemble $K_t$, $r = f_{\mathrm{ext}} - f_{\mathrm{int}}$",
                &FlowStyle::tinted(OCHRE.tint(0.14), OCHRE),
            );
            let check = flow_node(
                canvas,
                [cx, top + 122.0],
                128.0,
                42.0,
                r"$\|r\| \le \mathrm{TOL}$?",
                &FlowStyle::decision(TERRACOTTA_TINT, TERRACOTTA),
            );
            let update = flow_node(
                canvas,
                [cx + 142.0, top + 122.0],
                84.0,
                34.0,
                "Solve $\\Delta u$\n$u \\leftarrow u + \\Delta u$",
                &FlowStyle::step(),
            );
            let done = flow_node(
                canvas,
                [cx, top + 188.0],
                136.0,
                22.0,
                r"Accept $u_{n+1}$",
                &FlowStyle::terminator(FOREST_TINT, FOREST),
            );

            flow_arrow(canvas, start.bottom(), assemble.top(), None);
            flow_arrow(canvas, assemble.bottom(), check.top(), None);
            flow_arrow(canvas, check.bottom(), done.top(), Some("Yes"));
            flow_arrow(canvas, check.right(), update.left(), Some("No"));

            // Feedback loop from update back up into assemble.
            let loop_stroke = Stroke::medium().with_color(GRAY_MID).with_style(LineStyle::Solid);
            flow_connect(
                canvas,
                &[update.top(), [update.center()[0], assemble.center()[1]], assemble.right()],
                &loop_stroke,
                Some((
                    "$k \\leftarrow k+1$",
                    [(assemble.right()[0] + update.center()[0]) * 0.5, assemble.center()[1] - 6.0],
                    Anchor::MiddleBaseline,
                )),
            );
        });
    }

    std::fs::create_dir_all("assets")?;
    fig.save(Path::new("assets/diagram-sheet.svg"))?;
    Ok(())
}
