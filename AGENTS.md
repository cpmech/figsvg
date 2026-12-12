# Instructions for Agents

This is a clean-room, open-source, pure-Rust, SVG generator. **No code is ported from anywhere and 
non-MIT code is not even looked at, ever**.

`figsvg` is a pure-Rust, zero-dependency SVG generator for publication plots and technical diagrams:
drawing primitives, a frozen style table, plain text and LaTeX-subset math labels, annotation
helpers (arrowheads, dimensions, supports, leaders), 2D scientific plotting (curves, bars,
histograms, contours, multi-panel figures, legends, insets, slope icons), 2D mesh and flowchart
diagrams, and a declarative JSON/CSV specification and CLI. It has no HTML and no dependencies.
Output is deterministic: the same input writes the same bytes.

## Non-negotiables
- **Independent.** this project is independent. Behavior is designed from public documentation.
  Never copy another product's code, icons, artwork, help text, tooltips, templates or
  materials. File formats come from public (or the authors) specifications.
- **BSD-licensed code requires cpmech's authorization.** cpmech (Dorival Pedroso) must be contacted first
  for authorization to take a peek at such codes.
- **No commercial products.** Agents must not drive, script, automate or extract data from
  commercial products.
- **Never read, copy or link GPL/LGPL/AGPL code**.
- **Never break wasm**: everything must build for `wasm32-unknown-unknown`

## Never crash
- **No panics in non-test code:** no `unwrap()`, `expect()`, `panic!`, `unreachable!`, `todo!`,
  `unimplemented!`; no `unsafe` (`unsafe_code = "forbid"`).
- **Errors are `Result<T, E>`** through the crate's error type and `?`. An unfinished feature
  returns an error ("not supported yet: …"); it never panics.

## Commands

- Format: `cargo fmt` (rustfmt `max_width = 150`).
- Lint: `cargo clippy --all-targets -- -D warnings`.
- Test: `cargo test`.
- Docs: `cargo doc --no-deps`.
- wasm: `cargo check --target wasm32-unknown-unknown`.
- Style sheet: `cargo run --example style_sheet` rewrites `assets/style-sheet.svg`; its md5 must stay
  `0bfca2967f65b8f58481ead742a7c784` unless a style constant changes on purpose, in which case update
  both the asset and this line.
- Math sheet: `cargo run --example math_sheet` rewrites `assets/math-sheet.svg`; its md5 must stay
  `e52ac161cc085a84770aec953b46198e` unless the math renderer or sheet changes on purpose, in which
  case update both the asset and this line.
- Plot sheet: `cargo run --example plot_sheet` rewrites `assets/plot-sheet.svg`; its md5 must stay
  `5fe4491c1a1ca5723480c04c8d23e5e0` unless the plot renderer or sheet changes on purpose, in which
  case update both the asset and this line.
- Bar & histogram sheet: `cargo run --example bar_hist_sheet` rewrites `assets/bar-hist-sheet.svg`;
  its md5 must stay `5c8a3d6528c0a0155f82f83ec0d190e8` unless the bar/histogram renderer or sheet
  changes on purpose, in which case update both the asset and this line.
- Contour sheet: `cargo run --example contour_sheet` rewrites `assets/contour-sheet.svg`; its md5 must
  stay `1e86be8ab1fb2214ae61fd652e67ce68` unless the contour renderer or sheet changes on purpose, in
  which case update both the asset and this line.
- Diagram sheet: `cargo run --example diagram_sheet` rewrites `assets/diagram-sheet.svg`; its md5 must
  stay `f32d7fa19766448f2e4601b57758b2ed` unless the diagram renderer or sheet changes on purpose, in
  which case update both the asset and this line.
- Surface3D sheet: `cargo run --example surface3d_sheet` rewrites `assets/surface3d-sheet.svg`; its md5
  must stay `4513f3f3f6b3113f1d993413a3e0f577` unless the 3D surface renderer or sheet changes on
  purpose, in which case update both the asset and this line.
- Reference sheets + SVG rasterization: `zscripts/check-sheets.bash` (pass `--require-rsvg` in CI).
- Spelling: `zscripts/check-american-english.bash .` — American English everywhere (comments, docs,
  strings, Markdown, commit messages); a British form is a defect.
- All of the above: `zscripts/all.bash`.

## Code conventions

- **Comments are documentation, not conversation.** A comment states what the code does and why, for
  a reader who was not in the room: it does not address the owner, a reviewer or another agent ("the
  figure shows…", "as you asked", "this fixes what the review found"), report what was measured while
  the change was being made, or narrate the discussion that produced it. Justification by measurement
  belongs in the commit message, where the diff it refers to is still visible.
- American English, per the gate above. No `unsafe`. No dependencies beyond `std`: the crate is
  dependency-free and stays so.
- Every public item is documented, and the README examples are doctests.
- Determinism is a feature: no wall clock, no time stamps, no random identifiers, no hash-ordered
  iteration reaching the output, no absolute paths in the SVG, and fixed decimal formatting.
- Text is plain `<text>` in Libertinus Serif, with Libertinus Math on calligraphic capitals (`\mathcal`) and Unicode Mathematical Alphanumeric Symbols (`>= U+1D400`). Write Unicode symbols directly; no TeX tool is invoked.

## Layout

- `src/lib.rs` — module wiring, crate-level lints (`forbid(unsafe_code)`, `warn(missing_docs)`), and public re-exports.
- `src/canvas.rs` — `Canvas`, primitives, `PathBuilder`, markers, groups, clip paths, text, rich text, `Label`, save.
- `src/style.rs` — the frozen style table, `Fill`, `LineStyle`, `Stroke`, `Marker`, and the publication palette.
- `src/annotate.rs` — arrowheads, load arrows, dimensions, supports, symmetry lines, leaders.
- `src/geom.rs` — geometry helpers (`Pt`, `Rect`, vector math, `linspace`, `sample_grid`).
- `src/math.rs` — the LaTeX-subset typesetter, inline `$...$` rich text, and glyph-width estimator; `examples/math_sheet.rs` regenerates `assets/math-sheet.svg`.
- `src/plot/` — `Axes`, `Figure`, `LinePlot`, `FillBetween`, `RefLine`, `BarPlot`, `Histogram`, `Colormap`, `ContourPlot`, `DataShape`, `SlopeIcon`, `InsetSpec`, `Legend`, ticks.
- `src/diagram.rs` — 2D FEM mesh rendering and publication flowcharts.
- `src/spec.rs` — zero-dependency RFC 8259 JSON figure spec and RFC 4180 CSV parser.
- `src/bin/figsvg.rs` — zero-dependency CLI binary (`render`, `plot`, `schema`).
- `assets/*-sheet.svg` — visual reference sheets; `examples/*_sheet.rs` regenerate them.

## Release

- `CHANGELOG.md` follows Keep a Changelog; the `Cargo.toml` version is the published one.
- `cargo package --list` shows the crate sources, README, license, and changelog; the style-sheet
  assets are development references and stay excluded. `cargo package` must build and verify the
  package.
