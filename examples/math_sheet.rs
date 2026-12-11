//! Generates `assets/math-sheet.svg`, the visual reference for the math typesetter.
//!
//! Run with `cargo run --example math_sheet`. The sheet has one row per construct: the
//! source in plain text on the left, the typeset result in the middle, and the name of
//! the construct on the right.

use std::path::Path;

use figsvg::math;
use figsvg::{Anchor, Canvas, Color, Stroke, GRAY_LIGHT, STEEL_BLUE};

fn main() -> std::io::Result<()> {
    let mut canvas = Canvas::new(620.0, 618.0);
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

    let rows: [(&str, &str, Color); 13] = [
        (r"\alpha \beta \gamma \kappa \pi \Omega", "Greek letters", ink),
        (r"\pm \le \to \infty", "symbols", ink),
        (r"x", "variable, italic", ink),
        (r"\mathrm{max}", "upright run", ink),
        (r"x_1^2 + \alpha", "scripts + baseline", ink),
        (r"\sigma_t = -\eta_{cs} \sigma_s", "equation subscripts", ink),
        (r"x^{a_b} + 1", "nested script", ink),
        (r"\frac{t_s}{t_n}", "inline fraction", ink),
        (r"\dfrac{a}{b}", "stacked fraction", ink),
        (r"\sqrt{x_1}", "radical", ink),
        (r"\beta = 1.43", "colored label", STEEL_BLUE),
        (r"a<b & c>d", "escaping", ink),
        (r"\mathcal{CL}", "calligraphic script", ink),
    ];

    for (index, (source, construct, color)) in rows.iter().enumerate() {
        let y = 112.0 + index as f64 * 38.0;
        canvas.text(source, [28.0, y], 9.5, Anchor::StartBaseline, ink);
        let typeset = math::label_color(source, 17.0, *color).expect("the sheet expressions are valid");
        canvas.label(&typeset, [310.0, y], Anchor::StartBaseline);
        canvas.text(construct, [505.0, y], 8.5, Anchor::StartBaseline, ink);
    }

    canvas.text(
        r"A barred run (\sqrt or a \dfrac part) has no spaces; \dfrac must stand alone.",
        [28.0, 596.0],
        8.0,
        Anchor::StartBaseline,
        ink,
    );

    std::fs::create_dir_all("assets")?;
    canvas.save(Path::new("assets/math-sheet.svg"))?;
    println!("wrote assets/math-sheet.svg");
    Ok(())
}
