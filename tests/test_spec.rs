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
fn spec_schema_documents_all_option_keys() {
    assert!(render_json(SPEC_SCHEMA).is_ok(), "the schema document must render");
    for key in [
        "num_levels",
        "selected_color",
        "text_h",
        "text_v",
        "categories",
        "colors",
        "labels",
        "csv",
        "x_col",
        "y_col",
    ] {
        assert!(SPEC_SCHEMA.contains(key), "schema is missing `{key}`");
    }
}

#[test]
fn newly_documented_spec_keys_render() {
    let spec = r##"{
        "width": 420,
        "height": 320,
        "series": [
            {"type": "bar", "categories": ["A", "B"], "values": [5.0, 12.0], "colors": ["steel_blue", "terracotta"], "value_labels": "center"},
            {"type": "hist", "series": [[0.1, 0.2, 0.3], [0.2, 0.3, 0.4]], "labels": ["set A", "set B"], "bins": 3, "style": "stacked"},
            {"type": "contour", "xs": [0.0, 1.0], "ys": [0.0, 1.0], "zs": [0.0, 1.0, 1.0, 2.0], "num_levels": 10, "selected_level": 1.0, "selected_color": "#222222", "colors": ["#f3f3f3", "#c4513a", "#993322"], "colorbar": false},
            {"type": "slope_icon", "slope": 1.0, "x": 0.5, "y": 0.5, "text_h": "run", "text_v": "rise"}
        ]
    }"##;
    let svg = render_json(spec).expect("newly documented keys must render");
    assert!(svg.contains("run"), "slope horizontal text missing");
    assert!(svg.contains("rise"), "slope vertical text missing");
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
    assert_eq!(table.header_for("0"), "col0");
    assert_eq!(table.header_for("col1"), "col1");
    assert_eq!(table.header_for("missing"), "missing");
    assert!(table.column("99").is_err());

    // Semicolon, tab, single-column, empty, and header-only CSV inputs.
    let semi = parse_csv("# comment\nx;y\n1;2\n3;4\n").expect("semicolon csv");
    assert_eq!(semi.column("x").expect("x"), vec![1.0, 3.0]);
    let tab = parse_csv("a\tb\n10\t20\n").expect("tab csv");
    assert_eq!(tab.column("b").expect("b"), vec![20.0]);
    let one = parse_csv("5.0\n6.0\n").expect("single col");
    assert_eq!(one.column("0").expect("0"), vec![5.0, 6.0]);
    assert!(parse_csv("   \n# only comment\n").is_err());
    assert!(parse_csv("a,b\n").is_err());
}

