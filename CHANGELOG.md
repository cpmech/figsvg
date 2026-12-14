# Changelog

All notable changes to this project are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [2.3.0] - 2026-12-14

### Changed

- Opaque white page background (`Some(Color::WHITE)`) is now the default across `Canvas`, `Figure`,
  `Axes`, and `Axes3D` (pass `None` to `set_background` / `background` for a transparent SVG).
- Linear auto-ticks now select the nice 1–2–2.5–5 step whose aligned ticks inside `[min, max]`
  match the target count most closely, keeping label density consistent on unaligned ranges.

### Added

- `Axes::background(Option<Color>)` and `Axes3D::{background, finish, save}` for standalone page
  background control.
- `Surface3D::colormap(Colormap)` and `Surface3D::z_range(zmin, zmax)` for height-mapped 3D
  surfaces.
- `Axes3D::{box_aspect, show_box, labels, tick_font_size}` for normalized 3D display proportions
  and optional back-wall bounding boxes with grid lines, axis labels, and `z` ticks.
- `figsvg plot --bg` accepts `none` and `transparent` to emit a transparent page; the unset default
  is now white.

## [2.2.0] - 2026-12-12

### Added

- Pure-Rust orthographic 3D plotting in `figsvg::plot::surface3d`:
  - `Surface3D` for structured `(x[i][j], y[i][j], z[i][j])` and flat row-major parametric meshes
    with back-to-front painter sorting, two-sided Lambertian shading, optional wireframe/explicit
    facet strokes, automatic seam-fill strokes, and opacity control.
  - `Curve3D` for 3D polylines depth-sorted alongside surface facets.
  - `Triad3D` for 3D coordinate triad glyphs with arrowed axes, `figsvg::math` labels, and
    translucent rounded white pill backgrounds.
  - `Camera3D` right-handed orthographic projection `(elevation_deg, azimuth_deg, zoom)`.
  - `Axes3D` standalone 3D viewport and `Figure::{axes_3d, axes_3d_span}` for side-by-side 3D
    panels and mixed 2D/3D multi-panel figures.
  - Visual reference sheet `examples/surface3d_sheet.rs` (`assets/surface3d-sheet.svg`).

## [2.1.0] - 2026-12-12

### Added

- `Scale::Symlog { linthresh, linscale }` symmetrical-logarithmic axis scale with `Axes::x_scale`
  and `Axes::y_scale` builders, automatic symlog ticks, and visual-space auto-padding.
- `Colormap::YlOrRd` (9-stop ColorBrewer yellow-orange-red ramp) and `"ylorrd"` parser support.
- `ContourPlot::z_range(vmin, vmax)` for uniform contour bands and unified shared-colorbar ranges
  with bottom- and top-band out-of-range clamping.
- `ContourPlot::refine(k)` (grid bilinear and triangle barycentric subdivision, `1..=8`) so banded
  vector contours converge to Gouraud-shaded surfaces without densifying `show_mesh` wireframes.
- `ContourPlot::flat_cells(bool)` flat per-triangle shading option for compact vector fields.
- `Axes::vspan(x0, x1)` and `Axes::hspan(y0, y1)` returning `&mut Span` drawn beneath data series
  and participating in the legend.
- `TitleAlign::{Left, Center, Right}` with `Axes::title_align` and `Figure::title_align`.
- `LegendPos::{LowerCenter, UpperCenter, Fractional { u, v, anchor }}` and `BoxAnchor`.
- `\mathcal{A}`–`\mathcal{Z}` in `figsvg::math`, emitting `font-family="Libertinus Math"` on
  calligraphic capitals (including the eight BMP letterlike script code points and `>= U+1D400`
  runs, in both math and plain-text `rich_text` spans) and adding script-capital advance widths.
- `Marker::FilledCross` (`"X"`, `"filled_cross"`) and `LinePlot::zorder(i32)` stable draw ordering.
- `InsetSpec::connector_corners(Corner, Corner)` and `Corner::{LowerLeft, LowerRight, UpperLeft, UpperRight}`.

### Changed

- `Marker::parse("X")` now maps to `Marker::FilledCross` (previously `Marker::Cross`; `"x"` and
  `"cross"` remain `Marker::Cross`).
- `Scale` and `LegendPos` derive `PartialEq` without `Eq` because `Scale::Symlog` and
  `LegendPos::Fractional` carry `f64` payloads.

## [2.0.0] - 2026-12-11

### Added

