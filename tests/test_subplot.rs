mod common;

use common::assert_deterministic;
use figsvg::{Anchor, Color, Figure, Stroke, TickSpec, FOREST, STEEL_BLUE, TERRACOTTA};

#[test]
fn test_subplot_uniform_and_gridspec_spans() {
    let svg = assert_deterministic(|| {
        let x = [1.0, 2.0, 3.0, 4.0];
        let y = [1.0, 1.414, 1.732, 2.0];
        let z = [1.0, 4.0, 9.0, 16.0];

        let mut fig = Figure::new(540.0, 420.0);
        fig.grid(3, 2)
            .col_ratios(&[1.3, 1.0])
            .row_ratios(&[1.2, 1.0, 1.0])
            .gaps(12.0, 14.0)
            .padding(10.0)
            .title("GridSpec Layout with Ratios")
            .panel_letters(true)
            .background(Some(Color::WHITE));

        fig.axes_span(0..2, 0..1)
            .title("Tall Left")
            .labels("$x$", "$\\sqrt{x}$")
            .plot(&x, &y)
            .color(STEEL_BLUE);

        fig.axes_span(0..1, 1..2).title("Top Right").plot(&x, &z).color(TERRACOTTA);

        fig.axes_span(1..2, 1..2).title("Mid Right").plot(&x, &y).color(FOREST);

        fig.axes_span(2..3, 0..2).title("Full Bottom Span").labels("$x$", "$y$").plot(&x, &z);

        fig.overlay(|canvas| {
            canvas.line([10.0, 412.0], [530.0, 412.0], &Stroke::hairline());
            canvas.text("footer", [270.0, 418.0], 8.0, Anchor::MiddleBaseline, Color::BLACK);
        });

        fig.finish()
    });
    assert_eq!(svg.matches("<clipPath ").count(), 4);
    for expected in ["GridSpec Layout with Ratios", "(a)", "(b)", "(c)", "(d)", "footer"] {
        assert!(svg.contains(expected), "missing `{expected}`");
    }
}

#[test]
fn test_subplot_row_major_helper() {
    let svg = assert_deterministic(|| {
        let mut fig = Figure::new(500.0, 220.0);
        fig.grid(1, 2);
        fig.subplot(0).plot(&[0.0, 1.0], &[0.0, 1.0]);
        fig.subplot(1).plot(&[0.0, 1.0], &[1.0, 0.0]);
        fig.finish()
    });
    assert_eq!(svg.matches("<clipPath ").count(), 2);
}

#[test]
fn share_y_mixed_linear_and_log_panels_stay_independent() {
    let mut fig = Figure::new(520.0, 300.0);
    fig.grid(1, 2).share_y(true);
    fig.axes(0, 0).plot(&[0.0, 1.0, 2.0], &[0.0, 0.5, 1.0]);
    fig.axes(0, 1).log_y(true).plot(&[0.0, 1.0, 2.0], &[1.0, 10.0, 100.0]);
    let svg = fig.finish();

    for index in 0..2 {
        let clip = clip_rect(&svg, index);
        assert!(
            clip_group(&svg, index).matches("<polyline ").count() >= 1,
            "panel {index} must draw its curve"
        );
        let labels = panel_y_labels(&svg, clip);
        assert!(labels.len() >= 2, "panel {index} must keep at least two y labels, got {labels:?}");
    }

    let log_labels = panel_y_labels(&svg, clip_rect(&svg, 1));
    assert!(
        log_labels.iter().all(|value| *value > 0.0),
        "the logarithmic panel labels must be positive, got {log_labels:?}"
    );
}

#[test]
fn share_x_with_explicit_limits_applies_one_scale_to_every_panel() {
    let step = TickSpec::Step {
        major: 10.0,
        minor: None,
        decimals: None,
    };
    let mut fig = Figure::new(480.0, 400.0);
    fig.grid(2, 1).share_x(true);
    fig.axes(0, 0).ticks_x(step.clone()).plot(&[10.0, 20.0], &[0.0, 1.0]);
    fig.axes(1, 0).xlim(10.0, 20.0).ticks_x(step).plot(&[10.0, 20.0], &[1.0, 0.0]);
    let svg = fig.finish();

    let top = clip_rect(&svg, 0);
    let bottom = clip_rect(&svg, 1);
    assert_eq!(panel_x_labels(&svg, bottom), vec![10.0, 20.0]);
    // Sharing suppresses interior x labels; the top panel proves its adopted range by geometry.
    assert!(panel_x_labels(&svg, top).is_empty(), "interior x labels must be suppressed");
    assert!(
        x_span_fraction(&svg, top) >= 0.95,
        "the top curve must span the shared [10, 20] frame, got {}",
        x_span_fraction(&svg, top)
    );
    assert!(
        x_span_fraction(&svg, bottom) >= 0.95,
        "the bottom curve must span the shared [10, 20] frame, got {}",
        x_span_fraction(&svg, bottom)
    );
}

