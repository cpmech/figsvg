//! Multi-panel figure composition: uniform grids, spanning panels, super-titles, and panel letters.

use std::ops::Range;
use std::path::Path;

use crate::canvas::{Anchor, Canvas};
use crate::geom::Rect;
use crate::plot::axes::{Axes, RenderOptions, TitleAlign};
use crate::plot::contour::{ColorbarPos, ContourPlot};
use crate::plot::surface3d::Axes3D;
use crate::plot::ticks::Scale;
use crate::style::{Color, PANEL_LETTER_PX};

/// Maximum number of grid rows or columns allowed in a single [`Figure`].
const MAX_GRID_DIM: usize = 32;

struct PanelSlot {
    row_range: Range<usize>,
    col_range: Range<usize>,
    axes_2d: Option<Axes>,
    axes_3d: Option<Axes3D>,
}

impl PanelSlot {
    fn axes_2d(&self) -> Option<&Axes> {
        self.axes_2d.as_ref()
    }
}

type CanvasOverlay = Box<dyn Fn(&mut Canvas)>;

/// A multi-panel figure that lays out one or more [`Axes`] on a [`Canvas`].
///
/// Supports uniform `rows × cols` grids, arbitrary cell spans (like Matplotlib's `GridSpec`),
/// a super-title, automatic `(a)`, `(b)`, `(c)` panel letters, optional solid page background,
/// and arbitrary [`Canvas`] overlays.
pub struct Figure {
    width_px: f64,
    height_px: f64,
    rows: usize,
    cols: usize,
    row_ratios: Vec<f64>,
    col_ratios: Vec<f64>,
    panels: Vec<PanelSlot>,
    title: String,
    title_font_size: f64,
    title_x: f64,
    title_align: TitleAlign,
    panel_letters: bool,
    align_labels: bool,
    share_x: bool,
    share_y: bool,
    shared_colorbar: Option<ColorbarPos>,
    h_gap_px: f64,
    v_gap_px: f64,
    padding_px: f64,
    background: Option<Color>,
    overlays: Vec<CanvasOverlay>,
}

impl Figure {
    /// Creates a figure of `(width_px, height_px)` pixels with a 1×1 grid.
    pub fn new(width_px: f64, height_px: f64) -> Self {
        Self {
            width_px: if width_px.is_finite() && width_px > 0.0 { width_px } else { 360.0 },
            height_px: if height_px.is_finite() && height_px > 0.0 { height_px } else { 240.0 },
            rows: 1,
            cols: 1,
            row_ratios: Vec::new(),
            col_ratios: Vec::new(),
            panels: Vec::new(),
            title: String::new(),
            title_font_size: PANEL_LETTER_PX + 1.0,
            title_x: 0.5,
            title_align: TitleAlign::Center,
            panel_letters: false,
            align_labels: false,
            share_x: false,
            share_y: false,
            shared_colorbar: None,
            h_gap_px: 10.0,
            v_gap_px: 10.0,
            padding_px: 6.0,
            background: Some(Color::WHITE),
            overlays: Vec::new(),
        }
    }

    /// Configures a uniform `rows × cols` subplot grid (clamped to `1..=32` in each direction).
    pub fn grid(&mut self, rows: usize, cols: usize) -> &mut Self {
        self.rows = rows.clamp(1, MAX_GRID_DIM);
        self.cols = cols.clamp(1, MAX_GRID_DIM);
        self
    }

    /// Sets the default panel [`TitleAlign`] for panels that did not set their own alignment.
    pub fn title_align(&mut self, align: TitleAlign) -> &mut Self {
        self.title_align = align;
        self
    }

    /// Sets relative width ratios for grid columns (e.g. `&[1.0, 1.35]`).
    pub fn col_ratios(&mut self, ratios: &[f64]) -> &mut Self {
        self.col_ratios = ratios.iter().map(|&r| if r.is_finite() && r > 0.0 { r } else { 1.0 }).collect();
        self
    }

    /// Sets relative height ratios for grid rows (e.g. `&[1.0, 0.8]`).
    pub fn row_ratios(&mut self, ratios: &[f64]) -> &mut Self {
        self.row_ratios = ratios.iter().map(|&r| if r.is_finite() && r > 0.0 { r } else { 1.0 }).collect();
        self
    }

