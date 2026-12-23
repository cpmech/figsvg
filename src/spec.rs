//! Zero-dependency declarative JSON figure specification and CSV parser.
//!
//! Enables coding agents and CLI pipelines to render publication-ready SVG figures from JSON
//! specs or CSV tables without external dependencies, while remaining 100% compatible with
//! `wasm32-unknown-unknown` when using [`render_json`].

use std::collections::BTreeMap;
use std::path::Path;

use crate::plot::axes::Axes;
use crate::plot::bar::BarLabelPos;
use crate::plot::colormap::Colormap;
use crate::plot::contour::ColorbarPos;
use crate::plot::figure::Figure;
use crate::plot::hist::HistStyle;
use crate::plot::legend::{BoxAnchor, LegendPos};
use crate::plot::series::RayEndpoint;
use crate::plot::ticks::TickSpec;
use crate::style::{Color, LineStyle, Marker};

/// Complete JSON specification reference printed by `figsvg schema`.
///
/// Every field shown below is accepted by [`render_json`], and the schema document itself renders
/// cleanly to SVG. Enum choices and optional file-backed keys are summarized in `"$options"`.
pub const SPEC_SCHEMA: &str = r##"{
  "$schema": "figsvg-v2-spec",
  "$options": {
    "shared_colorbar": "right | left | top | bottom",
    "x_break / y_break / y_break_twinx": "[from, to] | {\"from\": 0.0, \"to\": 20.0, \"gap_px\": 22.0}",
    "ticks_x / ticks_y": "auto | none | pi | <count> | {\"step\": 0.5, \"minor\": 0.1, \"decimals\": 1} | {\"custom\": [[0, \"A\"]]}",
    "legend": "bool | best | upper_right | upper_left | upper_center | lower_right | lower_left | lower_center | center_right | center_left | outside_top | outside_bottom | outside_right | {\"pos\": \"best\" | {\"u\": 0.5, \"v\": 0.8, \"anchor\": \"center\"}, \"num_col\": 2, \"num_row\": 2, \"grid\": [2, 3], \"col_gap\": 10.0, \"frame\": true, \"font_size\": 8.5, \"handle_len\": 18, \"title\": \"Legend\"}",
    "line / scatter": "accepts x & y arrays, or external {\"csv\": \"data.csv\", \"x_col\": \"0\", \"y_col\": \"1\"} via render_json_with_base / CLI; style: - | -- | : | -. | none",
    "bar": "positions + values, or categories + values; colors: array of color names or hex strings; value_labels: none | edge | center",
    "bar value_labels": "none | edge | center",
    "hist style": "bar | stacked | step | stepfilled; bins: <count> | [edge0, edge1, ...]",
    "hist labels": "multi-series histogram: series: [[...], [...]] with labels: [\"set A\", \"set B\"]",
    "contour": "rectilinear (xs, ys, zs) or triangulated (+ triangles: [[i0,i1,i2], ...]); colormap: viridis | cividis | inferno | rdbu | coolwarm | terrain | greys | blues | ylorrd; num_levels: automatic level count; selected_color: used with selected_level; colors: array of color names or hex strings; colorbar_pos: right | left | top | bottom",
    "slope_icon": "slope, x, y, above, length, length_px, text_h, text_v",
    "ray": "horizontal (default), slope, or (x1, y1)",
    "csv series": "{\"type\": \"line\", \"csv\": \"data.csv\", \"x_col\": \"eps\", \"y_col\": \"sig\"} is resolved by render_json_with_base / the CLI and rejected by render_json"
  },
  "width": 640,
  "height": 420,
  "grid": [1, 2],
  "title": "Optional super-title with $LaTeX$",
  "title_font_size": 12.0,
  "title_x": 0.5,
  "panel_letters": true,
  "align_labels": true,
  "share_x": false,
  "share_y": false,
  "shared_colorbar": "right",
  "gaps": [14, 16],
  "padding": 10,
  "background": "#ffffff",
  "panels": [
    {
      "row": 0,
      "col": 0,
      "row_span": 1,
      "col_span": 1,
      "title": "Curves, bars, annotations & shapes",
      "xlabel": "Strain $\\varepsilon$",
      "ylabel": "Stress $\\sigma$ (kPa)",
      "xlabel_color": "#000000",
      "ylabel_color": "#000000",
      "xlabel_pad": 0.0,
      "ylabel_pad": 0.0,
      "ylabel_twinx": "Secondary",
      "ylabel_twinx_color": "terracotta",
      "ylim_twinx": [0.0, 1.0],
      "log_y_twinx": false,
      "invert_y_twinx": false,
      "xlim": [0.0, 1.0],
      "ylim": [0.0, 12.0],
      "margins": [0.05, 0.05],
      "log_x": false,
      "log_y": false,
      "equal_axes": false,
      "invert_x": false,
      "invert_y": false,
      "grid": true,
      "minor_grid": false,
      "open_frame": false,
      "hide_axes": false,
      "hide_xticks": false,
      "hide_yticks": false,
      "inward_ticks": false,
      "plot_background": "#ffffff",
      "ticks_x": {"step": 0.5, "minor": 0.25, "decimals": 1},
      "ticks_y": "auto",
      "ticks_x_rotation": 0.0,
      "ticks_y_rotation": 0.0,
      "legend": {"pos": "upper_left", "num_col": 1, "frame": true, "title": "Legend"},
      "series": [
        {"type": "fill_between", "x": [0.0, 1.0], "y1": [1.0, 11.0], "y2": [0.0, 9.0], "color": "steel_blue", "alpha": 0.2, "label": "band"},
        {"type": "line", "x": [0.0, 0.5, 1.0], "y": [0.0, 5.0, 10.0], "label": "$y = 10x$", "color": "steel_blue", "style": "-", "width": 1.87, "alpha": 1.0, "marker": "o", "marker_size": 3.5, "marker_every": 1, "marker_hollow": false, "stop_clip": false, "twinx": false},
        {"type": "line", "x": [0.0, 1.0], "y": [0.2, 0.8], "color": "terracotta", "style": "--", "twinx": true},
        {"type": "scatter", "x": [0.2, 0.8], "y": [2.0, 8.0], "label": "samples", "color": "terracotta", "marker": "s"},
        {"type": "bar", "positions": [0.3, 0.7], "values": [2.0, 3.0], "errors": [0.3, 0.4], "width": 0.08, "horizontal": false, "value_labels": "edge", "color": "forest", "alpha": 0.7},
        {"type": "bar", "categories": ["A", "B"], "values": [5.0, 12.0], "colors": ["steel_blue", "terracotta"], "value_labels": "center"},
        {"type": "hist", "values": [0.2, 0.4, 0.45, 0.6, 0.8], "bins": 4, "style": "step", "density": false, "color": "slate", "line_width": 1.0},
        {"type": "hist", "series": [[0.1, 0.2, 0.3], [0.2, 0.3, 0.4]], "labels": ["set A", "set B"], "bins": 3, "style": "stacked"},
        {"type": "hline", "y": 5.0, "color": "gray_mid", "style": "--"},
        {"type": "vline", "x": 0.5, "color": "gray_mid", "style": ":"},
        {"type": "cross", "x": 0.5, "y": 5.0},
        {"type": "ray", "x0": 0.0, "y0": 1.0, "slope": 6.0, "color": "ochre", "style": "-."},
        {"type": "slope_icon", "slope": 10.0, "x": 0.5, "y": 5.0, "above": false, "length_px": 24.0, "text_h": "run", "text_v": "rise"},
        {"type": "text", "x": 0.7, "y": 9.5, "text": "Peak", "font_size": 8.5, "color": "black", "rotation": 0.0, "boxed": true, "box_alpha": 0.85, "box_radius": 2.0},
        {"type": "circle", "cx": 0.5, "cy": 5.0, "r": 0.08, "color": "plum", "fill": "plum", "fill_alpha": 0.15},
        {"type": "rect", "x": 0.05, "y": 0.5, "width": 0.15, "height": 1.5, "color": "steel_blue", "style": "--"},
        {"type": "grid_2d", "xlim": [0.75, 0.95], "ylim": [0.5, 2.5], "nx": 2, "ny": 2, "show_cell_ids": false, "show_node_ids": false, "color": "gray_mid"},
        {"type": "inset", "u0": 0.58, "v0": 0.56, "width": 0.36, "height": 0.34, "indicator": false, "xlim": [0.0, 0.5], "ylim": [0.0, 5.0], "series": [{"type": "line", "x": [0.0, 0.5], "y": [0.0, 5.0], "color": "steel_blue"}]}
      ]
    },
    {
      "row": 0,
      "col": 1,
      "title": "Contour field",
      "xlabel": "$x$",
      "ylabel": "$y$",
      "series": [
        {"type": "contour", "xs": [0.0, 1.0], "ys": [0.0, 1.0], "zs": [0.0, 1.0, 1.0, 2.0], "colormap": "coolwarm", "filled": true, "fill_alpha": 1.0, "lines": true, "line_color": "#222222", "line_style": "-", "line_width": 0.8, "line_alpha": 1.0, "inline_labels": false, "label_font_size": 7.5, "selected_level": 1.0, "num_levels": 10, "selected_color": "#222222", "colors": ["#f3f3f3", "#c4513a", "#993322"], "colorbar": true, "colorbar_pos": "right", "colorbar_label": "$f$", "colorbar_decimals": 1, "colorbar_scientific": false, "show_mesh": false}
      ]
    }
  ]
}
"##;

#[derive(Clone, Copy)]
enum CsvPolicy<'a> {
    Deny,
    Allow(Option<&'a Path>),
}

