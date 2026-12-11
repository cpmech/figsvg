//! Dimensions, load arrows, supports, symmetry lines, and leaders.
//!
//! Every coordinate is a page pixel and every stroke comes from the frozen style table in
//! [`crate::style`]. The functions are deliberately forgiving: a zero-length span, a zero
//! direction, or a non-finite coordinate is skipped (or reduced to the part that still has
//! a well-defined direction) rather than producing `NaN` attributes. The no-op cases are
//! listed on each function.
//!
//! # Conventions
//!
//! A dimension's `offset` is the signed distance from the measured line to the dimension
//! line. In page coordinates `y` grows downward, so a positive horizontal offset puts the
//! dimension line below the geometry and a negative vertical offset puts it to the left.
//! Extension lines start on the measured line and run three pixels past the dimension
//! line. Arrowheads point inward at both ends, with each head's tip on an extension line
//! and its base outside the span, so the shaft needs no extension at any span.
//!
//! For [`support_fixed`], `normal` points from the support face into the support body, so
//! the hatching lies on the `+normal` side. For [`support_roller`], `normal` points from
//! the roller center toward the attachment point; the center is `at - radius * normal`.
//! The two conventions are stated because they differ, and each caller is expected to pass
//! the direction that puts the symbol on the desired side.

use crate::canvas::{Anchor, Canvas};
use crate::geom::{add, distance, norm, perpendicular, scale, sub, Pt};
use crate::style::{Color, Stroke, ARROW_HALF_WIDTH_PX, ARROW_LENGTH_PX, DIM_EXTENSION_PX, HATCH_SPACING_PX, LABEL_PX};

/// Length of a fixed-support hatch tick, in page pixels.
const HATCH_LENGTH_PX: f64 = 5.0;

/// Half-length factor of the roller base line relative to its radius.
///
/// The factor is greater than one so the ground line is wider than the circle it carries.
const ROLLER_BASE_FACTOR: f64 = 3.0;

/// Gap between a leader attachment point and its label, in page pixels.
const LEADER_GAP_PX: f64 = 3.0;

/// Draws a filled arrowhead with its tip at `tip` and pointing along `dir`.
///
/// The triangle is [`ARROW_LENGTH_PX`] long and `2 * ARROW_HALF_WIDTH_PX` wide at its
/// base. The base is the end closest to the shaft, so [`load_arrow`] can stop the shaft
/// there instead of running it into the filled triangle. A zero or non-finite direction
/// draws nothing.
pub fn arrow_head(c: &mut Canvas, tip: Pt, dir: Pt, stroke: &Stroke) {
    if !point_finite(tip) {
        return;
    }
    let Some(unit) = unit_direction(dir) else {
        return;
    };
    let base = add(tip, scale(unit, -ARROW_LENGTH_PX));
    let side = scale(perpendicular(unit), ARROW_HALF_WIDTH_PX);
    let left = add(base, side);
    let right = add(base, scale(side, -1.0));
    c.polygon(&[tip, left, right], stroke, Some(stroke.color.fill()));
}

/// Draws a load arrow with its tip at `tip` and a shaft of `length` along `dir`.
///
/// The shaft runs from `tip - length * dir` to the base of the arrowhead, so the filled
/// head meets the shaft without an overlap. A length no greater than the arrowhead draws
/// only the head. A non-finite or non-positive length also draws only the head; a zero or
/// non-finite direction draws nothing.
pub fn load_arrow(c: &mut Canvas, tip: Pt, dir: Pt, length: f64, stroke: &Stroke) {
    if !point_finite(tip) {
        return;
    }
    let Some(unit) = unit_direction(dir) else {
        return;
    };
    if length.is_finite() && length > ARROW_LENGTH_PX {
        let tail = add(tip, scale(unit, -length));
        let base = add(tip, scale(unit, -ARROW_LENGTH_PX));
        c.line(tail, base, stroke);
    }
    arrow_head(c, tip, unit, stroke);
}

