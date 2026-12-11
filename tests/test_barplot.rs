mod common;

use common::assert_deterministic;
use figsvg::{Axes, BarLabelPos, BarPlot, Color, LegendPos, Stroke, FOREST, OCHRE, PLUM, STEEL_BLUE, TERRACOTTA};

#[test]
fn test_barplot_numeric_vertical() {
    let svg = assert_deterministic(|| {
        let xx = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
        let yy = [5.0, 4.0, 3.0, 2.0, 1.0, 0.0, 1.0, 2.0, 3.0, 4.0];
        let mut ax = Axes::new();
        ax.bar(&xx, &yy).color(STEEL_BLUE);
        ax.finish(360.0, 240.0)
    });
    // 9 non-zero bars plus 1 clip rect (0-height bar may be skipped or zero height).
    assert!(svg.matches("<rect ").count() >= 9);
}

#[test]
fn test_barplot_stacked_categorical_with_colors_and_center_labels() {
    let svg = assert_deterministic(|| {
        let species = ["Adelie", "Chinstrap", "Gentoo"];
        let male = [73.0, 34.0, 61.0];
        let female = [73.0, 34.0, 58.0];
        let mut ax = Axes::new();
        ax.title("Number of penguins by sex");
        ax.bar_labels(&species, &male)
            .label("Male")
            .bar_width(0.6)
            .colors(&[TERRACOTTA, FOREST, STEEL_BLUE])
            .edge(Stroke::hairline().with_color(Color::BLACK))
            .value_labels(BarLabelPos::Center)
            .label_decimals(0);
        ax.bar_labels(&species, &female)
            .label("Female")
            .bar_width(0.6)
            .bottom(&male)
            .colors(&[Color::new(0xde, 0x31, 0x63), Color::new(0x40, 0xe0, 0xd0), Color::new(0x64, 0x95, 0xed)])
            .edge(Stroke::hairline().with_color(Color::BLACK))
            .value_labels(BarLabelPos::Center)
            .label_decimals(0);
        ax.legend(LegendPos::UpperRight);
        ax.finish(380.0, 260.0)
    });
    for expected in ["Adelie", "Chinstrap", "Gentoo", "Male", "Female", ">73</text>", ">58</text>"] {
        assert!(svg.contains(expected), "missing `{expected}` in stacked bar SVG");
    }
}

#[test]
fn test_barplot_horizontal_numeric_with_errors_and_inverted_y() {
    let svg = assert_deterministic(|| {
        let fruits = [1.0, 2.0, 3.0];
        let prices = [10.0, 20.0, 30.0];
        let errors = [3.0, 2.0, 1.0];
        let mut ax = Axes::new();
        ax.title("Fruits").xlabel("price").invert_y(true);
        let mut bar = BarPlot::new(&fruits, &prices);
        bar.horizontal(true)
            .errors(&errors)
            .value_labels(BarLabelPos::Edge)
            .label_decimals(1)
            .alpha(0.9);
        ax.add_bar(bar);
        ax.finish(360.0, 220.0)
    });
    for expected in ["Fruits", "price", "10.0", "20.0", "30.0"] {
        assert!(svg.contains(expected), "missing `{expected}`");
    }
}

#[test]
fn test_barplot_horizontal_categorical_with_errors() {
    let svg = assert_deterministic(|| {
        let fruits = ["Apple", "Banana", "Orange"];
        let prices = [10.0, 20.0, 30.0];
        let errors = [3.0, 2.0, 1.0];
        let mut ax = Axes::new();
        ax.title("Fruits").xlabel("price").invert_y(true);
        ax.bar_labels(&fruits, &prices)
            .horizontal(true)
            .errors(&errors)
            .value_labels(BarLabelPos::Edge)
            .label_decimals(0);
        ax.finish(360.0, 220.0)
    });
    for expected in ["Apple", "Banana", "Orange", ">10</text>", ">30</text>"] {
        assert!(svg.contains(expected), "missing `{expected}`");
    }
}

#[test]
fn test_barplot_negative_values_and_grouped_variants() {
    let svg_neg = assert_deterministic(|| {
        let cats = ["Uno", "Dos", "Tres", "Cuatro", "Cinco", "Seis", "Siete"];
        let y = [-2.5, -15.0, -5.0, -7.5, -2.5, -5.0, -17.5];
        let e = [0.5, 0.4, 0.1, 0.7, 0.2, 0.0, 1.7];
        let mut ax = Axes::new();
        ax.bar_labels(&cats, &y)
            .errors(&e)
            .color(PLUM)
            .value_labels(BarLabelPos::Edge)
            .label_decimals(1);
        ax.finish(420.0, 240.0)
    });
    assert!(svg_neg.contains("Uno") && svg_neg.contains("Siete") && svg_neg.contains("−17.5"));

    let svg_grp = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.bar_grouped(&["G1", "G2"], &[("S1", &[10.0, 14.0]), ("S2", &[8.0, 12.0])])
            .legend(LegendPos::UpperRight);
        ax.finish(340.0, 220.0)
    });
    assert!(svg_grp.contains("G1") && svg_grp.contains("S1") && svg_grp.contains("S2"));

    let svg_hgrp = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.invert_y(true).barh_grouped(
            &["Row A\n(sub)", "Row B\n(sub)"],
            &[("Alpha", &[4.2, 7.8], STEEL_BLUE), ("Beta", &[5.1, 6.3], OCHRE)],
            BarLabelPos::Edge,
            1,
        );
        ax.legend(LegendPos::LowerRight);
        ax.finish(380.0, 240.0)
    });
    assert!(svg_hgrp.contains("Row A") && svg_hgrp.contains("7.8") && svg_hgrp.contains("Alpha"));
}