/// Renders a JSON figure specification into an SVG string in memory (WASM-safe; no filesystem I/O).
///
/// External `"csv"` file references are rejected by this function; call
/// [`render_json_with_base`] when loading CSV data from disk is desired.
///
/// # Errors
///
/// Returns a descriptive error string if the JSON syntax or figure specification is invalid,
/// or if a series references an external `"csv"` path.
pub fn render_json(json_text: &str) -> Result<String, String> {
    render_json_inner(json_text, CsvPolicy::Deny)
}

/// Renders a JSON figure specification into an SVG string, resolving relative `csv` paths against `base_dir`.
///
/// # Errors
///
/// Returns a descriptive error string if the JSON syntax, CSV files, or figure fields are invalid.
pub fn render_json_with_base(json_text: &str, base_dir: Option<&Path>) -> Result<String, String> {
    render_json_inner(json_text, CsvPolicy::Allow(base_dir))
}

fn render_json_inner(json_text: &str, csv_policy: CsvPolicy<'_>) -> Result<String, String> {
    let root = JsonParser::new(json_text).parse()?;
    let obj = root.as_obj().ok_or_else(|| "top-level JSON value must be an object".to_string())?;

    let width = obj_f64(obj, "width").unwrap_or(420.0);
    let height = obj_f64(obj, "height").unwrap_or(280.0);
    let mut fig = Figure::new(width, height);

    if let Some(grid) = obj.get("grid").and_then(JsonValue::as_arr) {
        if grid.len() == 2 {
            let r = grid[0].as_usize().unwrap_or(1);
            let c = grid[1].as_usize().unwrap_or(1);
            fig.grid(r, c);
        }
    }
    if let Some(title) = obj_str(obj, "title") {
        fig.title(title);
    }
    if let Some(tfs) = obj_f64(obj, "title_font_size") {
        fig.title_font_size(tfs);
    }
    if let Some(tx) = obj_f64(obj, "title_x") {
        fig.title_x(tx);
    }
    if let Some(pl) = obj_bool(obj, "panel_letters") {
        fig.panel_letters(pl);
    }
    if let Some(al) = obj_bool(obj, "align_labels") {
        fig.align_labels(al);
    }
    if let Some(sx) = obj_bool(obj, "share_x") {
        fig.share_x(sx);
    }
    if let Some(sy) = obj_bool(obj, "share_y") {
        fig.share_y(sy);
    }
    if let Some(scb) = obj_str(obj, "shared_colorbar") {
        let pos = ColorbarPos::parse(scb).map_err(|e| format!("shared_colorbar `{scb}`: {e}"))?;
        fig.shared_colorbar(pos);
    }
    if let Some(gaps) = obj.get("gaps").and_then(JsonValue::as_arr) {
        if gaps.len() == 2 {
            fig.gaps(gaps[0].as_f64().unwrap_or(10.0), gaps[1].as_f64().unwrap_or(10.0));
        }
    }
    if let Some(pad) = obj_f64(obj, "padding") {
        fig.padding(pad);
    }
    if let Some(bg) = obj_str(obj, "background") {
        if bg.eq_ignore_ascii_case("none") || bg.eq_ignore_ascii_case("transparent") {
            fig.background(None);
        } else {
            let color = Color::parse(bg).map_err(|e| format!("background `{bg}`: {e}"))?;
            fig.background(Some(color));
        }
    }

    if let Some(panels) = obj.get("panels").and_then(JsonValue::as_arr) {
        for (idx, p_val) in panels.iter().enumerate() {
            let p_obj = p_val.as_obj().ok_or_else(|| format!("panel {idx} must be a JSON object"))?;
            let row = obj_usize(p_obj, "row");
            let col = obj_usize(p_obj, "col");
            let rspan = obj_usize(p_obj, "row_span").unwrap_or(1).max(1);
            let cspan = obj_usize(p_obj, "col_span").unwrap_or(1).max(1);
            let ax = match (row, col) {
                (Some(r), Some(c)) if rspan > 1 || cspan > 1 => fig.axes_span(r..r.saturating_add(rspan), c..c.saturating_add(cspan)),
                (Some(r), Some(c)) => fig.axes(r, c),
                _ => fig.subplot(idx),
            };
            apply_axes_spec(ax, p_obj, csv_policy).map_err(|e| format!("panel {idx}: {e}"))?;
        }
    } else {
        // Single-panel shorthand: top-level object describes the single Axes directly.
        let ax = fig.axes(0, 0);
        apply_axes_spec(ax, obj, csv_policy)?;
    }

    Ok(fig.finish())
}

fn apply_axes_spec(ax: &mut Axes, obj: &BTreeMap<String, JsonValue>, csv_policy: CsvPolicy<'_>) -> Result<(), String> {
    if let Some(t) = obj_str(obj, "title") {
        ax.title(t);
    }
    if let Some(xl) = obj_str(obj, "xlabel") {
        ax.xlabel(xl);
    }
    if let Some(yl) = obj_str(obj, "ylabel") {
        ax.ylabel(yl);
    }
    if let Some(c) = obj_str(obj, "xlabel_color") {
        ax.xlabel_color(Color::parse(c).map_err(|e| format!("xlabel_color `{c}`: {e}"))?);
    }
    if let Some(c) = obj_str(obj, "ylabel_color") {
        ax.ylabel_color(Color::parse(c).map_err(|e| format!("ylabel_color `{c}`: {e}"))?);
    }
    if let Some(p) = obj_f64(obj, "xlabel_pad") {
        ax.xlabel_pad(p);
    }
    if let Some(p) = obj_f64(obj, "ylabel_pad") {
        ax.ylabel_pad(p);
    }
    if let Some(yl2) = obj_str(obj, "ylabel_twinx") {
        ax.ylabel_twinx(yl2);
    }
    if let Some(c) = obj_str(obj, "ylabel_twinx_color") {
        ax.ylabel_twinx_color(Color::parse(c).map_err(|e| format!("ylabel_twinx_color `{c}`: {e}"))?);
    }
    if let Some(lim) = obj_f64_pair(obj, "ylim_twinx") {
        ax.ylim_twinx(lim[0], lim[1]);
    }
    if let Some(v) = obj_bool(obj, "log_y_twinx") {
        ax.log_y_twinx(v);
    }
    if let Some(v) = obj_bool(obj, "invert_y_twinx") {
        ax.invert_y_twinx(v);
    }
    if let Some(r) = obj_f64(obj, "ticks_x_rotation") {
        ax.ticks_x_rotation(r);
    }
    if let Some(r) = obj_f64(obj, "ticks_y_rotation") {
        ax.ticks_y_rotation(r);
    }
    if let Some(v) = obj_bool(obj, "hide_xticks") {
        ax.hide_xticks(v);
    }
    if let Some(v) = obj_bool(obj, "hide_yticks") {
        ax.hide_yticks(v);
    }
    if let Some(lim) = obj_f64_pair(obj, "xlim") {
        ax.xlim(lim[0], lim[1]);
    }
    if let Some(lim) = obj_f64_pair(obj, "ylim") {
        ax.ylim(lim[0], lim[1]);
    }
    if let Some(g) = obj_f64(obj, "x_break_gap_px") {
        ax.x_break_gap_px(g);
    }
    if let Some(g) = obj_f64(obj, "y_break_gap_px") {
        ax.y_break_gap_px(g);
    }
    if let Some(g) = obj_f64(obj, "y_break_twinx_gap_px") {
        ax.y_break_twinx_gap_px(g);
    }
    if let Some(val) = obj.get("x_break") {
        if let Some((from, to, gap)) = parse_axis_break_spec(val, "x_break")? {
            ax.x_break(from, to);
            if let Some(g) = gap {
                ax.x_break_gap_px(g);
            }
        }
    }
    if let Some(val) = obj.get("y_break") {
        if let Some((from, to, gap)) = parse_axis_break_spec(val, "y_break")? {
            ax.y_break(from, to);
            if let Some(g) = gap {
                ax.y_break_gap_px(g);
            }
        }
    }
    if let Some(val) = obj.get("y_break_twinx") {
        if let Some((from, to, gap)) = parse_axis_break_spec(val, "y_break_twinx")? {
            ax.y_break_twinx(from, to);
            if let Some(g) = gap {
                ax.y_break_twinx_gap_px(g);
            }
        }
    }
    if let Some(m) = obj_f64_pair(obj, "margins") {
        ax.margins(m[0], m[1]);
    }
    if let Some(v) = obj_bool(obj, "log_x") {
        ax.log_x(v);
    }
    if let Some(v) = obj_bool(obj, "log_y") {
        ax.log_y(v);
    }
    if let Some(v) = obj_bool(obj, "invert_x") {
        ax.invert_x(v);
    }
    if let Some(v) = obj_bool(obj, "invert_y") {
        ax.invert_y(v);
    }
    if let Some(v) = obj_bool(obj, "equal_axes") {
        ax.equal_axes(v);
    }
    if let Some(v) = obj_bool(obj, "grid") {
        ax.grid(v);
    }
    if let Some(v) = obj_bool(obj, "minor_grid") {
        ax.minor_grid(v);
    }
    if obj_bool(obj, "open_frame").unwrap_or(false) {
        ax.open_frame();
    }
    if let Some(v) = obj_bool(obj, "hide_axes") {
        ax.hide_axes(v);
    }
    if let Some(v) = obj_bool(obj, "inward_ticks") {
        ax.inward_ticks(v);
    }
    if let Some(bg) = obj_str(obj, "plot_background") {
        if let Ok(c) = Color::parse(bg) {
            ax.plot_background(Some(c));
        }
    }
    if let Some(tx) = obj.get("ticks_x") {
        ax.ticks_x(parse_tick_spec(tx)?);
    }
    if let Some(ty) = obj.get("ticks_y") {
        ax.ticks_y(parse_tick_spec(ty)?);
    }

    if let Some(series_arr) = obj.get("series").and_then(JsonValue::as_arr) {
        for (i, item) in series_arr.iter().enumerate() {
            let s_obj = item.as_obj().ok_or_else(|| format!("series[{i}] must be a JSON object"))?;
            apply_series_spec(ax, s_obj, csv_policy).map_err(|e| format!("series[{i}]: {e}"))?;
        }
    }

    if let Some(leg) = obj.get("legend") {
        apply_legend_spec(ax, leg)?;
    }
    Ok(())
}

