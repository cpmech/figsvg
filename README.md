# figsvg

Pure-Rust SVG canvas, publication plotting suite, and technical diagram generator, used with
`russell`, `gemlab`, `pmsim`, and `simcraft`.

The crate has no dependencies and uses only the standard library. Output is deterministic: the same
input writes the same bytes.

## Quick start

### Drawing on `Canvas`

```rust
use figsvg::{Anchor, Canvas, Color, Stroke};

let mut canvas = Canvas::new(120.0, 80.0);
canvas.line([10.0, 10.0], [110.0, 70.0], &Stroke::medium());
canvas.text("figsvg", [10.0, 30.0], 10.7, Anchor::StartBaseline, Color::BLACK);
assert!(canvas.finish().ends_with("</svg>\n"));
```

### Line plots, legends, and multi-panel figures

```rust
use figsvg::{linspace, Axes, LegendPos, Marker, STEEL_BLUE, TERRACOTTA};

let x = linspace(0.0, 1.0, 21);
let y1: Vec<f64> = x.iter().map(|v| v * v).collect();
let y2: Vec<f64> = x.iter().map(|v| v.sqrt()).collect();

let mut ax = Axes::new();
ax.plot(&x, &y1).label(r"$y = x^2$").color(STEEL_BLUE);
ax.plot(&x, &y2).label(r"$y = \sqrt{x}$").color(TERRACOTTA).dashed().marker(Marker::Circle).marker_every(4);
ax.grid_and_labels(r"Input $x$", r"Output $y$")
    .open_frame()
    .legend(LegendPos::Best);

let svg = ax.finish(320.0, 220.0);
assert!(svg.contains("<polyline "));
```

### Bar charts, histograms, and 2D contours

```rust
use figsvg::geom::sample_grid;
use figsvg::plot::{BarLabelPos, Colormap, Figure, HistStyle};

let mut fig = Figure::new(720.0, 240.0);
fig.grid(1, 3).panel_letters(true);

fig.axes(0, 0)
    .bar_labels(&["A", "B", "C"], &[12.0, 19.0, 9.5])
    .errors(&[1.1, 1.4, 0.8])
    .value_labels(BarLabelPos::Edge);

fig.axes(0, 1)
    .hist(&[1.0, 1.4, 1.8, 2.0, 2.2, 2.5, 2.9, 3.1, 3.8])
    .bins(5)
    .style(HistStyle::StepFilled);

let (xs, ys, zs) = sample_grid(-1.0, 1.0, -1.0, 1.0, 15, 15, |x, y| x * x - y * y);
fig.axes(0, 2)
    .equal_axes(true)
    .contour(&xs, &ys, &zs)
    .colormap(Colormap::CoolWarm)
    .selected_level(0.0)
    .colorbar(true);

let svg = fig.finish();
assert!(svg.contains("<path "));
```

### 2D meshes and flowcharts

`figsvg::diagram` provides `draw_mesh_2d` / `draw_mesh_2d_data` for triangular, quadrilateral, and
polygonal FEM meshes (boundary edge emphasis, node dots, node and cell IDs) alongside publication
flowchart blocks (`flow_node`, `flow_arrow`, `flow_connect`, `flow_group_box`):

```rust
use figsvg::diagram::{flow_arrow, flow_node, FlowStyle};
use figsvg::{Canvas, STEEL_BLUE, STEEL_BLUE_TINT};

let mut canvas = Canvas::new(220.0, 110.0);
let a = flow_node(&mut canvas, [110.0, 24.0], 120.0, 22.0, r"Assemble $K_t$", &FlowStyle::terminator(STEEL_BLUE_TINT, STEEL_BLUE));
let b = flow_node(&mut canvas, [110.0, 80.0], 120.0, 24.0, r"Solve $\Delta u$", &FlowStyle::step());
flow_arrow(&mut canvas, a.bottom(), b.top(), None);
assert!(canvas.finish().contains("Assemble"));
```

## CLI for agents and pipelines

The crate ships a zero-dependency `figsvg` binary that renders SVG figures directly from JSON
specifications or CSV tables:

```console
figsvg schema
figsvg render spec.json -o figure.svg
cat spec.json | figsvg render > figure.svg
figsvg plot data.csv --x strain --y stress_a,stress_b --grid --open-frame --legend best -o curve.svg
```

Programmatic callers (including `wasm32-unknown-unknown`) can invoke `figsvg::spec::render_json`
directly without filesystem I/O.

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
`λ`, `σ` and `ε`; no TeX tool is involved. `Canvas::rich_text` and all plotting titles, axis labels,
ticks, and legends automatically typeset inline `$...$` spans with `figsvg::math`. `Canvas::label`
places an SVG fragment with the advance width, height above the baseline, and depth below it carried
by a `Label`.

## Math labels