#[test]
fn share_x_union_of_explicit_limits_reaches_every_panel() {
    let step = TickSpec::Step {
        major: 10.0,
        minor: None,
        decimals: None,
    };
    let mut fig = Figure::new(480.0, 540.0);
    fig.grid(3, 1).share_x(true);
    fig.axes(0, 0).ticks_x(step.clone()).plot(&[0.0, 1.0], &[0.0, 1.0]);
    fig.axes(1, 0).xlim(10.0, 20.0).ticks_x(step.clone()).plot(&[10.0, 20.0], &[0.0, 1.0]);
    fig.axes(2, 0).xlim(30.0, 40.0).ticks_x(step).plot(&[30.0, 40.0], &[0.0, 1.0]);
    let svg = fig.finish();

    let clips: Vec<ClipRect> = (0..3).map(|index| clip_rect(&svg, index)).collect();
    assert_eq!(panel_x_labels(&svg, clips[2]), vec![10.0, 20.0, 30.0, 40.0]);
    // Interior labels are suppressed; each panel proves the shared [10, 40] range by geometry.
    assert!(panel_x_labels(&svg, clips[0]).is_empty());
    assert!(panel_x_labels(&svg, clips[1]).is_empty());
    let top_fraction = x_span_fraction(&svg, clips[0]);
    assert!(
        top_fraction > 0.0 && top_fraction < 0.1,
        "the top auto panel occupies about 1/30 of the shared frame, got {top_fraction}"
    );
    for (label, clip) in [("middle", clips[1]), ("bottom", clips[2])] {
        let fraction = x_span_fraction(&svg, clip);
        assert!(
            (0.30..=0.36).contains(&fraction),
            "the {label} panel occupies about one third of the shared frame, got {fraction}"
        );
    }
}

#[test]
fn share_x_union_of_explicit_limits_with_auto_top_panel() {
    let step = TickSpec::Step {
        major: 10.0,
        minor: None,
        decimals: None,
    };
    let mut fig = Figure::new(480.0, 400.0);
    fig.grid(2, 1).share_x(true);
    fig.axes(0, 0).ticks_x(step.clone()).plot(&[0.0, 1.0], &[0.0, 1.0]);
    fig.axes(1, 0).xlim(10.0, 20.0).ticks_x(step).plot(&[10.0, 20.0], &[1.0, 0.0]);
    let svg = fig.finish();

    let top = clip_rect(&svg, 0);
    let bottom = clip_rect(&svg, 1);
    assert_eq!(panel_x_labels(&svg, bottom), vec![10.0, 20.0]);
    assert!(panel_x_labels(&svg, top).is_empty());
    let top_xs = polyline_xs(clip_group(&svg, top.index));
    assert!(!top_xs.is_empty(), "the top panel must draw its curve");
    assert!(
        top_xs.iter().all(|x| *x < top.x),
        "the auto top curve lies outside the shared [10, 20] frame"
    );
}

#[test]
fn share_x_mixed_linear_and_log_panels_keep_their_own_labels() {
    let mut fig = Figure::new(480.0, 400.0);
    fig.grid(2, 1).share_x(true);
    fig.axes(0, 0).plot(&[-1.0, 0.0, 1.0], &[0.0, 1.0, 0.0]);
    fig.axes(1, 0).log_x(true).plot(&[1.0, 10.0, 100.0], &[0.0, 1.0, 2.0]);
    let svg = fig.finish();

    for index in 0..2 {
        let clip = clip_rect(&svg, index);
        assert!(
            clip_group(&svg, index).matches("<polyline ").count() >= 1,
            "panel {index} must draw its curve"
        );
        let labels = panel_x_labels(&svg, clip);
        assert!(labels.len() >= 2, "panel {index} must keep at least two x labels, got {labels:?}");
    }
}

#[derive(Clone, Copy, Debug)]
struct ClipRect {
    index: usize,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Parses every `<clipPath id="clipN"><rect ... />` definition into a clip rectangle.
fn clip_rects(svg: &str) -> Vec<ClipRect> {
    let mut rects = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<clipPath id=\"clip") {
        let fragment = &rest[start..];
        let id_start = "<clipPath id=\"clip".len();
        let id_end = fragment[id_start..].find('"').expect("clip id terminator") + id_start;
        let index: usize = fragment[id_start..id_end].parse().expect("clip id number");
        let rect_start = fragment.find("<rect ").expect("clip rectangle");
        let tag = &fragment[rect_start..];
        let tag_end = tag.find('>').expect("clip rectangle end");
        let tag = &tag[..tag_end];
        rects.push(ClipRect {
            index,
            x: number_attr(tag, "x").expect("clip x"),
            y: number_attr(tag, "y").expect("clip y"),
            width: number_attr(tag, "width").expect("clip width"),
            height: number_attr(tag, "height").expect("clip height"),
        });
        rest = &fragment[tag_end..];
    }
    rects
}

