//! Generates `assets/style-sheet.svg`, the visual reference sheet for the frozen style.
//!
//! Run with `cargo run --example style_sheet`. The sheet is 370 by 330 pixels with no
//! title, no frame, and a transparent background. It shows the three line weights with
//! their sizes, a symmetry line, a load arrow, a fixed support, a roller support, a
//! horizontal and a vertical dimension with plain labels, a quarter-ring polygon, a
//! circle marker, a curve sample, and one row of the five palette swatches with their
//! names and roles.

use std::f64::consts::PI;
use std::path::Path;

use figsvg::annotate;
use figsvg::{Anchor, Canvas, Color, Stroke, CURVE_PX, GRAY_LIGHT, GRAY_MID, LABEL_PX, PLUM, ROLLER_RADIUS_PX, STEEL_BLUE, TERRACOTTA};

fn main() -> std::io::Result<()> {
    let mut canvas = Canvas::new(370.0, 330.0);

    draw_line_weights(&mut canvas);
    draw_beam_and_supports(&mut canvas);
    draw_dimensions(&mut canvas);
    draw_ring_and_marker(&mut canvas);
    draw_curve_and_palette(&mut canvas);

    std::fs::create_dir_all("assets")?;
    canvas.save(Path::new("assets/style-sheet.svg"))?;
    println!("wrote assets/style-sheet.svg");
    Ok(())
}

/// Draws the three line weights and the symmetry line in the upper-left area.
fn draw_line_weights(canvas: &mut Canvas) {
    let rows = [
        (18.0, Stroke::hairline(), "0.53 px"),
        (34.0, Stroke::medium(), "0.93 px"),
        (50.0, Stroke::heavy(), "1.33 px"),
    ];
    for (y, stroke, label) in rows {
        canvas.line([12.0, y], [82.0, y], &stroke);
        canvas.text(label, [88.0, y + 3.2], 9.0, Anchor::StartBaseline, Color::BLACK);
    }
    annotate::symmetry_line(canvas, [12.0, 76.0], [150.0, 76.0]);
}

/// Draws the beam, its fixed and roller supports, and the load arrow.
fn draw_beam_and_supports(canvas: &mut Canvas) {
    let beam_y = 120.0;
    canvas.line([160.0, beam_y], [340.0, beam_y], &Stroke::heavy());
    annotate::support_fixed(canvas, [210.0, beam_y], [0.0, 1.0], 34.0);
    annotate::support_roller(canvas, [290.0, beam_y], [0.0, -1.0], ROLLER_RADIUS_PX);
    annotate::load_arrow(canvas, [310.0, 118.0], [0.0, 1.0], 28.0, &Stroke::medium());
    canvas.text("F", [320.0, 100.0], LABEL_PX, Anchor::StartBaseline, Color::BLACK);
}

/// Draws the two measured members and their dimensions.
fn draw_dimensions(canvas: &mut Canvas) {
    annotate::dimension_h(canvas, 160.0, 340.0, 120.0, 40.0, "");
    canvas.text("l", [250.0, 160.0 - LABEL_PX / 3.0], LABEL_PX, Anchor::MiddleBaseline, Color::BLACK);
    canvas.line([60.0, 95.0], [60.0, 185.0], &Stroke::medium());
    annotate::dimension_v(canvas, 95.0, 185.0, 60.0, -18.0, "");
    canvas.text(
        "h",
        [42.0 - LABEL_PX / 3.0, 140.0 + LABEL_PX * 0.25],
        LABEL_PX,
        Anchor::EndBaseline,
        Color::BLACK,
    );
}

/// Draws the quarter-ring polygon and its circle marker.
fn draw_ring_and_marker(canvas: &mut Canvas) {
    let center = [322.0, 200.0];
    let ring = quarter_ring(center, 26.0, 16.0, 12);
    canvas.polygon(&ring, &Stroke::medium(), None);
    canvas.circle(center, 1.6, &Stroke::hairline(), Some(Color::BLACK));
}

/// Draws a curve sample and one row of palette swatches with their names and roles.
fn draw_curve_and_palette(canvas: &mut Canvas) {
    let curve_y = 258.0;
    canvas.line([12.0, curve_y], [82.0, curve_y], &curve_stroke(Color::BLACK));
    canvas.text("curve, 1.87 px", [88.0, curve_y + 3.2], 9.0, Anchor::StartBaseline, Color::BLACK);

    let swatches = [
        (TERRACOTTA, "TERRACOTTA", "outer, normal"),
        (STEEL_BLUE, "STEEL_BLUE", "inner, subloading"),
        (PLUM, "PLUM", "highlight"),
        (GRAY_MID, "GRAY_MID", "dashed envelope"),
        (GRAY_LIGHT, "GRAY_LIGHT", "alignment guide"),
    ];
    for (index, (color, name, role)) in swatches.into_iter().enumerate() {
        let x = 12.0 + index as f64 * 71.0;
        canvas.line([x, 286.0], [x + 30.0, 286.0], &curve_stroke(color));
        canvas.text(name, [x, 300.0], 7.5, Anchor::StartBaseline, Color::BLACK);
        canvas.text(role, [x, 311.0], 7.0, Anchor::StartBaseline, Color::BLACK);
    }
}

/// Returns a stroke of the frozen curve weight in `color`.
fn curve_stroke(color: Color) -> Stroke {
    Stroke {
        width: CURVE_PX,
        color,
        dash: None,
    }
}

/// Returns a quarter-ring outline from 180 to 270 degrees, approximated by segments.
fn quarter_ring(center: [f64; 2], outer: f64, inner: f64, segments: usize) -> Vec<[f64; 2]> {
    let mut points = Vec::with_capacity(2 * (segments + 1));
    for index in 0..=segments {
        let angle = PI + PI * 0.5 * (index as f64 / segments as f64);
        points.push([center[0] + outer * angle.cos(), center[1] + outer * angle.sin()]);
    }
    for index in (0..=segments).rev() {
        let angle = PI + PI * 0.5 * (index as f64 / segments as f64);
        points.push([center[0] + inner * angle.cos(), center[1] + inner * angle.sin()]);
    }
    points
}
