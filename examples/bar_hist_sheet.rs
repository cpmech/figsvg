//! Generates `assets/bar-hist-sheet.svg`, a 2x2 visual showcase of bar charts and histograms.

use std::path::Path;

use figsvg::plot::{BarLabelPos, Figure, HistStyle, LegendPos, TickSpec};
use figsvg::style::{FOREST, OCHRE, PLUM, STEEL_BLUE, TERRACOTTA};

fn pseudo_normal(seed: u64, n: usize, mean: f64, sd: f64) -> Vec<f64> {
    // Deterministic Box-Muller via a simple LCG (zero external dependencies).
    let mut state = seed;
    let mut next_u = || -> f64 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let bits = ((state >> 11) as f64) / ((1u64 << 53) as f64);
        bits.clamp(1e-12, 1.0 - 1e-12)
    };
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let u1 = next_u();
        let u2 = next_u();
        let z = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
        out.push(mean + sd * z);
    }
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut fig = Figure::new(820.0, 560.0);
    fig.grid(2, 2)
        .panel_letters(true)
        .gaps(18.0, 22.0)
        .padding(12.0)
        .title("Bar Charts and Histograms");

    // (a) Categorical vertical bar chart with error bars and edge value labels.
    {
        let ax = fig.axes(0, 0);
        ax.title("Solver Runtime by Preconditioner")
            .ylabel("Wall time (s)")
            .grid(true)
            .open_frame()
            .ylim(0.0, 28.0);
        ax.bar_labels(&["Jacobi", "ILU(0)", "AMG", "Direct"], &[22.4, 14.8, 7.2, 11.6])
            .errors(&[1.6, 1.1, 0.7, 0.9])
            .colors(&[STEEL_BLUE, FOREST, OCHRE, PLUM])
            .bar_width(0.58)
            .value_labels(BarLabelPos::Edge)
            .label_decimals(1);
    }

    // (b) Stacked bar chart with center value labels and legend.
    {
        let ax = fig.axes(0, 1);
        ax.title("Assembly vs. Solve Time")
            .ylabel("Time (ms)")
            .grid(true)
            .open_frame()
            .ylim(0.0, 108.0)
            .ticks_x(TickSpec::Custom(vec![
                (0.0, "$10^3$".into()),
                (1.0, "$10^4$".into()),
                (2.0, "$10^5$".into()),
                (3.0, "$10^6$".into()),
            ]))
            .xlabel("Degrees of freedom");
        let xs = [0.0, 1.0, 2.0, 3.0];
        let asm = [12.0, 22.0, 34.0, 48.0];
        let slv = [8.0, 19.0, 33.0, 46.0];
        ax.bar(&xs, &asm)
            .bar_width(0.54)
            .color(STEEL_BLUE)
            .label("Assembly")
            .value_labels(BarLabelPos::Center)
            .label_decimals(0);
        ax.bar(&xs, &slv)
            .bottom(&asm)
            .bar_width(0.54)
            .color(TERRACOTTA)
            .label("Linear solve")
            .value_labels(BarLabelPos::Center)
            .label_decimals(0);
        ax.legend(LegendPos::UpperLeft);
    }

    // (c) Horizontal bar chart with error bars and top-to-bottom ranking.
    {
        let ax = fig.axes(1, 0);
        ax.title("Peak Shear Strength by Sample")
            .xlabel(r"$\tau_{\max}$ (kPa)")
            .grid(true)
            .open_frame()
            .invert_y(true)
            .xlim(0.0, 148.0);
        ax.bar_labels(&["Dense sand", "Silty sand", "Stiff clay", "Soft clay"], &[118.5, 92.0, 68.4, 34.2])
            .horizontal(true)
            .errors(&[6.5, 5.2, 4.8, 3.1])
            .color(FOREST)
            .bar_width(0.56)
            .value_labels(BarLabelPos::Edge)
            .label_decimals(1);
    }

    // (d) Multi-series histograms (StepFilled + Step density comparison).
    {
        let ax = fig.axes(1, 1);
        ax.title("Monte Carlo Sample Distributions")
            .xlabel(r"Friction angle $\varphi$ (deg)")
            .ylabel("Density")
            .grid(true)
            .open_frame();
        let sample_a = pseudo_normal(101, 450, 30.0, 2.4);
        let sample_b = pseudo_normal(202, 450, 34.2, 1.9);
        ax.hist(&sample_a)
            .bins(18)
            .range(22.0, 41.0)
            .density(true)
            .style(HistStyle::StepFilled)
            .color(STEEL_BLUE)
            .alpha(0.35)
            .label("Loose ($\\mu = 30^\\circ$)");
        ax.hist(&sample_b)
            .bins(18)
            .range(22.0, 41.0)
            .density(true)
            .style(HistStyle::Step)
            .color(TERRACOTTA)
            .label("Dense ($\\mu = 34.2^\\circ$)");
        ax.legend(LegendPos::UpperLeft);
    }

    std::fs::create_dir_all("assets")?;
    fig.save(Path::new("assets/bar-hist-sheet.svg"))?;
    Ok(())
}
