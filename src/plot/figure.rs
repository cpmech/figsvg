//! Multi-panel figure composition: uniform grids, spanning panels, super-titles, and panel letters.

use std::ops::Range;
use std::path::Path;

use crate::canvas::{Anchor, Canvas};
use crate::geom::Rect;
use crate::plot::axes::Axes;
use crate::style::{Color, PANEL_LETTER_PX};

struct PanelSlot {
    row_range: Range<usize>,
    col_range: Range<usize>,
    axes: Axes,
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
    panel_letters: bool,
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
            panel_letters: false,
            h_gap_px: 10.0,
            v_gap_px: 10.0,
            padding_px: 6.0,
            background: None,
            overlays: Vec::new(),
        }
    }

    /// Configures a uniform `rows × cols` subplot grid (clamped to at least 1×1).
    pub fn grid(&mut self, rows: usize, cols: usize) -> &mut Self {
        self.rows = rows.max(1);
        self.cols = cols.max(1);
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
    /// Automatically expands `rows` or `cols` if `(row, col)` exceeds the current grid size.
    pub fn axes(&mut self, row: usize, col: usize) -> &mut Axes {
        if row + 1 > self.rows {
            self.rows = row + 1;
        }
        if col + 1 > self.cols {
            self.cols = col + 1;
        }
        let target_r = row..(row + 1);
        let target_c = col..(col + 1);
        if let Some(pos) = self
            .panels
            .iter()
            .position(|slot| slot.row_range == target_r && slot.col_range == target_c)
        {
            return &mut self.panels[pos].axes;
        }
        self.panels.push(PanelSlot {
            row_range: target_r,
            col_range: target_c,
            axes: Axes::new(),
        });
        let last = self.panels.len() - 1;
        &mut self.panels[last].axes
    }

    /// Returns a mutable handle to the `index`-th subplot (0-based, row-major) in the current grid.
    pub fn subplot(&mut self, index: usize) -> &mut Axes {
        let cols = self.cols.max(1);
        let row = index / cols;
        let col = index % cols;
        self.axes(row, col)
    }

    /// Adds a panel spanning `row_range` and `col_range` (0-based half-open ranges, like `GridSpec`).
    pub fn axes_span(&mut self, row_range: Range<usize>, col_range: Range<usize>) -> &mut Axes {
        let r0 = row_range.start;
        let r1 = row_range.end.max(r0 + 1);
        let c0 = col_range.start;
        let c1 = col_range.end.max(c0 + 1);
        if r1 > self.rows {
            self.rows = r1;
        }
        if c1 > self.cols {
            self.cols = c1;
        }
        let rr = r0..r1;
        let cr = c0..c1;
        if let Some(pos) = self.panels.iter().position(|s| s.row_range == rr && s.col_range == cr) {
            return &mut self.panels[pos].axes;
        }
        self.panels.push(PanelSlot {
            row_range: rr,
            col_range: cr,
            axes: Axes::new(),
        });
        let last = self.panels.len() - 1;
        &mut self.panels[last].axes
    }

    /// Sets a figure-level super-title centered at the top (supports inline `$...$` math).
    pub fn title(&mut self, title: &str) -> &mut Self {
        self.title = title.to_string();
        self
    }

    /// Automatically draws `(a)`, `(b)`, `(c)`, ... at the top-left of each panel when `true`.
    pub fn panel_letters(&mut self, show: bool) -> &mut Self {
        self.panel_letters = show;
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

    /// Sets an optional opaque page background color (transparent by default).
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

    /// Renders all panels, super-title, panel letters, and overlays into `canvas`.
    pub fn render_to(&self, canvas: &mut Canvas) {
        if let Some(bg) = self.background {
            canvas.set_background(Some(bg));
        }
        let title_size = PANEL_LETTER_PX + 1.0;
        let title_band = if self.title.is_empty() { 0.0 } else { title_size * 1.6 };
        if !self.title.is_empty() {
            canvas.rich_text(
                &self.title,
                [self.width_px * 0.5, self.padding_px + title_size * 0.9],
                title_size,
                Anchor::MiddleBaseline,
                Color::BLACK,
            );
        }

        let grid_rect = Rect::new(
            self.padding_px,
            self.padding_px + title_band,
            (self.width_px - 2.0 * self.padding_px).max(1.0),
            (self.height_px - 2.0 * self.padding_px - title_band).max(1.0),
        );

        let rows = self.rows.max(1);
        let cols = self.cols.max(1);
        let avail_w = (grid_rect.width - self.h_gap_px * (cols - 1) as f64).max(1.0);
        let avail_h = (grid_rect.height - self.v_gap_px * (rows - 1) as f64).max(1.0);
        let col_w = compute_track_sizes(cols, &self.col_ratios, avail_w);
        let row_h = compute_track_sizes(rows, &self.row_ratios, avail_h);
        let col_x = track_offsets(grid_rect.x, &col_w, self.h_gap_px);
        let row_y = track_offsets(grid_rect.y, &row_h, self.v_gap_px);

        for (index, slot) in self.panels.iter().enumerate() {
            let c0 = slot.col_range.start.min(cols - 1);
            let c1 = slot.col_range.end.clamp(c0 + 1, cols);
            let r0 = slot.row_range.start.min(rows - 1);
            let r1 = slot.row_range.end.clamp(r0 + 1, rows);
            let x = col_x[c0];
            let y = row_y[r0];
            let w: f64 = col_w[c0..c1].iter().sum::<f64>() + self.h_gap_px * (c1 - c0 - 1) as f64;
            let h: f64 = row_h[r0..r1].iter().sum::<f64>() + self.v_gap_px * (r1 - r0 - 1) as f64;
            let panel_rect = Rect::new(x, y, w, h);

            slot.axes.render_to(canvas, panel_rect);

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
}
