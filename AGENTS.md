# AGENTS.md

`figsvg` is a pure-Rust SVG canvas for technical diagrams: primitives, a frozen style table, plain
text labels, a small LaTeX-subset math typesetter and annotation helpers (arrowheads, dimensions,
supports, leaders). It has no plotting, no mesh, no HTML and no dependency. Output is deterministic:
the same input writes the same bytes.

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
  `7263fcfbdc1a7566ab3497217b1ac2ff` unless the math renderer or sheet changes on purpose, in which
  case update both the asset and this line.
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
- Text is plain `<text>` in Libertinus Serif. Write Unicode symbols directly; no TeX tool is invoked.

## Layout

- `src/canvas.rs` — `Canvas`, primitives, groups, clip paths, text, `Label`, save.
- `src/style.rs` — the frozen style table and the palette.
- `src/annotate.rs` — arrowheads, load arrows, dimensions, supports, symmetry lines, leaders.
- `src/geom.rs` — geometry helpers; `src/lib.rs` — the public surface.
- `src/math.rs` — the LaTeX-subset typesetter; `examples/math_sheet.rs` regenerates `assets/math-sheet.svg`.
- `assets/style-sheet.{svg,png}` — visual reference; `examples/style_sheet.rs` regenerates it.

## Release

- `CHANGELOG.md` follows Keep a Changelog; the `Cargo.toml` version is the published one.
- `cargo package --list` shows the crate sources, README, license, and changelog; the style-sheet
  assets are development references and stay excluded. `cargo package` must build and verify the
  package.
- Publishing is Dorival's step.
