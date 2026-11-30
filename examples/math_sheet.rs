//! Generates `assets/math-sheet.svg`, the visual reference for the math typesetter.
//!
//! Run with `cargo run --example math_sheet`. The sheet has one row per construct: the
//! source in plain text on the left, the typeset result in the middle, and the name of
//! the construct on the right.

use std::path::Path;

use figsvg::math;
use figsvg::{Anchor, Canvas, Color, Stroke, GRAY_LIGHT};

fn main() -> std::io::Result<()> {
    let mut canvas = Canvas::new(620.0, 540.0);
    let ink = Color::BLACK;

    canvas.text("Math labels", [28.0, 34.0], 15.0, Anchor::StartBaseline, ink);
    canvas.text(
        "The figsvg::math subset, one row per construct",
        [28.0, 54.0],
        9.0,
        Anchor::StartBaseline,
        ink,
    );
    canvas.text("source", [28.0, 80.0], 8.0, Anchor::StartBaseline, ink);
    canvas.text("typeset", [310.0, 80.0], 8.0, Anchor::StartBaseline, ink);
    canvas.text("construct", [505.0, 80.0], 8.0, Anchor::StartBaseline, ink);
    canvas.line([28.0, 88.0], [592.0, 88.0], &Stroke::hairline().with_color(GRAY_LIGHT));

    let rows = [
        (r"\alpha \beta \gamma", "Greek letters"),
        (r"\pm \le \to \infty", "symbols"),
        (r"x", "variable, italic"),
        (r"\mathrm{max}", "upright run"),
        (r"x_1", "subscript"),
        (r"x^2", "superscript"),
        (r"x^{a_b}", "nested script"),
        (r"\frac{a}{b}", "inline fraction"),
        (r"\dfrac{a}{b}", "stacked fraction"),
        (r"\sqrt{x_1}", "radical"),
        (r"a<b & c>d", "escaping"),
    ];

    for (index, (source, construct)) in rows.iter().enumerate() {
        let y = 112.0 + index as f64 * 38.0;
        canvas.text(source, [28.0, y], 9.5, Anchor::StartBaseline, ink);
        let typeset = math::label(source, 17.0).expect("the sheet expressions are valid");
        canvas.label(&typeset, [310.0, y], Anchor::StartBaseline);
        canvas.text(construct, [505.0, y], 8.5, Anchor::StartBaseline, ink);
    }

    canvas.text(
        r"A barred run (\sqrt or a \dfrac part) has no spaces; \dfrac must end the expression.",
        [28.0, 518.0],
        8.0,
        Anchor::StartBaseline,
        ink,
    );

    std::fs::create_dir_all("assets")?;
    canvas.save(Path::new("assets/math-sheet.svg"))?;
    println!("wrote assets/math-sheet.svg");
    Ok(())
}