fn apply_series_spec(ax: &mut Axes, obj: &BTreeMap<String, JsonValue>, csv_policy: CsvPolicy<'_>) -> Result<(), String> {
    let kind = obj_str(obj, "type").unwrap_or("line");
    match kind {
        "line" | "scatter" => {
            let (x, y) = resolve_xy(obj, csv_policy)?;
            let lp = if kind == "scatter" { ax.scatter(&x, &y) } else { ax.plot(&x, &y) };
            if let Some(lbl) = obj_str(obj, "label") {
                lp.label(lbl);
            }
            if let Some(c) = obj_str(obj, "color") {
                let color = Color::parse(c).map_err(|e| format!("color `{c}`: {e}"))?;
                lp.color(color);
            }
            if let Some(w) = obj_f64(obj, "width") {
                lp.width(w);
            }
            if let Some(st) = obj_str(obj, "style") {
                if st.eq_ignore_ascii_case("none") {
                    lp.no_line();
                } else {
                    let style = LineStyle::parse(st).map_err(|e| format!("style `{st}`: {e}"))?;
                    lp.style(style);
                }
            }
            if let Some(a) = obj_f64(obj, "alpha") {
                lp.alpha(a);
            }
            if let Some(m) = obj_str(obj, "marker") {
                let marker = Marker::parse(m).map_err(|e| format!("marker `{m}`: {e}"))?;
                lp.marker(marker);
            }
            if let Some(ms) = obj_f64(obj, "marker_size") {
                lp.marker_size(ms);
            }
            if let Some(me) = obj_usize(obj, "marker_every") {
                lp.marker_every(me);
            }
            if let Some(mh) = obj_bool(obj, "marker_hollow") {
                lp.marker_hollow(mh);
            }
            if let Some(sc) = obj_bool(obj, "stop_clip") {
                lp.stop_clip(sc);
            }
            if let Some(tw) = obj_bool(obj, "twinx") {
                lp.twinx(tw);
            }
        }
        "fill_between" => {
            let x = obj_f64_vec(obj, "x").ok_or_else(|| "fill_between requires `x` array".to_string())?;
            let y1 = obj_f64_vec(obj, "y1").ok_or_else(|| "fill_between requires `y1` array".to_string())?;
            let y2 = obj_f64_vec(obj, "y2");
            let fb = ax.fill_between(&x, &y1, y2.as_deref());
            if let Some(lbl) = obj_str(obj, "label") {
                fb.label(lbl);
            }
            if let Some(c) = obj_str(obj, "color") {
                let color = Color::parse(c).map_err(|e| format!("color `{c}`: {e}"))?;
                fb.color(color);
            }
            if let Some(a) = obj_f64(obj, "alpha") {
                fb.alpha(a);
            }
        }
        "bar" => {
            let values = obj_f64_vec(obj, "values")
                .or_else(|| obj_f64_vec(obj, "y"))
                .ok_or_else(|| "bar requires `values` (or `y`) array".to_string())?;
            let bp = if let Some(cats) = obj_str_vec(obj, "categories") {
                let refs: Vec<&str> = cats.iter().map(String::as_str).collect();
                ax.bar_labels(&refs, &values)
            } else {
                let pos = obj_f64_vec(obj, "positions")
                    .or_else(|| obj_f64_vec(obj, "x"))
                    .unwrap_or_else(|| (0..values.len()).map(|i| i as f64).collect());
                ax.bar(&pos, &values)
            };
            if let Some(lbl) = obj_str(obj, "label") {
                bp.label(lbl);
            }
            if let Some(c) = obj_str(obj, "color") {
                bp.color(Color::parse(c).map_err(|e| format!("color `{c}`: {e}"))?);
            }
            if let Some(cs) = obj_str_vec(obj, "colors") {
                let parsed: Result<Vec<Color>, _> = cs.iter().map(|s| Color::parse(s)).collect();
                bp.colors(&parsed.map_err(|e| format!("colors: {e}"))?);
            }
            if let Some(w) = obj_f64(obj, "width") {
                bp.bar_width(w);
            }
            if let Some(h) = obj_bool(obj, "horizontal") {
                bp.horizontal(h);
            }
            if let Some(bot) = obj_f64_vec(obj, "bottom") {
                bp.bottom(&bot);
            }
            if let Some(err) = obj_f64_vec(obj, "errors") {
                bp.errors(&err);
            }
            if let Some(a) = obj_f64(obj, "alpha") {
                bp.alpha(a);
            }
            if let Some(vl) = obj_str(obj, "value_labels") {
                let pos = match vl.to_ascii_lowercase().as_str() {
                    "edge" => BarLabelPos::Edge,
                    "center" => BarLabelPos::Center,
                    _ => BarLabelPos::None,
                };
                bp.value_labels(pos);
            }
        }
        "hist" => {
            let hist = if let Some(multi) = obj.get("series").and_then(JsonValue::as_arr) {
                let mut vecs: Vec<Vec<f64>> = Vec::with_capacity(multi.len());
                for s in multi {
                    let v = s.as_arr().map(|a| a.iter().filter_map(JsonValue::as_f64).collect()).unwrap_or_default();
                    vecs.push(v);
                }
                let slices: Vec<&[f64]> = vecs.iter().map(Vec::as_slice).collect();
                let lbls = obj_str_vec(obj, "labels").unwrap_or_default();
                let lrefs: Vec<&str> = lbls.iter().map(String::as_str).collect();
                ax.hist_multi(&slices, &lrefs)
            } else {
                let vals = obj_f64_vec(obj, "values").ok_or_else(|| "hist requires `values` or `series`".to_string())?;
                ax.hist(&vals)
            };
            if let Some(lbl) = obj_str(obj, "label") {
                hist.label(lbl);
            }
            if let Some(c) = obj_str(obj, "color") {
                hist.color(Color::parse(c).map_err(|e| format!("color `{c}`: {e}"))?);
            }
            if let Some(cs) = obj_str_vec(obj, "colors") {
                let parsed: Result<Vec<Color>, _> = cs.iter().map(|s| Color::parse(s)).collect();
                hist.colors(&parsed.map_err(|e| format!("colors: {e}"))?);
            }
            if let Some(bins) = obj.get("bins") {
                if let Some(n) = bins.as_usize() {
                    hist.bins(n);
                } else if let Some(arr) = bins.as_arr() {
                    let edges: Vec<f64> = arr.iter().filter_map(JsonValue::as_f64).collect();
                    hist.bin_edges(&edges);
                }
            }
            if let Some(r) = obj_f64_pair(obj, "range") {
                hist.range(r[0], r[1]);
            }
            if let Some(st) = obj_str(obj, "style") {
                let style = match st.to_ascii_lowercase().as_str() {
                    "stacked" | "barstacked" => HistStyle::BarStacked,
                    "step" => HistStyle::Step,
                    "stepfilled" => HistStyle::StepFilled,
                    _ => HistStyle::Bar,
                };
                hist.style(style);
            }
            if let Some(d) = obj_bool(obj, "density") {
                hist.density(d);
            }
            if let Some(a) = obj_f64(obj, "alpha") {
                hist.alpha(a);
            }
            if let Some(lw) = obj_f64(obj, "line_width") {
                hist.line_width(lw);
            }
        }
        "contour" => {
            let xs = obj_f64_vec(obj, "xs").ok_or_else(|| "contour requires `xs`".to_string())?;
            let ys = obj_f64_vec(obj, "ys").ok_or_else(|| "contour requires `ys`".to_string())?;
            let zs = obj_f64_vec(obj, "zs").ok_or_else(|| "contour requires `zs`".to_string())?;
            let cp = if let Some(tris_val) = obj.get("triangles").and_then(JsonValue::as_arr) {
                let mut tris = Vec::with_capacity(tris_val.len());
                for t in tris_val {
                    if let Some(a) = t.as_arr() {
                        if a.len() == 3 {
                            if let (Some(i0), Some(i1), Some(i2)) = (a[0].as_usize(), a[1].as_usize(), a[2].as_usize()) {
                                tris.push([i0, i1, i2]);
                            }
                        }
                    }
                }
                ax.contour_tri(&xs, &ys, &zs, &tris)
            } else {
                ax.contour(&xs, &ys, &zs)
            };
            if let Some(lvs) = obj_f64_vec(obj, "levels") {
                cp.levels(&lvs);
            }
            if let Some(nl) = obj_usize(obj, "num_levels") {
                cp.num_levels(nl);
            }
            if let Some(cm) = obj_str(obj, "colormap") {
                cp.colormap(Colormap::parse(cm).map_err(|e| format!("colormap `{cm}`: {e}"))?);
            }
            if let Some(cs) = obj_str_vec(obj, "colors") {
                let parsed: Result<Vec<Color>, _> = cs.iter().map(|s| Color::parse(s)).collect();
                cp.colors(&parsed.map_err(|e| format!("colors: {e}"))?);
            }
            if let Some(f) = obj_bool(obj, "filled") {
                cp.filled(f);
            }
            if let Some(a) = obj_f64(obj, "fill_alpha") {
                cp.fill_alpha(a);
            }
            if let Some(l) = obj_bool(obj, "lines") {
                cp.lines(l);
            }
            if let Some(lc) = obj_str(obj, "line_color") {
                cp.line_color(Color::parse(lc).map_err(|e| format!("line_color `{lc}`: {e}"))?);
            }
            if let Some(ls) = obj_str(obj, "line_style") {
                cp.line_style(LineStyle::parse(ls).map_err(|e| format!("line_style `{ls}`: {e}"))?);
            }
            if let Some(lw) = obj_f64(obj, "line_width") {
                cp.line_width(lw);
            }
            if let Some(la) = obj_f64(obj, "line_alpha") {
                cp.line_alpha(la);
            }
            if let Some(il) = obj_bool(obj, "inline_labels") {
                cp.inline_labels(il);
            }
            if let Some(lfs) = obj_f64(obj, "label_font_size") {
                cp.label_font_size(lfs);
            }
            if let Some(sel) = obj_f64(obj, "selected_level") {
                cp.selected_level(sel);
                if let Some(sc) = obj_str(obj, "selected_color") {
                    let c = Color::parse(sc).map_err(|e| format!("selected_color `{sc}`: {e}"))?;
                    let w = obj_f64(obj, "selected_width").unwrap_or(2.0);
                    cp.selected_style(c, w, LineStyle::Solid);
                }
            }
            if let Some(cb) = obj_bool(obj, "colorbar") {
                cp.colorbar(cb);
            }
            if let Some(cbp) = obj_str(obj, "colorbar_pos") {
                cp.colorbar_pos(ColorbarPos::parse(cbp).map_err(|e| format!("colorbar_pos `{cbp}`: {e}"))?);
            }
            if let Some(cbl) = obj_str(obj, "colorbar_label") {
                cp.colorbar_label(cbl);
            }
            if let Some(cbd) = obj_usize(obj, "colorbar_decimals") {
                cp.colorbar_decimals(cbd);
            }
            if let Some(cbs) = obj_bool(obj, "colorbar_scientific") {
                cp.colorbar_scientific(cbs);
            }
            if let Some(sm) = obj_bool(obj, "show_mesh") {
                cp.show_mesh(sm);
            }
        }
        "hline" => {
            let y = obj_f64(obj, "y").ok_or_else(|| "hline requires `y`".to_string())?;
            let rl = ax.hline(y);
            apply_refline_style(rl, obj)?;
        }
        "vline" => {
            let x = obj_f64(obj, "x").ok_or_else(|| "vline requires `x`".to_string())?;
            let rl = ax.vline(x);
            apply_refline_style(rl, obj)?;
        }
        "cross" => {
            let x = obj_f64(obj, "x").unwrap_or(0.0);
            let y = obj_f64(obj, "y").unwrap_or(0.0);
            ax.cross(x, y);
        }
        "ray" => {
            let x0 = obj_f64(obj, "x0").unwrap_or(0.0);
            let y0 = obj_f64(obj, "y0").unwrap_or(0.0);
            let ep = if let Some(m) = obj_f64(obj, "slope") {
                RayEndpoint::Slope(m)
            } else if let (Some(x1), Some(y1)) = (obj_f64(obj, "x1"), obj_f64(obj, "y1")) {
                RayEndpoint::Coords(x1, y1)
            } else {
                RayEndpoint::Horizontal
            };
            let rl = ax.ray(x0, y0, ep);
            apply_refline_style(rl, obj)?;
        }
        "slope_icon" => {
            let slope = obj_f64(obj, "slope").ok_or_else(|| "slope_icon requires `slope`".to_string())?;
            let x = obj_f64(obj, "x").ok_or_else(|| "slope_icon requires `x`".to_string())?;
            let y = obj_f64(obj, "y").ok_or_else(|| "slope_icon requires `y`".to_string())?;
            let icon = ax.slope_icon(slope, x, y);
            if let Some(ab) = obj_bool(obj, "above") {
                icon.above(ab);
            }
            if let Some(len) = obj_f64(obj, "length") {
                icon.length(len);
            }
            if let Some(len_px) = obj_f64(obj, "length_px") {
                icon.length_px(len_px);
            }
            if let Some(th) = obj_str(obj, "text_h") {
                icon.text_h(th);
            }
            if let Some(tv) = obj_str(obj, "text_v") {
                icon.text_v(tv);
            }
        }
        "inset" => {
            let u0 = obj_f64(obj, "u0").unwrap_or(0.55);
            let v0 = obj_f64(obj, "v0").unwrap_or(0.55);
            let w = obj_f64(obj, "width").unwrap_or(0.38);
            let h = obj_f64(obj, "height").unwrap_or(0.35);
            let inset = ax.inset(u0, v0, w, h);
            if let Some(ind) = obj_bool(obj, "indicator") {
                inset.indicator(ind);
            }
            apply_axes_spec(inset.axes_mut(), obj, csv_policy)?;
        }
        "text" => {
            let x = obj_f64(obj, "x").ok_or_else(|| "text requires `x`".to_string())?;
            let y = obj_f64(obj, "y").ok_or_else(|| "text requires `y`".to_string())?;
            let content = obj_str(obj, "text").ok_or_else(|| "text requires `text`".to_string())?;
            let ann = ax.text(x, y, content);
            if let Some(fs) = obj_f64(obj, "font_size") {
                ann.font_size(fs);
            }
            if let Some(c) = obj_str(obj, "color") {
                ann.color(Color::parse(c).map_err(|e| format!("color `{c}`: {e}"))?);
            }
            if let Some(rot) = obj_f64(obj, "rotation") {
                ann.rotation(rot);
            }
            if obj_bool(obj, "boxed").unwrap_or(false) {
                ann.boxed();
            }
            if let Some(a) = obj_f64(obj, "box_alpha") {
                ann.box_alpha(a);
            }
            if let Some(r) = obj_f64(obj, "box_radius") {
                ann.box_radius(r);
            }
        }
        "circle" => {
            let cx = obj_f64(obj, "cx").ok_or_else(|| "circle requires `cx`".to_string())?;
            let cy = obj_f64(obj, "cy").ok_or_else(|| "circle requires `cy`".to_string())?;
            let r = obj_f64(obj, "r").ok_or_else(|| "circle requires `r`".to_string())?;
            let sh = ax.circle_data([cx, cy], r);
            apply_shape_style(sh, obj)?;
        }
        "rect" => {
            let x = obj_f64(obj, "x").ok_or_else(|| "rect requires `x`".to_string())?;
            let y = obj_f64(obj, "y").ok_or_else(|| "rect requires `y`".to_string())?;
            let w = obj_f64(obj, "width").ok_or_else(|| "rect requires `width`".to_string())?;
            let h = obj_f64(obj, "height").ok_or_else(|| "rect requires `height`".to_string())?;
            let sh = ax.rect_data(x, y, w, h);
            apply_shape_style(sh, obj)?;
        }
        "grid_2d" => {
            let xlim = obj_f64_pair(obj, "xlim").ok_or_else(|| "grid_2d requires `xlim`".to_string())?;
            let ylim = obj_f64_pair(obj, "ylim").ok_or_else(|| "grid_2d requires `ylim`".to_string())?;
            let nx = obj_usize(obj, "nx").unwrap_or(4);
            let ny = obj_usize(obj, "ny").unwrap_or(4);
            let sh = ax.grid_2d(xlim[0], xlim[1], ylim[0], ylim[1], nx, ny);
            if let Some(v) = obj_bool(obj, "show_cell_ids") {
                sh.show_cell_ids(v);
            }
            if let Some(v) = obj_bool(obj, "show_node_ids") {
                sh.show_node_ids(v);
            }
            apply_shape_style(sh, obj)?;
        }
        other => return Err(format!("unknown series type `{other}`")),
    }
    Ok(())
}

