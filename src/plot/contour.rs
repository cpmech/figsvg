//! Clean-room 2D contour plots for rectilinear grids and triangulated FEM meshes.
//!
//! Rectilinear grid cells are decomposed into four triangles around each cell's bilinear
//! midpoint, eliminating saddle ambiguity and letting both rectilinear grids and arbitrary
//! triangulated meshes share one watertight triangle iso-band clipper and iso-line chainer.

use std::collections::BTreeMap;

use crate::canvas::{Anchor, Canvas, PathBuilder};
use crate::geom::{Pt, Rect};
use crate::math::estimate_rich_width;
use crate::plot::axes::DataMap;
use crate::plot::colormap::Colormap;
use crate::style::{Color, LineStyle, StrError, Stroke, CURVE_PX, GRAY_MID, HAIRLINE_PX, LABEL_PX, MEDIUM_PX, TICK_PX};

/// Placement of a [`ContourPlot`] or shared [`Figure`](crate::Figure) colorbar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorbarPos {
    /// Vertical colorbar to the right of the plot (default).
    #[default]
    Right,
    /// Horizontal colorbar below the plot.
    Bottom,
    /// Horizontal colorbar above the plot.
    Top,
    /// Vertical colorbar to the left of the plot.
    Left,
}

impl ColorbarPos {
    /// Parses a colorbar position name (`"right"`, `"bottom"`, `"top"`, `"left"`).
    ///
    /// # Errors
    ///
    /// Returns a static message if the position name is unknown.
    pub fn parse(spec: &str) -> Result<Self, StrError> {
        match spec.trim().to_ascii_lowercase().as_str() {
            "right" => Ok(Self::Right),
            "bottom" => Ok(Self::Bottom),
            "top" => Ok(Self::Top),
            "left" => Ok(Self::Left),
            _ => Err("unknown colorbar position"),
        }
    }
}

/// Source scalar field geometry for a [`ContourPlot`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ContourSource {
    /// Rectilinear grid: `zs` is row-major of length `ys.len() * xs.len()`.
    Grid { xs: Vec<f64>, ys: Vec<f64>, zs: Vec<f64> },
    /// Unstructured triangulation: vertex coordinates `(xs, ys)`, scalar values `zs`, and triangles.
    Tri {
        xs: Vec<f64>,
        ys: Vec<f64>,
        zs: Vec<f64>,
        triangles: Vec<[usize; 3]>,
    },
}

/// A 2D scalar-field contour plot with optional filled bands, contour lines, highlighted
/// selected level, inline labels, triangulation wireframe, and colorbar.
#[derive(Clone, Debug, PartialEq)]
pub struct ContourPlot {
    pub(crate) source: ContourSource,
    pub(crate) levels: Vec<f64>,
    pub(crate) num_levels: usize,
    pub(crate) colormap: Colormap,
    pub(crate) colors: Vec<Color>,
    pub(crate) filled: bool,
    pub(crate) fill_alpha: f64,
    pub(crate) lines: bool,
    pub(crate) line_stroke: Stroke,
    pub(crate) inline_labels: bool,
    pub(crate) label_font_size: f64,
    pub(crate) selected_level: Option<f64>,
    pub(crate) selected_stroke: Stroke,
    pub(crate) colorbar: bool,
    pub(crate) colorbar_pos: ColorbarPos,
    pub(crate) colorbar_label: String,
    pub(crate) colorbar_decimals: Option<usize>,
    pub(crate) colorbar_scientific: bool,
    pub(crate) show_mesh: bool,
    pub(crate) mesh_stroke: Stroke,
    pub(crate) z_range: Option<(f64, f64)>,
    pub(crate) refine_factor: usize,
    pub(crate) flat_cells: bool,
}

impl ContourPlot {
    /// Creates a contour plot on a rectilinear grid `(xs, ys)` with row-major `zs[iy * nx + ix]`.
    pub fn from_grid(xs: &[f64], ys: &[f64], zs: &[f64]) -> Self {
        Self::with_source(ContourSource::Grid {
            xs: xs.to_vec(),
            ys: ys.to_vec(),
            zs: zs.to_vec(),
        })
    }

    /// Creates a contour plot on an unstructured triangulation `(xs, ys, zs, triangles)`.
    pub fn from_tri(xs: &[f64], ys: &[f64], zs: &[f64], triangles: &[[usize; 3]]) -> Self {
        Self::with_source(ContourSource::Tri {
            xs: xs.to_vec(),
            ys: ys.to_vec(),
            zs: zs.to_vec(),
            triangles: triangles.to_vec(),
        })
    }

    fn with_source(source: ContourSource) -> Self {
        Self {
            source,
            levels: Vec::new(),
            num_levels: 10,
            colormap: Colormap::CoolWarm,
            colors: Vec::new(),
            filled: true,
            fill_alpha: 1.0,
            lines: true,
            line_stroke: Stroke::hairline().with_color(Color::BLACK).with_width(0.65),
            inline_labels: false,
            label_font_size: 8.0,
            selected_level: None,
            selected_stroke: Stroke::curve(Color::BLACK).with_width(CURVE_PX),
            colorbar: true,
            colorbar_pos: ColorbarPos::Right,
            colorbar_label: String::new(),
            colorbar_decimals: None,
            colorbar_scientific: false,
            show_mesh: false,
            mesh_stroke: Stroke::hairline().with_color(GRAY_MID).with_width(0.45),
            z_range: None,
            refine_factor: 1,
            flat_cells: false,
        }
    }

    /// Sets explicit contour levels (sorted and deduplicated automatically at render time).
    pub fn levels(&mut self, levels: &[f64]) -> &mut Self {
        self.levels = levels.to_vec();
        self
    }

    /// Sets the target number of automatic contour levels (default `10`).
    pub fn num_levels(&mut self, count: usize) -> &mut Self {
        self.num_levels = count.clamp(2, 40);
        self
    }

    /// Sets an explicit scalar range `[vmin, vmax]` for uniform contour bands and colorbars.
    ///
    /// Non-finite inputs or `vmax <= vmin` are ignored.
    pub fn z_range(&mut self, vmin: f64, vmax: f64) -> &mut Self {
        if vmin.is_finite() && vmax.is_finite() && vmax > vmin {
            self.z_range = Some((vmin, vmax));
        }
        self
    }

    /// Subdivides each grid cell or triangle by `k` along each edge (clamped to `1..=8`, default `1`).
    ///
    /// The banded vector render of the refined piecewise-linear interpolant converges to a
    /// Gouraud-shaded surface with color error `O(1/k)` without inventing new curvature.
    /// Triangulation wireframes drawn by [`Self::show_mesh`] keep the original unrefined edges.
    pub fn refine(&mut self, k: usize) -> &mut Self {
        self.refine_factor = k.clamp(1, 8);
        self
    }

    /// Fills each triangle with a single flat color sampled at its mean scalar value when `true`.
    ///
    /// Skips iso-band clipping and iso-lines, trading band smoothness for smaller SVG size.
    pub fn flat_cells(&mut self, flag: bool) -> &mut Self {
        self.flat_cells = flag;
        self
    }

    /// Sets the colormap used for filled bands and colorbar.
    pub fn colormap(&mut self, cmap: Colormap) -> &mut Self {
        self.colormap = cmap;
        self
    }

    /// Sets explicit discrete band colors (overrides `colormap` when non-empty).
    pub fn colors(&mut self, colors: &[Color]) -> &mut Self {
        self.colors = colors.to_vec();
        self
    }

    /// Enables or disables filled iso-bands (default `true`).
    ///
    /// A constant field has no isolines: with `filled(false)` it renders nothing, while
    /// `filled(true)` fills the whole data domain with one band.
    pub fn filled(&mut self, flag: bool) -> &mut Self {
        self.filled = flag;
        self
    }

    /// Sets the opacity of filled iso-bands in `[0, 1]`.
    pub fn fill_alpha(&mut self, alpha: f64) -> &mut Self {
        if alpha.is_finite() {
            self.fill_alpha = alpha.clamp(0.0, 1.0);
        }
        self
    }

    /// Enables or disables iso-contour lines (default `true`).
    pub fn lines(&mut self, flag: bool) -> &mut Self {
        self.lines = flag;
        self
    }

    /// Sets the stroke for regular iso-contour lines.
    pub fn line_stroke(&mut self, stroke: Stroke) -> &mut Self {
        self.line_stroke = stroke;
        self
    }

    /// Sets the color of regular iso-contour lines.
    pub fn line_color(&mut self, color: Color) -> &mut Self {
        self.line_stroke = self.line_stroke.with_color(color);
        self
    }

    /// Sets the dash style of regular iso-contour lines.
    pub fn line_style(&mut self, style: LineStyle) -> &mut Self {
        self.line_stroke = self.line_stroke.with_style(style);
        self
    }

    /// Sets the width of regular iso-contour lines in pixels.
    pub fn line_width(&mut self, width_px: f64) -> &mut Self {
        if width_px.is_finite() && width_px >= 0.0 {
            self.line_stroke = self.line_stroke.with_width(width_px);
        }
        self
    }

    /// Sets the opacity of regular iso-contour lines in `[0, 1]`.
    pub fn line_alpha(&mut self, alpha: f64) -> &mut Self {
        self.line_stroke = self.line_stroke.with_opacity(alpha);
        self
    }

    /// Enables or disables inline level labels along contour lines (default `false`).
    pub fn inline_labels(&mut self, flag: bool) -> &mut Self {
        self.inline_labels = flag;
        self
    }

    /// Sets the font size in pixels for inline contour labels (default `8.0`).
    pub fn label_font_size(&mut self, size_px: f64) -> &mut Self {
        if size_px.is_finite() && size_px > 0.0 {
            self.label_font_size = size_px;
        }
        self
    }

    /// Highlights a specific contour level (for example `0.0` for a yield surface `f = 0`).
    pub fn selected_level(&mut self, level: f64) -> &mut Self {
        self.selected_level = level.is_finite().then_some(level);
        self
    }

    /// Sets the stroke used to draw the highlighted [`selected_level`](Self::selected_level).
    pub fn selected_stroke(&mut self, stroke: Stroke) -> &mut Self {
        self.selected_stroke = stroke;
        self
    }

    /// Sets the color and width of the highlighted selected level.
    pub fn selected_style(&mut self, color: Color, width_px: f64, style: LineStyle) -> &mut Self {
        self.selected_stroke = Stroke::curve(color).with_width(width_px).with_style(style);
        self
    }

    /// Enables or disables the colorbar alongside the plot (default `true` when `filled`).
    pub fn colorbar(&mut self, flag: bool) -> &mut Self {
        self.colorbar = flag;
        self
    }

    /// Sets the label drawn beside the colorbar (supports inline `$...$` math).
    pub fn colorbar_label(&mut self, label: &str) -> &mut Self {
        self.colorbar_label = label.to_string();
        self
    }

    /// Sets the placement of the colorbar (`Right`, `Bottom`, `Top`, `Left`).
    pub fn colorbar_pos(&mut self, pos: ColorbarPos) -> &mut Self {
        self.colorbar_pos = pos;
        self
    }

    /// Fixes the number of decimal places shown on colorbar tick labels.
    pub fn colorbar_decimals(&mut self, decimals: usize) -> &mut Self {
        self.colorbar_decimals = Some(decimals.min(6));
        self
    }

    /// Formats colorbar tick labels in scientific notation (e.g. `1.2 × 10^{-3}`) when `true`.
    pub fn colorbar_scientific(&mut self, flag: bool) -> &mut Self {
        self.colorbar_scientific = flag;
        self
    }

    /// Draws the triangulation edges over the contour (for `from_tri` meshes).
    pub fn show_mesh(&mut self, flag: bool) -> &mut Self {
        self.show_mesh = flag;
        self
    }

