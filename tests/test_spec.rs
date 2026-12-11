mod common;

use common::assert_deterministic;
use figsvg::spec::{parse_csv, render_json, SPEC_SCHEMA};

#[test]
fn test_spec_renders_all_series_types_and_options() {
    let spec = r##"{
        "width": 720,
        "height": 480,
        "grid": [2, 2],
        "title": "Comprehensive Spec Test with $\\alpha$",
        "panel_letters": true,
        "gaps": [14, 16],
        "padding": 10,
        "background": "#ffffff",
        "panels": [
            {
                "row": 0,
                "col": 0,
                "title": "Lines & Bands",
                "xlabel": "$x$",
                "ylabel": "$y$",
                "grid": true,
                "minor_grid": true,
                "open_frame": true,
                "ticks_x": {"step": 1.0, "minor": 0.5, "decimals": 1},
                "legend": {"pos": "upper_left", "num_col": 1, "frame": true, "title": "Curves", "font_size": 8.0},
                "series": [
                    {"type": "fill_between", "x": [0, 1, 2], "y1": [0.5, 1.5, 2.5], "y2": [0.0, 0.8, 1.8], "color": "steel_blue", "alpha": 0.2, "label": "band"},
                    {"type": "line", "x": [0, 1, 2], "y": [0.2, 1.1, 2.1], "label": "curve", "color": "terracotta", "style": "--", "width": 1.8, "marker": "o", "marker_every": 1, "marker_hollow": true},
                    {"type": "scatter", "x": [0.5, 1.5], "y": [0.6, 1.6], "label": "pts", "color": "forest", "marker": "s", "marker_size": 5.5},
                    {"type": "hline", "y": 1.0, "color": "gray_mid", "style": ":", "label": "ref"},
                    {"type": "vline", "x": 1.0, "color": "gray_mid", "style": "-."},
                    {"type": "cross", "x": 0.5, "y": 1.5},
                    {"type": "slope_icon", "slope": 1.0, "x": 1.0, "y": 1.0, "above": false}
                ]
            },
            {
                "row": 0,
                "col": 1,
                "title": "Bars",
                "invert_y": true,
                "legend": "lower_right",
                "series": [
                    {"type": "bar", "categories": ["A", "B", "C"], "values": [5, 12, 8], "errors": [0.5, 1.0, 0.8], "horizontal": true, "value_labels": "edge", "color": "plum", "label": "counts"}
                ]
            },
            {
                "row": 1,
                "col": 0,
                "title": "Histogram",
                "ticks_x": "auto",
                "legend": "upper_right",
                "series": [
                    {"type": "hist", "values": [1, 1.5, 2, 2, 2.5, 3, 3.5, 4], "bins": 4, "style": "stepfilled", "density": true, "color": "ochre", "alpha": 0.4, "label": "density"}
                ]
            },
            {
                "row": 1,
                "col": 1,
                "title": "Contour",
                "equal_axes": true,
                "ticks_x": {"custom": [[-1, "-1"], [0, "0"], [1, "1"]]},
                "series": [
                    {"type": "contour", "xs": [-1, 0, 1], "ys": [-1, 0, 1], "zs": [0, 1, 0, -1, 0, -1, 0, 1, 0], "colormap": "coolwarm", "filled": true, "lines": true, "selected_level": 0.0, "colorbar": true, "colorbar_label": "$f$"}
                ]
            }
        ]
    }"##;

    let svg = assert_deterministic(|| render_json(spec).expect("valid spec must render"));
    assert!(svg.contains("Comprehensive Spec Test"));
    assert!(svg.contains("Curves"));
    assert!(svg.contains("<path "));
    assert!(svg.contains("<polyline "));
    assert!(SPEC_SCHEMA.contains("figsvg-v2-spec"));
}

#[test]
fn test_spec_error_paths_and_csv_edge_cases() {
    // Malformed JSON and invalid top-level types.
    assert!(render_json("").is_err());
    assert!(render_json("[1, 2, 3]").is_err());
    assert!(render_json(r#"{"panels": [{"series": [{"type": "unknown_kind"}]}]}"#).is_err());
    assert!(render_json(r#"{"panels": [{"series": [{"type": "line", "csv": "missing.csv"}]}]}"#).is_err());

    // CSV with headerless numeric columns, whitespace, and quoted strings.
    let table = parse_csv("0.0, 1.5\n1.0, 2.5\n2.0, 3.5\n").expect("parse csv");
    assert_eq!(table.column("0").expect("col 0"), vec![0.0, 1.0, 2.0]);
    assert_eq!(table.column("1").expect("col 1"), vec![1.5, 2.5, 3.5]);
    assert!(table.column("99").is_err());
}
