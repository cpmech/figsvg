mod common;

use common::assert_deterministic;
use figsvg::{sample_grid, Axes, Color, Colormap, ContourPlot, Figure, LineStyle, Stroke, FOREST, STEEL_BLUE, TERRACOTTA};

#[test]
fn test_contour_custom_levels_selected_and_inline_labels() {
    let svg = assert_deterministic(|| {
        let (xs, ys, zs) = sample_grid(-2.0, 2.0, -2.0, 2.0, 15, 15, |x, y| x * x + y * y);
        let mut ax = Axes::new();
        let mut cp = ContourPlot::from_grid(&xs, &ys, &zs);
        cp.levels(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0])
            .colormap(Colormap::Custom(vec![
                Color::new(0xfc, 0xae, 0xae),
                Color::new(0xda, 0x98, 0xd1),
                Color::new(0x55, 0x94, 0xd2),
                Color::new(0xe6, 0xd9, 0x69),
            ]))
            .fill_alpha(0.85)
            .lines(true)
            .line_stroke(Stroke::hairline().with_color(Color::BLACK).with_style(LineStyle::Dotted))
            .selected_level(2.0)
            .selected_stroke(Stroke::heavy().with_color(FOREST).with_width(2.4))
            .inline_labels(true)
            .colorbar(true)
            .colorbar_label("temperature");
        ax.equal_axes(true).add_contour(cp);
        ax.finish(380.0, 300.0)
    });
    assert!(svg.contains("<path "));
    assert!(svg.contains("<polyline "));
    assert!(svg.contains("temperature"));
    assert!(svg.contains("stroke-width=\"2.4\""));
}

#[test]
fn test_contour_no_lines_and_no_colorbar() {
    let svg = assert_deterministic(|| {
        let (xs, ys, zs) = sample_grid(-2.0, 2.0, -2.0, 2.0, 11, 11, |x, y| x * x + y * y);
        let mut ax = Axes::new();
        ax.contour(&xs, &ys, &zs)
            .levels(&[1.0, 3.0, 5.0, 7.0])
            .colormap(Colormap::Custom(vec![TERRACOTTA, FOREST, STEEL_BLUE]))
            .lines(false)
            .inline_labels(false)
            .colorbar(false);
        ax.finish(300.0, 240.0)
    });
    assert!(svg.contains("<path "));
    assert!(!svg.contains("<polyline "));
}

#[test]
fn test_contour_all_builtin_colormaps() {
    let (xs, ys, zs) = sample_grid(-1.5, 1.5, -1.5, 1.5, 11, 11, |x, y| x * x - y * y);
    let cmaps = [
        Colormap::Viridis,
        Colormap::Cividis,
        Colormap::Inferno,
        Colormap::RdBu,
        Colormap::CoolWarm,
        Colormap::Terrain,
        Colormap::Greys,
        Colormap::Blues,
    ];
    for cmap in cmaps {
        let svg = assert_deterministic(|| {
            let mut ax = Axes::new();
            ax.contour(&xs, &ys, &zs).num_levels(7).colormap(cmap.clone()).lines(false).colorbar(true);
            ax.finish(280.0, 220.0)
        });
        assert!(svg.contains("<path "));
    }
}

#[test]
fn test_contour_triangulated_mesh_with_edges() {
    let svg = assert_deterministic(|| {
        let x = [0.0, 1.0, 2.0, 3.0, 0.5, 1.5, 2.5, 1.0, 2.0, 1.5];
        let y = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 3.0];
        let z: Vec<f64> = x.iter().zip(&y).map(|(&a, &b)| a + b).collect();
        let tris = [[0, 1, 4], [1, 5, 4], [2, 6, 5], [4, 5, 7], [5, 8, 7], [7, 8, 9], [1, 2, 5], [2, 3, 6]];
        let mut ax = Axes::new();
        ax.equal_axes(true);
        ax.contour_tri(&x, &y, &z, &tris)
            .colormap(Colormap::CoolWarm)
            .lines(true)
            .show_mesh(true)
            .mesh_stroke(Stroke::hairline().with_color(FOREST).with_style(LineStyle::Dashed))
            .colorbar(true)
            .colorbar_label("$x + y$");
        ax.finish(360.0, 280.0)
    });
    assert!(svg.contains("<path "));
    assert!(svg.contains("stroke-dasharray="));
    assert!(svg.contains("font-style=\"italic\">x</tspan>"));
}

#[test]
fn test_contour_side_by_side_subplots_with_colorbars() {
    let svg = assert_deterministic(|| {
        let (xs, ys, zs) = sample_grid(-2.0, 2.0, 0.0, 2.0, 11, 11, |x, y| x * x + y * y);
        let mut fig = Figure::new(640.0, 280.0);
        fig.grid(1, 2).gaps(14.0, 0.0);
        fig.axes(0, 0)
            .equal_axes(true)
            .contour(&xs, &ys, &zs)
            .colormap(Colormap::Viridis)
            .colorbar(true)
            .colorbar_label("$x^2 + y^2$");
        fig.axes(0, 1)
            .equal_axes(true)
            .contour(&xs, &ys, &zs)
            .colormap(Colormap::Blues)
            .filled(false)
            .lines(true)
            .inline_labels(true);
        fig.finish()
    });
    assert!(svg.matches("<clipPath ").count() == 2);
    assert!(svg.contains("<path "));
    assert!(svg.contains("<polyline "));
}
