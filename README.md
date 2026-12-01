# figsvg

Pure-Rust SVG canvas for technical diagrams, used with `russell`, `gemlab` and `pmsim`.

The crate has no dependencies and uses only the standard library. Output is deterministic: the same
program writes the same bytes.

## Quick start

```rust
use figsvg::{Anchor, Canvas, Color, Stroke};

let mut canvas = Canvas::new(120.0, 80.0);
canvas.line([10.0, 10.0], [110.0, 70.0], &Stroke::medium());
canvas.text("figsvg", [10.0, 30.0], 10.7, Anchor::StartBaseline, Color::BLACK);
assert!(canvas.finish().ends_with("</svg>\n"));
```

## Groups and clipping

`Canvas::group` wraps a drawing callback in a `<g>` pair. Both the transform and the clip are
optional:

```rust
use figsvg::{Canvas, Stroke, Transform};

let mut canvas = Canvas::new(400.0, 200.0);
let window = canvas.clip_circle([220.0, 90.0], 34.0);
canvas.group(
    Some(Transform::translate_scale(220.0, 90.0, 3.0)),
    Some(window),
    |canvas| {
        // Drawn around the origin, then magnified and placed inside the window.
        canvas.circle([0.0, 0.0], 6.0, &Stroke::hairline(), None);
    },
);
```

`clip_circle` and `clip_rect` append a clip path in canvas coordinates and return a `ClipId` that
belongs to that canvas only. The clip is the outer group and the transform is the inner group, so
the clip window stays fixed in canvas coordinates while the transform magnifies only the content: a
zoom inset is a fixed circular window with magnified content inside it. Strokes inside a transformed
group scale with it, as in SVG. `Transform` offers a translation, a rotation, and a uniform scale
only; there is no skew and no non-uniform scale.

## Text and labels

`Canvas::text` writes plain text in Libertinus Serif. Write Unicode symbols directly, such as `β`,
`λ`, `σ` and `ε`; no TeX tool is involved. `Canvas::label` places an SVG fragment with the advance
width, height above the baseline, and depth below it carried by a `Label`.

## Math labels

`figsvg::math::label` (black ink) and `figsvg::math::label_color` (custom `Color`) typeset a small
LaTeX subset into a `Label` made of one `<text>` element and nested `<tspan>`s. No font metrics are
read and no external tool runs, so the reported width is zero; place the label with
`Anchor::StartBaseline`. Latin and Greek letters are italic; digits, operators, punctuation, and
`\mathrm` runs are upright.

```rust
use figsvg::math;
use figsvg::{Anchor, Canvas};

let mut canvas = Canvas::new(200.0, 80.0);
let label = math::label(r"x_1^2 + \alpha", 10.7).unwrap();
canvas.label(&label, [20.0, 40.0], Anchor::StartBaseline);
assert!(canvas.finish().contains("font-style=\"italic\""));
```

The grammar is:

- Greek letters `\alpha` through `\omega`, `\Gamma` through `\Omega`, and the variants `\varepsilon`,
  `\vartheta`, `\varrho`, `\varsigma`, and `\varphi`.
- The symbols `\pm`, `\mp`, `\cdot`, `\times`, `\le`, `\ge`, `\ne`, `\approx`, `\to`, `\infty`,
  `\partial`, and `\nabla`.
- Scripts `_x`, `_{ab}`, `^x`, and `^{ab}`, which may nest outside barred runs and return subsequent
  text to the enclosing baseline.
- `\sqrt{x}`, the radical glyph followed by a barred radicand.
- `\frac{a}{b}`, an inline solidus, and `\dfrac{a}{b}`, a standalone stacked fraction.
- `\mathrm{...}`, an upright run.
- Any other character is literal text, XML-escaped.

A barred run, which is a radicand or a `\dfrac` part, may not contain a space because librsvg stops
an overline at the first space. Scripts inside a barred run must be flat and use Unicode subscript
and superscript characters, since a shifted `<tspan>` would break the bar. Because `\dfrac` has no
font metrics to position it at an inline pen offset or advance past it, it must stand alone as the
entire expression, with its stack centered on the label origin.

## Style sheet

[The style sheet](https://raw.githubusercontent.com/cpmech/figsvg/main/assets/style-sheet.svg) is
the visual reference for the frozen style: line weights, palette, supports, dimensions, and the
annotation symbols. `cargo run --example style_sheet` regenerates it, and
`cargo run --example math_sheet` regenerates
[the math sheet](https://raw.githubusercontent.com/cpmech/figsvg/main/assets/math-sheet.svg).

The reference-sheet assets stay out of the published package: they are development references, and
crates.io resolves a relative README link against crates.io rather than against files in the crate.
The absolute repository URL works on every surface.

## Gates

Run `bash zscripts/all.bash` before every commit. It stops at the first failure and runs:

```console
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps
cargo check --target wasm32-unknown-unknown
zscripts/check-american-english.bash .
```

It also regenerates both reference sheets and checks their md5 digests against the values recorded in
`AGENTS.md`.

## Layout

```text
src/lib.rs        module wiring and re-exports; crate documentation
src/canvas.rs     page, groups, primitives, text, labels, finish, save
src/style.rs      the frozen style table (weights, label sizes, arrowhead, hatch) and palette
src/annotate.rs   dimensions, leaders, supports, load arrows, symmetry lines
src/geom.rs       small geometry helpers (Pt, distance, interpolation, normalization)
src/math.rs       the LaTeX-subset math typesetter
examples/         the style-sheet and math-sheet programs
assets/           generated SVG/PNG of the reference sheets
```

## Provenance

The 2D layout, bounds and boundary-segment ideas are adapted from `pedroso_mesher`'s MIT-licensed
`src/core/io/svg.rs`.