    /// Returns a mutable handle to the [`Axes`] at 0-based `(row, col)`, creating it if absent.
    ///
    /// Automatically expands `rows` or `cols` up to 32 if `(row, col)` exceeds the current grid size.
    pub fn axes(&mut self, row: usize, col: usize) -> &mut Axes {
        let row = row.min(MAX_GRID_DIM - 1);
        let col = col.min(MAX_GRID_DIM - 1);
        self.axes_span(row..(row + 1), col..(col + 1))
    }

    /// Returns a mutable handle to the `index`-th subplot (0-based, row-major) in the current grid.
    pub fn subplot(&mut self, index: usize) -> &mut Axes {
        let cols = self.cols.max(1);
        let row = index / cols;
        let col = index % cols;
        self.axes(row, col)
    }

    fn ensure_slot(&mut self, row_range: Range<usize>, col_range: Range<usize>) -> usize {
        let r0 = row_range.start.min(MAX_GRID_DIM - 1);
        let r1 = row_range.end.clamp(r0 + 1, MAX_GRID_DIM);
        let c0 = col_range.start.min(MAX_GRID_DIM - 1);
        let c1 = col_range.end.clamp(c0 + 1, MAX_GRID_DIM);
        if r1 > self.rows {
            self.rows = r1;
        }
        if c1 > self.cols {
            self.cols = c1;
        }
        let rr = r0..r1;
        let cr = c0..c1;
        if let Some(pos) = self.panels.iter().position(|s| s.row_range == rr && s.col_range == cr) {
            return pos;
        }
        self.panels.push(PanelSlot {
            row_range: rr,
            col_range: cr,
            axes_2d: None,
            axes_3d: None,
        });
        self.panels.len() - 1
    }

    /// Adds a panel spanning `row_range` and `col_range` (0-based half-open ranges, like `GridSpec`).
    pub fn axes_span(&mut self, row_range: Range<usize>, col_range: Range<usize>) -> &mut Axes {
        let idx = self.ensure_slot(row_range, col_range);
        let slot = &mut self.panels[idx];
        slot.axes_3d = None;
        slot.axes_2d.get_or_insert_with(Axes::new)
    }

    /// Returns a mutable handle to the 3D [`Axes3D`] panel at 0-based `(row, col)`, creating it if absent.
    pub fn axes_3d(&mut self, row: usize, col: usize) -> &mut Axes3D {
        let row = row.min(MAX_GRID_DIM - 1);
        let col = col.min(MAX_GRID_DIM - 1);
        self.axes_3d_span(row..(row + 1), col..(col + 1))
    }

    /// Adds a 3D [`Axes3D`] panel spanning `row_range` and `col_range` (0-based half-open ranges).
    pub fn axes_3d_span(&mut self, row_range: Range<usize>, col_range: Range<usize>) -> &mut Axes3D {
        let idx = self.ensure_slot(row_range, col_range);
        let slot = &mut self.panels[idx];
        slot.axes_2d = None;
        slot.axes_3d.get_or_insert_with(Axes3D::new)
    }

    /// Sets a figure-level super-title centered at the top (supports inline `$...$` math).
    pub fn title(&mut self, title: &str) -> &mut Self {
        self.title = title.to_string();
        self
    }

    /// Sets the figure super-title font size in pixels.
    pub fn title_font_size(&mut self, size_px: f64) -> &mut Self {
        if size_px.is_finite() && size_px > 0.0 {
            self.title_font_size = size_px;
        }
        self
    }

    /// Sets the horizontal super-title position as a fraction of figure width in `[0, 1]` (default `0.5`).
    pub fn title_x(&mut self, frac: f64) -> &mut Self {
        if frac.is_finite() {
            self.title_x = frac.clamp(0.0, 1.0);
        }
        self
    }

    /// Automatically draws `(a)`, `(b)`, `(c)`, ... at the top-left of each panel when `true`.
    pub fn panel_letters(&mut self, show: bool) -> &mut Self {
        self.panel_letters = show;
        self
    }

    /// Synchronizes left margins within each column and bottom margins within each row so
    /// y-labels and x-labels align cleanly across stacked/side-by-side panels.
    pub fn align_labels(&mut self, align: bool) -> &mut Self {
        self.align_labels = align;
        self
    }