/// Draws a connected open line through `pts` ending with an arrowhead at the final vertex.
///
/// The arrowhead points along the last non-zero segment of `pts`, with the shaft trimmed
/// back to the base of the arrowhead so the filled triangle meets the line without poking
/// past the tip. Fewer than two points, any non-finite coordinate, or a path whose points
/// all coincide draws nothing.
pub fn arrow_polyline(c: &mut Canvas, pts: &[Pt], stroke: &Stroke) {
    if pts.len() < 2 || !pts.iter().all(|pt| point_finite(*pt)) {
        return;
    }
    let tip = pts[pts.len() - 1];
    let Some((anchor_idx, prev)) = pts[..pts.len() - 1].iter().enumerate().rev().find(|(_, pt)| **pt != tip) else {
        return;
    };
    let delta = sub(tip, *prev);
    let Some(unit) = unit_direction(delta) else {
        return;
    };
    let last_len = norm(delta);
    let base = add(tip, scale(unit, -ARROW_LENGTH_PX));
    let mut shaft: Vec<Pt> = pts[..=anchor_idx].to_vec();
    if last_len > ARROW_LENGTH_PX {
        shaft.push(base);
    }
    if shaft.len() == 2 {
        c.line(shaft[0], shaft[1], stroke);
    } else if shaft.len() > 2 {
        c.polyline(&shaft, stroke);
    }
    arrow_head(c, tip, unit, stroke);
}

/// Draws a horizontal dimension between `from_x` and `to_x` on the line `at_y`.
///
/// The dimension line is at `at_y + offset`; `offset` is signed, so a positive value puts
/// it below the measured line. Extension lines start at `at_y` and run
/// [`DIM_EXTENSION_PX`] past the dimension line. Inward arrowheads sit at both ends, each
/// with its tip on an extension line and its base outside the span, so the shaft runs from
/// one extension line to the other without an extension at any span. The label is plain
/// text in [`LABEL_PX`] size, centered above the dimension line with its baseline
/// `LABEL_PX / 3` above it. A zero-length span, a non-finite coordinate, or a non-finite
/// offset draws nothing, and empty text draws no label.
pub fn dimension_h(c: &mut Canvas, from_x: f64, to_x: f64, at_y: f64, offset: f64, text: &str) {
    if !all_finite(&[from_x, to_x, at_y, offset]) || from_x == to_x {
        return;
    }
    let (left, right) = ordered(from_x, to_x);
    let dimension_y = at_y + offset;
    let extension_end = extension_end(dimension_y, offset);
    let stroke = Stroke::medium();
    c.line([left, at_y], [left, extension_end], &stroke);
    c.line([right, at_y], [right, extension_end], &stroke);
    c.line([left, dimension_y], [right, dimension_y], &stroke);
    arrow_head(c, [left, dimension_y], [1.0, 0.0], &stroke);
    arrow_head(c, [right, dimension_y], [-1.0, 0.0], &stroke);
    place_label(c, text, dimension_h_label_point(left, right, at_y, offset), Anchor::MiddleBaseline);
}

/// Returns the label anchor for a horizontal dimension.
///
/// The point is the horizontal midpoint of the span and `LABEL_PX / 3` above the
/// dimension line. It is exposed to the crate so the placement can be checked directly.
pub(crate) fn dimension_h_label_point(left: f64, right: f64, at_y: f64, offset: f64) -> Pt {
    [(left + right) * 0.5, at_y + offset - LABEL_PX / 3.0]
}

/// Draws a vertical dimension between `from_y` and `to_y` on the line `at_x`.
///
/// This is the mirror of [`dimension_h`]: the dimension line is at `at_x + offset`,
/// extension lines start at `at_x` and run three pixels past it, and inward arrowheads sit
/// at the top and bottom, each with its tip on an extension line and its base outside the
/// span, so the shaft runs from one extension line to the other without an extension at
/// any span. The label is plain text in [`LABEL_PX`] size, kept upright and centered
/// vertically to the left of the dimension line, with its right edge `LABEL_PX / 3` away
/// from it. A zero-length span or a non-finite coordinate draws nothing, and empty text
/// draws no label.
pub fn dimension_v(c: &mut Canvas, from_y: f64, to_y: f64, at_x: f64, offset: f64, text: &str) {
    if !all_finite(&[from_y, to_y, at_x, offset]) || from_y == to_y {
        return;
    }
    let (top, bottom) = ordered(from_y, to_y);
    let dimension_x = at_x + offset;
    let extension_end = extension_end(dimension_x, offset);
    let stroke = Stroke::medium();
    c.line([at_x, top], [extension_end, top], &stroke);
    c.line([at_x, bottom], [extension_end, bottom], &stroke);
    c.line([dimension_x, top], [dimension_x, bottom], &stroke);
    arrow_head(c, [dimension_x, top], [0.0, 1.0], &stroke);
    arrow_head(c, [dimension_x, bottom], [0.0, -1.0], &stroke);
    if text.is_empty() {
        return;
    }
    let middle = (top + bottom) * 0.5;
    let baseline = middle + LABEL_PX * 0.25;
    let label_x = dimension_x - LABEL_PX / 3.0;
    c.text(text, [label_x, baseline], LABEL_PX, Anchor::EndBaseline, Color::BLACK);
}