fn clip_rect(svg: &str, index: usize) -> ClipRect {
    clip_rects(svg)
        .into_iter()
        .find(|rect| rect.index == index)
        .unwrap_or_else(|| panic!("missing clip {index}"))
}

/// Returns the contents of the `<g clip-path="url(#clipN)">` group.
fn clip_group(svg: &str, index: usize) -> &str {
    let marker = format!("<g clip-path=\"url(#clip{index})\">");
    let start = svg.find(&marker).unwrap_or_else(|| panic!("missing clip group {index}")) + marker.len();
    let rest = &svg[start..];
    let mut depth = 1usize;
    let mut cursor = 0usize;
    while let Some(offset) = rest[cursor..].find('<') {
        let at = cursor + offset;
        let tail = &rest[at..];
        if tail.starts_with("</g>") {
            depth -= 1;
            if depth == 0 {
                return &rest[..at];
            }
        } else if tail.starts_with("<g ") || tail.starts_with("<g>") {
            depth += 1;
        }
        cursor = at + 1;
    }
    panic!("unclosed clip group {index}");
}

/// Parses `<text>` elements, flattening nested tags into plain text.
fn svg_texts(svg: &str) -> Vec<SvgText> {
    let mut texts = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<text ") {
        let fragment = &rest[start..];
        let open_end = fragment.find('>').expect("text open tag");
        let tag = &fragment[..open_end];
        let close = fragment.find("</text>").expect("text close tag");
        texts.push(SvgText {
            x: number_attr(tag, "x").expect("text x"),
            y: number_attr(tag, "y").expect("text y"),
            anchor: string_attr(tag, "text-anchor").expect("text anchor"),
            content: flatten_tags(&fragment[open_end + 1..close]),
        });
        rest = &fragment[close + "</text>".len()..];
    }
    texts
}

struct SvgText {
    x: f64,
    y: f64,
    anchor: String,
    content: String,
}

/// Returns sorted numeric x tick labels drawn just below `clip`.
fn panel_x_labels(svg: &str, clip: ClipRect) -> Vec<f64> {
    let bottom = clip.y + clip.height;
    let mut values: Vec<f64> = svg_texts(svg)
        .into_iter()
        .filter(|text| text.anchor == "middle")
        .filter(|text| text.y > bottom && text.y < bottom + 40.0)
        .filter(|text| text.x >= clip.x - 2.0 && text.x <= clip.x + clip.width + 2.0)
        .filter_map(|text| label_value(&text.content))
        .collect();
    values.sort_by(|a, b| a.partial_cmp(b).expect("finite x labels"));
    values
}

/// Returns sorted numeric y tick labels drawn in the left margin band of `clip`.
fn panel_y_labels(svg: &str, clip: ClipRect) -> Vec<f64> {
    let mut values: Vec<f64> = svg_texts(svg)
        .into_iter()
        .filter(|text| text.anchor == "end")
        .filter(|text| text.x < clip.x && text.x > clip.x - 60.0)
        .filter(|text| text.y >= clip.y - 2.0 && text.y <= clip.y + clip.height + 2.0)
        .filter_map(|text| label_value(&text.content))
        .collect();
    values.sort_by(|a, b| a.partial_cmp(b).expect("finite y labels"));
    values
}

/// Returns every x coordinate in the polylines of one clip group.
fn polyline_xs(group: &str) -> Vec<f64> {
    let mut xs = Vec::new();
    let mut rest = group;
    while let Some(start) = rest.find("<polyline ") {
        let fragment = &rest[start..];
        let tag_end = fragment.find('>').expect("polyline tag end");
        let tag = &fragment[..tag_end];
        if let Some(points) = string_attr(tag, "points") {
            for pair in points.split_whitespace() {
                if let Some((x, _)) = pair.split_once(',') {
                    if let Ok(value) = x.parse::<f64>() {
                        xs.push(value);
                    }
                }
            }
        }
        rest = &fragment[tag_end..];
    }
    xs
}

/// Returns the fraction of the clip width covered by the polyline x extent.
fn x_span_fraction(svg: &str, clip: ClipRect) -> f64 {
    let xs = polyline_xs(clip_group(svg, clip.index));
    let (lo, hi) = xs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &x| (lo.min(x), hi.max(x)));
    (hi - lo) / clip.width
}

fn label_value(text: &str) -> Option<f64> {
    text.trim().replace('\u{2212}', "-").parse::<f64>().ok()
}

fn number_attr(tag: &str, name: &str) -> Option<f64> {
    string_attr(tag, name)?.parse().ok()
}

fn string_attr(tag: &str, name: &str) -> Option<String> {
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