- Pure-Rust publication plotting in `figsvg::plot`:
  - `Axes` with linear and base-10 log scales (including log-scale bars and histograms), secondary
    right-hand y-axes (`twinx`), colored/padded axis labels, rotated tick labels, step-aware
    numeric tick formatting (preventing label collisions on small or large-offset ranges),
    custom/pi/step ticks, normalized explicit limits (swapping `min > max` and expanding
    `min == max` symmetrically), thin continuous default grids, open/full/origin/none frames,
    `PlotText` (rotated and custom-boxed callouts), `PlotArrow`, and `DataMap` overlays.
  - Multi-panel `Figure` with uniform grids, `GridSpec`-style cell spans, super-title, automatic
    `(a)`/`(b)` panel letters, `align_labels`, `share_x`/`share_y` (unifying single-cell panels
    sharing one `Scale` per column/row, adopting the union of explicit limits when set, and leaving
    mixed-scale or solo groups independent), and `shared_colorbar` (adopting the first explicit
    level list in panel order across all panels, or unifying auto levels across z ranges).
  - Series types: `LinePlot` (lines, dashes, markers, hollow markers, scatter, `twinx`, `stop_clip`),
    `FillBetween` (shaded bands with crossing interpolation), `RefLine` (`hline`, `vline`, `cross`,
    `ray`), `BarPlot` (vertical, horizontal, stacked, grouped, error bars, value labels),
    `Histogram` (`Bar`, `BarStacked`, `Step`, `StepFilled`, auto Freedman-Diaconis/Sturges bins,
    density normalization), `DataShape`/`CurveSeg` (data-space polygons, polycurves, circles,
    rectangles, arcs, grids, and 2D meshes via `Axes::add_shape` and helpers), `SlopeIcon` (linear
    and log-log slope triangles with fractional `length` and pixel `length_px`), `InsetSpec`
    (magnified zoom insets with corner connectors), and `Legend` (`Best` least-overlap placement,
    corners, outside top/bottom/right, multi-column).
  - 2D `ContourPlot` (rectilinear grids + unstructured triangulations, Sutherland-Hodgman iso-band
    clipping, chained iso-lines, single-level isolines, constant scalar field rendering as one
    mid-colormap band with a single centered colorbar label, highlighted selected level, inline
    labels, mesh overlay, explicit band colors, `ColorbarPos` on all four sides, value-linear
    band/tick spacing and midpoint color sampling for non-uniform explicit levels, step-aware and
    explicit scientific/decimal colorbar formatting) and `Colormap` (`Viridis`, `Cividis`,
    `Inferno`, `RdBu`, `CoolWarm`, `Terrain`, `Greys`, `Blues`, `Custom`).
- Technical diagram helpers in `figsvg::diagram`: 2D polygonal/FEM mesh rendering (`draw_mesh_2d`,
  `draw_mesh_2d_data`, `MeshStyle` with `node_radius`, `node_color`, and `id_font_size` builders)
  with boundary edge emphasis and node/cell IDs, plus flowchart primitives (`flow_node`,
  `flow_arrow`, `flow_connect`, `flow_group_box`, `FlowShape`, `FlowStyle`).
- Zero-dependency RFC 8259 JSON figure renderer (`figsvg::spec::render_json` with no filesystem
  I/O, `render_json_with_base` for optional CSV paths, RFC 4180 CSV parser with UTF-8 BOM and
  quoted-field support) and CLI binary (`src/bin/figsvg.rs` with `render`, `plot`, and `schema`
  subcommands).
- `Canvas` enhancements: `PathBuilder`, `ellipse`, `arc`, `marker`, `set_background`, `rich_text`
  (automatic inline `$...$` math typesetting), `rich_text_rotated`, and XML 1.0 control-character
  stripping.
- `style` enhancements: `Fill` (solid and translucent opacity), `LineStyle` (`Solid`, `Dashed`,
  `Dotted`, `DashDot`, custom dash patterns), `Stroke::none`/`curve`/`with_style`/`with_opacity`,
  `Marker`/`MarkerStyle`, `Color::parse`, `FOREST_TINT`, and the 7-color publication `PALETTE`
  (`FOREST`, `OCHRE`, `SLATE`, `CRIMSON`).
- `geom` additions: `Rect`, `linspace`, and `sample_grid`.
- `math` additions: approximate Libertinus Serif width estimators (`estimate_text_width`,
  `estimate_math_width`, `estimate_rich_width`), inline `$...$` rich-text rendering, accents
  (`\hat`, `\bar`, `\tilde`, `\dot`), `\mathbf`, `\bm`, `\boldsymbol`, `\text`, `\mathbb`,
  `\underline`, spacing (`\,`, `\;`, `\:`, `\quad`), math operators (`\sin`, `\cos`, `\tan`, `\ln`,
  `\log`, `\exp`, `\min`, `\max`, `\det`, `\tr`), and nesting-depth protection.
- Visual showcase examples: `examples/plot_sheet.rs`, `examples/bar_hist_sheet.rs`,
  `examples/contour_sheet.rs`, and `examples/diagram_sheet.rs`.

### Changed

- `Canvas` filled primitives now take `Option<Fill>` instead of `Option<Color>` (use
  `color.fill()` or `color.fill_alpha(alpha)`), and `Stroke` uses `LineStyle` + `opacity`.
- `Legend` struct fields are now crate-private; configure legends via their builder methods.
- Thin continuous light-gray grid lines are the default major grid style.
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
