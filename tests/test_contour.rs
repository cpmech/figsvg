mod common;

use common::assert_deterministic;
use figsvg::{sample_grid, Axes, Color, ColorbarPos, Colormap, ContourPlot, Figure, LineStyle, Stroke, FOREST, STEEL_BLUE, TERRACOTTA};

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

#[test]
fn shared_colorbar_uses_first_explicit_levels_in_every_panel() {
    let xs = [0.0, 1.0, 2.0];
    let ys = [0.0, 1.0, 2.0];
    let z_auto = [0.0, 1.0, 2.0, 0.0, 1.0, 2.0, 0.0, 1.0, 2.0];
    let z_explicit: Vec<f64> = z_auto.iter().map(|z| 10.0 * z).collect();
    let explicit_levels = [0.0, 2.5, 5.0, 7.5, 10.0];

    let svg = assert_deterministic(|| {
        let mut fig = Figure::new(640.0, 280.0);
        fig.grid(1, 2).shared_colorbar(ColorbarPos::Right);
        fig.axes(0, 0).contour(&xs, &ys, &z_auto).colorbar(true);
        fig.axes(0, 1).contour(&xs, &ys, &z_explicit).levels(&explicit_levels).colorbar(true);
        fig.finish()
    });

    let groups = clip_group_bodies(&svg);
    assert_eq!(groups.len(), 2, "expected one clipped data layer per panel");

    let panel_a = path_fills(&groups[0]);
    let panel_b = path_fills(&groups[1]);
    assert_eq!(panel_a.len(), 1, "panel A must lie entirely inside the first shared band");
    assert_eq!(panel_b.len(), 4, "panel B must render one band per shared interval");

    let bars = colorbar_band_rects(&svg);
    assert_eq!(bars.len(), 4, "shared colorbar must draw one rectangle per band");
    let bar_fills: Vec<&str> = bars.iter().map(|(_, fill)| fill.as_str()).collect();

    assert_eq!(panel_a[0], bar_fills[0], "panel A must use the bottom shared band color");
    assert_eq!(panel_b[3], bar_fills[3], "panel B's top band must use the top shared band color");

    let ticks = colorbar_tick_labels(&svg);
    assert_eq!(ticks, explicit_levels, "shared colorbar must display the first explicit level list");

    // Regression guard: without a shared colorbar, panel B keeps its own explicit levels.
    let svg_single = assert_deterministic(|| {
        let mut ax = Axes::new();
        ax.contour(&xs, &ys, &z_explicit).levels(&explicit_levels).colorbar(true);
        ax.finish(320.0, 280.0)
    });
    assert_eq!(colorbar_tick_labels(&svg_single), explicit_levels);
}

/// Returns the body of every `<g clip-path="url(#clipN)">` group in document order.
fn clip_group_bodies(svg: &str) -> Vec<String> {
    let mut bodies = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<g clip-path=\"url(#clip") {
        let element = &rest[start..];
        let open_end = element.find('>').expect("clip group open tag");
        let body = &element[open_end + 1..];
        let mut depth = 1usize;
        let mut cursor = 0usize;
        let mut body_end = None;
        while let Some(offset) = body[cursor..].find('<') {
            let at = cursor + offset;
            let tail = &body[at..];
            if tail.starts_with("</g>") {
                depth -= 1;
                if depth == 0 {
                    body_end = Some(at);
                    cursor = at + 4;
                    break;
                }
            } else if tail.starts_with("<g ") || tail.starts_with("<g>") {
                depth += 1;
            }
            cursor = at + 1;
        }
        let end = body_end.unwrap_or_else(|| panic!("unclosed clip group"));
        bodies.push(body[..end].to_string());
        rest = &body[cursor..];
    }
    bodies
}

/// Returns the `fill` value of every `<path>` element carrying a `fill` attribute.
fn path_fills(fragment: &str) -> Vec<String> {
    let mut fills = Vec::new();
    let mut rest = fragment;
    while let Some(start) = rest.find("<path ") {
        let element = &rest[start..];
        let tag_end = element.find('>').expect("path tag end");
        if let Some(fill) = attr_value(&element[..tag_end], "fill") {
            fills.push(fill);
        }
        rest = &element[tag_end + 1..];
    }
    fills
}

/// Returns `(x, fill)` for every colorbar band rectangle in bottom-to-top drawing order.
fn colorbar_band_rects(svg: &str) -> Vec<(f64, String)> {
    let mut bands = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<rect ") {
        let element = &rest[start..];
        let tag_end = element.find('>').expect("rect tag end");
        let tag = &element[..tag_end];
        if attr_value(tag, "width").as_deref() == Some("9.5") {
            let x = attr_value(tag, "x").and_then(|value| value.parse::<f64>().ok());
            if let (Some(x), Some(fill)) = (x, attr_value(tag, "fill")) {
                if fill != "none" {
                    bands.push((x, fill));
                }
            }
        }
        rest = &element[tag_end + 1..];
    }
    bands
}

struct SvgText {
    x: f64,
    content: String,
}

/// Parses `<text>` elements, flattening nested tags such as `<tspan>` into plain text.
fn svg_texts(svg: &str) -> Vec<SvgText> {
    let mut texts = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<text ") {
        let element = &rest[start..];
        let open_end = element.find('>').expect("text open tag");
        let close = element.find("</text>").expect("text close tag");
        let x = attr_value(&element[..open_end], "x")
            .and_then(|value| value.parse::<f64>().ok())
            .expect("text x");
        texts.push(SvgText {
            x,
            content: flatten_tags(&element[open_end + 1..close]),
        });
        rest = &element[close + "</text>".len()..];
    }
    texts
}

/// Returns the numeric labels drawn to the right of the colorbar band rectangle.
fn colorbar_tick_labels(svg: &str) -> Vec<f64> {
    let bar_x = colorbar_band_rects(svg).first().expect("colorbar band rectangle").0;
    svg_texts(svg)
        .into_iter()
        .filter(|text| text.x > bar_x + 9.5)
        .filter_map(|text| text.content.trim().replace('\u{2212}', "-").parse::<f64>().ok())
        .collect()
}

fn attr_value(tag: &str, name: &str) -> Option<String> {
    let pattern = format!(" {name}=\"");
    let start = tag.find(&pattern)? + pattern.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn flatten_tags(fragment: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in fragment.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}