/// Draws a fixed support of `width` centered at `at` with a 45-degree hatch.
///
/// The face is a medium line perpendicular to `normal`; the hatch ticks are hairlines on
/// the `+normal` side, spaced [`HATCH_SPACING_PX`] apart along the face. The first tick
/// starts at the `-t` end of the face, so a width that is not a multiple of the spacing
/// ends with a shorter gap rather than a re-spaced pattern. A zero or non-finite normal,
/// or a non-positive width, draws nothing.
pub fn support_fixed(c: &mut Canvas, at: Pt, normal: Pt, width: f64) {
    if !point_finite(at) || !width.is_finite() || width <= 0.0 {
        return;
    }
    let Some(unit) = unit_direction(normal) else {
        return;
    };
    let tangent = perpendicular(unit);
    let half = width * 0.5;
    let start = add(at, scale(tangent, -half));
    let end = add(at, scale(tangent, half));
    c.line(start, end, &Stroke::medium());
    let Some(diagonal) = unit_direction(add(tangent, unit)) else {
        return;
    };
    let count = hatch_count(width);
    for index in 0..count {
        let along = index as f64 * HATCH_SPACING_PX;
        let tick_start = add(start, scale(tangent, along));
        let tick_end = add(tick_start, scale(diagonal, HATCH_LENGTH_PX));
        c.line(tick_start, tick_end, &Stroke::hairline());
    }
}

/// Maximum number of hatch ticks drawn on a single fixed support (guards against overflow on huge widths).
const MAX_HATCH_TICKS: usize = 4096;

/// Returns the number of hatch ticks used for a fixed support of `width`.
///
/// The count is `floor(width / spacing) + 1`, which includes both face ends when the
/// width is an exact multiple of the spacing, capped at [`MAX_HATCH_TICKS`].
fn hatch_count(width: f64) -> usize {
    let raw = (width / HATCH_SPACING_PX + 1e-9).floor();
    if !raw.is_finite() || raw <= 0.0 {
        1
    } else if raw >= (MAX_HATCH_TICKS - 1) as f64 {
        MAX_HATCH_TICKS
    } else {
        raw as usize + 1
    }
}

/// Draws a roller support of `radius` whose circle touches `at`.
///
/// The center is `at - radius * normal`; a short base line is drawn tangent to the circle
/// on the far side from `at`. Both the circle and the base line are hairlines. A zero or
/// non-finite normal, or a non-positive radius, draws nothing.
pub fn support_roller(c: &mut Canvas, at: Pt, normal: Pt, radius: f64) {
    if !point_finite(at) || !radius.is_finite() || radius <= 0.0 {
        return;
    }
    let Some(unit) = unit_direction(normal) else {
        return;
    };
    let center = add(at, scale(unit, -radius));
    c.circle(center, radius, &Stroke::hairline(), None);
    let ground = add(center, scale(unit, -radius));
    let tangent = perpendicular(unit);
    let half = radius * ROLLER_BASE_FACTOR;
    c.line(add(ground, scale(tangent, -half)), add(ground, scale(tangent, half)), &Stroke::hairline());
}

/// Draws a symmetry line from `a` to `b` with the frozen 4-3 dash pattern.
///
/// The stroke is a hairline. A zero-length line or a non-finite endpoint draws nothing.
pub fn symmetry_line(c: &mut Canvas, a: Pt, b: Pt) {
    if !point_finite(a) || !point_finite(b) || a == b {
        return;
    }
    c.line(a, b, &Stroke::dashed());
}