fn apply_refline_style(rl: &mut crate::plot::series::RefLine, obj: &BTreeMap<String, JsonValue>) -> Result<(), String> {
    if let Some(lbl) = obj_str(obj, "label") {
        rl.label(lbl);
    }
    if let Some(c) = obj_str(obj, "color") {
        rl.color(Color::parse(c).map_err(|e| format!("color `{c}`: {e}"))?);
    }
    if let Some(w) = obj_f64(obj, "width") {
        rl.width(w);
    }
    if let Some(st) = obj_str(obj, "style") {
        rl.style(LineStyle::parse(st).map_err(|e| format!("style `{st}`: {e}"))?);
    }
    Ok(())
}

fn apply_shape_style(sh: &mut crate::plot::shapes::DataShape, obj: &BTreeMap<String, JsonValue>) -> Result<(), String> {
    if let Some(lbl) = obj_str(obj, "label") {
        sh.label(lbl);
    }
    if let Some(c) = obj_str(obj, "color") {
        sh.color(Color::parse(c).map_err(|e| format!("color `{c}`: {e}"))?);
    }
    if let Some(w) = obj_f64(obj, "width") {
        sh.width(w);
    }
    if let Some(st) = obj_str(obj, "style") {
        sh.style(LineStyle::parse(st).map_err(|e| format!("style `{st}`: {e}"))?);
    }
    if let Some(fc) = obj_str(obj, "fill") {
        let color = Color::parse(fc).map_err(|e| format!("fill `{fc}`: {e}"))?;
        let alpha = obj_f64(obj, "fill_alpha").unwrap_or(1.0);
        sh.fill_alpha(color, alpha);
    }
    Ok(())
}