#[test]
fn test_spec_extended_options_json_escapes_and_error_branches() {
    use figsvg::spec::parse_legend_pos;

    // Exercise all legend position aliases and unknown error.
    for alias in [
        "best",
        "auto",
        "upper_right",
        "ur",
        "top_right",
        "upper_left",
        "ul",
        "top_left",
        "lower_right",
        "lr",
        "bottom_right",
        "lower_left",
        "ll",
        "bottom_left",
        "center_right",
        "cr",
        "center_left",
        "cl",
        "outside_top",
        "top",
        "outside_bottom",
        "bottom",
        "outside_right",
        "right",
    ] {
        assert!(parse_legend_pos(alias).is_ok(), "failed alias {alias}");
    }
    assert!(parse_legend_pos("nowhere").is_err());

    // Single-panel shorthand with transparent background, all JSON string escapes, scientific numbers,
    // numeric/multi-series hist, triangulated contour, rays, inset, and boolean/null legend.
    let shorthand = r##"{
        "background": "transparent",
        "title": "Escapes: \"quote\" \\ \/ \b\f\n\r\t \u03b1",
        "xlim": [0.0, 2.0e0],
        "ylim": [1.0e-1, 1.0E+1],
        "margins": [0.05, 0.05],
        "log_x": false,
        "log_y": false,
        "invert_x": false,
        "inward_ticks": true,
        "plot_background": "#fafafa",
        "ticks_x": "pi",
        "ticks_y": 4,
        "legend": true,
        "series": [
            {"type": "line", "x": [0, 1, 2], "y": [1, 2, 3], "style": "none", "alpha": 0.8, "marker": "o", "marker_size": 5, "stop_clip": true},
            {"type": "bar", "positions": [0.5, 1.5], "values": [2, 4], "bottom": [0.2, 0.2], "width": 0.3, "colors": ["steel_blue", "terracotta"], "alpha": 0.7, "value_labels": "center"},
            {"type": "hist", "series": [[0.2, 0.5, 1.1], [0.8, 1.4, 1.8]], "labels": ["h1", "h2"], "colors": ["forest", "ochre"], "bins": [0.0, 1.0, 2.0], "range": [0.0, 2.0], "style": "stacked", "line_width": 0.8},
            {"type": "hist", "values": [0.3, 0.9, 1.5], "bins": 3, "style": "step"},
            {"type": "hist", "values": [0.4, 1.0, 1.6], "bins": 3, "style": "bar"},
            {"type": "contour", "xs": [0, 2, 2, 0], "ys": [0, 0, 2, 2], "zs": [0, 1, 2, 1], "triangles": [[0, 1, 2], [0, 2, 3]], "levels": [0.0, 0.5, 1.0, 1.5, 2.0], "num_levels": 5, "fill_alpha": 0.6, "line_color": "black", "inline_labels": true, "selected_level": 1.0, "selected_color": "terracotta", "selected_width": 2.0, "show_mesh": true, "colorbar": false},
            {"type": "ray", "x0": 0.0, "y0": 1.0, "slope": 1.0, "width": 1.0, "style": "--", "label": "r1"},
            {"type": "ray", "x0": 0.0, "y0": 1.0, "x1": 2.0, "y1": 3.0},
            {"type": "ray", "x0": 0.0, "y0": 2.0},
            {"type": "slope_icon", "slope": 1.0, "x": 1.0, "y": 2.0, "length": 0.12, "text_h": "1", "text_v": "1"},
            {"type": "inset", "u0": 0.55, "v0": 0.55, "width": 0.35, "height": 0.35, "indicator": true, "xlim": [0.2, 1.0], "ylim": [0.5, 2.5], "series": [{"type": "line", "x": [0.2, 1.0], "y": [0.5, 2.5]}]}
        ]
    }"##;
    let svg = assert_deterministic(|| render_json(shorthand).expect("shorthand spec"));
    assert!(svg.contains("α"));

    // Spanning panels, subplot auto-index, tick specs ("none", empty {}), and legend false/null/handle_len.
    let spanning = r##"{
        "grid": [2, 2],
        "panels": [
            {"row": 0, "col": 0, "col_span": 2, "ticks_x": "none", "ticks_y": {}, "legend": {"pos": "best", "handle_len": 16}, "series": []},
            {"hide_axes": true, "legend": false, "series": []},
            {"legend": null, "series": [{"type": "bar", "values": [1, 2], "value_labels": "none"}]}
        ]
    }"##;
    assert_deterministic(|| render_json(spanning).expect("spanning spec"));

    // Exercise JSON parser & spec validation error branches.
    let bad_inputs = [
        "{} extra",
        "{unquoted: 1}",
        r#"{"a" 1}"#,
        r#"{"a": 1 "b": 2}"#,
        "[1 2]",
        r#""unterminated"#,
        r#""bad\escape""#,
        "\"bad\\u12\"",
        "\"bad\\uZZZZ\"",
        r#""trailing\"#,
        "tru",
        "nul",
        "fals",
        "12.34e+",
        "?",
        &format!("{}{}", "[".repeat(70), "]".repeat(70)),
        r#"{"background": "notacolor"}"#,
        r#"{"panels": [123]}"#,
        r#"{"series": [123]}"#,
        r#"{"ticks_x": "badtick"}"#,
        r#"{"ticks_x": true}"#,
        r#"{"legend": 42}"#,
        r#"{"series": [{"type": "line"}]}"#,
        r#"{"series": [{"type": "line", "x": [0], "y": [0], "color": "bad"}]}"#,
        r#"{"series": [{"type": "line", "x": [0], "y": [0], "style": "bad"}]}"#,
        r#"{"series": [{"type": "line", "x": [0], "y": [0], "marker": "bad"}]}"#,
        r#"{"series": [{"type": "fill_between"}]}"#,
        r#"{"series": [{"type": "bar"}]}"#,
        r#"{"series": [{"type": "hist"}]}"#,
        r#"{"series": [{"type": "contour"}]}"#,
        r#"{"series": [{"type": "hline"}]}"#,
        r#"{"series": [{"type": "vline"}]}"#,
        r#"{"series": [{"type": "slope_icon"}]}"#,
    ];
    for bad in bad_inputs {
        assert!(render_json(bad).is_err(), "expected error for `{bad}`");
    }
}