    /// Shares x-axis limits across the single-cell panels of each column and hides x-axis
    /// tick labels and x-labels on interior (non-bottom) rows in multi-row grids.
    ///
    /// Limits are shared only when a column contains at least two single-cell panels and
    /// every one uses the same x-axis [`Scale`] and x-axis break. A column with fewer than two
    /// single-cell panels or mixing differing scales or breaks is left independent, so its panels
    /// keep their own tick labels.
    ///
    /// If any panel in the column sets explicit x limits, the shared range is the union of
    /// the resolved ranges of the explicit panels, and every panel in the column adopts it
    /// (including the panel that set explicit limits). Otherwise the shared range is the
    /// union of the automatic ranges.
    pub fn share_x(&mut self, share: bool) -> &mut Self {
        self.share_x = share;
        self
    }

    /// Shares y-axis limits across the single-cell panels of each row and hides y-axis
    /// tick labels and y-labels on interior (non-leftmost) columns in multi-column grids.
    ///
    /// Limits are shared only when a row contains at least two single-cell panels and
    /// every one uses the same y-axis [`Scale`] and y-axis break. A row with fewer than two
    /// single-cell panels or mixing differing scales or breaks is left independent, so its panels
    /// keep their own tick labels.
    ///
    /// If any panel in the row sets explicit y limits, the shared range is the union of
    /// the resolved ranges of the explicit panels, and every panel in the row adopts it
    /// (including the panel that set explicit limits). Otherwise the shared range is the
    /// union of the automatic ranges.
    pub fn share_y(&mut self, share: bool) -> &mut Self {
        self.share_y = share;
        self
    }

    /// Replaces per-panel contour colorbars with one shared figure-level colorbar placed at `pos`.
    ///
    /// If any contour sets explicit levels, the first such contour in panel order provides the
    /// shared levels; otherwise the levels are auto-computed over the union of all z ranges. Every
    /// panel, including panels that set their own explicit levels, renders its bands with the
    /// shared levels while the figure colorbar is active.
    pub fn shared_colorbar(&mut self, pos: ColorbarPos) -> &mut Self {
        self.shared_colorbar = Some(pos);
        self
    }

    /// Sets the horizontal and vertical gaps between grid cells, in pixels.
    pub fn gaps(&mut self, h_gap_px: f64, v_gap_px: f64) -> &mut Self {
        if h_gap_px.is_finite() && h_gap_px >= 0.0 {
            self.h_gap_px = h_gap_px;
        }
        if v_gap_px.is_finite() && v_gap_px >= 0.0 {
            self.v_gap_px = v_gap_px;
        }
        self
    }

    /// Sets the outer page padding around the subplot grid, in pixels.
    pub fn padding(&mut self, pad_px: f64) -> &mut Self {
        if pad_px.is_finite() && pad_px >= 0.0 {
            self.padding_px = pad_px;
        }
        self
    }

    /// Sets an optional opaque page background color (`Some(Color::WHITE)` by default; pass `None` for transparent).
    pub fn background(&mut self, color: Option<Color>) -> &mut Self {
        self.background = color;
        self
    }

    /// Registers an overlay callback that draws directly onto the underlying [`Canvas`].
    pub fn overlay<F>(&mut self, draw: F) -> &mut Self
    where
        F: Fn(&mut Canvas) + 'static,
    {
        self.overlays.push(Box::new(draw));
        self
    }