fn apply_legend_spec(ax: &mut Axes, val: &JsonValue) -> Result<(), String> {
    match val {
        JsonValue::Bool(false) | JsonValue::Null => {
            ax.no_legend();
        }
        JsonValue::Bool(true) => {
            ax.legend(LegendPos::Best);
        }
        JsonValue::Str(s) => {
            ax.legend(parse_legend_pos(s)?);
        }
        JsonValue::Obj(m) => {
            let pos = match m.get("pos") {
                Some(JsonValue::Str(s)) => parse_legend_pos(s)?,
                Some(JsonValue::Obj(pm)) => parse_fractional_legend_pos(pm)?,
                Some(_) => return Err("legend pos must be a string or {\"u\", \"v\", \"anchor\"?} object".to_string()),
                None if m.contains_key("u") || m.contains_key("v") => parse_fractional_legend_pos(m)?,
                None => LegendPos::Best,
            };
            let leg = ax.legend(pos);
            if let Some(nc) = obj_usize(m, "num_col") {
                leg.num_col(nc);
            }
            if let Some(nr) = obj_usize(m, "num_row") {
                leg.num_row(nr);
            }
            if let Some(JsonValue::Arr(g)) = m.get("grid") {
                if g.len() == 2 {
                    if let (Some(r), Some(c)) = (g[0].as_f64(), g[1].as_f64()) {
                        if r >= 0.0 && c >= 0.0 {
                            leg.grid(r as usize, c as usize);
                        }
                    }
                }
            }
            if let Some(cg) = obj_f64(m, "col_gap") {
                leg.col_gap(cg);
            }
            if let Some(fr) = obj_bool(m, "frame") {
                leg.frame(fr);
            }
            if let Some(fs) = obj_f64(m, "font_size") {
                leg.font_size(fs);
            }
            if let Some(hl) = obj_f64(m, "handle_len") {
                leg.handle_len(hl);
            }
            if let Some(t) = obj_str(m, "title") {
                leg.title(t);
            }
        }
        _ => return Err("legend must be a bool, string, or object".to_string()),
    }
    Ok(())
}

/// Parses a legend position name such as `"best"`, `"upper_right"`, `"lower_center"`, `"outside_top"`.
pub fn parse_legend_pos(s: &str) -> Result<LegendPos, String> {
    match s.trim().to_ascii_lowercase().replace('-', "_").as_str() {
        "best" | "auto" => Ok(LegendPos::Best),
        "upper_right" | "ur" | "top_right" => Ok(LegendPos::UpperRight),
        "upper_left" | "ul" | "top_left" => Ok(LegendPos::UpperLeft),
        "upper_center" | "uc" | "top_center" => Ok(LegendPos::UpperCenter),
        "lower_right" | "lr" | "bottom_right" => Ok(LegendPos::LowerRight),
        "lower_left" | "ll" | "bottom_left" => Ok(LegendPos::LowerLeft),
        "lower_center" | "lc" | "bottom_center" => Ok(LegendPos::LowerCenter),
        "center_right" | "cr" => Ok(LegendPos::CenterRight),
        "center_left" | "cl" => Ok(LegendPos::CenterLeft),
        "outside_top" | "top" => Ok(LegendPos::OutsideTop),
        "outside_bottom" | "bottom" => Ok(LegendPos::OutsideBottom),
        "outside_right" | "right" => Ok(LegendPos::OutsideRight),
        other => Err(format!("unknown legend position `{other}`")),
    }
}

fn parse_fractional_legend_pos(m: &BTreeMap<String, JsonValue>) -> Result<LegendPos, String> {
    let u = obj_f64(m, "u").ok_or_else(|| "fractional legend position requires numeric `u`".to_string())?;
    let v = obj_f64(m, "v").ok_or_else(|| "fractional legend position requires numeric `v`".to_string())?;
    let anchor = obj_str(m, "anchor").map(parse_box_anchor).transpose()?.unwrap_or(BoxAnchor::Center);
    Ok(LegendPos::Fractional { u, v, anchor })
}

fn parse_box_anchor(s: &str) -> Result<BoxAnchor, String> {
    match s.trim().to_ascii_lowercase().replace('-', "_").as_str() {
        "lower_left" | "ll" | "bottom_left" => Ok(BoxAnchor::LowerLeft),
        "lower_center" | "lc" | "bottom_center" => Ok(BoxAnchor::LowerCenter),
        "lower_right" | "lr" | "bottom_right" => Ok(BoxAnchor::LowerRight),
        "center_left" | "cl" => Ok(BoxAnchor::CenterLeft),
        "center" | "c" => Ok(BoxAnchor::Center),
        "center_right" | "cr" => Ok(BoxAnchor::CenterRight),
        "upper_left" | "ul" | "top_left" => Ok(BoxAnchor::UpperLeft),
        "upper_center" | "uc" | "top_center" => Ok(BoxAnchor::UpperCenter),
        "upper_right" | "ur" | "top_right" => Ok(BoxAnchor::UpperRight),
        other => Err(format!("unknown legend anchor `{other}`")),
    }
}

fn parse_axis_break_spec(val: &JsonValue, field: &str) -> Result<Option<(f64, f64, Option<f64>)>, String> {
    match val {
        JsonValue::Null => Ok(None),
        JsonValue::Arr(a) => {
            if a.len() != 2 {
                return Err(format!("{field} must be a [from, to] array or {{\"from\", \"to\", \"gap_px\"?}} object"));
            }
            let (Some(from), Some(to)) = (a[0].as_f64(), a[1].as_f64()) else {
                return Err(format!("{field} endpoints must be finite numbers"));
            };
            if !from.is_finite() || !to.is_finite() || from == to {
                return Err(format!("{field} requires distinct finite endpoints"));
            }
            Ok(Some((from, to, None)))
        }
        JsonValue::Obj(m) => {
            let from = obj_f64(m, "from").ok_or_else(|| format!("{field} object requires numeric `from`"))?;
            let to = obj_f64(m, "to").ok_or_else(|| format!("{field} object requires numeric `to`"))?;
            if !from.is_finite() || !to.is_finite() || from == to {
                return Err(format!("{field} requires distinct finite endpoints"));
            }
            let gap = match m.get("gap_px") {
                None | Some(JsonValue::Null) => None,
                Some(v) => {
                    let g = v.as_f64().ok_or_else(|| format!("{field}.gap_px must be a positive number"))?;
                    if !g.is_finite() || g <= 0.0 {
                        return Err(format!("{field}.gap_px must be a positive number"));
                    }
                    Some(g)
                }
            };
            Ok(Some((from, to, gap)))
        }
        _ => Err(format!("{field} must be a [from, to] array or {{\"from\", \"to\", \"gap_px\"?}} object")),
    }
}

fn parse_tick_spec(val: &JsonValue) -> Result<TickSpec, String> {
    match val {
        JsonValue::Str(s) => match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(TickSpec::Auto),
            "none" => Ok(TickSpec::None),
            "pi" => Ok(TickSpec::MultipleOfPi { minor_subdivisions: Some(3) }),
            other => Err(format!("unknown tick spec `{other}`")),
        },
        JsonValue::Num(n) => {
            let count = if n.is_finite() && *n >= 0.0 { (*n).min(1000.0) as usize } else { 0 };
            Ok(TickSpec::Count(count))
        }
        JsonValue::Obj(m) => {
            if let Some(step) = obj_f64(m, "step") {
                Ok(TickSpec::Step {
                    major: step,
                    minor: obj_f64(m, "minor"),
                    decimals: obj_usize(m, "decimals"),
                })
            } else if let Some(custom) = m.get("custom").and_then(JsonValue::as_arr) {
                let mut entries = Vec::new();
                for pair in custom {
                    if let Some(p) = pair.as_arr() {
                        if p.len() == 2 {
                            if let (Some(v), Some(lbl)) = (p[0].as_f64(), p[1].as_str()) {
                                entries.push((v, lbl.to_string()));
                            }
                        }
                    }
                }
                Ok(TickSpec::Custom(entries))
            } else {
                Ok(TickSpec::Auto)
            }
        }
        _ => Err("invalid tick specification".to_string()),
    }
}

fn resolve_xy(obj: &BTreeMap<String, JsonValue>, csv_policy: CsvPolicy<'_>) -> Result<(Vec<f64>, Vec<f64>), String> {
    if let (Some(x), Some(y)) = (obj_f64_vec(obj, "x"), obj_f64_vec(obj, "y")) {
        return Ok((x, y));
    }
    if let Some(csv_rel) = obj_str(obj, "csv") {
        let base_dir = match csv_policy {
            CsvPolicy::Deny => {
                return Err("external `csv` paths are disabled in `render_json`; use `render_json_with_base`".to_string());
            }
            CsvPolicy::Allow(base) => base,
        };
        let path = match base_dir {
            Some(base) if !Path::new(csv_rel).is_absolute() => base.join(csv_rel),
            _ => Path::new(csv_rel).to_path_buf(),
        };
        let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read CSV `{}`: {e}", path.display()))?;
        let table = parse_csv(&text)?;
        let x_sel = obj_str(obj, "x_col").unwrap_or("0");
        let y_sel = obj_str(obj, "y_col").unwrap_or("1");
        let x = table.column(x_sel)?;
        let y = table.column(y_sel)?;
        return Ok((x, y));
    }
    Err("line/scatter series requires `x` and `y` arrays (or `csv` + `x_col`/`y_col`)".to_string())
}

// ---------------------------------------------------------------------------
// Zero-dependency CSV table parser
// ---------------------------------------------------------------------------

/// A parsed numeric CSV table with optional column headers.
#[derive(Clone, Debug, PartialEq)]
pub struct CsvTable {
    /// Column names (from header row, or `"col0"`, `"col1"`, ... when headerless).
    pub headers: Vec<String>,
    /// Column-major numeric values (`columns[col][row]`; unparseable entries become `f64::NAN`).
    pub columns: Vec<Vec<f64>>,
}

impl CsvTable {
    /// Looks up a column by header name or 0-based numeric index string (`"0"`, `"1"`, ...).
    ///
    /// # Errors
    ///
    /// Returns an error if no column matches `selector`.
    pub fn column(&self, selector: &str) -> Result<Vec<f64>, String> {
        let sel = selector.trim();
        if let Some(pos) = self.headers.iter().position(|h| h == sel) {
            return Ok(self.columns[pos].clone());
        }
        if let Ok(idx) = sel.parse::<usize>() {
            if let Some(col) = self.columns.get(idx) {
                return Ok(col.clone());
            }
        }
        Err(format!("CSV column `{sel}` not found (available: {:?})", self.headers))
    }