/// Draws a leader from `from` to `to`, with the arrowhead at `to`.
///
/// The shaft is a hairline and stops at the base of the filled head. The plain-text label
/// is placed at the tail: to the right of `from` with `StartBaseline` when the arrow points
/// left, and to the left with `EndBaseline` otherwise, leaving a three-pixel gap from the
/// attachment point. The label's baseline is at `from[1]`. A zero-length leader or a
/// non-finite endpoint draws nothing, and empty text draws no label.
pub fn leader(c: &mut Canvas, from: Pt, to: Pt, text: &str) {
    if !point_finite(from) || !point_finite(to) || from == to {
        return;
    }
    let delta = sub(to, from);
    let Some(unit) = unit_direction(delta) else {
        return;
    };
    let length = distance(from, to);
    load_arrow(c, to, unit, length, &Stroke::hairline());
    if text.is_empty() {
        return;
    }
    let (x, anchor) = if to[0] < from[0] {
        (from[0] + LEADER_GAP_PX, Anchor::StartBaseline)
    } else {
        (from[0] - LEADER_GAP_PX, Anchor::EndBaseline)
    };
    c.text(text, [x, from[1]], LABEL_PX, anchor, Color::BLACK);
}

/// Places a plain-text label, omitting it when the text is empty.
fn place_label(c: &mut Canvas, text: &str, at: Pt, anchor: Anchor) {
    if text.is_empty() {
        return;
    }
    c.text(text, at, LABEL_PX, anchor, Color::BLACK);
}

/// Returns the ordered pair `(minimum, maximum)`.
fn ordered(a: f64, b: f64) -> (f64, f64) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

/// Returns the coordinate three pixels past a dimension line in the offset direction.
fn extension_end(dimension: f64, offset: f64) -> f64 {
    if offset < 0.0 {
        dimension - DIM_EXTENSION_PX
    } else {
        dimension + DIM_EXTENSION_PX
    }
}

/// Returns a finite unit vector, or `None` for zero or non-finite input.
fn unit_direction(vector: Pt) -> Option<Pt> {
    if !point_finite(vector) {
        return None;
    }
    let max_c = vector[0].abs().max(vector[1].abs());
    if max_c == 0.0 || !max_c.is_finite() {
        return None;
    }
    let scaled = [vector[0] / max_c, vector[1] / max_c];
    let length = norm(scaled);
    Some([scaled[0] / length, scaled[1] / length])
}

/// Returns `true` when both coordinates are finite.
fn point_finite(point: Pt) -> bool {
    point[0].is_finite() && point[1].is_finite()
}

