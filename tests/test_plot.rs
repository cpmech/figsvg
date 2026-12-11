mod common;

use std::f64::consts::PI;

use common::assert_deterministic;
use figsvg::{linspace, Axes, Color, Figure, LegendPos, TickSpec, STEEL_BLUE, TERRACOTTA};

#[test]
fn test_plot_quotes_xml_escaping_and_tex_math() {
    let svg = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.title(r#"Stress "A" & 'B' < $\hat{\sigma}_1^\star$ > $\|\mathbf{C}_{\mathrm{ep}}^{\mathrm{alg}}\|_F$"#)
            .labels(
                r"$\sigma_{\mathrm{t|tr}} / \sigma_{\mathrm{t|tr}}^{\mathrm{crit}}$",
                r"$\mathrm{tr}(\boldsymbol{\varepsilon}_{\mathrm{p}})$",
            )
            .grid(true)
            .open_frame();
        ax.plot(&[0.0, 1.0, 2.0], &[0.0, 1.0, 4.0]).label(r"$\hat{\beta} = 20$");
        ax.legend(LegendPos::UpperLeft);
        ax.finish(420.0, 260.0)
    });
    assert!(svg.contains("&amp;"));
    assert!(svg.contains("&lt;"));
    assert!(svg.contains("&gt;"));
    assert!(svg.contains("font-style=\"normal\">ˆ</tspan>"));
}

#[test]
fn test_plot_log_scales_and_wide_decade_stride() {
    let svg = assert_deterministic(|| {
        let mut fig = Figure::new(660.0, 440.0);
        fig.grid(2, 2);

        let x = [1.0, 10.0, 100.0, 1000.0];
        let y_lin = [1.0, 2.0, 3.0, 4.0];
        let y_log = [1e0, 1e-4, 1e-9, 1e-15];

        fig.axes(0, 0).title("Log X").log_x(true).grid(true).minor_grid(true).plot(&x, &y_lin);

        fig.axes(0, 1)
            .title("Wide Log Y (18 decades)")
            .log_y(true)
            .ylim(1e-16, 1e3)
            .grid(true)
            .plot(&[0.0, 5.0, 10.0, 15.0], &y_log);

        fig.axes(1, 0)
            .title("Log-Log")
            .log_x(true)
            .log_y(true)
            .grid(true)
            .plot(&x, &[1e-1, 1e-2, 1e-3, 1e-4]);

        fig.axes(1, 1)
            .title("Inverted X & Y")
            .invert_x(true)
            .invert_y(true)
            .inward_ticks(true)
            .plot_background(Some(Color::new(0xfa, 0xfa, 0xfa)))
            .plot(&[0.0, 1.0, 2.0], &[0.0, 1.0, 4.0]);

        fig.finish()
    });
    assert!(svg.contains("10"));
    assert!(svg.matches("<clipPath ").count() == 4);
}

#[test]
fn test_plot_multiple_of_pi_and_custom_multiline_ticks() {
    let svg_pi = assert_deterministic(|| {
        let x = linspace(-2.0 * PI, 2.0 * PI, 81);
        let y: Vec<f64> = x.iter().map(|v| v.sin()).collect();
        let mut ax = Axes::new();
        ax.title("Multiple of Pi")
            .ticks_x_pi(Some(2))
            .ticks_y(TickSpec::Step {
                major: 0.5,
                minor: Some(0.25),
                decimals: Some(1),
            })
            .grid(true);
        ax.plot(&x, &y).color(STEEL_BLUE);
        ax.finish(420.0, 240.0)
    });
    assert!(svg_pi.contains("π"));
    assert!(svg_pi.contains("−2"));

    let svg_custom = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.ylim(0.0, 10.0)
            .ticks_x_labels(&[0.0, 1.0, 2.0], &["Low\n(a)", "Mid\n(b)", "High\n(c)"])
            .ticks_y_labels(&[0.0, 5.0, 10.0], &["Stage 1:\nLine 2", "Stage 2:\nLine 2", "Stage 3:\nLine 2"])
            .font_sizes(8.5, 9.5, 10.5);
        ax.plot(&[0.0, 1.0, 2.0], &[1.0, 6.0, 9.0]).color(TERRACOTTA);
        ax.finish(380.0, 240.0)
    });
    assert!(svg_custom.contains("Stage 1:") && svg_custom.contains("Line 2") && svg_custom.contains("Low"));
}

#[test]
fn test_plot_origin_axes_equal_and_hide_axes() {
    let svg_origin = assert_deterministic(|| {
        let x = linspace(-4.0, 4.0, 81);
        let y: Vec<f64> = x.iter().map(|&v| if v.abs() < 1e-7 { 1.0 } else { v.tanh() / v }).collect();
        let mut ax = Axes::new();
        ax.origin_axes(0.0, 0.0)
            .origin_x_bounds(-4.2, 4.2)
            .origin_y_bounds(0.0, 1.05)
            .range(-4.5, 4.5, -0.05, 1.1)
            .labels("$z$", r"$\mathrm{tanhc}(z)$");
        ax.plot(&x, &y).color(STEEL_BLUE);
        ax.finish(360.0, 220.0)
    });
    assert!(svg_origin.contains("tanhc"));
    assert!(svg_origin.contains("<polyline "));

    let svg_hidden = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.title("Frameless Diagram")
            .hide_axes(true)
            .equal_axes(true)
            .ticks_x(TickSpec::None)
            .ticks_y(TickSpec::None);
        ax.plot(&[0.0, 1.0, 0.0], &[0.0, 0.5, 1.0]);
        ax.finish(260.0, 200.0)
    });
    assert!(svg_hidden.contains("Frameless Diagram"));
}