    /// Sets the stroke for triangulation mesh edges.
    pub fn mesh_stroke(&mut self, stroke: Stroke) -> &mut Self {
        self.mesh_stroke = stroke;
        self
    }

    /// Returns the spatial `(xmin, xmax, ymin, ymax)` data bounds of this contour field.
    pub(crate) fn xy_bounds(&self) -> Option<(f64, f64, f64, f64)> {
        let (xs, ys) = match &self.source {
            ContourSource::Grid { xs, ys, .. } | ContourSource::Tri { xs, ys, .. } => (xs, ys),
        };
        let mut xlo = f64::INFINITY;
        let mut xhi = f64::NEG_INFINITY;
        let mut ylo = f64::INFINITY;
        let mut yhi = f64::NEG_INFINITY;
        for &x in xs {
            if x.is_finite() {
                xlo = xlo.min(x);
                xhi = xhi.max(x);
            }
        }
        for &y in ys {
            if y.is_finite() {
                ylo = ylo.min(y);
                yhi = yhi.max(y);
            }
        }
        if xlo.is_finite() && xhi.is_finite() && ylo.is_finite() && yhi.is_finite() {
            Some((xlo, xhi, ylo, yhi))
        } else {
            None
        }
    }

    /// Returns whether this contour needs a colorbar on the right of the plot.
    pub(crate) fn wants_colorbar(&self) -> bool {
        self.colorbar && self.filled
    }

    /// Estimates the margin pixel width/height required for the colorbar, ticks, and label.
    pub(crate) fn colorbar_margin_px(&self) -> f64 {
        self.colorbar_margin_for(self.colorbar_pos)
    }

    /// Estimates the margin pixel size required for a colorbar placed at `pos`.
    pub(crate) fn colorbar_margin_for(&self, pos: ColorbarPos) -> f64 {
        self.colorbar_margin_with_levels(pos, None)
    }

    /// Estimates the margin pixel size required for a colorbar placed at `pos` with optional shared levels.
    pub(crate) fn colorbar_margin_with_levels(&self, pos: ColorbarPos, override_levels: Option<&[f64]>) -> f64 {
        if !self.wants_colorbar() {
            return 0.0;
        }
        match pos {
            ColorbarPos::Right | ColorbarPos::Left => {
                let owned;
                let levels = match override_levels {
                    Some(l) => l,
                    None => {
                        owned = self.resolved_levels();
                        &owned
                    }
                };
                let span = match (levels.first(), levels.last()) {
                    (Some(&a), Some(&b)) => (b - a).abs(),
                    _ => 0.0,
                };
                let zero_tol = if span > 0.0 && span.is_finite() { span * 1e-9 } else { 0.0 };
                let max_tick_w = if levels.is_empty() && !self.has_explicit_levels() && self.is_constant_field() {
                    let mid = self.z_bounds().map_or(0.0, |(zlo, zhi)| 0.5 * (zlo + zhi));
                    self.format_cb_labels(&[mid], 0.0)
                        .iter()
                        .map(|label| estimate_rich_width(label, TICK_PX))
                        .fold(18.0_f64, f64::max)
                } else {
                    let labels = self.format_cb_labels(levels, zero_tol);
                    labels.iter().map(|label| estimate_rich_width(label, TICK_PX)).fold(18.0_f64, f64::max)
                };
                let label_w = if self.colorbar_label.is_empty() { 0.0 } else { LABEL_PX * 1.45 + 4.0 };
                // gap (7) + bar (9.5) + tick (3.5) + gap (3) + ticks + label
                7.0 + 9.5 + 6.5 + max_tick_w + label_w
            }
            ColorbarPos::Bottom | ColorbarPos::Top => {
                let label_h = if self.colorbar_label.is_empty() { 0.0 } else { LABEL_PX * 1.35 + 3.0 };
                // gap (8) + bar (9.5) + tick (3.5) + tick labels + label
                8.0 + 9.5 + 3.5 + TICK_PX * 1.35 + label_h
            }
        }
    }

    /// Returns whether `levels` are evenly spaced within floating-point tolerance.
    fn levels_are_uniform(levels: &[f64]) -> bool {
        let (Some(&lo), Some(&hi)) = (levels.first(), levels.last()) else {
            return false;
        };
        let span = (hi - lo).abs();
        span == 0.0 || levels.windows(2).all(|w| ((w[1] - w[0]) - (levels[1] - levels[0])).abs() <= span * 1e-9)
    }

    /// Resolves the fill color of iso-band `band` for the given `levels`.
    ///
    /// Colormap bands sample at the midpoint of the band's value interval, so the field and the
    /// colorbar share one value scale even when the levels are not evenly spaced. Explicit
    /// discrete `colors` keep the index-based selection.
    fn band_color(&self, band: usize, levels: &[f64]) -> Color {
        if !self.colors.is_empty() {
            return self.colors[band % self.colors.len()];
        }
        let (Some(&lo), Some(&hi)) = (levels.first(), levels.last()) else {
            return self.colormap.sample(0.5);
        };
        let (Some(&band_lo), Some(&band_hi)) = (levels.get(band), levels.get(band + 1)) else {
            return self.colormap.sample(0.5);
        };
        let span = hi - lo;
        let t = if span.abs() == 0.0 {
            0.5
        } else if Self::levels_are_uniform(levels) {
            // An even split gives the same midpoint fraction without rounding drift, keeping
            // evenly spaced output byte-identical.
            (band as f64 + 0.5) / (levels.len() - 1) as f64
        } else {
            (0.5 * (band_lo + band_hi) - lo) / span
        };
        self.colormap.sample(t)
    }

    /// Resolves the single fill color of a constant scalar field.
    fn constant_color(&self) -> Color {
        match self.colors.first() {
            Some(&color) => color,
            None => self.colormap.sample(0.5),
        }
    }

    /// Returns whether explicit levels were specified by the user.
    pub(crate) fn has_explicit_levels(&self) -> bool {
        !self.levels.is_empty()
    }

    /// Returns the finite `(z_min, z_max)` scalar bounds of this contour field.
    pub(crate) fn z_bounds(&self) -> Option<(f64, f64)> {
        let zs = match &self.source {
            ContourSource::Grid { zs, .. } | ContourSource::Tri { zs, .. } => zs,
        };
        let mut zlo = f64::INFINITY;
        let mut zhi = f64::NEG_INFINITY;
        for &z in zs {
            if z.is_finite() {
                zlo = zlo.min(z);
                zhi = zhi.max(z);
            }
        }
        if zlo.is_finite() && zhi.is_finite() {
            Some((zlo, zhi))
        } else {
            None
        }
    }

    /// Returns whether the finite scalar range is constant within the relative tolerance
    /// used to resolve automatic contour levels.
    fn is_constant_field(&self) -> bool {
        let Some((zlo, zhi)) = self.z_bounds() else {
            return false;
        };
        let scale = zlo.abs().max(zhi.abs());
        (zhi - zlo).abs() <= scale * 1e-12 || zhi <= zlo
    }

    /// Formats a batch of colorbar tick values honoring `colorbar_scientific` and `colorbar_decimals`.
    fn format_cb_labels(&self, values: &[f64], zero_tol: f64) -> Vec<String> {
        let clean: Vec<f64> = values.iter().map(|&v| if v.abs() <= zero_tol { 0.0 } else { v }).collect();
        if self.colorbar_scientific {
            let decimals = self.colorbar_decimals.unwrap_or(1);
            return clean.iter().map(|&v| format_cb_scientific(v, decimals)).collect();
        }
        if let Some(d) = self.colorbar_decimals {
            return clean
                .iter()
                .map(|&v| if v < 0.0 { format!("−{:.d$}", v.abs()) } else { format!("{v:.d$}") })
                .collect();
        }
        let scientific = step_aware_scientific(&clean);
        crate::plot::ticks::format_value_labels(&clean, scientific)
    }

    /// Returns the effective scalar range (`z_range` when set, otherwise the data `z_bounds`).
    fn effective_z_bounds(&self) -> Option<(f64, f64)> {
        self.z_range.or_else(|| self.z_bounds())
    }

    /// Computes shared contour levels across multiple contour panels (for [`Figure::shared_colorbar`](crate::Figure::shared_colorbar)).
    ///
    /// The first contour in panel order that sets explicit levels provides the shared list. Without
    /// explicit levels, the list is computed over the union of all effective scalar bounds (using
    /// uniform levels when any contour specifies [`Self::z_range`]).
    pub(crate) fn unified_levels(primary: &Self, all: &[&Self]) -> Vec<f64> {
        if let Some(contour) = all.iter().find(|c| c.has_explicit_levels()) {
            return contour.resolved_levels();
        }
        let any_z_range = all.iter().any(|c| c.z_range.is_some());
        let mut zlo = f64::INFINITY;
        let mut zhi = f64::NEG_INFINITY;
        for c in all {
            if let Some((a, b)) = c.effective_z_bounds() {
                zlo = zlo.min(a);
                zhi = zhi.max(b);
            }
        }
        if !zlo.is_finite() || !zhi.is_finite() || zhi <= zlo {
            return primary.resolved_levels();
        }
        if any_z_range {
            uniform_levels(zlo, zhi, primary.num_levels)
        } else {
            nice_levels(zlo, zhi, primary.num_levels)
        }
    }

    /// Resolves sorted, strictly increasing contour levels.
    pub(crate) fn resolved_levels(&self) -> Vec<f64> {
        if !self.levels.is_empty() {
            let mut lv: Vec<f64> = self.levels.iter().copied().filter(|v| v.is_finite()).collect();
            lv.sort_by(|a, b| a.total_cmp(b));
            if let (Some(&lo), Some(&hi)) = (lv.first(), lv.last()) {
                let span = (hi - lo).abs();
                let tol = if span > 0.0 { span * 1e-12 } else { lo.abs().max(1.0) * 1e-12 };
                lv.dedup_by(|a, b| (*a - *b).abs() <= tol);
            }
            return lv;
        }
        if let Some((vmin, vmax)) = self.z_range {
            return uniform_levels(vmin, vmax, self.num_levels);
        }
        let Some((zlo, zhi)) = self.z_bounds() else {
            return Vec::new();
        };
        let scale = zlo.abs().max(zhi.abs());
        if (zhi - zlo).abs() <= scale * 1e-12 || zhi <= zlo {
            return Vec::new();
        }
        nice_levels(zlo, zhi, self.num_levels)
    }

    /// Builds the unified list of triangles `(x, y, z)` representing this scalar field.
    fn triangles(&self) -> Vec<[Vert; 3]> {
        let k = self.refine_factor;
        match &self.source {
            ContourSource::Grid { xs, ys, zs } => {
                if k <= 1 {
                    return grid_to_triangles(xs, ys, zs);
                }
                let (rxs, rys, rzs) = refine_grid(xs, ys, zs, k);
                grid_to_triangles(&rxs, &rys, &rzs)
            }
            ContourSource::Tri { xs, ys, zs, triangles } => {
                let n = xs.len().min(ys.len()).min(zs.len());
                let cap = triangles.len().saturating_mul(k * k);
                let mut tris = Vec::with_capacity(cap);
                for &[i0, i1, i2] in triangles {
                    if i0 >= n || i1 >= n || i2 >= n {
                        continue;
                    }
                    let v0 = Vert {
                        x: xs[i0],
                        y: ys[i0],
                        z: zs[i0],
                    };
                    let v1 = Vert {
                        x: xs[i1],
                        y: ys[i1],
                        z: zs[i1],
                    };
                    let v2 = Vert {
                        x: xs[i2],
                        y: ys[i2],
                        z: zs[i2],
                    };
                    if v0.is_finite() && v1.is_finite() && v2.is_finite() {
                        if k <= 1 {
                            tris.push([v0, v1, v2]);
                        } else {
                            subdivide_triangle([v0, v1, v2], k, &mut tris);
                        }
                    }
                }
                tris
            }
        }
    }

