mod common;

use common::assert_deterministic;
use figsvg::{Axes, Color, HistStyle, Histogram, LegendPos, FOREST, OCHRE, STEEL_BLUE, TERRACOTTA};

#[test]
fn test_histogram_multi_bar_stacked() {
    let svg = assert_deterministic(|| {
        let s1 = [1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0, 2.0, 3.0, 3.0, 4.0, 5.0, 6.0];
        let s2 = [-1.0, -1.0, 0.0, 1.0, 2.0, 3.0];
        let s3 = [5.0, 6.0, 7.0, 8.0];
        let mut ax = Axes::new();
        let mut hist = Histogram::multi(&[&s1, &s2, &s3], &["first", "second", "third"]);
        hist.colors(&[Color::new(0xcd, 0x00, 0x00), Color::new(0x18, 0x62, 0xab), Color::new(0xcd, 0x8c, 0x00)])
            .style(HistStyle::BarStacked)
            .bins(9)
            .edge_color(Color::BLACK)
            .line_width(0.8);
        ax.add_hist(hist);
        ax.legend(LegendPos::UpperRight);
        ax.finish(360.0, 240.0)
    });
    for expected in ["first", "second", "third", "#cd0000", "#1862ab", "#cd8c00"] {
        assert!(svg.contains(expected), "missing `{expected}`");
    }
}

#[test]
fn test_histogram_all_styles_bin_specs_and_density() {
    let data_a = [0.2, 0.5, 0.8, 1.1, 1.3, 1.4, 1.6, 1.9, 2.1, 2.4, 2.8, 3.2];
    let data_b = [1.0, 1.2, 1.5, 1.7, 1.8, 2.0, 2.2, 2.5, 2.9, 3.5];

    // Step and StepFilled with density normalization and explicit range.
    let svg_step = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.hist(&data_a)
            .range(0.0, 4.0)
            .density(true)
            .style(HistStyle::StepFilled)
            .color(STEEL_BLUE)
            .alpha(0.35)
            .label("StepFilled");
        ax.hist(&data_b)
            .bin_edges(&[0.0, 0.8, 1.6, 2.4, 3.2, 4.0])
            .density(true)
            .style(HistStyle::Step)
            .color(TERRACOTTA)
            .label("Step");
        ax.legend(LegendPos::UpperRight);
        ax.finish(360.0, 240.0)
    });
    assert!(svg_step.contains("<polygon "));
    assert!(svg_step.contains("<polyline "));
    assert!(svg_step.contains("StepFilled") && svg_step.contains("Step"));

    // Side-by-side Bar style with multi-series.
    let svg_bar = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.hist_multi(&[&data_a, &data_b], &["A", "B"])
            .bins(6)
            .style(HistStyle::Bar)
            .colors(&[FOREST, OCHRE])
            .alpha(0.8);
        ax.legend(LegendPos::UpperLeft);
        ax.finish(360.0, 240.0)
    });
    assert!(svg_bar.contains(">A</text>") && svg_bar.contains(">B</text>"));
}