    /// Returns the display header name of a column selected by name or index.
    pub fn header_for(&self, selector: &str) -> String {
        let sel = selector.trim();
        if self.headers.iter().any(|h| h == sel) {
            return sel.to_string();
        }
        if let Ok(idx) = sel.parse::<usize>() {
            if let Some(h) = self.headers.get(idx) {
                return h.clone();
            }
        }
        sel.to_string()
    }
}

/// Parses comma-, semicolon-, or tab-separated numeric CSV text (auto-detecting an optional header row).
///
/// Strips a leading UTF-8 BOM, supports RFC 4180 double-quoted fields (including escaped `""`
/// quotes and embedded delimiters), and ignores blank lines and `#` comment lines.
///
/// # Errors
///
/// Returns an error if the CSV contains no data rows.
pub fn parse_csv(text: &str) -> Result<CsvTable, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    if lines.is_empty() {
        return Err("CSV input is empty".to_string());
    }
    let delim = detect_csv_delim(lines[0]);

    let first_cells = split_csv_line(lines[0], delim);
    let has_header = first_cells.iter().any(|c| !c.is_empty() && !c.parse::<f64>().is_ok_and(f64::is_finite));

    let (headers, data_lines) = if has_header {
        (first_cells, &lines[1..])
    } else {
        let hdrs: Vec<String> = (0..first_cells.len()).map(|i| format!("col{i}")).collect();
        (hdrs, &lines[..])
    };

    if data_lines.is_empty() {
        return Err("CSV contains a header but no data rows".to_string());
    }

    let ncols = headers.len();
    let mut columns = vec![Vec::with_capacity(data_lines.len()); ncols];
    for line in data_lines {
        let cells = split_csv_line(line, delim);
        for c in 0..ncols {
            let v = cells.get(c).and_then(|s| s.parse::<f64>().ok()).unwrap_or(f64::NAN);
            columns[c].push(v);
        }
    }

    Ok(CsvTable { headers, columns })
}

/// Detects the field delimiter on a CSV header/first line, ignoring characters inside quotes.
fn detect_csv_delim(line: &str) -> char {
    let mut in_quotes = false;
    let mut has_semi = false;
    let mut has_tab = false;
    for ch in line.chars() {
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if !in_quotes {
            if ch == ',' {
                return ',';
            } else if ch == ';' {
                has_semi = true;
            } else if ch == '\t' {
                has_tab = true;
            }
        }
    }
    if has_semi {
        ';'
    } else if has_tab {
        '\t'
    } else {
        ','
    }
}

/// Splits one CSV row on `delim`, honoring RFC 4180 double-quoted fields and `""` escapes.
fn split_csv_line(line: &str, delim: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    let mut in_quotes = false;
    let mut was_quoted = false;
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                cur.push(ch);
            }
        } else if ch == delim {
            out.push(if was_quoted { std::mem::take(&mut cur) } else { cur.trim().to_string() });
            cur.clear();
            was_quoted = false;
        } else if ch == '"' && cur.trim().is_empty() && !was_quoted {
            cur.clear();
            in_quotes = true;
            was_quoted = true;
        } else if !(was_quoted && ch.is_whitespace()) {
            cur.push(ch);
        }
    }
    out.push(if was_quoted { cur } else { cur.trim().to_string() });
    out
}

// ---------------------------------------------------------------------------
// Zero-dependency RFC 8259 JSON parser
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum JsonValue {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsonValue>),
    Obj(BTreeMap<String, JsonValue>),
}

impl JsonValue {
    fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Num(n) => Some(*n),
            _ => None,
        }
    }
    fn as_usize(&self) -> Option<usize> {
        match self {
            Self::Num(n) if n.is_finite() && *n >= 0.0 && *n <= 1_000_000.0 => Some(*n as usize),
            _ => None,
        }
    }
    fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }
    fn as_arr(&self) -> Option<&[JsonValue]> {
        match self {
            Self::Arr(a) => Some(a.as_slice()),
            _ => None,
        }
    }
    fn as_obj(&self) -> Option<&BTreeMap<String, JsonValue>> {
        match self {
            Self::Obj(m) => Some(m),
            _ => None,
        }
    }
}