    /// Renders all panels, super-title, panel letters, shared colorbar, and overlays into `canvas`.
    pub fn render_to(&self, canvas: &mut Canvas) {
        canvas.set_background(self.background);
        let title_size = self.title_font_size;
        let title_band = if self.title.is_empty() { 0.0 } else { title_size * 1.6 };
        if !self.title.is_empty() {
            canvas.rich_text(
                &self.title,
                [self.width_px * self.title_x, self.padding_px + title_size * 0.9],
                title_size,
                Anchor::MiddleBaseline,
                Color::BLACK,
            );
        }

        // Reserve figure-level strip when a shared colorbar is requested and a contour is present.
        let shared_contour = self.shared_colorbar.and_then(|pos| {
            self.panels
                .iter()
                .filter_map(PanelSlot::axes_2d)
                .find_map(|ax| ax.primary_colorbar_contour())
                .map(|c| (pos, c))
        });
        let shared_levels_vec: Option<Vec<f64>> = shared_contour.map(|(_, primary)| {
            let all: Vec<&ContourPlot> = self
                .panels
                .iter()
                .filter_map(PanelSlot::axes_2d)
                .flat_map(|ax| ax.contour_plots().iter())
                .collect();
            ContourPlot::unified_levels(primary, &all)
        });
        let shared_levels = shared_levels_vec.as_deref();
        let (cb_left, cb_right, cb_top, cb_bottom) = if let Some((pos, contour)) = shared_contour {
            let sz = contour.colorbar_margin_with_levels(pos, shared_levels);
            match pos {
                ColorbarPos::Right => (0.0, sz, 0.0, 0.0),
                ColorbarPos::Left => (sz, 0.0, 0.0, 0.0),
                ColorbarPos::Top => (0.0, 0.0, sz, 0.0),
                ColorbarPos::Bottom => (0.0, 0.0, 0.0, sz),
            }
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };

        let grid_rect = Rect::new(
            self.padding_px + cb_left,
            self.padding_px + title_band + cb_top,
            (self.width_px - 2.0 * self.padding_px - cb_left - cb_right).max(1.0),
            (self.height_px - 2.0 * self.padding_px - title_band - cb_top - cb_bottom).max(1.0),
        );

        let rows = self.rows.clamp(1, MAX_GRID_DIM);
        let cols = self.cols.clamp(1, MAX_GRID_DIM);
        let avail_w = (grid_rect.width - self.h_gap_px * (cols - 1) as f64).max(1.0);
        let avail_h = (grid_rect.height - self.v_gap_px * (rows - 1) as f64).max(1.0);
        let col_w = compute_track_sizes(cols, &self.col_ratios, avail_w);
        let row_h = compute_track_sizes(rows, &self.row_ratios, avail_h);
        let col_x = track_offsets(grid_rect.x, &col_w, self.h_gap_px);
        let row_y = track_offsets(grid_rect.y, &row_h, self.v_gap_px);

        let panel_rect_for = |slot: &PanelSlot| -> (usize, usize, usize, usize, Rect) {
            let c0 = slot.col_range.start.min(cols - 1);
            let c1 = slot.col_range.end.clamp(c0 + 1, cols);
            let r0 = slot.row_range.start.min(rows - 1);
            let r1 = slot.row_range.end.clamp(r0 + 1, rows);
            let x = col_x[c0];
            let y = row_y[r0];
            let w: f64 = col_w[c0..c1].iter().sum::<f64>() + self.h_gap_px * (c1 - c0 - 1) as f64;
            let h: f64 = row_h[r0..r1].iter().sum::<f64>() + self.v_gap_px * (r1 - r0 - 1) as f64;
            (r0, r1, c0, c1, Rect::new(x, y, w, h))
        };

        let suppress_cb = shared_contour.is_some();

        // Compute per-column shared x-limits and per-row shared y-limits when requested.
        let mut col_xlim: Vec<Option<(f64, f64)>> = vec![None; cols];
        let mut col_bottom_row: Vec<usize> = vec![0; cols];
        if self.share_x {
            for c in 0..cols {
                let mut members: Vec<&Axes> = Vec::new();
                let mut bottom_r1 = 0;
                for panel in &self.panels {
                    let Some(ax) = panel.axes_2d() else {
                        continue;
                    };
                    let (_r0, r1, c0, c1, _) = panel_rect_for(panel);
                    if c1 == c0 + 1 && c0 == c {
                        members.push(ax);
                        bottom_r1 = bottom_r1.max(r1);
                    }
                }
                if members.len() < 2 {
                    continue;
                }
                let scale = members[0].current_x_scale();
                let x_break = members[0].current_x_break();
                if members
                    .iter()
                    .any(|member| member.current_x_scale() != scale || member.current_x_break() != x_break)
                {
                    continue;
                }
                col_xlim[c] = shared_group_limits(&members, scale, true);
                col_bottom_row[c] = bottom_r1;
            }
        }
        let mut row_ylim: Vec<Option<(f64, f64)>> = vec![None; rows];
        let mut row_left_col: Vec<usize> = vec![cols; rows];
        if self.share_y {
            for r in 0..rows {
                let mut members: Vec<&Axes> = Vec::new();
                let mut left_c0 = cols;
                for panel in &self.panels {
                    let Some(ax) = panel.axes_2d() else {
                        continue;
                    };
                    let (r0, r1, c0, _c1, _) = panel_rect_for(panel);
                    if r1 == r0 + 1 && r0 == r {
                        members.push(ax);
                        left_c0 = left_c0.min(c0);
                    }
                }
                if members.len() < 2 {
                    continue;
                }
                let scale = members[0].current_y_scale();
                let y_break = members[0].current_y_break();
                if members
                    .iter()
                    .any(|member| member.current_y_scale() != scale || member.current_y_break() != y_break)
                {
                    continue;
                }
                row_ylim[r] = shared_group_limits(&members, scale, false);
                row_left_col[r] = left_c0;
            }
        }

        // Optional pass: synchronize column left margins and row bottom margins for aligned labels.
        let mut col_left = vec![0.0_f64; cols];
        let mut row_bottom = vec![0.0_f64; rows];
        if self.align_labels {
            for slot in &self.panels {
                let Some(ax) = slot.axes_2d() else {
                    continue;
                };
                let (r0, r1, c0, c1, rect) = panel_rect_for(slot);
                let share_x_active = self.share_x && col_xlim[c0].is_some() && c1 == c0 + 1;
                let share_y_active = self.share_y && row_ylim[r0].is_some() && r1 == r0 + 1;
                let opts = RenderOptions {
                    suppress_colorbar: suppress_cb,
                    suppress_x: share_x_active && r1 < col_bottom_row[c0],
                    suppress_y: share_y_active && c0 > row_left_col[r0],
                    shared_xlim: if share_x_active { col_xlim[c0] } else { None },
                    shared_ylim: if share_y_active { row_ylim[r0] } else { None },
                    shared_contour_levels: shared_levels,
                    ..RenderOptions::default()
                };
                let (ml, mb) = ax.compute_natural_margins(rect, opts);
                col_left[c0] = col_left[c0].max(ml);
                row_bottom[r1 - 1] = row_bottom[r1 - 1].max(mb);
            }
        }

        for (index, slot) in self.panels.iter().enumerate() {
            let (r0, r1, c0, c1, panel_rect) = panel_rect_for(slot);
            if let Some(ax) = &slot.axes_2d {
                let share_x_active = self.share_x && col_xlim[c0].is_some() && c1 == c0 + 1;
                let share_y_active = self.share_y && row_ylim[r0].is_some() && r1 == r0 + 1;
                let opts = RenderOptions {
                    min_left_margin: if self.align_labels { col_left[c0] } else { 0.0 },
                    min_bottom_margin: if self.align_labels { row_bottom[r1 - 1] } else { 0.0 },
                    suppress_colorbar: suppress_cb,
                    suppress_x: share_x_active && r1 < col_bottom_row[c0],
                    suppress_y: share_y_active && c0 > row_left_col[r0],
                    shared_xlim: if share_x_active { col_xlim[c0] } else { None },
                    shared_ylim: if share_y_active { row_ylim[r0] } else { None },
                    shared_contour_levels: shared_levels,
                    default_title_align: self.title_align,
                };
                ax.render_to_with_options(canvas, panel_rect, opts);
            } else if let Some(ax3d) = &slot.axes_3d {
                ax3d.render_to(canvas, panel_rect);
            }

            if self.panel_letters {
                let letter = panel_letter(index);
                canvas.text(
                    &letter,
                    [panel_rect.left() + 3.0, panel_rect.top() + PANEL_LETTER_PX * 0.95],
                    PANEL_LETTER_PX,
                    Anchor::StartBaseline,
                    Color::BLACK,
                );
            }
        }

        if let Some((pos, contour)) = shared_contour {
            let anchor = match pos {
                ColorbarPos::Right | ColorbarPos::Left => {
                    let inset_y = (grid_rect.height * 0.08).min(24.0);
                    Rect::new(
                        grid_rect.x,
                        grid_rect.y + inset_y,
                        grid_rect.width,
                        (grid_rect.height - 2.0 * inset_y).max(20.0),
                    )
                }
                ColorbarPos::Bottom | ColorbarPos::Top => {
                    let inset_x = (grid_rect.width * 0.12).min(48.0);
                    Rect::new(
                        grid_rect.x + inset_x,
                        grid_rect.y,
                        (grid_rect.width - 2.0 * inset_x).max(40.0),
                        grid_rect.height,
                    )
                }
            };
            contour.render_colorbar_at(canvas, anchor, pos, 0.0, shared_levels);
        }

        for overlay in &self.overlays {
            overlay(canvas);
        }
    }