    /// Fills the whole data domain with one band for a constant scalar field.
    fn render_constant_band(&self, canvas: &mut Canvas, map: &DataMap, tris: &[[Vert; 3]]) {
        let color = self.constant_color();
        let fill = Some(color.fill_alpha(self.fill_alpha));
        // A subtle matching micro-stroke eliminates SVG anti-aliasing seams between adjacent cells.
        let seam = Stroke::hairline().with_color(color).with_width(0.35).with_opacity(self.fill_alpha);
        let mut pb = PathBuilder::new();
        let mut has_poly = false;
        for tri in tris {
            let pts: Vec<Pt> = tri.iter().filter_map(|v| map.to_px(v.x, v.y)).collect();
            if pts.len() < 3 {
                continue;
            }
            pb.move_to(pts[0]);
            for &p in &pts[1..] {
                pb.line_to(p);
            }
            pb.close();
            has_poly = true;
        }
        if has_poly {
            canvas.path(&pb.finish(), &seam, fill);
        }
    }

    /// Draws a single-band colorbar and one centered tick label for a constant scalar field.
    fn render_constant_colorbar(&self, canvas: &mut Canvas, anchor_rect: Rect, pos: ColorbarPos, offset_px: f64) {
        let Some((zlo, zhi)) = self.z_bounds() else {
            return;
        };
        let mid = 0.5 * (zlo + zhi);
        let Some(label) = self.format_cb_labels(&[mid], 0.0).into_iter().next() else {
            return;
        };
        let color = self.constant_color();
        let tick_stroke = Stroke::hairline().with_width(HAIRLINE_PX * 1.3);

        match pos {
            ColorbarPos::Right => {
                let bar_x = anchor_rect.right() + 7.0 + offset_px;
                let bar_w = 9.5;
                let bar_y = anchor_rect.top();
                let bar_h = anchor_rect.height;
                canvas.rect(bar_x, bar_y, bar_w, bar_h, &Stroke::none(), Some(color.fill_alpha(self.fill_alpha)));
                canvas.rect(bar_x, bar_y, bar_w, bar_h, &Stroke::medium().with_width(MEDIUM_PX), None);

                let py = bar_y + bar_h * 0.5;
                let max_tick_w = estimate_rich_width(&label, TICK_PX);
                canvas.line([bar_x + bar_w, py], [bar_x + bar_w + 3.5, py], &tick_stroke);
                canvas.rich_text(
                    &label,
                    [bar_x + bar_w + 6.0, py + TICK_PX * 0.30],
                    TICK_PX,
                    Anchor::StartBaseline,
                    Color::BLACK,
                );

                if !self.colorbar_label.is_empty() {
                    let lx = bar_x + bar_w + 6.0 + max_tick_w + LABEL_PX * 1.1;
                    canvas.rich_text_rotated(
                        &self.colorbar_label,
                        [lx, bar_y + bar_h * 0.5],
                        -90.0,
                        LABEL_PX,
                        Anchor::MiddleBaseline,
                        Color::BLACK,
                    );
                }
            }
            ColorbarPos::Left => {
                let bar_w = 9.5;
                let bar_x = anchor_rect.left() - 7.0 - offset_px - bar_w;
                let bar_y = anchor_rect.top();
                let bar_h = anchor_rect.height;
                canvas.rect(bar_x, bar_y, bar_w, bar_h, &Stroke::none(), Some(color.fill_alpha(self.fill_alpha)));
                canvas.rect(bar_x, bar_y, bar_w, bar_h, &Stroke::medium().with_width(MEDIUM_PX), None);

                let py = bar_y + bar_h * 0.5;
                let max_tick_w = estimate_rich_width(&label, TICK_PX);
                canvas.line([bar_x, py], [bar_x - 3.5, py], &tick_stroke);
                canvas.rich_text(&label, [bar_x - 6.0, py + TICK_PX * 0.30], TICK_PX, Anchor::EndBaseline, Color::BLACK);

                if !self.colorbar_label.is_empty() {
                    let lx = bar_x - 6.0 - max_tick_w - LABEL_PX * 0.65;
                    canvas.rich_text_rotated(
                        &self.colorbar_label,
                        [lx, bar_y + bar_h * 0.5],
                        -90.0,
                        LABEL_PX,
                        Anchor::MiddleBaseline,
                        Color::BLACK,
                    );
                }
            }
            ColorbarPos::Bottom | ColorbarPos::Top => {
                let bar_h = 9.5;
                let bar_x = anchor_rect.left();
                let bar_w = anchor_rect.width;
                let is_bottom = pos == ColorbarPos::Bottom;
                let bar_y = if is_bottom {
                    anchor_rect.bottom() + 8.0 + offset_px
                } else {
                    anchor_rect.top() - 8.0 - offset_px - bar_h
                };
                canvas.rect(bar_x, bar_y, bar_w, bar_h, &Stroke::none(), Some(color.fill_alpha(self.fill_alpha)));
                canvas.rect(bar_x, bar_y, bar_w, bar_h, &Stroke::medium().with_width(MEDIUM_PX), None);

                let px = bar_x + bar_w * 0.5;
                if is_bottom {
                    canvas.line([px, bar_y + bar_h], [px, bar_y + bar_h + 3.5], &tick_stroke);
                    canvas.rich_text(
                        &label,
                        [px, bar_y + bar_h + 3.5 + TICK_PX * 1.02],
                        TICK_PX,
                        Anchor::MiddleBaseline,
                        Color::BLACK,
                    );
                } else {
                    canvas.line([px, bar_y], [px, bar_y - 3.5], &tick_stroke);
                    canvas.rich_text(&label, [px, bar_y - 5.5], TICK_PX, Anchor::MiddleBaseline, Color::BLACK);
                }

                if !self.colorbar_label.is_empty() {
                    let ly = if is_bottom {
                        bar_y + bar_h + 3.5 + TICK_PX * 1.35 + LABEL_PX * 0.95
                    } else {
                        bar_y - 6.0 - TICK_PX * 1.15 - LABEL_PX * 0.35
                    };
                    canvas.rich_text(
                        &self.colorbar_label,
                        [bar_x + bar_w * 0.5, ly],
                        LABEL_PX,
                        Anchor::MiddleBaseline,
                        Color::BLACK,
                    );
                }
            }
        }
    }

