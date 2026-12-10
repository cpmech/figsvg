# Changelog

All notable changes to this project are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.1.1] - 2026-12-10

### Fixed

- Uppercase Greek letters are typeset upright, like operators, instead of italic.
- A space that terminates a Greek or ordinary symbol command before a letter or digit (as in
  `\Delta s`) is consumed instead of emitted as word spacing.

## [1.1.0] - 2026-12-08

### Added

- `Canvas::rounded_rect`, which falls back to `rect` when the radius is zero or exceeds half the
  shorter side.
- `annotate::arrow_polyline`, an arrowhead placed along the last non-coincident segment of a
  polyline.
- `math::label_aligned`, the LaTeX-subset typesetter with a caller-chosen `Anchor`.
- `Color::lerp` and `Color::tint`, plus the `TERRACOTTA_TINT`, `STEEL_BLUE_TINT`, `PLUM_TINT` and
  `GRAY_TINT` constants for shaded regions.

## [1.0.0] - 2026-12-01

### Added

- `Canvas`, a transparent SVG page with a view box, deterministic element order, XML escaping,
  finite-input guards, and `finish`/`save` output.
- Drawing primitives: lines, polylines, rectangles, circles, arbitrary SVG paths (including
  curves), filled and unfilled polygons, plain text in Libertinus Serif, and labels placed by
  width, height, and depth.
- The frozen style table: `HAIRLINE_PX`, `MEDIUM_PX`, `HEAVY_PX`, `CURVE_PX`, `LABEL_PX`,
  `PANEL_LETTER_PX`, `ARROW_LENGTH_PX`, `ARROW_HALF_WIDTH_PX`, `HATCH_SPACING_PX`,
  `HATCH_ANGLE_DEG`, `ROLLER_RADIUS_PX`, `SYMMETRY_DASH`, `MARGIN_PX`, `DIM_OFFSET_PX`, and
  `DIM_EXTENSION_PX`.
- The `Color` palette: `TERRACOTTA`, `STEEL_BLUE`, `PLUM`, `GRAY_MID`, and `GRAY_LIGHT`, plus the
  `Color::BLACK` and `Color::WHITE` constants and the `Stroke` builders.
- The annotation layer: filled arrowheads, load arrows, horizontal and vertical dimensions,
  fixed and roller supports, leaders, and symmetry lines.
- Groups with optional translation, rotation, and uniform scale; clip paths through
  `clip_circle` and `clip_rect`; and nested groups that close in reverse order.
- Plain-text labels: `Label` carries an SVG fragment with its advance width, height, and depth, and
  `Canvas::label` places it. Text is Libertinus Serif; Unicode symbols are written directly and no
  TeX tool is invoked.
- `figsvg::math` (`label` and `label_color`), a dependency-free LaTeX-subset typesetter for labels:
  Greek letters and symbols, scripts with baseline restoration, radicals, inline and standalone
  stacked fractions, upright `\mathrm` runs, and escaped literal text.
- Generated style-sheet and math-sheet visual references in `assets/`.
- The determinism guarantee: identical drawing commands produce byte-identical SVG, with no wall
  clock, no random identifiers, and no hash-order iteration in the output.