    /// Renders this figure and returns the finished SVG document string.
    pub fn finish(&self) -> String {
        let mut canvas = Canvas::new(self.width_px, self.height_px);
        self.render_to(&mut canvas);
        canvas.finish()
    }

    /// Renders this figure and writes it to `path`.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut canvas = Canvas::new(self.width_px, self.height_px);
        self.render_to(&mut canvas);
        canvas.save(path)
    }
}

/// Returns the shared limits for one column (horizontal) or row group.
///
/// The group adopts the union of the resolved ranges of the panels that set explicit limits,
/// or of all panels when none does. A logarithmic union that reaches zero or below is rejected.
fn shared_group_limits(members: &[&Axes], scale: Scale, horizontal: bool) -> Option<(f64, f64)> {
    let any_explicit = members.iter().any(|member| {
        if horizontal {
            member.has_explicit_xlim()
        } else {
            member.has_explicit_ylim()
        }
    });
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for member in members {
        let explicit = if horizontal {
            member.has_explicit_xlim()
        } else {
            member.has_explicit_ylim()
        };
        if any_explicit && !explicit {
            continue;
        }
        let (x0, x1, y0, y1) = member.resolve_bounds();
        let (a, b) = if horizontal { (x0, x1) } else { (y0, y1) };
        lo = lo.min(a);
        hi = hi.max(b);
    }
    if lo.is_finite() && hi.is_finite() && hi > lo && (scale != Scale::Log10 || lo > 0.0) {
        Some((lo, hi))
    } else {
        None
    }
}