    /// Renders filled bands, mesh wireframe, contour lines, selected level, and inline labels inside the clipped plot region.
    pub(crate) fn render_field(&self, canvas: &mut Canvas, map: &DataMap, override_levels: Option<&[f64]>) {
        let owned;
        let levels = match override_levels {
            Some(l) => l,
            None => {
                owned = self.resolved_levels();
                &owned
            }
        };
        let tris = self.triangles();
        if tris.is_empty() {
            return;
        }

        // 1. Filled iso-bands (or flat per-triangle cells).
        if self.flat_cells {
            if self.filled {
                let (zlo, zhi) = if levels.len() >= 2 {
                    (levels[0], levels[levels.len() - 1])
                } else {
                    self.effective_z_bounds().unwrap_or((0.0, 1.0))
                };
                for tri in &tris {
                    let pts: Vec<Pt> = tri.iter().filter_map(|v| map.to_px(v.x, v.y)).collect();
                    if pts.len() == 3 {
                        let z_mean = (tri[0].z + tri[1].z + tri[2].z) / 3.0;
                        let t = if zhi > zlo {
                            ((z_mean - zlo) / (zhi - zlo)).clamp(0.0, 1.0)
                        } else {
                            0.5
                        };
                        let color = self.colormap.sample(t);
                        let fill = Some(color.fill_alpha(self.fill_alpha));
                        let seam = Stroke::hairline().with_color(color).with_width(0.35).with_opacity(self.fill_alpha);
                        canvas.polygon(&pts, &seam, fill);
                    }
                }
            }
        } else if self.filled && !self.has_explicit_levels() && levels.len() < 2 && self.is_constant_field() {
            self.render_constant_band(canvas, map, &tris);
        } else if self.filled && levels.len() >= 2 {
            let n_bands = levels.len() - 1;
            for band in 0..n_bands {
                let lo = levels[band];
                let hi = levels[band + 1];
                let color = self.band_color(band, levels);
                let fill = Some(color.fill_alpha(self.fill_alpha));
                // A subtle matching micro-stroke eliminates SVG anti-aliasing seams between adjacent cells.
                let seam = Stroke::hairline().with_color(color).with_width(0.35).with_opacity(self.fill_alpha);
                let is_bottom_band = band == 0;
                let is_top_band = band + 1 == n_bands;
                let mut pb = PathBuilder::new();
                let mut has_poly = false;
                for tri in &tris {
                    if let Some(poly) = clip_triangle_band(tri, lo, hi, is_bottom_band, is_top_band) {
                        let pts: Vec<Pt> = poly.iter().filter_map(|v| map.to_px(v.x, v.y)).collect();
                        if pts.len() >= 3 {
                            pb.move_to(pts[0]);
                            for &p in &pts[1..] {
                                pb.line_to(p);
                            }
                            pb.close();
                            has_poly = true;
                        }
                    }
                }
                if has_poly {
                    canvas.path(&pb.finish(), &seam, fill);
                }
            }
        }

        // 2. Optional triangulation mesh edges.
        if self.show_mesh {
            if let ContourSource::Tri { xs, ys, triangles, .. } = &self.source {
                let n = xs.len().min(ys.len());
                let mut edges: BTreeMap<(usize, usize), ()> = BTreeMap::new();
                for &[a, b, c] in triangles {
                    if a >= n || b >= n || c >= n {
                        continue;
                    }
                    for (u, v) in [(a, b), (b, c), (c, a)] {
                        let key = if u < v { (u, v) } else { (v, u) };
                        edges.insert(key, ());
                    }
                }
                for (u, v) in edges.keys() {
                    if let (Some(p0), Some(p1)) = (map.to_px(xs[*u], ys[*u]), map.to_px(xs[*v], ys[*v])) {
                        canvas.line(p0, p1, &self.mesh_stroke);
                    }
                }
            }
        }

        // 3. Iso-contour lines + optional inline labels (skipped in flat-cell mode).
        let mut label_anchors: Vec<(Pt, String)> = Vec::new();
        if self.lines && !self.flat_cells {
            let tol = contour_chain_tol(map);
            let level_labels = format_levels(levels, 0.0);
            for (level_idx, &level) in levels.iter().enumerate() {
                if self.selected_level.is_some_and(|sel| (sel - level).abs() < 1e-12) {
                    continue;
                }
                let chains = extract_isoline_chains(&tris, level, tol);
                let mut best_label_pt: Option<(f64, Pt)> = None;
                for chain in &chains {
                    let pts: Vec<Pt> = chain.iter().filter_map(|&[x, y]| map.to_px(x, y)).collect();
                    if pts.len() >= 2 {
                        canvas.polyline(&pts, &self.line_stroke);
                        if self.inline_labels {
                            let len = polyline_length(&pts);
                            if len >= 42.0 && best_label_pt.is_none_or(|(bl, _)| len > bl) {
                                if let Some(mid) = polyline_midpoint(&pts) {
                                    let padded = map.plot_rect().inset(14.0, 10.0, 14.0, 10.0);
                                    if padded.contains(mid) {
                                        best_label_pt = Some((len, mid));
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some((_, pt)) = best_label_pt {
                    if let Some(label) = level_labels.get(level_idx) {
                        label_anchors.push((pt, label.clone()));
                    }
                }
            }
        }

        // 4. Highlighted selected level (drawn on top of regular contour lines).
        if let Some(sel) = self.selected_level {
            let tol = contour_chain_tol(map);
            let chains = extract_isoline_chains(&tris, sel, tol);
            for chain in &chains {
                let pts: Vec<Pt> = chain.iter().filter_map(|&[x, y]| map.to_px(x, y)).collect();
                if pts.len() >= 2 {
                    canvas.polyline(&pts, &self.selected_stroke);
                }
            }
        }

        // 5. Inline level labels with clean white pill halos (spaced to avoid overlaps).
        if self.inline_labels {
            let mut placed: Vec<Pt> = Vec::new();
            for (pt, text) in label_anchors {
                if placed.iter().any(|&p| (p[0] - pt[0]).hypot(p[1] - pt[1]) < 24.0) {
                    continue;
                }
                let w = estimate_rich_width(&text, self.label_font_size) + 4.0;
                let h = self.label_font_size * 1.15;
                canvas.rounded_rect(
                    pt[0] - w * 0.5,
                    pt[1] - h * 0.5,
                    w,
                    h,
                    2.0,
                    &Stroke::none(),
                    Some(Color::WHITE.fill_alpha(0.88)),
                );
                canvas.rich_text(
                    &text,
                    [pt[0], pt[1] + self.label_font_size * 0.30],
                    self.label_font_size,
                    Anchor::MiddleBaseline,
                    Color::BLACK,
                );
                placed.push(pt);
            }
        }
    }

    /// Draws the colorbar adjacent to `anchor_rect` at `pos` with extra `offset_px` separation.
    pub(crate) fn render_colorbar_at(
        &self,
        canvas: &mut Canvas,
        anchor_rect: Rect,
        pos: ColorbarPos,
        offset_px: f64,
        override_levels: Option<&[f64]>,
    ) {
        if !self.wants_colorbar() {
            return;
        }
        let owned;
        let levels = match override_levels {
            Some(l) => l,
            None => {
                owned = self.resolved_levels();
                &owned
            }
        };
        if levels.len() < 2 {
            if levels.is_empty() && !self.has_explicit_levels() && self.is_constant_field() {
                self.render_constant_colorbar(canvas, anchor_rect, pos, offset_px);
            }
            return;
        }
        let lo = levels[0];
        let hi = levels[levels.len() - 1];
        let span = hi - lo;
        let span_abs = span.abs();
        let uniform = Self::levels_are_uniform(levels);
        // Adjacent bands overlap by a hairline only when their pixel heights are equal; on a
        // non-uniform value scale that overlap would distort the measured proportions.
        let seam_pad = if uniform { 0.3 } else { 0.0 };
        let fracs: Vec<f64> = levels
            .iter()
            .map(|&value| if span_abs > 0.0 { (value - lo) / span } else { 0.5 })
            .collect();
        let n_bands = levels.len() - 1;
        let tick_stroke = Stroke::hairline().with_width(HAIRLINE_PX * 1.3);

        match pos {
            ColorbarPos::Right => {
                let bar_x = anchor_rect.right() + 7.0 + offset_px;
                let bar_w = 9.5;
                let bar_y = anchor_rect.top();
                let bar_h = anchor_rect.height;

                for i in 0..n_bands {
                    let color = self.band_color(i, levels);
                    // Evenly spaced levels keep the equal-split arithmetic so reference outputs
                    // remain byte-identical; non-uniform levels map values onto the bar.
                    let (y_top, band_h) = if uniform {
                        let band_h = bar_h / n_bands as f64;
                        (bar_y + bar_h - (i + 1) as f64 * band_h, band_h)
                    } else {
                        let frac_lo = fracs[i];
                        let frac_hi = fracs[i + 1];
                        (bar_y + bar_h * (1.0 - frac_hi), bar_h * (frac_hi - frac_lo))
                    };
                    canvas.rect(
                        bar_x,
                        y_top,
                        bar_w,
                        band_h + seam_pad,
                        &Stroke::none(),
                        Some(color.fill_alpha(self.fill_alpha)),
                    );
                }
                canvas.rect(bar_x, bar_y, bar_w, bar_h, &Stroke::medium().with_width(MEDIUM_PX), None);

                let max_ticks = ((bar_h / 20.0).floor() as usize).clamp(2, levels.len());
                let stride = (levels.len().saturating_sub(1)).div_ceil(max_ticks.saturating_sub(1).max(1)).max(1);
                let mut drawn: Vec<(f64, f64)> = Vec::new();
                let mut last_tick_py: Option<f64> = None;

                for (i, &lv) in levels.iter().enumerate() {
                    let frac = if uniform { i as f64 / (levels.len() - 1) as f64 } else { fracs[i] };
                    let py = bar_y + bar_h * (1.0 - frac);
                    let is_top = i == levels.len() - 1;
                    if i != 0 && i % stride != 0 {
                        if !is_top {
                            continue;
                        }
                        if last_tick_py.is_some_and(|prev| (prev - py).abs() < 15.0) {
                            continue;
                        }
                    }
                    last_tick_py = Some(py);
                    drawn.push((lv, py));
                }

                let values: Vec<f64> = drawn.iter().map(|&(value, _)| value).collect();
                let labels = self.format_cb_labels(&values, span_abs * 1e-9);
                let mut max_tick_w = 0.0_f64;
                for (&(_, py), label) in drawn.iter().zip(&labels) {
                    canvas.line([bar_x + bar_w, py], [bar_x + bar_w + 3.5, py], &tick_stroke);
                    max_tick_w = max_tick_w.max(estimate_rich_width(label, TICK_PX));
                    canvas.rich_text(
                        label,
                        [bar_x + bar_w + 6.0, py + TICK_PX * 0.30],
                        TICK_PX,
                        Anchor::StartBaseline,
                        Color::BLACK,
                    );
                }

                if !self.colorbar_label.is_empty() {
                    let lx = bar_x + bar_w + 6.0 + max_tick_w + LABEL_PX * 1.1;
                    canvas.rich_text_rotated(
                        &self.colorbar_label,
                        [lx, bar_y + bar_h * 0.5],
                        -90.0,
                        LABEL_PX,
                        Anchor::MiddleBaseline,
                        Color::BLACK,
                    );
                }
            }
            ColorbarPos::Left => {
                let bar_w = 9.5;
                let bar_x = anchor_rect.left() - 7.0 - offset_px - bar_w;
                let bar_y = anchor_rect.top();
                let bar_h = anchor_rect.height;

                for i in 0..n_bands {
                    let color = self.band_color(i, levels);
                    // Evenly spaced levels keep the equal-split arithmetic so reference outputs
                    // remain byte-identical; non-uniform levels map values onto the bar.
                    let (y_top, band_h) = if uniform {
                        let band_h = bar_h / n_bands as f64;
                        (bar_y + bar_h - (i + 1) as f64 * band_h, band_h)
                    } else {
                        let frac_lo = fracs[i];
                        let frac_hi = fracs[i + 1];
                        (bar_y + bar_h * (1.0 - frac_hi), bar_h * (frac_hi - frac_lo))
                    };
                    canvas.rect(
                        bar_x,
                        y_top,
                        bar_w,
                        band_h + seam_pad,
                        &Stroke::none(),
                        Some(color.fill_alpha(self.fill_alpha)),
                    );
                }
                canvas.rect(bar_x, bar_y, bar_w, bar_h, &Stroke::medium().with_width(MEDIUM_PX), None);

                let max_ticks = ((bar_h / 20.0).floor() as usize).clamp(2, levels.len());
                let stride = (levels.len().saturating_sub(1)).div_ceil(max_ticks.saturating_sub(1).max(1)).max(1);
                let mut drawn: Vec<(f64, f64)> = Vec::new();

                for (i, &lv) in levels.iter().enumerate() {
                    if i != 0 && i % stride != 0 && i != levels.len() - 1 {
                        continue;
                    }
                    let frac = if uniform { i as f64 / (levels.len() - 1) as f64 } else { fracs[i] };
                    let py = bar_y + bar_h * (1.0 - frac);
                    drawn.push((lv, py));
                }

                let values: Vec<f64> = drawn.iter().map(|&(value, _)| value).collect();
                let labels = self.format_cb_labels(&values, span_abs * 1e-9);
                let mut max_tick_w = 0.0_f64;
                for (&(_, py), label) in drawn.iter().zip(&labels) {
                    canvas.line([bar_x, py], [bar_x - 3.5, py], &tick_stroke);
                    max_tick_w = max_tick_w.max(estimate_rich_width(label, TICK_PX));
                    canvas.rich_text(label, [bar_x - 6.0, py + TICK_PX * 0.30], TICK_PX, Anchor::EndBaseline, Color::BLACK);
                }

                if !self.colorbar_label.is_empty() {
                    let lx = bar_x - 6.0 - max_tick_w - LABEL_PX * 0.65;
                    canvas.rich_text_rotated(
                        &self.colorbar_label,
                        [lx, bar_y + bar_h * 0.5],
                        -90.0,
                        LABEL_PX,
                        Anchor::MiddleBaseline,
                        Color::BLACK,
                    );
                }
            }
            ColorbarPos::Bottom | ColorbarPos::Top => {
                let bar_h = 9.5;
                let bar_x = anchor_rect.left();
                let bar_w = anchor_rect.width;
                let is_bottom = pos == ColorbarPos::Bottom;
                let bar_y = if is_bottom {
                    anchor_rect.bottom() + 8.0 + offset_px
                } else {
                    anchor_rect.top() - 8.0 - offset_px - bar_h
                };
                for i in 0..n_bands {
                    let color = self.band_color(i, levels);
                    // Evenly spaced levels keep the equal-split arithmetic so reference outputs
                    // remain byte-identical; non-uniform levels map values onto the bar.
                    let (x_left, band_w) = if uniform {
                        let band_w = bar_w / n_bands as f64;
                        (bar_x + i as f64 * band_w, band_w)
                    } else {
                        let frac_lo = fracs[i];
                        let frac_hi = fracs[i + 1];
                        (bar_x + bar_w * frac_lo, bar_w * (frac_hi - frac_lo))
                    };
                    canvas.rect(
                        x_left,
                        bar_y,
                        band_w + seam_pad,
                        bar_h,
                        &Stroke::none(),
                        Some(color.fill_alpha(self.fill_alpha)),
                    );
                }
                canvas.rect(bar_x, bar_y, bar_w, bar_h, &Stroke::medium().with_width(MEDIUM_PX), None);

                let max_ticks = ((bar_w / 42.0).floor() as usize).clamp(2, levels.len());
                let stride = (levels.len().saturating_sub(1)).div_ceil(max_ticks.saturating_sub(1).max(1)).max(1);
                let mut drawn: Vec<(f64, f64)> = Vec::new();
                for (i, &lv) in levels.iter().enumerate() {
                    if i != 0 && i % stride != 0 && i != levels.len() - 1 {
                        continue;
                    }
                    let frac = if uniform { i as f64 / (levels.len() - 1) as f64 } else { fracs[i] };
                    let px = bar_x + bar_w * frac;
                    drawn.push((lv, px));
                }

                let values: Vec<f64> = drawn.iter().map(|&(value, _)| value).collect();
                let labels = self.format_cb_labels(&values, span_abs * 1e-9);
                for (&(_, px), label) in drawn.iter().zip(&labels) {
                    if is_bottom {
                        canvas.line([px, bar_y + bar_h], [px, bar_y + bar_h + 3.5], &tick_stroke);
                        canvas.rich_text(
                            label,
                            [px, bar_y + bar_h + 3.5 + TICK_PX * 1.02],
                            TICK_PX,
                            Anchor::MiddleBaseline,
                            Color::BLACK,
                        );
                    } else {
                        canvas.line([px, bar_y], [px, bar_y - 3.5], &tick_stroke);
                        canvas.rich_text(label, [px, bar_y - 5.5], TICK_PX, Anchor::MiddleBaseline, Color::BLACK);
                    }
                }

                if !self.colorbar_label.is_empty() {
                    let ly = if is_bottom {
                        bar_y + bar_h + 3.5 + TICK_PX * 1.35 + LABEL_PX * 0.95
                    } else {
                        bar_y - 6.0 - TICK_PX * 1.15 - LABEL_PX * 0.35
                    };
                    canvas.rich_text(
                        &self.colorbar_label,
                        [bar_x + bar_w * 0.5, ly],
                        LABEL_PX,
                        Anchor::MiddleBaseline,
                        Color::BLACK,
                    );
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Vert {
    x: f64,
    y: f64,
    z: f64,
}

impl Vert {
    fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

/// Generates `count` uniform contour levels spanning `[vmin, vmax]` with exact endpoints.
fn uniform_levels(vmin: f64, vmax: f64, count: usize) -> Vec<f64> {
    let n = count.max(2);
    let step = (vmax - vmin) / (n - 1) as f64;
    (0..n).map(|i| if i + 1 == n { vmax } else { vmin + i as f64 * step }).collect()
}

/// Decomposes a rectilinear grid into 4 triangles per cell around each cell's bilinear midpoint.
fn grid_to_triangles(xs: &[f64], ys: &[f64], zs: &[f64]) -> Vec<[Vert; 3]> {
    let nx = xs.len();
    let ny = ys.len();
    let Some(n_pts) = nx.checked_mul(ny) else {
        return Vec::new();
    };
    if nx < 2 || ny < 2 || zs.len() < n_pts {
        return Vec::new();
    }
    let Some(n_tris) = (nx - 1).checked_mul(ny - 1).and_then(|c| c.checked_mul(4)) else {
        return Vec::new();
    };
    let mut tris = Vec::with_capacity(n_tris);
    for iy in 0..(ny - 1) {
        let y0 = ys[iy];
        let y1 = ys[iy + 1];
        for ix in 0..(nx - 1) {
            let x0 = xs[ix];
            let x1 = xs[ix + 1];
            let z0 = zs[iy * nx + ix];
            let z1 = zs[iy * nx + ix + 1];
            let z2 = zs[(iy + 1) * nx + ix + 1];
            let z3 = zs[(iy + 1) * nx + ix];
            if ![x0, x1, y0, y1, z0, z1, z2, z3].iter().all(|v| v.is_finite()) {
                continue;
            }
            let v0 = Vert { x: x0, y: y0, z: z0 };
            let v1 = Vert { x: x1, y: y0, z: z1 };
            let v2 = Vert { x: x1, y: y1, z: z2 };
            let v3 = Vert { x: x0, y: y1, z: z3 };
            let vc = Vert {
                x: 0.5 * (x0 + x1),
                y: 0.5 * (y0 + y1),
                z: 0.25 * (z0 + z1 + z2 + z3),
            };
            tris.push([v0, v1, vc]);
            tris.push([v1, v2, vc]);
            tris.push([v2, v3, vc]);
            tris.push([v3, v0, vc]);
        }
    }
    tris
}

/// Refines a rectilinear grid by factor `k` per cell using bilinear interpolation.
fn refine_grid(xs: &[f64], ys: &[f64], zs: &[f64], k: usize) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let nx = xs.len();
    let ny = ys.len();
    if nx < 2 || ny < 2 || zs.len() < nx.saturating_mul(ny) {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let rnx = k * (nx - 1) + 1;
    let rny = k * (ny - 1) + 1;
    let mut rxs = Vec::with_capacity(rnx);
    for ix in 0..(nx - 1) {
        let x0 = xs[ix];
        let x1 = xs[ix + 1];
        for s in 0..k {
            rxs.push(x0 + (x1 - x0) * (s as f64 / k as f64));
        }
    }
    rxs.push(xs[nx - 1]);

    let mut rys = Vec::with_capacity(rny);
    for iy in 0..(ny - 1) {
        let y0 = ys[iy];
        let y1 = ys[iy + 1];
        for s in 0..k {
            rys.push(y0 + (y1 - y0) * (s as f64 / k as f64));
        }
    }
    rys.push(ys[ny - 1]);

    let mut rzs = vec![0.0; rnx * rny];
    for iy in 0..(ny - 1) {
        for ix in 0..(nx - 1) {
            let z00 = zs[iy * nx + ix];
            let z10 = zs[iy * nx + ix + 1];
            let z01 = zs[(iy + 1) * nx + ix];
            let z11 = zs[(iy + 1) * nx + ix + 1];
            let sy_end = if iy + 2 == ny { k + 1 } else { k };
            let sx_end = if ix + 2 == nx { k + 1 } else { k };
            for sy in 0..sy_end {
                let v = sy as f64 / k as f64;
                let riy = iy * k + sy;
                for sx in 0..sx_end {
                    let u = sx as f64 / k as f64;
                    let rix = ix * k + sx;
                    let z = match (sx == 0, sx == k, sy == 0, sy == k) {
                        (true, _, true, _) => z00,
                        (_, true, true, _) => z10,
                        (true, _, _, true) => z01,
                        (_, true, _, true) => z11,
                        (_, _, true, _) => (1.0 - u) * z00 + u * z10,
                        (_, _, _, true) => (1.0 - u) * z01 + u * z11,
                        (true, _, _, _) => (1.0 - v) * z00 + v * z01,
                        (_, true, _, _) => (1.0 - v) * z10 + v * z11,
                        _ => (1.0 - u) * (1.0 - v) * z00 + u * (1.0 - v) * z10 + (1.0 - u) * v * z01 + u * v * z11,
                    };
                    rzs[riy * rnx + rix] = z;
                }
            }
        }
    }
    (rxs, rys, rzs)
}

/// Subdivides `tri` into `k * k` congruent subtriangles by uniform barycentric interpolation.
fn subdivide_triangle(tri: [Vert; 3], k: usize, out: &mut Vec<[Vert; 3]>) {
    let [v0, v1, v2] = tri;
    let kf = k as f64;
    let pt = |i: usize, j: usize| -> Vert {
        let w1 = i as f64 / kf;
        let w2 = j as f64 / kf;
        let w0 = 1.0 - w1 - w2;
        Vert {
            x: w0 * v0.x + w1 * v1.x + w2 * v2.x,
            y: w0 * v0.y + w1 * v1.y + w2 * v2.y,
            z: w0 * v0.z + w1 * v1.z + w2 * v2.z,
        }
    };
    for i in 0..k {
        for j in 0..(k - i) {
            out.push([pt(i, j), pt(i + 1, j), pt(i, j + 1)]);
            if i + j + 1 < k {
                out.push([pt(i + 1, j), pt(i + 1, j + 1), pt(i, j + 1)]);
            }
        }
    }
}

/// Clips triangle `tri` to the scalar interval `lo <= z <= hi`, clamping out-of-range values
/// into the bottom band (`is_bottom_band`) or top band (`is_top_band`).
fn clip_triangle_band(tri: &[Vert; 3], lo: f64, hi: f64, is_bottom_band: bool, is_top_band: bool) -> Option<Vec<Vert>> {
    let zmin = tri[0].z.min(tri[1].z).min(tri[2].z);
    let zmax = tri[0].z.max(tri[1].z).max(tri[2].z);
    let flat_tol = (hi - lo).abs() * 1e-12;
    if (zmax - zmin).abs() <= flat_tol {
        let in_band = (zmin >= lo || is_bottom_band) && (zmin < hi || is_top_band);
        return in_band.then(|| tri.to_vec());
    }
    if (!is_bottom_band && zmax <= lo) || (!is_top_band && zmin >= hi) {
        return None;
    }
    let clipped_lo = if is_bottom_band {
        tri.to_vec()
    } else {
        let c = clip_poly_halfspace(tri, |v| v.z - lo);
        if c.len() < 3 {
            return None;
        }
        c
    };
    let clipped = if is_top_band {
        clipped_lo
    } else {
        clip_poly_halfspace(&clipped_lo, |v| hi - v.z)
    };
    if clipped.len() >= 3 {
        Some(clipped)
    } else {
        None
    }
}

fn clip_poly_halfspace(poly: &[Vert], dist: impl Fn(Vert) -> f64) -> Vec<Vert> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    let mut prev = poly[poly.len() - 1];
    let mut d_prev = dist(prev);
    for &curr in poly {
        let d_curr = dist(curr);
        let in_prev = d_prev >= 0.0;
        let in_curr = d_curr >= 0.0;
        if in_prev && in_curr {
            out.push(curr);
        } else if in_prev && !in_curr {
            out.push(interp_vert(prev, curr, d_prev, d_curr));
        } else if !in_prev && in_curr {
            out.push(interp_vert(prev, curr, d_prev, d_curr));
            out.push(curr);
        }
        prev = curr;
        d_prev = d_curr;
    }
    out
}

fn interp_vert(a: Vert, b: Vert, da: f64, db: f64) -> Vert {
    let denom = da - db;
    let t = if denom.abs() > 1e-30 { (da / denom).clamp(0.0, 1.0) } else { 0.5 };
    Vert {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
        z: a.z + (b.z - a.z) * t,
    }
}

/// Extracts and deterministically chains iso-contour segments `z == level` across `tris`.
fn extract_isoline_chains(tris: &[[Vert; 3]], level: f64, tol: f64) -> Vec<Vec<Pt>> {
    let inv_tol = if tol > 0.0 { 1.0 / tol } else { 1e6 };
    let key_of = |p: Pt| -> (i64, i64) { ((p[0] * inv_tol).round() as i64, (p[1] * inv_tol).round() as i64) };

    let mut pos: BTreeMap<(i64, i64), Pt> = BTreeMap::new();
    let mut adj: BTreeMap<(i64, i64), Vec<(i64, i64)>> = BTreeMap::new();

    let mut zmin = f64::INFINITY;
    let mut zmax = f64::NEG_INFINITY;
    let mut z_max_abs = level.abs();
    for tri in tris {
        for v in tri {
            zmin = zmin.min(v.z);
            zmax = zmax.max(v.z);
            z_max_abs = z_max_abs.max(v.z.abs());
        }
    }
    let z_span = if zmin.is_finite() && zmax.is_finite() {
        (zmax - zmin).abs()
    } else {
        0.0
    };
    let z_scale = if z_span > 0.0 && z_span.is_finite() {
        z_span.min(z_max_abs)
    } else {
        0.0
    };
    let eps = if z_scale > 0.0 { z_scale * 1e-12 } else { 1e-30 };

    for tri in tris {
        let mut crossings = [[0.0; 2]; 2];
        let mut count = 0;
        for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
            let mut da = a.z - level;
            let mut db = b.z - level;
            if da == 0.0 {
                da = eps;
            }
            if db == 0.0 {
                db = eps;
            }
            if (da > 0.0) != (db > 0.0) && count < 2 {
                let t = (da / (da - db)).clamp(0.0, 1.0);
                crossings[count] = [a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t];
                count += 1;
            }
        }
        if count == 2 {
            let ka = key_of(crossings[0]);
            let kb = key_of(crossings[1]);
            if ka != kb {
                pos.entry(ka).or_insert(crossings[0]);
                pos.entry(kb).or_insert(crossings[1]);
                adj.entry(ka).or_default().push(kb);
                adj.entry(kb).or_default().push(ka);
            }
        }
    }

    let keys: Vec<(i64, i64)> = adj.keys().copied().collect();
    let mut chains = Vec::new();

    let pop_edge = |adj: &mut BTreeMap<(i64, i64), Vec<(i64, i64)>>, cur: (i64, i64)| -> Option<(i64, i64)> {
        let next = adj.get_mut(&cur)?.pop()?;
        if let Some(back) = adj.get_mut(&next) {
            if let Some(p) = back.iter().position(|&e| e == cur) {
                back.swap_remove(p);
            }
        }
        Some(next)
    };

    // Trace open boundary paths first (degree 1).
    for &start in &keys {
        if adj.get(&start).is_none_or(|n| n.len() != 1) {
            continue;
        }
        let mut chain = Vec::new();
        if let Some(&pt) = pos.get(&start) {
            chain.push(pt);
        }
        let mut cur = start;
        while let Some(next) = pop_edge(&mut adj, cur) {
            if let Some(&pt) = pos.get(&next) {
                chain.push(pt);
            }
            cur = next;
        }
        if chain.len() >= 2 {
            chains.push(chain);
        }
    }

    // Trace closed loops.
    for &start in &keys {
        while adj.get(&start).is_some_and(|n| !n.is_empty()) {
            let mut chain = Vec::new();
            if let Some(&pt) = pos.get(&start) {
                chain.push(pt);
            }
            let mut cur = start;
            while let Some(next) = pop_edge(&mut adj, cur) {
                if let Some(&pt) = pos.get(&next) {
                    chain.push(pt);
                }
                cur = next;
                if cur == start {
                    break;
                }
            }
            if chain.len() >= 2 {
                chains.push(chain);
            }
        }
    }

    chains
}

fn contour_chain_tol(map: &DataMap) -> f64 {
    let (x0, x1) = map.xlim();
    let (y0, y1) = map.ylim();
    ((x1 - x0).abs().max((y1 - y0).abs()) * 1e-6).max(1e-12)
}

fn polyline_length(pts: &[Pt]) -> f64 {
    pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
}

fn polyline_midpoint(pts: &[Pt]) -> Option<Pt> {
    let total = polyline_length(pts);
    if total <= 0.0 || pts.len() < 2 {
        return None;
    }
    let half = total * 0.5;
    let mut acc = 0.0;
    for w in pts.windows(2) {
        let seg = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if acc + seg >= half && seg > 1e-12 {
            let t = (half - acc) / seg;
            return Some([w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t]);
        }
        acc += seg;
    }
    pts.get(pts.len() / 2).copied()
}

/// Computes clean nice-step contour levels covering `[zlo, zhi]`.
fn nice_levels(zlo: f64, zhi: f64, target: usize) -> Vec<f64> {
    let span = zhi - zlo;
    let raw = span / target.max(2) as f64;
    let exp = raw.log10().floor();
    let mag = 10.0_f64.powf(exp);
    let frac = raw / mag;
    let nice = if frac <= 1.25 {
        1.0
    } else if frac <= 2.25 {
        2.0
    } else if frac <= 3.25 {
        2.5
    } else if frac <= 7.0 {
        5.0
    } else {
        10.0
    };
    let step = nice * mag;
    let start = (zlo / step).floor() as i64;
    let end = (zhi / step).ceil() as i64;
    let mut out = Vec::new();
    for k in start..=end {
        let mut v = k as f64 * step;
        if v.abs() < step * 1e-9 {
            v = 0.0;
        }
        out.push(v);
    }
    out
}

/// Formats contour level values with step-aware precision and optional zero snapping.
fn format_levels(levels: &[f64], zero_tol: f64) -> Vec<String> {
    let cleaned: Vec<f64> = levels.iter().map(|&v| if v.abs() <= zero_tol { 0.0 } else { v }).collect();
    let scientific = step_aware_scientific(&cleaned);
    crate::plot::ticks::format_value_labels(&cleaned, scientific)
}

/// Returns whether the smallest positive adjacent step needs more than six fixed decimals.
fn step_aware_scientific(values: &[f64]) -> bool {
    let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mut step = f64::INFINITY;
    for pair in sorted.windows(2) {
        let diff = pair[1] - pair[0];
        if diff.is_finite() && diff > 0.0 {
            step = step.min(diff);
        }
    }
    step.is_finite() && step < 1e-6
}

/// Formats one colorbar value in inline math scientific notation exactly as configured today.
fn format_cb_scientific(value: f64, decimals: usize) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let negative = value < 0.0;
    let abs_v = value.abs();
    let mut exp = abs_v.log10().floor() as i32;
    let mut mantissa = abs_v / 10.0_f64.powi(exp);
    let step = 10.0_f64.powi(-(decimals as i32));
    if mantissa >= 10.0 - 0.5 * step {
        mantissa /= 10.0;
        exp += 1;
    }
    let sign = if negative { "−" } else { "" };
    format!("${sign}{mantissa:.decimals$}\\times 10^{{{exp}}}$")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::sample_grid;
    use crate::Axes;

    /// Returns the value of attribute `name` in an SVG opening tag.
    fn attr_value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
        let pattern = format!(" {name}=\"");
        let start = tag.find(&pattern)? + pattern.len();
        let rest = &tag[start..];
        let end = rest.find('"')?;
        Some(&rest[..end])
    }

    /// Returns the opening tags of every element named `name`.
    fn element_tags<'a>(svg: &'a str, name: &str) -> Vec<&'a str> {
        let open = format!("<{name} ");
        let mut tags = Vec::new();
        let mut offset = 0;
        while let Some(found) = svg[offset..].find(&open) {
            let start = offset + found;
            let Some(end) = svg[start..].find('>') else {
                break;
            };
            tags.push(&svg[start..start + end + 1]);
            offset = start + end + 1;
        }
        tags
    }

    /// Returns the inner content of every element named `name`.
    fn element_contents<'a>(svg: &'a str, name: &str) -> Vec<&'a str> {
        let open = format!("<{name} ");
        let close = format!("</{name}>");
        let mut contents = Vec::new();
        let mut offset = 0;
        while let Some(found) = svg[offset..].find(&open) {
            let start = offset + found;
            let Some(open_end) = svg[start..].find('>') else {
                break;
            };
            let body_start = start + open_end + 1;
            let Some(close_rel) = svg[body_start..].find(&close) else {
                break;
            };
            contents.push(&svg[body_start..body_start + close_rel]);
            offset = body_start + close_rel + close.len();
        }
        contents
    }

    /// Strips nested SVG tags so that text and `tspan` content can be read as one string.
    fn strip_tags(text: &str) -> String {
        let mut out = String::new();
        let mut in_tag = false;
        for ch in text.chars() {
            match ch {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => out.push(ch),
                _ => {}
            }
        }
        out
    }

    /// Returns a path's total absolute subpath area and the area of its point bounding box.
    fn path_area_metrics(d: &str) -> (f64, f64) {
        let mut tokens = d.split_whitespace();
        let mut current: Vec<Pt> = Vec::new();
        let mut area = 0.0;
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        while let Some(command) = tokens.next() {
            match command {
                "M" | "L" => {
                    let x = tokens.next().and_then(|token| token.parse::<f64>().ok());
                    let y = tokens.next().and_then(|token| token.parse::<f64>().ok());
                    let (Some(x), Some(y)) = (x, y) else {
                        continue;
                    };
                    if command == "M" && !current.is_empty() {
                        area += shoelace_area(&current);
                        current.clear();
                    }
                    current.push([x, y]);
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
                "Z" => {
                    area += shoelace_area(&current);
                    current.clear();
                }
                _ => {}
            }
        }
        if !current.is_empty() {
            area += shoelace_area(&current);
        }
        let bbox = if min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite() {
            (max_x - min_x) * (max_y - min_y)
        } else {
            0.0
        };
        (area, bbox)
    }

    /// Returns the absolute shoelace area of a closed polygon.
    fn shoelace_area(pts: &[Pt]) -> f64 {
        if pts.len() < 3 {
            return 0.0;
        }
        let mut twice = 0.0;
        for (i, &a) in pts.iter().enumerate() {
            let b = pts[(i + 1) % pts.len()];
            twice += a[0] * b[1] - b[0] * a[1];
        }
        (0.5 * twice).abs()
    }

    /// Parses a plain or inline-math scientific level label back into a number.
    fn parse_level_label(label: &str) -> f64 {
        let mut text = label.trim();
        let mut sign = 1.0;
        if let Some(rest) = text.strip_prefix('−') {
            sign = -1.0;
            text = rest;
        }
        if let Some(rest) = text.strip_prefix('$').and_then(|s| s.strip_suffix('$')) {
            text = rest;
        }
        if let Some(exp_text) = text.strip_prefix("10^{").and_then(|s| s.strip_suffix('}')) {
            return sign * 10.0_f64.powi(exp_text.parse::<i32>().unwrap());
        }
        if let Some((mantissa, exp_text)) = text.split_once(" \\times 10^{") {
            let exp_text = exp_text.strip_suffix('}').unwrap();
            let mantissa: f64 = mantissa.parse().unwrap();
            let exp: i32 = exp_text.parse().unwrap();
            return sign * mantissa * 10.0_f64.powi(exp);
        }
        sign * text.parse::<f64>().unwrap()
    }

    /// Samples a field, formats its resolved levels, and checks distinct, faithful labels.
    fn check_level_labels(offset: f64, scale: f64, x_coeff: f64, y_coeff: f64) -> (Vec<f64>, Vec<String>) {
        let (xs, ys, zs) = sample_grid(0.0, 1.0, 0.0, 1.0, 9, 9, |x, y| offset + scale * (x_coeff * x + y_coeff * y));
        let cp = ContourPlot::from_grid(&xs, &ys, &zs);
        let levels = cp.resolved_levels();
        let labels = format_levels(&levels, 0.0);
        assert_eq!(labels.len(), levels.len());
        assert!(labels.len() >= 7);
        assert!(levels.windows(2).all(|w| w[1] > w[0]));
        for (i, a) in labels.iter().enumerate() {
            for b in &labels[i + 1..] {
                assert_ne!(a, b);
            }
        }
        let step = levels.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 0.0).fold(f64::INFINITY, f64::min);
        assert!(step.is_finite());
        for (label, &level) in labels.iter().zip(&levels) {
            assert!((parse_level_label(label) - level).abs() <= step * 0.5);
        }
        (levels, labels)
    }

    #[test]
    fn contour_level_labels_are_step_aware() {
        check_level_labels(1e-4, 1e-4, 1.0, 2.0);

        let (levels, _) = check_level_labels(1e6, 1.0, 1.0, 2.0);
        assert!(levels.windows(2).all(|w| w[1] > w[0]));

        let (_, labels) = check_level_labels(0.0, 1e-18, 1.0, 1.0);
        assert!(labels.iter().any(|label| label.contains("10^{")));
    }

    #[test]
    fn colorbar_labels_for_tiny_field_are_distinct() {
        let (xs, ys, zs) = sample_grid(0.0, 1.0, 0.0, 1.0, 9, 9, |x, y| 1e-4 * (1.0 + x + 2.0 * y));
        let cp = ContourPlot::from_grid(&xs, &ys, &zs);
        let levels = cp.resolved_levels();

        let mut axes = Axes::new();
        axes.contour(&xs, &ys, &zs).filled(true).lines(false).colorbar(true);
        let svg = axes.finish(460.0, 340.0);

        let mut band_x = None;
        for tag in element_tags(&svg, "rect") {
            if attr_value(tag, "width") != Some("9.5") {
                continue;
            }
            if attr_value(tag, "fill").is_none_or(|fill| fill == "none") {
                continue;
            }
            band_x = attr_value(tag, "x").and_then(|value| value.parse::<f64>().ok());
            break;
        }
        let band_x = band_x.expect("colorbar band rectangle");

        let tags = element_tags(&svg, "text");
        let contents = element_contents(&svg, "text");
        assert_eq!(tags.len(), contents.len());
        let mut texts = Vec::new();
        let mut parsed = Vec::new();
        for (tag, content) in tags.iter().zip(contents) {
            let x = attr_value(tag, "x")
                .and_then(|value| value.parse::<f64>().ok())
                .unwrap_or(f64::NEG_INFINITY);
            if x <= band_x + 9.5 {
                continue;
            }
            let text = strip_tags(content).trim().to_string();
            let Some(value) = text.replace('−', "-").parse::<f64>().ok() else {
                continue;
            };
            texts.push(text);
            parsed.push(value);
        }

        assert!(texts.len() >= 7, "found only {} colorbar labels", texts.len());
        for (i, a) in texts.iter().enumerate() {
            for b in &texts[i + 1..] {
                assert_ne!(a, b);
            }
        }
        let step = levels.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 0.0).fold(f64::INFINITY, f64::min);
        assert!(step.is_finite());
        for value in parsed {
            let nearest = levels.iter().map(|&level| (level - value).abs()).fold(f64::INFINITY, f64::min);
            assert!(nearest <= step * 0.5);
        }
    }

    #[test]
    fn grid_and_tri_contours_produce_deterministic_bands_and_lines() {
        let (xs, ys, zs) = sample_grid(-2.0, 2.0, -2.0, 2.0, 17, 17, |x, y| x * x - y * y);
        let cp = ContourPlot::from_grid(&xs, &ys, &zs);
        let levels = cp.resolved_levels();
        assert!(levels.len() >= 5);
        let tris = cp.triangles();
        assert_eq!(tris.len(), 16 * 16 * 4);

        let chains = extract_isoline_chains(&tris, 0.0, 1e-5);
        assert!(!chains.is_empty());

        let tri_cp = ContourPlot::from_tri(
            &[0.0, 1.0, 1.0, 0.0],
            &[0.0, 0.0, 1.0, 1.0],
            &[0.0, 1.0, 2.0, 1.0],
            &[[0, 1, 2], [0, 2, 3]],
        );
        assert_eq!(tri_cp.triangles().len(), 2);
        let band = clip_triangle_band(&tri_cp.triangles()[0], 0.5, 1.5, false, false);
        assert!(band.is_some());
        let flat = [
            Vert { x: 0.0, y: 0.0, z: 0.0 },
            Vert { x: 1.0, y: 0.0, z: 0.0 },
            Vert { x: 0.5, y: 1.0, z: 0.0 },
        ];
        assert!(clip_triangle_band(&flat, -0.5, 0.0, false, false).is_none());
        assert!(clip_triangle_band(&flat, 0.0, 0.5, false, false).is_some());
        assert!(clip_triangle_band(&flat, -0.5, 0.0, false, true).is_some());

        // Exercise degenerate contour helpers directly.
        let mut no_cb = ContourPlot::from_grid(&[], &[], &[]);
        no_cb.colorbar(false).filled(false).fill_alpha(f64::NAN).selected_level(f64::NAN);
        assert!(no_cb.xy_bounds().is_none());
        assert_eq!(no_cb.colorbar_margin_px(), 0.0);
        let mut canvas = Canvas::new(120.0, 120.0);
        no_cb.render_colorbar_at(&mut canvas, Rect::new(10.0, 10.0, 80.0, 80.0), ColorbarPos::Right, 0.0, None);

        let v = Vert { x: 1.0, y: 2.0, z: 3.0 };
        assert_eq!(interp_vert(v, v, 0.0, 0.0).x, 1.0);
        assert!(!extract_isoline_chains(&tri_cp.triangles(), 0.5, 0.0).is_empty());
        assert!(polyline_midpoint(&[[0.0, 0.0]]).is_none());
        assert!(polyline_midpoint(&[[1.0, 1.0], [1.0, 1.0]]).is_none());
        assert!(!nice_levels(0.0, 3.0, 10).is_empty());
        assert_eq!(format_levels(&[125.0], 0.0), vec!["125".to_string()]);
        assert_eq!(format_levels(&[-250.0], 0.0), vec!["−250".to_string()]);
        assert_eq!(format_levels(&[0.0], 0.0), vec!["0".to_string()]);
    }

    #[test]
    fn large_offset_levels_and_bands_survive() {
        let mut total_areas = [0.0_f64; 2];
        for (idx, &offset) in [1e12, 1e6].iter().enumerate() {
            // The half-level shift keeps every band nonempty while levels stay unit-spaced.
            let (xs, ys, zs) = sample_grid(0.0, 1.0, 0.0, 1.0, 9, 9, |x, y| offset + 0.5 + x + 2.0 * y);
            let levels = [offset, offset + 1.0, offset + 2.0, offset + 3.0, offset + 4.0];

            let mut cp = ContourPlot::from_grid(&xs, &ys, &zs);
            cp.levels(&levels);
            assert_eq!(cp.resolved_levels().len(), 5, "explicit levels collapsed at offset {offset}");

            let mut axes = Axes::new();
            axes.contour(&xs, &ys, &zs).levels(&levels).filled(true).lines(false).colorbar(false);
            let svg = axes.finish(420.0, 340.0);

            let mut filled_paths = 0;
            let mut area_total = 0.0;
            for tag in element_tags(&svg, "path") {
                if attr_value(tag, "fill").is_none_or(|fill| fill == "none") {
                    continue;
                }
                let Some(d) = attr_value(tag, "d") else {
                    continue;
                };
                let (area, _bbox) = path_area_metrics(d);
                filled_paths += 1;
                area_total += area;
            }
            assert_eq!(filled_paths, 4, "expected four filled bands at offset {offset}");
            assert!(area_total > 0.0, "bands have no area at offset {offset}");
            total_areas[idx] = area_total;
        }

        let relative = (total_areas[0] - total_areas[1]).abs() / total_areas[1].abs();
        assert!(relative <= 1e-6, "large-offset band area relative error {relative}");
    }

    #[test]
    fn constant_field_renders_one_band_and_single_colorbar_label() {
        let (xs, ys, zs) = sample_grid(0.0, 1.0, 0.0, 1.0, 9, 9, |_, _| 42.0);
        let mut axes = Axes::new();
        axes.contour(&xs, &ys, &zs).filled(true).lines(true).colorbar(true);
        let svg = axes.finish(420.0, 320.0);

        let mut best: Option<(f64, f64)> = None;
        for tag in element_tags(&svg, "path") {
            if attr_value(tag, "fill").is_none_or(|fill| fill == "none") {
                continue;
            }
            let Some(d) = attr_value(tag, "d") else {
                continue;
            };
            let (area, bbox) = path_area_metrics(d);
            if best.is_none_or(|(best_area, _)| area > best_area) {
                best = Some((area, bbox));
            }
        }
        let (area, bbox) = best.unwrap_or((0.0, 0.0));
        assert!(area > 0.0, "constant band path has no area");
        assert!((area - bbox).abs() <= bbox * 0.01, "band area {area} differs from bbox area {bbox}");

        let labels: Vec<String> = element_contents(&svg, "text")
            .iter()
            .map(|content| strip_tags(content).trim().to_string())
            .filter(|text| text.replace('−', "-").parse::<f64>().is_ok_and(|value| (value - 42.0).abs() < 1e-9))
            .collect();
        assert_eq!(labels.len(), 1, "expected exactly one constant label, found {labels:?}");

        let mut band_x = None;
        for tag in element_tags(&svg, "rect") {
            if attr_value(tag, "width") != Some("9.5") {
                continue;
            }
            if attr_value(tag, "fill").is_none_or(|fill| fill == "none") {
                continue;
            }
            band_x = attr_value(tag, "x").and_then(|value| value.parse::<f64>().ok());
            break;
        }
        let band_x = band_x.expect("colorbar band rectangle");

        let tags = element_tags(&svg, "text");
        let contents = element_contents(&svg, "text");
        assert_eq!(tags.len(), contents.len());
        let mut colorbar_values = Vec::new();
        for (tag, content) in tags.iter().zip(contents) {
            let x = attr_value(tag, "x")
                .and_then(|value| value.parse::<f64>().ok())
                .unwrap_or(f64::NEG_INFINITY);
            if x <= band_x + 9.5 {
                continue;
            }
            let text = strip_tags(content).trim().to_string();
            if let Ok(value) = text.replace('−', "-").parse::<f64>() {
                colorbar_values.push(value);
            }
        }
        assert_eq!(colorbar_values.len(), 1, "expected one colorbar tick label, found {colorbar_values:?}");
        assert!((colorbar_values[0] - 42.0).abs() < 1e-9);
        assert!(!colorbar_values.contains(&0.0));
    }

    #[test]
    fn constant_field_colorbar_positions_emit_one_label() {
        let (xs, ys, zs) = sample_grid(0.0, 1.0, 0.0, 1.0, 9, 9, |_, _| 42.0);
        let cp = ContourPlot::from_grid(&xs, &ys, &zs);
        let anchor = Rect::new(10.0, 10.0, 80.0, 80.0);
        for pos in [ColorbarPos::Right, ColorbarPos::Bottom, ColorbarPos::Top, ColorbarPos::Left] {
            let mut canvas = Canvas::new(120.0, 120.0);
            cp.render_colorbar_at(&mut canvas, anchor, pos, 0.0, None);
            let svg = canvas.finish();
            assert_eq!(element_tags(&svg, "text").len(), 1, "expected one label for {pos:?}");
        }
    }

    #[test]
    fn constant_field_without_fill_stays_empty() {
        let (xs, ys, zs) = sample_grid(0.0, 1.0, 0.0, 1.0, 9, 9, |_, _| 42.0);
        let mut axes = Axes::new();
        axes.contour(&xs, &ys, &zs).filled(false).lines(true).colorbar(true);
        let svg = axes.finish(420.0, 320.0);

        assert!(element_tags(&svg, "path").is_empty(), "a constant field without fill must not draw paths");
        let mut drew_band = false;
        for tag in element_tags(&svg, "rect") {
            drew_band |= attr_value(tag, "width") == Some("9.5") && attr_value(tag, "fill").is_some_and(|fill| fill != "none");
        }
        assert!(!drew_band, "a constant field without fill must not draw a colorbar band");
    }

    #[test]
    fn svg_path_helpers_cover_malformed_and_multisubpath_inputs() {
        assert!(element_tags("<text x", "text").is_empty());
        assert!(element_contents("<text x", "text").is_empty());
        assert!(element_contents("<text x>body", "text").is_empty());
        assert_eq!(strip_tags("<b>a</b>c"), "ac");

        let (area, bbox) = path_area_metrics("M 0 0 L 1 0 L 1 1 M 2 2 L 3 2 L 3 3 X 9");
        assert!(area > 0.0 && bbox > 0.0);
        assert_eq!(path_area_metrics("X 1 2"), (0.0, 0.0));
        assert_eq!(shoelace_area(&[[0.0, 0.0], [1.0, 1.0]]), 0.0);
        assert_eq!(parse_level_label("−$10^{2}$"), -100.0);
    }

    #[test]
    fn internal_helpers_cover_degenerate_bands_colors_and_bounds() {
        use crate::style::TERRACOTTA;
        // Non-finite spatial coordinates are skipped when computing bounds.
        let sparse = ContourPlot::from_grid(&[f64::NAN, 1.0], &[0.0, f64::NAN, 2.0], &[0.0; 6]);
        assert_eq!(sparse.xy_bounds(), Some((1.0, 1.0, 0.0, 2.0)));

        // A field with no finite values has no scalar bounds or levels.
        let nan = ContourPlot::from_grid(&[0.0, 1.0], &[0.0, 1.0], &[f64::NAN; 4]);
        assert!(nan.z_bounds().is_none());
        assert!(!nan.is_constant_field());
        assert!(nan.resolved_levels().is_empty());

        let mut cp = ContourPlot::from_grid(&[0.0, 1.0], &[0.0, 1.0], &[42.0; 4]);
        assert_eq!(cp.band_color(0, &[]), cp.colormap.sample(0.5));
        assert_eq!(cp.band_color(7, &[0.0, 1.0]), cp.colormap.sample(0.5));
        assert_eq!(cp.band_color(0, &[5.0, 5.0]), cp.colormap.sample(0.5));
        assert_eq!(cp.band_color(0, &[0.0, 1.0]), cp.colormap.sample(0.5));
        assert!(!ContourPlot::levels_are_uniform(&[]));
        assert!(ContourPlot::levels_are_uniform(&[3.0]));
        assert!(ContourPlot::levels_are_uniform(&[0.0, 1.0, 2.0]));

        cp.colors(&[TERRACOTTA]);
        assert_eq!(cp.band_color(0, &[]), TERRACOTTA);
        assert_eq!(cp.constant_color(), TERRACOTTA);

        // Explicit levels containing only non-finite entries resolve to an empty list.
        cp.levels(&[f64::NAN]);
        assert!(cp.resolved_levels().is_empty());

        let empty = ContourPlot::from_grid(&[], &[], &[]);
        assert!(ContourPlot::unified_levels(&empty, &[&empty]).is_empty());

        // A midpoint below the segment-resolution guard falls back to the middle sample.
        let tiny_mid = polyline_midpoint(&[[0.0, 0.0], [5.0e-13, 0.0]]);
        assert_eq!(tiny_mid, Some([5.0e-13, 0.0]));
        assert!(!step_aware_scientific(&[f64::NAN, 1.0, 2.0]));
        assert!(step_aware_scientific(&[1.0, 1.0 + 1e-8]));

        // Constant colorbar labels honor zero, sign, and mantissa rollover.
        assert_eq!(format_cb_scientific(0.0, 1), "0");
        assert!(format_cb_scientific(-2.5, 1).contains("−2.5"));
        assert!(format_cb_scientific(9.99, 1).contains("10^{1}"));

        let mut canvas = Canvas::new(120.0, 120.0);
        empty.render_constant_colorbar(&mut canvas, Rect::new(10.0, 10.0, 80.0, 80.0), ColorbarPos::Right, 0.0);
    }

    #[test]
    fn field_rendering_skips_unmapped_bands_and_mesh_on_grids() {
        use std::cell::RefCell;
        use std::rc::Rc;

        let captured: Rc<RefCell<Option<DataMap>>> = Rc::new(RefCell::new(None));
        let sink = Rc::clone(&captured);
        let mut axes = Axes::new();
        axes.xlim(0.0, 1.0).ylim(0.0, 1.0);
        axes.draw_overlay(move |_canvas, map| {
            *sink.borrow_mut() = Some(*map);
        });
        axes.plot(&[0.0, 1.0], &[0.0, 1.0]);
        let svg = axes.finish(240.0, 180.0);
        assert!(svg.starts_with("<svg "));
        let map = captured.borrow().expect("overlay captured the data map");

        let mut canvas = Canvas::new(240.0, 180.0);
        let nan_tris = [[
            Vert { x: f64::NAN, y: 0.0, z: 0.0 },
            Vert { x: 0.0, y: 0.0, z: 0.0 },
            Vert { x: 1.0, y: 1.0, z: 0.0 },
        ]];
        let cp = ContourPlot::from_grid(&[0.0, 1.0], &[0.0, 1.0], &[42.0; 4]);
        cp.render_constant_band(&mut canvas, &map, &nan_tris);

        // `show_mesh` on a rectilinear grid has no triangulation edges to draw.
        let field = ContourPlot::from_grid(&[0.0, 1.0], &[0.0, 1.0], &[0.0, 1.0, 1.0, 2.0]);
        field.render_field(&mut canvas, &map, Some(&[100.0, 200.0]));
        let mut mesh_grid = field.clone();
        mesh_grid.show_mesh(true);
        mesh_grid.render_field(&mut canvas, &map, Some(&[0.5, 1.5]));

        // A selected level outside the field has no chains.
        let mut selected = field.clone();
        selected.selected_level(99.0);
        selected.render_field(&mut canvas, &map, Some(&[0.5, 1.5]));
        assert!(canvas.finish().starts_with("<svg "));
    }

    #[test]
    fn z_range_clamping_refine_and_flat_cells() {
        use crate::plot::Figure;

        // Degenerate z_range is ignored.
        let mut deg = ContourPlot::from_grid(&[0.0, 1.0], &[0.0, 1.0], &[0.0, 0.5, 0.5, 1.0]);
        deg.z_range(1.0, 1.0).z_range(f64::NAN, 2.0);
        assert!(deg.z_range.is_none());

        // Two grids with different maxima share identical colors under z_range(0, 0.02).
        let mut fig = Figure::new(480.0, 220.0);
        fig.grid(1, 2).shared_colorbar(ColorbarPos::Right);
        fig.axes(0, 0)
            .contour(&[0.0, 1.0], &[0.0, 1.0], &[0.0, 0.005, 0.005, 0.01])
            .colormap(Colormap::YlOrRd)
            .z_range(0.0, 0.02)
            .num_levels(5)
            .lines(false);
        fig.axes(0, 1)
            .contour(&[0.0, 1.0], &[0.0, 1.0], &[0.0, 0.01, 0.01, 0.02])
            .colormap(Colormap::YlOrRd)
            .z_range(0.0, 0.02)
            .num_levels(5)
            .lines(false);
        let shared_svg = fig.finish();
        assert!(shared_svg.contains("0.02"));

        // Bottom and top clamping leave no missing polygons for out-of-range fields.
        let mut lo_field = ContourPlot::from_grid(&[0.0, 1.0], &[0.0, 1.0], &[-0.5, -0.2, -0.2, 0.5]);
        lo_field.z_range(0.0, 1.0).num_levels(5).lines(false);
        let mut hi_field = ContourPlot::from_grid(&[0.0, 1.0], &[0.0, 1.0], &[0.5, 1.2, 1.2, 1.5]);
        hi_field.z_range(0.0, 1.0).num_levels(5).lines(false);
        let mut ax_lo = Axes::new();
        ax_lo
            .contour(&[0.0, 1.0], &[0.0, 1.0], &[-0.5, -0.2, -0.2, 0.5])
            .z_range(0.0, 1.0)
            .num_levels(5)
            .lines(false);
        let mut ax_hi = Axes::new();
        ax_hi
            .contour(&[0.0, 1.0], &[0.0, 1.0], &[0.5, 1.2, 1.2, 1.5])
            .z_range(0.0, 1.0)
            .num_levels(5)
            .lines(false);
        assert!(ax_lo.finish(200.0, 160.0).contains("<path "));
        assert!(ax_hi.finish(200.0, 160.0).contains("<path "));

        // Refine: k=1 matches unrefined; triangle count scales by k^2; linear field is exact; mesh edges unchanged.
        let xs = [0.0, 1.0, 0.0];
        let ys = [0.0, 0.0, 1.0];
        let zs = [1.0, 3.0, 4.0]; // z = 1 + 2x + 3y
        let tris = [[0, 1, 2]];
        let base_tri = ContourPlot::from_tri(&xs, &ys, &zs, &tris);
        let mut ref_tri = base_tri.clone();
        ref_tri.refine(3).show_mesh(true);
        let sub = ref_tri.triangles();
        assert_eq!(sub.len(), 9);
        for t in &sub {
            for v in t {
                let exact = 1.0 + 2.0 * v.x + 3.0 * v.y;
                assert!((v.z - exact).abs() < 1e-12);
            }
        }
        // Grid refinement scales triangle count by k^2 and reproduces linear fields.
        let gxs = [0.0, 2.0];
        let gys = [0.0, 3.0];
        let gzs = [1.0, 5.0, 10.0, 14.0]; // z = 1 + 2x + 3y
        let base_grid = ContourPlot::from_grid(&gxs, &gys, &gzs);
        let mut ref_grid = base_grid.clone();
        ref_grid.refine(2);
        assert_eq!(ref_grid.triangles().len(), base_grid.triangles().len() * 4);
        for t in &ref_grid.triangles() {
            for v in t {
                let exact = 1.0 + 2.0 * v.x + 3.0 * v.y;
                assert!((v.z - exact).abs() < 1e-12);
            }
        }
        // Mesh edge count on refined triangulation equals the original 3 edges.
        let mut ax_mesh = Axes::new();
        ax_mesh
            .contour_tri(&xs, &ys, &zs, &tris)
            .refine(3)
            .show_mesh(true)
            .lines(false)
            .filled(false)
            .colorbar(false);
        let mesh_svg = ax_mesh.finish(200.0, 160.0);
        // 3 mesh edges (plus frame/ticks). Compare against refine(1): must be identical.
        let mut ax_mesh1 = Axes::new();
        ax_mesh1
            .contour_tri(&xs, &ys, &zs, &tris)
            .refine(1)
            .show_mesh(true)
            .lines(false)
            .filled(false)
            .colorbar(false);
        assert_eq!(mesh_svg, ax_mesh1.finish(200.0, 160.0));

        // Flat cells: polygon count equals triangle count and color equals mean-value sample.
        let mut ax_flat = Axes::new();
        ax_flat
            .contour_tri(&xs, &ys, &[0.0, 0.5, 1.0], &tris)
            .colormap(Colormap::YlOrRd)
            .z_range(0.0, 1.0)
            .flat_cells(true)
            .colorbar(false);
        let flat_svg = ax_flat.finish(200.0, 160.0);
        assert_eq!(flat_svg.matches("<polygon ").count(), 1);
        let expected_hex = Colormap::YlOrRd.sample(0.5).to_hex();
        assert!(flat_svg.contains(&expected_hex));

        // Exact shared fill colors across panels under z_range, including out-of-range bottom/top clamping.
        let mut ax_bottom = Axes::new();
        ax_bottom
            .contour(&[0.0, 1.0], &[0.0, 1.0], &[-5.0, -4.0, -3.0, -2.0])
            .colormap(Colormap::YlOrRd)
            .z_range(0.0, 1.0)
            .num_levels(5)
            .lines(false)
            .colorbar(false);
        let bot_svg = ax_bottom.finish(200.0, 160.0);
        let bottom_band_hex = Colormap::YlOrRd.sample(0.125).to_hex();
        assert!(bot_svg.contains(&format!("fill=\"{bottom_band_hex}\"")));

        let mut ax_top = Axes::new();
        ax_top
            .contour(&[0.0, 1.0], &[0.0, 1.0], &[2.0, 3.0, 4.0, 5.0])
            .colormap(Colormap::YlOrRd)
            .z_range(0.0, 1.0)
            .num_levels(5)
            .lines(false)
            .colorbar(false);
        let top_svg = ax_top.finish(200.0, 160.0);
        let top_band_hex = Colormap::YlOrRd.sample(0.875).to_hex();
        assert!(top_svg.contains(&format!("fill=\"{top_band_hex}\"")));

        // Shared z_range across two panels emits identical fill hex for the same scalar subrange.
        let mut ax_p1 = Axes::new();
        ax_p1
            .contour(&[0.0, 1.0], &[0.0, 1.0], &[0.3, 0.35, 0.4, 0.45])
            .colormap(Colormap::Viridis)
            .z_range(0.0, 1.0)
            .num_levels(5)
            .lines(false)
            .colorbar(false);
        let mut ax_p2 = Axes::new();
        ax_p2
            .contour(&[0.0, 1.0], &[0.0, 1.0], &[0.3, 0.35, 0.4, 0.45])
            .colormap(Colormap::Viridis)
            .z_range(0.0, 1.0)
            .num_levels(5)
            .lines(false)
            .colorbar(false);
        let band1_hex = Colormap::Viridis.sample(0.375).to_hex();
        assert!(ax_p1.finish(200.0, 160.0).contains(&format!("fill=\"{band1_hex}\"")));
        assert!(ax_p2.finish(200.0, 160.0).contains(&format!("fill=\"{band1_hex}\"")));

        // refine_grid(2) preserves valid shared edges/corners adjacent to a NaN cell without 0.0 * NaN tainting.
        let nxs = [0.0, 1.0, 2.0];
        let nys = [0.0, 1.0];
        let nzs = [1.0, 2.0, f64::NAN, 3.0, 4.0, 5.0];
        let (rxs, rys, rzs) = refine_grid(&nxs, &nys, &nzs, 2);
        let rnx = rxs.len();
        assert_eq!(rnx, 5);
        assert_eq!(rys.len(), 3);
        // Entire left cell (rix in 0..=2, riy in 0..=2) must remain finite, including the shared right edge rix == 2.
        for riy in 0..3 {
            for rix in 0..=2 {
                assert!(
                    rzs[riy * rnx + rix].is_finite(),
                    "valid vertex ({rix}, {riy}) was tainted by NaN neighbor"
                );
            }
        }
    }
}
