mod common;

use common::assert_deterministic;
use figsvg::{Color, Figure, LegendPos, Marker, Stroke, STEEL_BLUE, TERRACOTTA};

#[test]
fn test_slope_icon_below_and_above_positive_and_negative() {
    let svg = assert_deterministic(|| {
        let mut fig = Figure::new(660.0, 260.0);
        fig.grid(1, 2);

        // Positive and negative slopes below the line.
        {
            let ax = fig.axes(0, 0);
            ax.title("Slope icons below").xlim(0.0, 4.0).ylim(0.0, 4.0).grid(true);
            ax.plot(&[0.0, 4.0], &[0.0, 4.0]).color(STEEL_BLUE);
            ax.plot(&[0.0, 4.0], &[4.0, 0.0]).color(TERRACOTTA);
            ax.slope_icon(1.0, 1.5, 1.5).above(false).length(0.14).offset_px(6.0);
            ax.slope_icon(-1.0, 2.5, 1.5).above(false).length(0.12).text_h("1").text_v("-1");
        }

        // Positive and negative slopes above the line with custom stroke and fill.
        {
            let ax = fig.axes(0, 1);
            ax.title("Slope icons above").xlim(0.0, 4.0).ylim(0.0, 4.0).grid(true);
            ax.plot(&[0.0, 4.0], &[0.5, 2.5]).color(STEEL_BLUE);
            ax.plot(&[0.0, 4.0], &[3.5, 1.5]).color(TERRACOTTA);
            ax.slope_icon(0.5, 2.0, 1.5)
                .above(true)
                .length(0.16)
                .offset_px(7.0)
                .fill(Color::WHITE)
                .stroke(Stroke::medium().with_color(Color::BLACK));
            ax.slope_icon(-0.5, 2.0, 2.5).above(true).length(0.13).show_text(false);
        }

        fig.finish()
    });
    assert!(svg.matches("<polygon ").count() >= 4);
    assert!(svg.contains("0.5"));
}

#[test]
fn test_slope_icon_all_four_scale_combinations() {
    let svg = assert_deterministic(|| {
        let mut fig = Figure::new(680.0, 480.0);
        fig.grid(2, 2);

        // (0,0) lin-lin
        let ax = fig.axes(0, 0);
        ax.title("lin-lin").plot(&[1.0, 4.0], &[1.0, 7.0]);
        ax.slope_icon(2.0, 2.5, 4.0).above(false);

        // (0,1) log-lin
        let ax = fig.axes(0, 1);
        ax.title("log-lin").log_x(true).plot(&[1.0, 10.0, 100.0], &[0.0, 2.0, 4.0]);
        ax.slope_icon(2.0, 10.0, 2.0).above(true);

        // (1,0) lin-log
        let ax = fig.axes(1, 0);
        ax.title("lin-log").log_y(true).plot(&[0.0, 1.0, 2.0], &[1.0, 10.0, 100.0]);
        ax.slope_icon(1.0, 1.0, 10.0).above(false);

        // (1,1) log-log FEM convergence example
        let ax = fig.axes(1, 1);
        let h = [0.5_f64, 0.25, 0.125, 0.0625, 0.03125];
        let e2: Vec<f64> = h.iter().map(|&v| v * v).collect();
        let e3: Vec<f64> = h.iter().map(|&v| v * v * v).collect();
        ax.title("log-log convergence").log_x(true).log_y(true).grid(true);
        ax.plot(&h, &e2).marker(Marker::Circle).label("$O(h^2)$");
        ax.plot(&h, &e3).marker(Marker::Square).dashed().label("$O(h^3)$");
        ax.slope_icon(2.0, 0.12, 0.12 * 0.12).above(true);
        ax.slope_icon(3.0, 0.12, 0.12 * 0.12 * 0.12).above(false);
        ax.legend(LegendPos::LowerRight);

        fig.finish()
    });
    assert!(svg.matches("<polygon ").count() >= 5);
}