fn obj_str<'a>(obj: &'a BTreeMap<String, JsonValue>, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(JsonValue::as_str)
}
fn obj_f64(obj: &BTreeMap<String, JsonValue>, key: &str) -> Option<f64> {
    obj.get(key).and_then(JsonValue::as_f64)
}
fn obj_usize(obj: &BTreeMap<String, JsonValue>, key: &str) -> Option<usize> {
    obj.get(key).and_then(JsonValue::as_usize)
}
fn obj_bool(obj: &BTreeMap<String, JsonValue>, key: &str) -> Option<bool> {
    obj.get(key).and_then(JsonValue::as_bool)
}
fn obj_f64_pair(obj: &BTreeMap<String, JsonValue>, key: &str) -> Option<[f64; 2]> {
    let a = obj.get(key)?.as_arr()?;
    if a.len() == 2 {
        Some([a[0].as_f64()?, a[1].as_f64()?])
    } else {
        None
    }
}
fn obj_f64_vec(obj: &BTreeMap<String, JsonValue>, key: &str) -> Option<Vec<f64>> {
    let a = obj.get(key)?.as_arr()?;
    Some(a.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect())
}
fn obj_str_vec(obj: &BTreeMap<String, JsonValue>, key: &str) -> Option<Vec<String>> {
    let a = obj.get(key)?.as_arr()?;
    Some(a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn parse(mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        let val = self.parse_value(0)?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(format!("trailing JSON characters at byte {}", self.pos));
        }
        Ok(val)
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, String> {
        if depth > 64 {
            return Err("JSON nesting depth exceeded".to_string());
        }
        self.skip_ws();
        let Some(&b) = self.bytes.get(self.pos) else {
            return Err("unexpected end of JSON input".to_string());
        };
        match b {
            b'{' => self.parse_object(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b'"' => self.parse_string().map(JsonValue::Str),
            b't' => self.expect_lit(b"true", JsonValue::Bool(true)),
            b'f' => self.expect_lit(b"false", JsonValue::Bool(false)),
            b'n' => self.expect_lit(b"null", JsonValue::Null),
            b'-' | b'0'..=b'9' => self.parse_number().map(JsonValue::Num),
            _ => Err(format!("unexpected JSON token at byte {}", self.pos)),
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, String> {
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Obj(map));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(format!("expected string key in object at byte {}", self.pos));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' after key `{key}` at byte {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Obj(map));
                }
                _ => return Err(format!("expected ',' or '}}' in object at byte {}", self.pos)),
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, String> {
        self.pos += 1; // '['
        let mut arr = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Arr(arr));
        }
        loop {
            let val = self.parse_value(depth)?;
            arr.push(val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Arr(arr));
                }
                _ => return Err(format!("expected ',' or ']' in array at byte {}", self.pos)),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.pos += 1; // '"'
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let Some(&esc) = self.bytes.get(self.pos) else {
                    return Err("unterminated string escape".to_string());
                };
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        let ch = if (0xD800..=0xDBFF).contains(&code) {
                            if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                return Err("unpaired high UTF-16 surrogate in JSON string".to_string());
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err("invalid low UTF-16 surrogate in JSON string".to_string());
                            }
                            let scalar = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                            char::from_u32(scalar).ok_or_else(|| "invalid unicode surrogate pair".to_string())?
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return Err("unpaired low UTF-16 surrogate in JSON string".to_string());
                        } else {
                            char::from_u32(code).ok_or_else(|| "invalid unicode escape".to_string())?
                        };
                        out.push(ch);
                    }
                    _ => return Err(format!("invalid JSON escape at byte {}", self.pos)),
                }
            } else if b < 0x20 {
                return Err(format!("unescaped control character 0x{b:02X} in JSON string at byte {}", self.pos));
            } else {
                // Consume valid UTF-8 slice up to the next '"', '\\', or control byte.
                let start = self.pos;
                while self.pos < self.bytes.len() && self.bytes[self.pos] != b'"' && self.bytes[self.pos] != b'\\' && self.bytes[self.pos] >= 0x20 {
                    self.pos += 1;
                }
                let slice = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| "invalid UTF-8 in JSON string".to_string())?;
                out.push_str(slice);
            }
        }
        Err("unterminated JSON string".to_string())
    }

    fn parse_hex4(&mut self) -> Result<u32, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err("incomplete \\uXXXX escape".to_string());
        }
        let s = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).map_err(|_| "invalid hex escape".to_string())?;
        self.pos += 4;
        u32::from_str_radix(s, 16).map_err(|_| "invalid hex digits in \\uXXXX".to_string())
    }

    fn parse_number(&mut self) -> Result<f64, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(format!("leading zeros are not allowed in JSON numbers at byte {start}"));
                }
            }
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(format!("invalid JSON number at byte {start}")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(format!("expected digit after '.' in JSON number at byte {}", self.pos));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(format!("expected exponent digits in JSON number at byte {}", self.pos));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| "invalid number".to_string())?;
        let val = s.parse::<f64>().map_err(|_| format!("invalid JSON number `{s}`"))?;
        if !val.is_finite() {
            return Err(format!("JSON number `{s}` overflows f64"));
        }
        Ok(val)
    }

    fn expect_lit(&mut self, lit: &[u8], val: JsonValue) -> Result<JsonValue, String> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(format!("unexpected JSON literal at byte {}", self.pos))
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\n' | b'\r' | b'\t') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_spec_renders_multi_panel_svg() {
        let spec = r##"{
            "width": 520,
            "height": 240,
            "grid": [1, 2],
            "panel_letters": true,
            "background": "#ffffff",
            "panels": [
                {
                    "title": "Line + Band",
                    "xlabel": "$x$",
                    "ylabel": "$y$",
                    "grid": true,
                    "open_frame": true,
                    "legend": "best",
                    "series": [
                        {"type": "fill_between", "x": [0, 1, 2], "y1": [0.2, 1.2, 4.2], "y2": [0.0, 0.8, 3.8], "color": "steel_blue", "alpha": 0.2},
                        {"type": "line", "x": [0, 1, 2], "y": [0, 1, 4], "label": "$x^2$", "color": "steel_blue", "marker": "o"}
                    ]
                },
                {
                    "title": "Bars",
                    "series": [
                        {"type": "bar", "categories": ["A", "B", "C"], "values": [5, 12, 8], "value_labels": "edge", "color": "terracotta"}
                    ]
                }
            ]
        }"##;
        let svg = render_json(spec).expect("valid spec must render");
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains(">(a)</text>"));
        assert!(svg.contains(">(b)</text>"));
        assert!(svg.contains(">12</text>"));
        assert_eq!(svg, render_json(spec).expect("deterministic"));
    }

    #[test]
    fn csv_parser_handles_headers_and_numeric_indices() {
        let csv = "# comment\neps,sig1,sig2\n0.0,0.0,0.0\n0.1,50.0,45.0\n0.2,80.0,70.0\n";
        let table = parse_csv(csv).expect("csv parses");
        assert_eq!(table.headers, vec!["eps", "sig1", "sig2"]);
        assert_eq!(table.column("eps").unwrap(), vec![0.0, 0.1, 0.2]);
        assert_eq!(table.column("2").unwrap(), vec![0.0, 45.0, 70.0]);
    }

    #[test]
    fn invalid_specs_report_actionable_errors() {
        let cases: &[(&str, &str)] = &[
            (
                r#"{"panels":[{"series":[{"type":"contour","xs":[0,1],"ys":[0,1],"zs":[0,1,1,2],"colormap":"notacolormap"}]}]}"#,
                "colormap",
            ),
            (
                r#"{"panels":[{"series":[{"type":"line","x":[0],"y":[0],"color":"notacolor"}]}]}"#,
                "color",
            ),
            (r#"{"panels":[{"series":[{"type":"line","x":[0],"y":[0],"style":"wavy"}]}]}"#, "style"),
            (r#"{"panels":[{"series":[{"type":"line","x":[0],"y":[0],"marker":"??"}]}]}"#, "marker"),
            (r#"{"panels":[{"legend":"nowhere"}]}"#, "legend position"),
            (r#"{"panels":[{"ticks_x":"sometimes"}]}"#, "tick spec"),
            (
                r#"{"panels":[{"series":[{"type":"contour","ys":[0,1],"zs":[0,1,1,2]}]}]}"#,
                "requires `xs`",
            ),
            (
                r#"{"panels":[{"series":[{"type":"contour","xs":[0,1],"zs":[0,1,1,2]}]}]}"#,
                "requires `ys`",
            ),
            (r#"{"panels":[{"series":[{"type":"contour","xs":[0,1],"ys":[0,1]}]}]}"#, "requires `zs`"),
            (r#"{"panels":[{"series":[{"type":"bar"}]}]}"#, "bar requires `values`"),
            (r#"{"panels":[{"series":[{"type":"hist"}]}]}"#, "hist requires `values`"),
            (
                r#"{"panels":[{"series":[{"type":"slope_icon","x":0,"y":0}]}]}"#,
                "slope_icon requires `slope`",
            ),
            (
                r#"{"panels":[{"series":[{"type":"inset","series":[{"type":"line","x":[0]}]}]}]}"#,
                "series[0]",
            ),
            (
                r#"{"panels":[{"series":[{"type":"fill_between","y1":[0]}]}]}"#,
                "fill_between requires `x`",
            ),
            (r#"{"panels":[{"series":[{"type":"fill_between","x":[0]}]}]}"#, "requires `y1`"),
            (
                r#"{"panels":[{"series":[{"type":"fill_between","x":[0],"y1":[0],"color":"bad"}]}]}"#,
                "color",
            ),
            (r#"{"panels":[{"series":[{"type":"bar","values":[1],"color":"bad"}]}]}"#, "color"),
            (r#"{"panels":[{"series":[{"type":"bar","values":[1],"colors":["bad"]}]}]}"#, "colors"),
            (r#"{"panels":[{"series":[{"type":"hist","values":[1],"color":"bad"}]}]}"#, "color"),
            (r#"{"panels":[{"series":[{"type":"hist","values":[1],"colors":["bad"]}]}]}"#, "colors"),
            (
                r#"{"panels":[{"series":[{"type":"contour","xs":[0,1],"ys":[0,1],"zs":[0,1,1,2],"colors":["bad"]}]}]}"#,
                "colors",
            ),
            (
                r#"{"panels":[{"series":[{"type":"contour","xs":[0,1],"ys":[0,1],"zs":[0,1,1,2],"line_color":"bad"}]}]}"#,
                "line_color",
            ),
            (
                r#"{"panels":[{"series":[{"type":"contour","xs":[0,1],"ys":[0,1],"zs":[0,1,1,2],"line_style":"bad"}]}]}"#,
                "line_style",
            ),
            (
                r#"{"panels":[{"series":[{"type":"contour","xs":[0,1],"ys":[0,1],"zs":[0,1,1,2],"selected_level":1,"selected_color":"bad"}]}]}"#,
                "selected_color",
            ),
            (r#"{"panels":[{"series":[{"type":"slope_icon","slope":1,"y":0}]}]}"#, "requires `x`"),
            (r#"{"panels":[{"series":[{"type":"slope_icon","slope":1,"x":0}]}]}"#, "requires `y`"),
            (
                r#"{"panels":[{"series":[{"type":"text","x":0,"y":0,"text":"a","color":"bad"}]}]}"#,
                "color",
            ),
            (r#"{"panels":[{"series":[{"type":"hline","y":0,"color":"bad"}]}]}"#, "color"),
            (r#"{"panels":[{"series":[{"type":"vline","x":0,"style":"bad"}]}]}"#, "style"),
            (r#"{"panels":[{"series":[{"type":"grid_2d","xlim":[0,1]}]}]}"#, "requires `ylim`"),
            (r#"{"panels":[{"series":[{"type":"circle","cy":0,"r":1}]}]}"#, "requires `cx`"),
            (r#"{"panels":[{"series":[{"type":"rect","x":0,"y":0,"height":1}]}]}"#, "requires `width`"),
            (r#"{"panels":[{"series":[{"type":"text","x":0,"y":0}]}]}"#, "text requires `text`"),
            (r#"{"panels":[{"series":[{"type":"grid_2d","ylim":[0,1]}]}]}"#, "grid_2d requires `xlim`"),
            (r#"{"panels":[{"series":[{"type":"mystery"}]}]}"#, "unknown series type"),
            (r#"{"shared_colorbar":"middle","panels":[]}"#, "shared_colorbar"),
            (r#"{"background":"notacolor"}"#, "background"),
            (r#"{"panels":[{"legend":3}]}"#, "legend must be"),
            (r#"{"panels":[3]}"#, "panel 0 must be"),
            (r#"[1,2,3]"#, "top-level JSON"),
            (r#"{"padding":"wide"#, "unterminated"),
            (r#"["#, "unexpected end"),
            (r#"{"panels":[{"series":[{"type":"line","csv":"data.csv"}]}]}"#, "csv"),
            (r#"{"panels":[{"y_break":[0]}]}"#, "y_break"),
            (r#"{"panels":[{"y_break":["a",20]}]}"#, "y_break"),
            (r#"{"panels":[{"y_break":[10,10]}]}"#, "y_break"),
            (r#"{"panels":[{"x_break":{"to":10}}]}"#, "x_break"),
            (r#"{"panels":[{"x_break":{"from":0}}]}"#, "x_break"),
            (r#"{"panels":[{"x_break":{"from":5,"to":5}}]}"#, "x_break"),
            (r#"{"panels":[{"y_break":{"from":0,"to":20,"gap_px":-4}}]}"#, "gap_px"),
            (r#"{"panels":[{"y_break":{"from":0,"to":20,"gap_px":"wide"}}]}"#, "gap_px"),
            (r#"{"panels":[{"y_break":true}]}"#, "y_break"),
        ];
        for (spec, needle) in cases {
            let err = render_json(spec).err().unwrap_or_default();
            assert!(!err.is_empty(), "spec {spec:?} was accepted but must fail");
            assert!(err.contains(needle), "error {err:?} for {spec:?} does not mention {needle:?}");
        }
    }

    #[test]
    fn accepted_spec_objects_and_csv_parser_branches() {
        // Ignored grid/gaps lengths, unparseable plot backgrounds, and wrong JSON field types fall
        // back to the documented defaults instead of failing.
        let spec = r##"{
            "width": "wide",
            "height": 180,
            "title": 7,
            "panel_letters": "yes",
            "grid": [1],
            "gaps": [9],
            "background": "none",
            "shared_colorbar": "left",
            "share_x": true,
            "share_y": true,
            "panels": [
                {
                    "xlim": [0],
                    "ylim": [0, 2, 3],
                    "x_break": {"from": 0.1, "to": 0.4, "gap_px": 24.0},
                    "x_break_gap_px": 24.0,
                    "y_break": {"from": 0.0, "to": 0.5},
                    "y_break_gap_px": 20.0,
                    "y_break_twinx": {"from": 0.0, "to": 0.5, "gap_px": 18.0},
                    "y_break_twinx_gap_px": 18.0,
                    "plot_background": "notacolor",
                    "ticks_x": {"step": 1.0, "minor": 0.5, "decimals": 2},
                    "ticks_y": {"custom": [[0, "A"], [1, 2], [2]]},
                    "legend": {"pos": "best", "num_col": 2, "frame": false, "font_size": 8.0, "handle_len": 20.0, "title": ""},
                    "series": [
                        {"type": "fill_between", "x": [0, 1, 2], "y1": [0, 1, 2], "label": "band", "color": "steel_blue", "alpha": 0.2},
                        {"type": "fill_between", "x": [0, 1], "y1": [0, 1]},
                        {"type": "bar", "values": [1.0, 2.0], "label": "bars", "color": "forest", "colors": ["forest", "plum"], "width": 0.5, "horizontal": false, "bottom": [0, 0], "errors": [0.1, 0.2], "alpha": 0.8, "value_labels": "edge"},
                        {"type": "bar", "values": [1.0, 2.0]},
                        {"type": "hist", "values": [0, 1, 1, 2], "bins": [0, 1, 2], "label": "h", "color": "slate", "colors": ["slate", "ochre"], "range": [0, 2], "style": "stepfilled", "density": true, "alpha": 0.7, "line_width": 1.0},
                        {"type": "hist", "values": [0, 1, 2], "bins": "auto"},
                        {"type": "hist", "values": [0, 1, 2]},
                        {"type": "text", "x": 0, "y": 1, "text": "plain", "font_size": 9.0, "color": "black", "rotation": 10.0, "boxed": true, "box_alpha": 0.8, "box_radius": 2.0},
                        {"type": "text", "x": 0, "y": 1, "text": "bare"},
                        {"type": "line", "x": [0, 1], "y": [0, 1], "style": "none", "alpha": 0.5},
                        {"type": "inset", "series": [{"type": "line", "x": [0, 1], "y": [0, 1]}]}
                    ]
                },
                {
                    "y_break_twinx": [0.0, 0.5],
                    "ylabel_twinx": "R",
                    "series": [
                        {"type": "contour", "xs": [0, 1], "ys": [0, 1], "zs": [0, 1, 1, 2],
                         "triangles": [[0, 1], [0, 1, 2, 3], ["a", 0, 1], [0, 1, 2], 5]}
                    ]
                }
            ]
        }"##;
        let svg = render_json(spec).expect("accepted fields must render");
        assert!(svg.contains("width=\"420\""), "bad width must keep the default");
        assert!(svg.contains("plain"));

        // Private accessors and object helpers reject mismatched JSON shapes.
        assert_eq!(JsonValue::Bool(true).as_f64(), None);
        assert_eq!(JsonValue::Num(1.0).as_bool(), None);
        assert_eq!(JsonValue::Num(1.0).as_str(), None);
        let mut obj = BTreeMap::new();
        obj.insert("pair".to_string(), JsonValue::Arr(vec![JsonValue::Num(1.0)]));
        assert_eq!(obj_f64_pair(&obj, "pair"), None);
        assert_eq!(obj_f64(&obj, "missing"), None);

        // Tick specifications: scalar strings, numeric counts, step objects, and custom pairs.
        assert_eq!(parse_tick_spec(&JsonValue::Str("auto".into())), Ok(TickSpec::Auto));
        assert_eq!(parse_tick_spec(&JsonValue::Str("none".into())), Ok(TickSpec::None));
        assert_eq!(
            parse_tick_spec(&JsonValue::Str("pi".into())),
            Ok(TickSpec::MultipleOfPi { minor_subdivisions: Some(3) })
        );
        assert!(parse_tick_spec(&JsonValue::Str("nope".into())).is_err());
        assert_eq!(parse_tick_spec(&JsonValue::Num(-2.0)), Ok(TickSpec::Count(0)));
        assert_eq!(parse_tick_spec(&JsonValue::Bool(true)), Err("invalid tick specification".to_string()));
        let custom = JsonValue::Obj(BTreeMap::from([(
            "custom".to_string(),
            JsonValue::Arr(vec![
                JsonValue::Arr(vec![JsonValue::Num(0.0), JsonValue::Str("A".into())]),
                JsonValue::Arr(vec![JsonValue::Num(1.0)]),
                JsonValue::Num(2.0),
            ]),
        )]));
        assert_eq!(parse_tick_spec(&custom), Ok(TickSpec::Custom(vec![(0.0, "A".to_string())])));
        assert_eq!(parse_tick_spec(&JsonValue::Obj(BTreeMap::new())), Ok(TickSpec::Auto));

        // BOM, quoted delimiters and quotes, headerless numeric indices, and ragged rows.
        let bom = parse_csv("\u{feff}x,y\n1,2\n3,4\n").expect("BOM csv");
        assert_eq!(bom.headers, vec!["x", "y"]);
        assert_eq!(bom.column("y").unwrap(), vec![2.0, 4.0]);

        let quoted = parse_csv("\"a,b\",\"c\"\"d\"\n1,2\n3,4\n").expect("quoted csv");
        assert_eq!(quoted.headers, vec!["a,b", "c\"d"]);
        assert_eq!(quoted.column("a,b").unwrap(), vec![1.0, 3.0]);

        let split = split_csv_line("\"line1\nline2\",3", ',');
        assert_eq!(split, vec!["line1\nline2".to_string(), "3".to_string()]);
        // Whitespace after a closing quote is ignored without trimming the quoted cell.
        assert_eq!(split_csv_line("\" a \" , 2", ','), vec![" a ".to_string(), "2".to_string()]);

        let ragged = parse_csv("a,b\n1\n2,3\n").expect("ragged csv");
        assert_eq!(ragged.columns[0], vec![1.0, 2.0]);
        assert!(ragged.columns[1][0].is_nan());
        assert_eq!(ragged.columns[1][1], 3.0);
        assert!(ragged.column("missing").is_err());
        assert_eq!(ragged.header_for("99"), "99");
    }

    #[test]
    fn malformed_json_reports_specific_parser_errors() {
        let cases: &[(&str, &str)] = &[
            (r#"{"a":"\q"}"#, "invalid JSON escape"),
            (r#"{"a":"\u12"#, "incomplete \\uXXXX escape"),
            (r#"{"a":"\uZZZZ"}"#, "invalid hex digits"),
            (r#"{"a":"\uD800"}"#, "unpaired high UTF-16 surrogate"),
            (r#"{"a":"\uDC00"}"#, "unpaired low UTF-16 surrogate"),
            (r#"{"a":"\uD800\u0041"}"#, "invalid low UTF-16 surrogate"),
            ("{\"a\":\"x\ny\"}", "unescaped control character"),
            (r#"{"a":01}"#, "leading zeros"),
            (r#"{"a":1.}"#, "expected digit after"),
            (r#"{"a":1e}"#, "expected exponent digits"),
            (r#"{"a":tru}"#, "unexpected JSON literal"),
            (r#"{"a":1e999}"#, "overflows f64"),
            (r#"{"a" 1}"#, "expected ':'"),
            (r#"{"a":1 "b":2}"#, "expected ',' or '}'"),
            (r#"[1 2]"#, "expected ',' or ']'"),
            (r#"{"a":}"#, "unexpected JSON token"),
            (r#"{"a":1}}"#, "trailing JSON characters"),
        ];
        for (json, needle) in cases {
            let err = render_json(json).err().unwrap_or_default();
            assert!(err.contains(needle), "error {err:?} for {json:?} does not mention {needle:?}");
        }
    }

    #[test]
    fn csv_series_resolve_absolute_paths_and_report_missing_columns() {
        let dir = std::env::temp_dir().join(format!("figsvg_spec_release_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let csv_path = dir.join("data.csv");
        std::fs::write(&csv_path, "x,y\n0,0\n1,2\n").expect("write csv");

        let absolute = csv_path.to_string_lossy().replace('\\', "/");
        let spec = format!(r#"{{"panels":[{{"series":[{{"type":"line","csv":"{absolute}","x_col":"x","y_col":"y"}}]}}]}}"#);
        let svg = render_json_with_base(&spec, Some(&dir)).expect("absolute csv renders");
        assert!(svg.contains("<polyline "));

        let missing = format!(r#"{{"panels":[{{"series":[{{"type":"line","csv":"{absolute}","x_col":"x","y_col":"missing"}}]}}]}}"#);
        let err = render_json_with_base(&missing, Some(&dir)).expect_err("missing column must fail");
        assert!(err.contains("CSV column `missing` not found"), "unexpected error: {err}");

        let _ = std::fs::remove_file(&csv_path);
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn legend_positions_fractional_and_ylorrd_spec_parse() {
        assert_eq!(parse_legend_pos("lower_center").unwrap(), LegendPos::LowerCenter);
        assert_eq!(parse_legend_pos("upper-center").unwrap(), LegendPos::UpperCenter);
        assert_eq!(parse_legend_pos("lc").unwrap(), LegendPos::LowerCenter);
        assert_eq!(parse_legend_pos("uc").unwrap(), LegendPos::UpperCenter);

        for anchor in [
            "lower_left",
            "lower_center",
            "lower_right",
            "center_left",
            "center",
            "center_right",
            "upper_left",
            "upper_center",
            "upper_right",
        ] {
            let spec = format!(
                r#"{{"panels":[{{"legend":{{"pos":{{"u":0.5,"v":0.5,"anchor":"{anchor}"}}}},"series":[{{"type":"line","x":[0,1],"y":[0,1],"label":"A"}}]}}]}}"#
            );
            assert!(render_json(&spec).unwrap().contains(">A</text>"));
        }

        let flat_frac = r#"{"panels":[{"legend":{"u":0.3,"v":0.7},"series":[{"type":"line","x":[0,1],"y":[0,1],"label":"B"}]}]}"#;
        assert!(render_json(flat_frac).unwrap().contains(">B</text>"));

        let ylorrd = r#"{"panels":[{"series":[{"type":"contour","xs":[0,1],"ys":[0,1],"zs":[0,0.5,0.5,1],"colormap":"ylorrd"}]}]}"#;
        assert!(render_json(ylorrd).unwrap().contains("<path "));

        assert!(render_json(r#"{"panels":[{"legend":{"pos":123}}]}"#).is_err());
        assert!(render_json(r#"{"panels":[{"legend":{"pos":{"u":0.5,"v":0.5,"anchor":"nope"}}}]}"#).is_err());
    }
}
