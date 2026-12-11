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
    let bar_fills: Vec<&str> = bars.iter().map(|band| band.fill.as_str()).collect();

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

#[test]
fn colorbar_bands_and_ticks_follow_value_spacing() {
    let svg = assert_deterministic(|| {
        let (xs, ys, zs) = sample_grid(0.0, 1.0, 0.0, 1.0, 9, 9, |x, _| 100.0 * x);
        let mut ax = Axes::new();
        ax.contour(&xs, &ys, &zs)
            .levels(&[0.0, 1.0, 2.0, 10.0, 100.0])
            .filled(true)
            .lines(false)
            .colorbar(true);
        ax.finish(560.0, 400.0)
    });

    let frame = colorbar_frame(&svg);
    let bands = colorbar_band_rects(&svg);
    assert_eq!(bands.len(), 4, "one colorbar band per level interval");
    for (band, expected) in bands.iter().zip([0.01, 0.01, 0.08, 0.90]) {
        let fraction = band.height / frame.height;
        assert!(
            (fraction - expected).abs() <= 0.002,
            "band height fraction {fraction} is not the value fraction {expected}"
        );
    }

    let ticks = colorbar_tick_ys(&svg, frame.x);
    assert_eq!(ticks.len(), 5, "every level needs a colorbar tick");
    for (y, expected) in ticks.iter().zip([0.0, 0.01, 0.02, 0.10, 1.0]) {
        let fraction = (frame.y + frame.height - y) / frame.height;
        assert!(
            (fraction - expected).abs() <= 0.002,
            "tick value fraction {fraction} is not the value fraction {expected}"
        );
    }

    let groups = clip_group_bodies(&svg);
    assert_eq!(groups.len(), 1, "expected one clipped data layer");
    let top_fill = &bands.last().expect("top colorbar band").fill;
    let paths = svg_paths(&groups[0]);
    let field = paths
        .iter()
        .find(|path| &path.fill == top_fill)
        .expect("field band matching the top colorbar band");
    let points = path_points(&field.d);
    let min_x = points.iter().map(|point| point.0).fold(f64::INFINITY, f64::min);
    let max_x = points.iter().map(|point| point.0).fold(f64::NEG_INFINITY, f64::max);
    let extent = (max_x - min_x) / clip_rect_width(&svg, 0);
    assert!(
        (0.89..=0.91).contains(&extent),
        "the 10..100 field band must span 90 percent of the clip width, got {extent}"
    );
}

#[test]
fn uniform_colorbar_geometry_stays_equal_split() {
    let svg = assert_deterministic(|| {
        let (xs, ys, zs) = sample_grid(0.0, 1.0, 0.0, 1.0, 9, 9, |x, _| x);
        let mut ax = Axes::new();
        ax.contour(&xs, &ys, &zs)
            .levels(&[0.0, 1.0, 2.0, 3.0, 4.0])
            .filled(true)
            .lines(false)
            .colorbar(true);
        ax.finish(560.0, 400.0)
    });

    let frame = colorbar_frame(&svg);
    let bands = colorbar_band_rects(&svg);
    assert_eq!(bands.len(), 4, "one colorbar band per level interval");
    let quarter = frame.height / 4.0;
    // Uniform bands keep the 0.3 px seam overlap, so their drawn rectangles are 0.3 px taller
    // than the equal value interval they cover.
    let net_height = |band: &SvgRect| band.height - 0.3;
    for band in &bands {
        let height = net_height(band);
        assert!(
            (height - quarter).abs() <= 0.002,
            "uniform levels must split the bar evenly, got net height {height} for a quarter of {}",
            frame.height
        );
    }

    let ticks = colorbar_tick_ys(&svg, frame.x);
    assert_eq!(ticks.len(), 5, "every level needs a colorbar tick");
    for (y, expected) in ticks.iter().zip([0.0, 0.25, 0.5, 0.75, 1.0]) {
        let fraction = (frame.y + frame.height - y) / frame.height;
        assert!((fraction - expected).abs() <= 0.002, "uniform tick fraction {fraction} is not {expected}");
    }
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

struct SvgRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    fill: String,
}