/// Computes proportional track widths/heights from optional `ratios`.
fn compute_track_sizes(count: usize, ratios: &[f64], avail: f64) -> Vec<f64> {
    let weights: Vec<f64> = (0..count).map(|i| ratios.get(i).copied().unwrap_or(1.0)).collect();
    let total: f64 = weights.iter().sum::<f64>().max(1e-12);
    weights.into_iter().map(|w| (avail * w / total).max(1.0)).collect()
}

/// Computes cumulative start offsets for each track given `sizes` and `gap`.
fn track_offsets(start: f64, sizes: &[f64], gap: f64) -> Vec<f64> {
    let mut out = Vec::with_capacity(sizes.len());
    let mut cur = start;
    for &s in sizes {
        out.push(cur);
        cur += s + gap;
    }
    out
}

/// Formats a 0-based panel index as `(a)`, `(b)`, ..., `(z)`, `(aa)`, ...
fn panel_letter(index: usize) -> String {
    let mut n = index;
    let mut chars = Vec::new();
    loop {
        chars.push((b'a' + (n % 26) as u8) as char);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    chars.reverse();
    let letters: String = chars.into_iter().collect();
    format!("({letters})")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::linspace;

    #[test]
    fn two_by_two_figure_renders_panel_letters_and_super_title() {
        let x = linspace(0.0, 1.0, 11);
        let mut fig = Figure::new(640.0, 440.0);
        fig.grid(2, 2).title("Four curves").panel_letters(true);
        for i in 0..4 {
            let p = (i + 1) as f64;
            let y: Vec<f64> = x.iter().map(|v| v.powf(p)).collect();
            let ax = fig.subplot(i);
            ax.plot(&x, &y).label(&format!("$x^{{{p}}}$"));
            ax.grid_labels_legend("$x$", "$y$");
        }
        let svg = fig.finish();
        assert!(svg.contains(">Four curves</text>"));
        assert!(svg.contains(">(a)</text>"));
        assert!(svg.contains(">(b)</text>"));
        assert!(svg.contains(">(c)</text>"));
        assert!(svg.contains(">(d)</text>"));
        assert_eq!(svg, fig.finish());
    }

    #[test]
    fn spanning_panels_work() {
        let mut fig = Figure::new(500.0, 360.0);
        fig.grid(2, 2);
        fig.axes_span(0..1, 0..2).plot(&[0.0, 1.0], &[0.0, 1.0]);
        fig.axes(1, 0).plot(&[0.0, 1.0], &[1.0, 0.0]);
        fig.axes(1, 1).plot(&[0.0, 1.0], &[0.0, 0.5]);
        let svg = fig.finish();
        assert_eq!(svg.matches("<clipPath ").count(), 3);
        assert_eq!(panel_letter(26), "(aa)");
        assert_eq!(panel_letter(27), "(ab)");
        assert_eq!(panel_letter(52), "(ba)");
    }

    #[test]
    fn shared_group_limits_reject_empty_groups() {
        assert_eq!(shared_group_limits(&[], Scale::Linear, true), None);
        assert_eq!(shared_group_limits(&[], Scale::Log10, false), None);
    }

    #[test]
    fn share_x_and_share_y_unify_matching_symlog_and_isolate_differing_symlog() {
        let s1 = Scale::Symlog {
            linthresh: 0.2,
            linscale: 1.15,
        };
        let s2 = Scale::Symlog {
            linthresh: 1.0,
            linscale: 1.15,
        };

        // Matching symlog scales share x limits across rows in the same column and hide top tick labels.
        let mut fig_same = Figure::new(400.0, 360.0);
        fig_same.grid(2, 1).share_x(true);
        fig_same.axes(0, 0).x_scale(s1).plot(&[-0.2, 10.0], &[0.0, 1.0]);
        fig_same.axes(1, 0).x_scale(s1).plot(&[-0.2, 1000.0], &[0.0, 2.0]);
        let svg_same = fig_same.finish();
        assert_eq!(svg_same.matches(">1000</text>").count(), 1);

        // Differing symlog scales stay independent even with share_x(true) / share_y(true).
        let mut fig_diff = Figure::new(400.0, 360.0);
        fig_diff.grid(2, 1).share_x(true);
        fig_diff.axes(0, 0).x_scale(s1).xlim(-0.3, 10.0).plot(&[-0.2, 10.0], &[0.0, 1.0]);
        fig_diff.axes(1, 0).x_scale(s2).xlim(-2.0, 1000.0).plot(&[-1.0, 1000.0], &[0.0, 2.0]);
        let svg_diff = fig_diff.finish();
        assert!(svg_diff.contains(">0.2</text>"));
        assert!(svg_diff.contains(">1000</text>"));

        let mut fig_y = Figure::new(500.0, 260.0);
        fig_y.grid(1, 2).share_y(true);
        fig_y.axes(0, 0).y_scale(s1).plot(&[0.0, 1.0], &[-0.2, 10.0]);
        fig_y.axes(0, 1).y_scale(s1).plot(&[0.0, 1.0], &[-0.2, 1000.0]);
        let svg_y = fig_y.finish();
        assert_eq!(svg_y.matches(">1000</text>").count(), 1);

        // Matching y_break / x_break shares limits; differing breaks stay independent.
        let mut fig_brk_same = Figure::new(500.0, 260.0);
        fig_brk_same.grid(1, 2).share_y(true);
        fig_brk_same
            .axes(0, 0)
            .y_break(0.0, 20.0)
            .ylim(0.0, 70.0)
            .plot(&[0.0, 1.0], &[25.0, 60.0]);
        fig_brk_same
            .axes(0, 1)
            .y_break(0.0, 20.0)
            .ylim(0.0, 70.0)
            .plot(&[0.0, 1.0], &[30.0, 65.0]);
        assert_eq!(fig_brk_same.finish().matches(">60</text>").count(), 1);

        let mut fig_brk_diff = Figure::new(500.0, 260.0);
        fig_brk_diff.grid(1, 2).share_y(true);
        fig_brk_diff
            .axes(0, 0)
            .y_break(0.0, 20.0)
            .ylim(0.0, 70.0)
            .plot(&[0.0, 1.0], &[25.0, 60.0]);
        fig_brk_diff.axes(0, 1).ylim(0.0, 70.0).plot(&[0.0, 1.0], &[30.0, 65.0]);
        assert_eq!(fig_brk_diff.finish().matches(">60</text>").count(), 2);

        let mut fig_xbrk_diff = Figure::new(360.0, 360.0);
        fig_xbrk_diff.grid(2, 1).share_x(true);
        fig_xbrk_diff
            .axes(0, 0)
            .x_break(0.0, 20.0)
            .xlim(0.0, 60.0)
            .plot(&[25.0, 55.0], &[0.0, 1.0]);
        fig_xbrk_diff.axes(1, 0).xlim(0.0, 60.0).plot(&[25.0, 55.0], &[0.0, 1.0]);
        assert_eq!(fig_xbrk_diff.finish().matches(">40</text>").count(), 2);
    }
}
