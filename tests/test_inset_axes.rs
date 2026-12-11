mod common;

use common::assert_deterministic;
use figsvg::{linspace, sample_grid, Axes, Colormap, Figure, LineStyle, Stroke, STEEL_BLUE, TERRACOTTA};

#[test]
fn test_inset_over_curves_and_text_with_custom_indicator() {
    let svg = assert_deterministic(|| {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let y = [1.0, 4.0, 9.0, 16.0, 25.0, 36.0, 49.0, 64.0];

        let mut ax = Axes::new();
        ax.range(0.0, 10.0, 0.0, 100.0).grid(true);
        ax.plot(&x, &y).color(STEEL_BLUE);
        ax.text(8.0, 64.0, "LOOK!");

        let inset = ax.inset(0.08, 0.35, 0.42, 0.56);
        inset.indicator_stroke(Stroke::hairline().with_color(TERRACOTTA).with_style(LineStyle::Dashed));
        inset.axes_mut().title("ZOOM").range(6.8, 8.6, 40.0, 72.0).grid(true);
        inset.axes_mut().plot(&x, &y).color(STEEL_BLUE);
        inset.axes_mut().text(8.0, 64.0, "LOOK!");

        ax.finish(420.0, 280.0)
    });
    assert_eq!(svg.matches("<clipPath ").count(), 2);
    assert!(svg.contains("ZOOM"));
    assert!(svg.matches("LOOK!").count() >= 2);
}

#[test]
fn test_inset_over_bars_and_contours_and_disabled_indicator() {
    let svg = assert_deterministic(|| {
        let mut fig = Figure::new(720.0, 280.0);
        fig.grid(1, 2);

        // (0,0) Vertical bar chart with inset in upper-right and no indicator.
        {
            let x = [0.0, 1.0, 2.0, 3.0, 4.0];
            let y = [5.0, 4.0, 3.0, 2.0, 1.0];
            let ax = fig.axes(0, 0);
            ax.bar(&x, &y).color(STEEL_BLUE);
            let inset = ax.inset(0.55, 0.55, 0.40, 0.40);
            inset.indicator(false);
            inset.axes_mut().range(0.5, 2.5, 2.0, 4.5);
            inset.axes_mut().bar(&x, &y).color(TERRACOTTA);
        }

        // (0,1) Contour with zoomed inset placed below-left of zoom region (tests other connector branch).
        {
            let (xs, ys, zs) = sample_grid(-2.0, 2.0, -2.0, 2.0, 13, 13, |x, y| x * x + y * y);
            let ax = fig.axes(0, 1);
            ax.equal_axes(true);
            ax.contour(&xs, &ys, &zs).colormap(Colormap::Viridis).colorbar(false);
            let inset = ax.inset(0.06, 0.08, 0.42, 0.42);
            inset.axes_mut().range(0.2, 1.4, 0.2, 1.4);
            inset.axes_mut().contour(&xs, &ys, &zs).colormap(Colormap::Viridis).colorbar(false);
        }

        fig.finish()
    });
    assert_eq!(svg.matches("<clipPath ").count(), 4);
}

#[test]
fn test_inset_connector_directions_above_and_below() {
    let svg = assert_deterministic(|| {
        let x = linspace(0.0, 10.0, 61);
        let y: Vec<f64> = x.iter().map(|&v| (v * 0.6).sin()).collect();
        let mut ax = Axes::new();
        ax.range(0.0, 10.0, -1.5, 1.5);
        ax.plot(&x, &y);
        // Inset strictly above zoom box.
        ax.inset(0.3, 0.6, 0.35, 0.35).axes_mut().range(3.0, 6.0, -1.1, -0.3);
        // Inset strictly below zoom box.
        ax.inset(0.3, 0.05, 0.35, 0.35).axes_mut().range(3.0, 6.0, 0.3, 1.1);
        ax.finish(400.0, 300.0)
    });
    assert_eq!(svg.matches("<clipPath ").count(), 3);
}
