# Changelog

All notable changes to this project are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Pure-Rust publication plotting in `figsvg::plot`: `Axes`, multi-panel `Figure` (grids, spanning
  cells, super-title, automatic panel letters), `LinePlot` (lines, dashes, markers, hollow markers,
  scatter), `FillBetween` (shaded bands with crossing interpolation), `RefLine` (`hline`, `vline`,
  `cross`, `ray`), `BarPlot` (vertical, horizontal, stacked, grouped, error bars, value labels),
  `Histogram` (`Bar`, `BarStacked`, `Step`, `StepFilled`, auto Freedman-Diaconis/Sturges bins,
  density normalization), `Colormap` (`Viridis`, `Cividis`, `Inferno`, `RdBu`, `CoolWarm`,
  `Terrain`, `Greys`, `Custom`), 2D `ContourPlot` (rectilinear grids + unstructured triangulations,
  Sutherland-Hodgman iso-band clipping, chained iso-lines, highlighted selected level, inline
  labels, mesh overlay, vertical colorbar), `SlopeIcon` (linear & log-log slope triangles),
  `InsetSpec` (magnified zoom insets with corner connectors), nice ticks (`Linear`, `Log10` with
  sub-decade labels, `MultipleOfPi`, custom), and `Legend` (`Best` least-overlap placement,
  corners, outside top/bottom/right, multi-column).
- Technical diagram helpers in `figsvg::diagram`: 2D polygonal/FEM mesh rendering (`draw_mesh_2d`,
  `draw_mesh_2d_data`, `MeshStyle`) with boundary edge emphasis and node/cell IDs, plus flowchart
  primitives (`flow_node`, `flow_arrow`, `flow_connect`, `flow_group_box`, `FlowShape`,
  `FlowStyle`).
- Zero-dependency declarative JSON/CSV spec renderer (`figsvg::spec`) and CLI binary
  (`src/bin/figsvg.rs` with `render`, `plot`, and `schema` subcommands) for agents and pipelines.
- `Canvas` enhancements: `PathBuilder`, `ellipse`, `arc`, `marker`, `set_background`, `rich_text`
  (automatic inline `$...$` math typesetting), and `rich_text_rotated`.
- `style` enhancements: `Fill` (solid and translucent opacity), `LineStyle` (`Solid`, `Dashed`,
  `Dotted`, `DashDot`, custom dash patterns), `Stroke::none`/`curve`/`with_style`/`with_opacity`,
  `Marker`/`MarkerStyle`, `Color::parse`, and the 7-color publication `PALETTE` (`FOREST`, `OCHRE`,
  `SLATE`, `CRIMSON`).
- `geom` additions: `Rect`, `linspace`, and `sample_grid`.
- `math` additions: approximate Libertinus Serif width estimators (`estimate_text_width`,
  `estimate_math_width`, `estimate_rich_width`), inline `$...$` rich-text rendering, combining
  accents (`\hat`, `\bar`, `\tilde`, `\dot`), and additional operators/symbols.
- Visual showcase examples: `examples/plot_sheet.rs`, `examples/bar_hist_sheet.rs`,
  `examples/contour_sheet.rs`, and `examples/diagram_sheet.rs`.

### Changed

- `Canvas` filled primitives now take `Option<Fill>` instead of `Option<Color>` (use
  `color.fill()` or `color.fill_alpha(alpha)`), and `Stroke` uses `LineStyle` + `opacity`.
- Enforced `#![forbid(unsafe_code)]` at the crate root.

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