`figsvg::math::label` (black ink) and `figsvg::math::label_color` (custom `Color`) typeset a small
LaTeX subset into a `Label` made of one `<text>` element and nested `<tspan>`s. No font metrics are
read and no external tool runs, so the reported width is zero; place the label with
`Anchor::StartBaseline`. Latin and lowercase Greek letters are italic; uppercase Greek letters,
digits, operators, punctuation, and `\mathrm` runs are upright.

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
- The symbols `\pm`, `\mp`, `\cdot`, `\times`, `\le`, `\ge`, `\ne`, `\approx`, `\equiv`, `\in`,
  `\notin`, `\to`, `\rightarrow`, `\leftarrow`, `\Rightarrow`, `\Leftarrow`, `\leftrightarrow`,
  `\infty`, `\partial`, `\nabla`, `\ell`, `\circ`, `\deg`, `\star`, `\propto`, `\sim`, `\perp`,
  `\parallel`, `\|`, `\angle`, `\sum`, and `\int`.
- Upright named operators `\sin`, `\cos`, `\tan`, `\ln`, `\log`, `\exp`, `\min`, `\max`, `\det`,
  and `\tr`, plus spacing commands `\,`, `\;`, `\:`, and `\quad`.
- Accents `\hat`, `\bar`, `\tilde`, and `\dot`.
- Scripts `_x`, `_{ab}`, `^x`, and `^{ab}`, which may nest outside barred runs and return subsequent
  text to the enclosing baseline.
- `\sqrt{x}`, the radical glyph followed by a barred radicand.
- `\frac{a}{b}`, an inline solidus, and `\dfrac{a}{b}`, a standalone stacked fraction.
- Style commands `\mathrm{...}`, `\text{...}`, `\mathbf{...}`, `\bm{...}`, `\boldsymbol{...}`,
  `\mathbb{...}`, `\mathcal{...}`, and `\underline{...}`.
- Any other character is literal text, XML-escaped.

Plain text and standard math use `Libertinus Serif`; calligraphic capitals (`\mathcal{A}`–`\mathcal{Z}`,
including the eight BMP letterlike script code points) and runs `>= U+1D400` emit
`font-family="Libertinus Math"`, so both `Libertinus Serif` and `Libertinus Math` should be installed
wherever SVGs are rasterized.
The repository bundles the five needed OpenType faces (SIL OFL 1.1) and a relocatable Fontconfig
file under `assets/fonts/` (excluded from the published crate); set
`FONTCONFIG_FILE=assets/fonts/fonts.conf` when invoking `rsvg-convert` in environments without
system-installed Libertinus fonts.

A barred run, which is a radicand or a `\dfrac` part, may not contain a space because librsvg stops
an overline at the first space. Scripts inside a barred run must be flat and use Unicode subscript
and superscript characters, since a shifted `<tspan>` would break the bar. Because `\dfrac` has no
font metrics to position it at an inline pen offset or advance past it, it must stand alone as the
entire expression, with its stack centered on the label origin.

## Reference sheets

- [The style sheet](https://raw.githubusercontent.com/cpmech/figsvg/main/assets/style-sheet.svg) —
  regenerated by `cargo run --example style_sheet`.
- [The math sheet](https://raw.githubusercontent.com/cpmech/figsvg/main/assets/math-sheet.svg) —
  regenerated by `cargo run --example math_sheet`.
- Visual showcases for plots, bar/histograms, 2D contours, and technical diagrams are generated by
  `cargo run --example plot_sheet`, `bar_hist_sheet`, `contour_sheet`, and `diagram_sheet`.

The reference-sheet assets stay out of the published package: they are development references, and
crates.io resolves a relative README link against crates.io rather than against files in the crate.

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

It also regenerates `style-sheet.svg` and `math-sheet.svg` and verifies their md5 digests against
the values recorded in `AGENTS.md`.

## Layout

```text
src/lib.rs          module wiring and re-exports; crate documentation
src/canvas.rs       page, groups, primitives, PathBuilder, markers, rich text, finish, save
src/style.rs        frozen style table, publication palette, Fill, LineStyle, Stroke, Marker
src/annotate.rs     dimensions, leaders, supports, load arrows, symmetry lines
src/geom.rs         geometry helpers (Pt, Rect, vector math, linspace, sample_grid)
src/math.rs         LaTeX-subset math typesetter, inline $...$ rich text, glyph-width estimator
src/plot/           pure-Rust plotting: Axes, Figure, LinePlot, FillBetween, RefLine, BarPlot,
                    Histogram, Colormap, ContourPlot, SlopeIcon, InsetSpec, Legend, ticks
src/diagram.rs      2D FEM mesh rendering and publication flowcharts
src/spec.rs         zero-dependency JSON figure spec and CSV table parser
src/bin/figsvg.rs   zero-dependency CLI binary (render, plot, schema)
examples/           style-sheet, math-sheet, plot-sheet, bar-hist, contour, and diagram generators
assets/             generated SVG/PNG of the reference sheets
```