/// Parses every `<rect>` element that carries numeric geometry and a fill.
fn svg_rects(svg: &str) -> Vec<SvgRect> {
    let mut rects = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<rect ") {
        let element = &rest[start..];
        let tag_end = element.find('>').expect("rect tag end");
        let tag = &element[..tag_end];
        let number = |name: &str| attr_value(tag, name).and_then(|value| value.parse::<f64>().ok());
        if let (Some(x), Some(y), Some(width), Some(height), Some(fill)) =
            (number("x"), number("y"), number("width"), number("height"), attr_value(tag, "fill"))
        {
            rects.push(SvgRect { x, y, width, height, fill });
        }
        rest = &element[tag_end + 1..];
    }
    rects
}

/// Returns every colorbar band rectangle in bottom-to-top drawing order.
fn colorbar_band_rects(svg: &str) -> Vec<SvgRect> {
    svg_rects(svg)
        .into_iter()
        .filter(|rect| (rect.width - 9.5).abs() < 1e-9 && rect.fill != "none")
        .collect()
}

/// Returns the colorbar frame rectangle.
fn colorbar_frame(svg: &str) -> SvgRect {
    svg_rects(svg)
        .into_iter()
        .find(|rect| (rect.width - 9.5).abs() < 1e-9 && rect.fill == "none")
        .expect("colorbar frame rectangle")
}

/// Returns the y coordinates of colorbar ticks drawn on the right side of the frame.
fn colorbar_tick_ys(svg: &str, frame_x: f64) -> Vec<f64> {
    let mut ticks = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<line ") {
        let element = &rest[start..];
        let tag_end = element.find('>').expect("line tag end");
        let tag = &element[..tag_end];
        let number = |name: &str| attr_value(tag, name).and_then(|value| value.parse::<f64>().ok());
        if let (Some(x1), Some(y1), Some(x2)) = (number("x1"), number("y1"), number("x2")) {
            if (x1 - (frame_x + 9.5)).abs() <= 0.02 && (x2 - (frame_x + 13.0)).abs() <= 0.02 {
                ticks.push(y1);
            }
        }
        rest = &element[tag_end + 1..];
    }
    ticks
}

struct SvgPath {
    d: String,
    fill: String,
}

/// Parses every `<path>` element that carries both path data and a fill.
fn svg_paths(fragment: &str) -> Vec<SvgPath> {
    let mut paths = Vec::new();
    let mut rest = fragment;
    while let Some(start) = rest.find("<path ") {
        let element = &rest[start..];
        let tag_end = element.find('>').expect("path tag end");
        let tag = &element[..tag_end];
        if let (Some(d), Some(fill)) = (attr_value(tag, "d"), attr_value(tag, "fill")) {
            paths.push(SvgPath { d, fill });
        }
        rest = &element[tag_end + 1..];
    }
    paths
}

/// Returns the coordinate pairs of a path made only of `M` and `L` commands.
fn path_points(d: &str) -> Vec<(f64, f64)> {
    let mut numbers = d.split_whitespace().filter_map(|token| token.parse::<f64>().ok());
    let mut points = Vec::new();
    while let (Some(x), Some(y)) = (numbers.next(), numbers.next()) {
        points.push((x, y));
    }
    points
}

/// Returns the width of the numbered clipped data rectangle.
fn clip_rect_width(svg: &str, index: usize) -> f64 {
    let marker = format!("<clipPath id=\"clip{index}\">");
    let start = svg.find(&marker).expect("clip path definition") + marker.len();
    let rest = &svg[start..];
    let end = rest.find("</clipPath>").expect("clip path end");
    let rect_start = rest[..end].find("<rect ").expect("clip rectangle");
    let rect = &rest[rect_start..end];
    let tag_end = rect.find('>').expect("clip rectangle tag end");
    attr_value(&rect[..tag_end], "width")
        .and_then(|value| value.parse::<f64>().ok())
        .expect("clip rectangle width")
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
    let bar_x = colorbar_band_rects(svg).first().expect("colorbar band rectangle").x;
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