/// Returns `true` when every value is finite.
fn all_finite(values: &[f64]) -> bool {
    values.iter().all(|value| value.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Canvas;

    fn attribute(tag: &str, name: &str) -> Option<f64> {
        let marker = format!("{name}=\"");
        let start = tag.find(&marker)? + marker.len();
        let rest = &tag[start..];
        let end = rest.find('"')?;
        rest[..end].parse().ok()
    }

    fn lines(svg: &str) -> Vec<[f64; 4]> {
        svg.match_indices("<line ")
            .filter_map(|(position, _)| {
                let tag = &svg[position..];
                let end = tag.find("/>")?;
                let tag = &tag[..end];
                Some([attribute(tag, "x1")?, attribute(tag, "y1")?, attribute(tag, "x2")?, attribute(tag, "y2")?])
            })
            .collect()
    }

    fn polygons(svg: &str) -> Vec<Vec<Pt>> {
        svg.match_indices("<polygon ")
            .filter_map(|(position, _)| {
                let tag = &svg[position..];
                let end = tag.find("/>")?;
                let tag = &tag[..end];
                let marker = "points=\"";
                let start = tag.find(marker)? + marker.len();
                let rest = &tag[start..];
                let stop = rest.find('"')?;
                let points = rest[..stop]
                    .split_whitespace()
                    .map(|pair| {
                        let (x, y) = pair.split_once(',')?;
                        Some([x.parse().ok()?, y.parse().ok()?])
                    })
                    .collect::<Option<Vec<Pt>>>()?;
                Some(points)
            })
            .collect()
    }

    fn text_position(svg: &str) -> Option<Pt> {
        let start = svg.find("<text ")? + "<text ".len();
        let tag = &svg[start..];
        let end = tag.find('>')?;
        let tag = &tag[..end];
        Some([attribute(tag, "x")?, attribute(tag, "y")?])
    }

    fn approx(left: f64, right: f64) {
        assert!((left - right).abs() < 1e-6, "expected {right}, got {left}");
    }

    /// Compares a coordinate read back from three-decimal SVG output.
    fn approx_rendered(left: f64, right: f64) {
        assert!((left - right).abs() < 1e-3, "expected {right}, got {left}");
    }

    fn has_segment(segments: &[[f64; 4]], expected: [f64; 4]) -> bool {
        segments
            .iter()
            .any(|segment| (0..4).all(|index| (segment[index] - expected[index]).abs() < 1e-6))
    }

    fn point_is(point: Pt, expected: Pt) -> bool {
        (point[0] - expected[0]).abs() < 1e-6 && (point[1] - expected[1]).abs() < 1e-6
    }

    fn has_head_tip(heads: &[Vec<Pt>], expected: Pt) -> bool {
        heads.iter().any(|points| points.first().is_some_and(|tip| point_is(*tip, expected)))
    }

    fn has_vertex(heads: &[Vec<Pt>], expected: Pt) -> bool {
        heads.iter().any(|points| points.iter().any(|point| point_is(*point, expected)))
    }

    #[test]
    fn horizontal_dimension_geometry_is_exact() {
        let mut canvas = Canvas::new(120.0, 140.0);
        dimension_h(&mut canvas, 20.0, 80.0, 100.0, 12.0, "ℓ");
        let svg = canvas.finish();
        let segments = lines(&svg);
        assert!(has_segment(&segments, [20.0, 100.0, 20.0, 115.0]));
        assert!(has_segment(&segments, [80.0, 100.0, 80.0, 115.0]));
        assert!(has_segment(&segments, [20.0, 112.0, 80.0, 112.0]));

        let heads = polygons(&svg);
        assert!(has_head_tip(&heads, [20.0, 112.0]));
        assert!(has_head_tip(&heads, [80.0, 112.0]));
        assert!(has_vertex(&heads, [13.0, 109.75]));
        assert!(has_vertex(&heads, [13.0, 114.25]));
        assert!(has_vertex(&heads, [87.0, 109.75]));
        assert!(has_vertex(&heads, [87.0, 114.25]));

        let anchor = dimension_h_label_point(20.0, 80.0, 100.0, 12.0);
        approx(anchor[0], 50.0);
        approx(anchor[1], 112.0 - LABEL_PX / 3.0);
        let position = text_position(&svg).expect("the label must be placed");
        approx_rendered(position[0], anchor[0]);
        approx_rendered(position[1], anchor[1]);
        assert!(svg.contains("text-anchor=\"middle\""));
        assert!(svg.contains("font-size=\"10.7\""));
        assert!(svg.contains(">ℓ</text>"));
    }

    #[test]
    fn dimension_h_short_span_heads_sit_outside_the_span() {
        let mut canvas = Canvas::new(100.0, 140.0);
        dimension_h(&mut canvas, 40.0, 52.0, 100.0, 12.0, "");
        let svg = canvas.finish();
        let segments = lines(&svg);
        assert!(has_segment(&segments, [40.0, 100.0, 40.0, 115.0]));
        assert!(has_segment(&segments, [52.0, 100.0, 52.0, 115.0]));
        assert!(has_segment(&segments, [40.0, 112.0, 52.0, 112.0]));

        let heads = polygons(&svg);
        assert!(has_head_tip(&heads, [40.0, 112.0]));
        assert!(has_head_tip(&heads, [52.0, 112.0]));
        assert!(has_vertex(&heads, [33.0, 109.75]));
        assert!(has_vertex(&heads, [33.0, 114.25]));
        assert!(has_vertex(&heads, [59.0, 109.75]));
        assert!(has_vertex(&heads, [59.0, 114.25]));

        let anchor = dimension_h_label_point(40.0, 52.0, 100.0, 12.0);
        approx(anchor[0], 46.0);
        approx(anchor[1], 112.0 - LABEL_PX / 3.0);
    }

    #[test]
    fn dimension_v_short_span_heads_sit_outside_the_span() {
        let mut canvas = Canvas::new(100.0, 100.0);
        dimension_v(&mut canvas, 30.0, 42.0, 60.0, -18.0, "");
        let svg = canvas.finish();
        let segments = lines(&svg);
        assert!(has_segment(&segments, [60.0, 30.0, 39.0, 30.0]));
        assert!(has_segment(&segments, [60.0, 42.0, 39.0, 42.0]));
        assert!(has_segment(&segments, [42.0, 30.0, 42.0, 42.0]));

        let heads = polygons(&svg);
        assert!(has_head_tip(&heads, [42.0, 30.0]));
        assert!(has_head_tip(&heads, [42.0, 42.0]));
        assert!(has_vertex(&heads, [39.75, 23.0]));
        assert!(has_vertex(&heads, [44.25, 23.0]));
        assert!(has_vertex(&heads, [39.75, 49.0]));
        assert!(has_vertex(&heads, [44.25, 49.0]));
    }

    #[test]
    fn zero_length_and_non_finite_dimensions_are_skipped() {
        let mut canvas = Canvas::new(100.0, 100.0);
        dimension_h(&mut canvas, 50.0, 50.0, 50.0, 12.0, "x");
        dimension_h(&mut canvas, f64::NAN, 80.0, 50.0, 12.0, "x");
        dimension_v(&mut canvas, 50.0, 50.0, 50.0, 12.0, "x");
        let svg = canvas.finish();
        assert!(!svg.contains("NaN"));
        assert!(!svg.contains("inf"));
        assert!(lines(&svg).is_empty());
        assert!(polygons(&svg).is_empty());
    }

    #[test]
    fn fixed_support_hatch_count_and_side() {
        let mut canvas = Canvas::new(100.0, 100.0);
        support_fixed(&mut canvas, [50.0, 50.0], [0.0, 1.0], 12.0);
        let svg = canvas.finish();
        assert_eq!(svg.matches("<line").count(), 6);
        assert_eq!(svg.matches("stroke-width=\"0.53\"").count(), 5);
        assert_eq!(svg.matches("stroke-width=\"0.93\"").count(), 1);
        for segment in lines(&svg) {
            if segment[1] == 50.0 && segment[3] == 50.0 {
                continue;
            }
            approx(segment[1], 50.0);
            assert!(segment[3] > 50.0);
        }
    }

    #[test]
    fn fixed_support_skips_a_zero_normal() {
        let mut canvas = Canvas::new(100.0, 100.0);
        support_fixed(&mut canvas, [50.0, 50.0], [0.0, 0.0], 12.0);
        support_fixed(&mut canvas, [50.0, 50.0], [0.0, 1.0], 0.0);
        let svg = canvas.finish();
        assert!(!svg.contains("<line"));
    }

    #[test]
    fn symmetry_line_carries_the_frozen_dash() {
        let mut canvas = Canvas::new(100.0, 100.0);
        symmetry_line(&mut canvas, [10.0, 10.0], [50.0, 10.0]);
        let svg = canvas.finish();
        assert!(svg.contains("stroke-dasharray=\"4 3\""));
        assert!(svg.contains("stroke-width=\"0.53\""));
    }

    #[test]
    fn roller_ground_line_is_wider_than_the_circle() {
        let radius = 2.6;
        let mut canvas = Canvas::new(100.0, 100.0);
        support_roller(&mut canvas, [50.0, 50.0], [0.0, -1.0], radius);
        let svg = canvas.finish();
        let start = svg.find("<circle ").expect("roller circle");
        let tag = &svg[start..];
        let end = tag.find("/>").expect("closed circle");
        let tag = &tag[..end];
        let cx = attribute(tag, "cx").expect("cx");
        let cy = attribute(tag, "cy").expect("cy");
        let r = attribute(tag, "r").expect("r");
        approx(cx, 50.0);
        approx(cy, 52.6);
        approx(r, radius);
        let center = [cx, cy];
        approx(distance(center, [50.0, 50.0]), radius);

        let half = radius * ROLLER_BASE_FACTOR;
        assert!(half > radius);
        assert!(has_segment(&lines(&svg), [50.0 - half, 55.2, 50.0 + half, 55.2]));
        assert!(has_segment(&lines(&svg), [42.2, 55.2, 57.8, 55.2]));
    }

    #[test]
    fn load_arrow_stops_at_the_head_base() {
        let mut canvas = Canvas::new(100.0, 100.0);
        load_arrow(&mut canvas, [50.0, 50.0], [0.0, 1.0], 20.0, &Stroke::medium());
        let svg = canvas.finish();
        let segments = lines(&svg);
        assert!(has_segment(&segments, [50.0, 30.0, 50.0, 43.0]));
        let tips: Vec<Pt> = polygons(&svg).iter().filter_map(|points| points.first().copied()).collect();
        assert!(tips.iter().any(|tip| (tip[0] - 50.0).abs() < 1e-6 && (tip[1] - 50.0).abs() < 1e-6));
    }

    #[test]
    fn zero_directions_are_skipped_without_nan() {
        let mut canvas = Canvas::new(100.0, 100.0);
        arrow_head(&mut canvas, [50.0, 50.0], [0.0, 0.0], &Stroke::medium());
        load_arrow(&mut canvas, [50.0, 50.0], [0.0, 0.0], 20.0, &Stroke::medium());
        support_roller(&mut canvas, [50.0, 50.0], [0.0, 0.0], 2.6);
        leader(&mut canvas, [10.0, 10.0], [10.0, 10.0], "x");
        let svg = canvas.finish();
        assert!(!svg.contains("NaN"));
        assert!(!svg.contains("inf"));
        assert!(!svg.contains("<line"));
        assert!(!svg.contains("<circle"));
        assert!(!svg.contains("<polygon"));
        assert!(!svg.contains("<text"));
    }

    #[test]
    fn vertical_dimension_places_plain_text_left_of_the_line() {
        let mut canvas = Canvas::new(100.0, 100.0);
        dimension_v(&mut canvas, 30.0, 50.0, 60.0, -18.0, "σ");
        let svg = canvas.finish();
        let position = text_position(&svg).expect("the label must be placed");
        approx_rendered(position[0], 42.0 - LABEL_PX / 3.0);
        approx_rendered(position[1], 40.0 + LABEL_PX * 0.25);
        assert!(svg.contains("text-anchor=\"end\""));
        assert!(svg.contains(">σ</text>"));
        assert!(!svg.contains("<g transform"));
    }

    #[test]
    fn leader_places_plain_text_on_the_tail_side() {
        let mut canvas = Canvas::new(100.0, 100.0);
        leader(&mut canvas, [70.0, 40.0], [30.0, 40.0], "β");
        let svg = canvas.finish();
        let position = text_position(&svg).expect("the label must be placed");
        approx_rendered(position[0], 70.0 + LEADER_GAP_PX);
        approx_rendered(position[1], 40.0);
        assert!(svg.contains("text-anchor=\"start\""));
        assert!(svg.contains(">β</text>"));

        let mut canvas = Canvas::new(100.0, 100.0);
        leader(&mut canvas, [30.0, 40.0], [70.0, 40.0], "λ");
        let svg = canvas.finish();
        let position = text_position(&svg).expect("the label must be placed");
        approx_rendered(position[0], 30.0 - LEADER_GAP_PX);
        approx_rendered(position[1], 40.0);
        assert!(svg.contains("text-anchor=\"end\""));
        assert!(svg.contains(">λ</text>"));
    }

    #[test]
    fn empty_labels_draw_no_text() {
        let mut canvas = Canvas::new(100.0, 100.0);
        dimension_h(&mut canvas, 10.0, 50.0, 40.0, 12.0, "");
        dimension_v(&mut canvas, 10.0, 50.0, 40.0, 12.0, "");
        leader(&mut canvas, [10.0, 10.0], [50.0, 10.0], "");
        let svg = canvas.finish();
        assert!(!svg.contains("<text"));
        assert!(!lines(&svg).is_empty());
    }

    #[test]
    fn arrow_polyline_stops_at_head_base_and_handles_bends() {
        let mut canvas = Canvas::new(100.0, 100.0);
        arrow_polyline(&mut canvas, &[[10.0, 10.0], [40.0, 10.0], [40.0, 50.0]], &Stroke::medium());
        arrow_polyline(&mut canvas, &[[10.0, 80.0], [30.0, 80.0]], &Stroke::medium());
        arrow_polyline(&mut canvas, &[[5.0, 5.0]], &Stroke::medium());
        arrow_polyline(&mut canvas, &[[5.0, 5.0], [5.0, 5.0]], &Stroke::medium());
        let svg = canvas.finish();
        assert!(svg.contains("<polyline points=\"10,10 40,10 40,43\""));
        assert!(has_segment(&lines(&svg), [10.0, 80.0, 23.0, 80.0]));
        assert!(has_head_tip(&polygons(&svg), [40.0, 50.0]));
        assert!(has_head_tip(&polygons(&svg), [30.0, 80.0]));
    }
}
