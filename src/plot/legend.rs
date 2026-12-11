//! Plot legend layout, automatic least-overlap placement, and rendering.

use crate::canvas::{Anchor, Canvas};
use crate::geom::{Pt, Rect};
use crate::math::estimate_rich_width;
use crate::style::{Color, Fill, MarkerStyle, Stroke, GRAY_MID, TICK_PX};

/// Placement of a plot legend relative to the axes frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LegendPos {
    /// Automatically picks the inside position with the least overlap against plotted data.
    #[default]
    Best,
    /// Upper-right corner inside the axes frame.
    UpperRight,
    /// Upper-left corner inside the axes frame.
    UpperLeft,
    /// Lower-right corner inside the axes frame.
    LowerRight,
    /// Lower-left corner inside the axes frame.
    LowerLeft,
    /// Vertically centered on the right inside the axes frame.
    CenterRight,
    /// Vertically centered on the left inside the axes frame.
    CenterLeft,
    /// Centered above the axes frame (below the title, if any).
    OutsideTop,
    /// Centered below the x-axis label.
    OutsideBottom,
    /// To the right of the axes frame.
    OutsideRight,
}

impl LegendPos {
    /// Returns `true` when this position reserves space outside the axes box.
    pub const fn is_outside(self) -> bool {
        matches!(self, Self::OutsideTop | Self::OutsideBottom | Self::OutsideRight)
    }
}

/// Visual sample drawn beside a legend label.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LegendSwatch {
    /// A horizontal line sample with an optional centered marker.
    Line {
        /// Line stroke (width `0.0` omits the line for marker-only scatter series).
        stroke: Stroke,
        /// Optional marker centered on the sample line.
        marker: Option<MarkerStyle>,
    },
    /// A small filled/stroked rectangle sample (for `FillBetween`, bars, histograms, contours).
    Patch {
        /// Interior fill.
        fill: Option<Fill>,
        /// Outline stroke.
        stroke: Stroke,
    },
}

/// One item displayed inside a legend.
#[derive(Clone, Debug, PartialEq)]
pub struct LegendEntry {
    /// Display label (supports inline `$...$` math).
    pub label: String,
    /// Visual swatch drawn beside the label.
    pub swatch: LegendSwatch,
}

/// Legend styling and layout configuration.
#[derive(Clone, Debug, PartialEq)]
pub struct Legend {
    /// Placement inside or outside the axes box.
    pub pos: LegendPos,
    /// Number of columns (`0` chooses automatically: 1 inside/right, or multi-column for top/bottom).
    pub num_col: usize,
    /// Whether to draw the legend box border and backdrop.
    pub frame: bool,
    /// Font size of legend entries, in pixels.
    pub font_size: f64,
    /// Width of the swatch handle, in pixels.
    pub handle_len: f64,
    /// Optional legend title rendered at the top of the box.
    pub title: Option<String>,
    /// Backdrop fill when `frame` is `true`.
    pub background: Fill,
    /// Border stroke when `frame` is `true`.
    pub border: Stroke,
}

impl Default for Legend {
    fn default() -> Self {
        Self::new()
    }
}

impl Legend {
    /// Creates a legend with publication defaults (`LegendPos::Best`, framed, `TICK_PX` font).
    pub fn new() -> Self {
        Self {
            pos: LegendPos::Best,
            num_col: 0,
            frame: true,
            font_size: TICK_PX,
            handle_len: 18.0,
            title: None,
            background: Color::WHITE.fill_alpha(0.92),
            border: Stroke::hairline().with_color(GRAY_MID),
        }
    }

    /// Sets the legend position.
    pub fn pos(&mut self, pos: LegendPos) -> &mut Self {
        self.pos = pos;
        self
    }

    /// Sets the number of columns (`0` = automatic).
    pub fn num_col(&mut self, cols: usize) -> &mut Self {
        self.num_col = cols;
        self
    }

    /// Enables or disables the legend frame and backdrop.
    pub fn frame(&mut self, show: bool) -> &mut Self {
        self.frame = show;
        self
    }

    /// Sets the font size in pixels.
    pub fn font_size(&mut self, size_px: f64) -> &mut Self {
        if size_px.is_finite() && size_px > 0.0 {
            self.font_size = size_px;
        }
        self
    }

    /// Sets the swatch handle width in pixels.
    pub fn handle_len(&mut self, len_px: f64) -> &mut Self {
        if len_px.is_finite() && len_px > 4.0 {
            self.handle_len = len_px;
        }
        self
    }

    /// Sets an optional title displayed at the top of the legend box.
    pub fn title(&mut self, title: &str) -> &mut Self {
        self.title = if title.is_empty() { None } else { Some(title.to_string()) };
        self
    }

    /// Sets the backdrop fill of the legend box.
    pub fn background(&mut self, fill: Fill) -> &mut Self {
        self.background = fill;
        self
    }

    /// Sets the border stroke of the legend box.
    pub fn border(&mut self, stroke: Stroke) -> &mut Self {
        self.border = stroke;
        self
    }

    /// Computes the pixel dimensions and grid layout of the legend for `entries`.
    pub(crate) fn layout(&self, entries: &[LegendEntry], max_width_px: f64) -> LegendLayout {
        let pad_x = 7.5;
        let pad_y = (self.font_size * 0.58).clamp(3.5, 5.5);
        let handle_gap = 5.5;
        let col_gap = 12.0;
        let row_h = (self.font_size * 1.45).max(9.0);

        let item_widths: Vec<f64> = entries
            .iter()
            .map(|e| self.handle_len + handle_gap + estimate_rich_width(&e.label, self.font_size) * 1.15 + 3.5)
            .collect();

        let cols = if entries.is_empty() {
            1
        } else if self.num_col > 0 {
            self.num_col.min(entries.len())
        } else if matches!(self.pos, LegendPos::OutsideTop | LegendPos::OutsideBottom) {
            // Fit as many entries per row as cleanly fit within `max_width_px`.
            let max_item = item_widths.iter().copied().fold(0.0_f64, f64::max);
            let per_row = if max_item > 0.0 && max_width_px > 0.0 {
                (((max_width_px - 2.0 * pad_x + col_gap) / (max_item + col_gap)).floor() as usize).max(1)
            } else {
                entries.len()
            };
            per_row.min(entries.len())
        } else {
            1
        };

        let rows = entries.len().div_ceil(cols);
        let mut col_widths = vec![0.0_f64; cols];
        for (i, &w) in item_widths.iter().enumerate() {
            let col = i % cols;
            col_widths[col] = col_widths[col].max(w);
        }

        let title_h = if self.title.is_some() { row_h + 2.0 } else { 0.0 };
        let title_w = self.title.as_deref().map_or(0.0, |t| estimate_rich_width(t, self.font_size));

        let content_w = (col_widths.iter().sum::<f64>() + col_gap * cols.saturating_sub(1) as f64).max(title_w);
        let content_h = title_h + row_h * rows as f64;

        LegendLayout {
            width: content_w + 2.0 * pad_x,
            height: content_h + 2.0 * pad_y,
            cols,
            col_widths,
            pad_x,
            pad_y,
            handle_gap,
            col_gap,
            row_h,
            title_h,
        }
    }

    /// Computes the legend bounding rectangle and draws it onto `canvas`.
    pub(crate) fn draw(
        &self,
        canvas: &mut Canvas,
        entries: &[LegendEntry],
        plot_rect: Rect,
        page_rect: Rect,
        occupied_points: &[Pt],
        outside_anchor_y: f64,
    ) {
        if entries.is_empty() {
            return;
        }
        let max_w = if self.pos.is_outside() { page_rect.width } else { plot_rect.width };
        let layout = self.layout(entries, max_w);
        let rect = self.place_rect(&layout, plot_rect, occupied_points, outside_anchor_y);

        if self.frame {
            canvas.rounded_rect(rect.x, rect.y, rect.width, rect.height, 2.5, &self.border, Some(self.background));
        }

        let mut y_cursor = rect.y + layout.pad_y;
        if let Some(title) = &self.title {
            canvas.rich_text(
                title,
                [rect.x + rect.width * 0.5, y_cursor + layout.row_h * 0.72],
                self.font_size,
                Anchor::MiddleBaseline,
                Color::BLACK,
            );
            y_cursor += layout.title_h;
        }

        for (i, entry) in entries.iter().enumerate() {
            let row = i / layout.cols;
            let col = i % layout.cols;
            let col_x: f64 = layout.col_widths[..col].iter().sum::<f64>() + layout.col_gap * col as f64;
            let x0 = rect.x + layout.pad_x + col_x;
            let row_mid_y = y_cursor + (row as f64 + 0.5) * layout.row_h;
            let baseline_y = row_mid_y + self.font_size * 0.30;

            match entry.swatch {
                LegendSwatch::Line { stroke, marker } => {
                    if stroke.width > 0.0 && stroke.opacity > 0.0 {
                        canvas.line([x0, row_mid_y], [x0 + self.handle_len, row_mid_y], &stroke);
                    }
                    if let Some(m) = marker {
                        canvas.marker([x0 + self.handle_len * 0.5, row_mid_y], &m);
                    }
                }
                LegendSwatch::Patch { fill, stroke } => {
                    let h = (self.font_size * 0.75).max(6.0);
                    canvas.rect(x0, row_mid_y - h * 0.5, self.handle_len, h, &stroke, fill);
                }
            }

            canvas.rich_text(
                &entry.label,
                [x0 + self.handle_len + layout.handle_gap, baseline_y],
                self.font_size,
                Anchor::StartBaseline,
                Color::BLACK,
            );
        }
    }

    fn place_rect(&self, layout: &LegendLayout, plot_rect: Rect, occupied_points: &[Pt], outside_anchor_y: f64) -> Rect {
        let inset = 6.0;
        let candidate = |pos: LegendPos| -> Rect {
            match pos {
                LegendPos::UpperRight => Rect::new(
                    plot_rect.right() - inset - layout.width,
                    plot_rect.top() + inset,
                    layout.width,
                    layout.height,
                ),
                LegendPos::UpperLeft => Rect::new(plot_rect.left() + inset, plot_rect.top() + inset, layout.width, layout.height),
                LegendPos::LowerRight => Rect::new(
                    plot_rect.right() - inset - layout.width,
                    plot_rect.bottom() - inset - layout.height,
                    layout.width,
                    layout.height,
                ),
                LegendPos::LowerLeft => Rect::new(
                    plot_rect.left() + inset,
                    plot_rect.bottom() - inset - layout.height,
                    layout.width,
                    layout.height,
                ),
                LegendPos::CenterRight => Rect::new(
                    plot_rect.right() - inset - layout.width,
                    plot_rect.center()[1] - layout.height * 0.5,
                    layout.width,
                    layout.height,
                ),
                LegendPos::CenterLeft => Rect::new(
                    plot_rect.left() + inset,
                    plot_rect.center()[1] - layout.height * 0.5,
                    layout.width,
                    layout.height,
                ),
                LegendPos::OutsideTop => Rect::new(plot_rect.center()[0] - layout.width * 0.5, outside_anchor_y, layout.width, layout.height),
                LegendPos::OutsideBottom => Rect::new(plot_rect.center()[0] - layout.width * 0.5, outside_anchor_y, layout.width, layout.height),
                LegendPos::OutsideRight => Rect::new(plot_rect.right() + 8.0, plot_rect.top(), layout.width, layout.height),
                LegendPos::Best => Rect::new(
                    plot_rect.right() - inset - layout.width,
                    plot_rect.top() + inset,
                    layout.width,
                    layout.height,
                ),
            }
        };

        if self.pos != LegendPos::Best {
            return candidate(self.pos);
        }

        let candidates = [
            LegendPos::UpperRight,
            LegendPos::UpperLeft,
            LegendPos::LowerRight,
            LegendPos::LowerLeft,
            LegendPos::CenterRight,
            LegendPos::CenterLeft,
        ];
        let mut best_rect = candidate(LegendPos::UpperRight);
        let mut best_score = usize::MAX;
        for pos in candidates {
            let rect = candidate(pos);
            let padded = Rect::new(rect.x - 2.0, rect.y - 2.0, rect.width + 4.0, rect.height + 4.0);
            let score = occupied_points.iter().filter(|&&pt| padded.contains(pt)).count();
            if score < best_score {
                best_score = score;
                best_rect = rect;
                if score == 0 {
                    break;
                }
            }
        }
        best_rect
    }
}

/// Computed dimensions of a legend box.
#[derive(Clone, Debug)]
pub(crate) struct LegendLayout {
    pub(crate) width: f64,
    pub(crate) height: f64,
    cols: usize,
    col_widths: Vec<f64>,
    pad_x: f64,
    pad_y: f64,
    handle_gap: f64,
    col_gap: f64,
    row_h: f64,
    title_h: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{Marker, STEEL_BLUE, TERRACOTTA};

    #[test]
    fn best_position_avoids_populated_corners() {
        let entries = vec![
            LegendEntry {
                label: "series A".to_string(),
                swatch: LegendSwatch::Line {
                    stroke: Stroke::curve(STEEL_BLUE),
                    marker: None,
                },
            },
            LegendEntry {
                label: "series B".to_string(),
                swatch: LegendSwatch::Line {
                    stroke: Stroke::curve(TERRACOTTA),
                    marker: Some(MarkerStyle::filled(Marker::Circle, TERRACOTTA)),
                },
            },
        ];
        let legend = Legend::new();
        let plot_rect = Rect::new(40.0, 20.0, 260.0, 180.0);
        // Crowd the upper-right corner so Best picks UpperLeft.
        let occupied: Vec<Pt> = (0..20).map(|i| [230.0 + i as f64 * 2.0, 30.0 + i as f64]).collect();
        let layout = legend.layout(&entries, plot_rect.width);
        let rect = legend.place_rect(&layout, plot_rect, &occupied, 0.0);
        assert!(rect.x < plot_rect.center()[0], "expected UpperLeft, got {rect:?}");
        assert!(rect.y < plot_rect.center()[1], "expected UpperLeft, got {rect:?}");
    }

    #[test]
    fn outside_top_auto_columns_lays_out_horizontally() {
        let entries: Vec<LegendEntry> = ["A", "B", "C"]
            .into_iter()
            .map(|l| LegendEntry {
                label: l.to_string(),
                swatch: LegendSwatch::Line {
                    stroke: Stroke::curve(STEEL_BLUE),
                    marker: None,
                },
            })
            .collect();
        let mut legend = Legend::new();
        legend.pos(LegendPos::OutsideTop);
        let layout = legend.layout(&entries, 300.0);
        assert_eq!(layout.cols, 3);

        // Exercise Legend::default, empty entries, zero width, invalid setters, and full Best scan.
        let mut def = Legend::default();
        def.font_size(0.0).font_size(f64::NAN).handle_len(2.0).title("T").title("");
        assert_eq!(def.layout(&[], 200.0).cols, 1);
        assert!(legend.layout(&entries, 0.0).cols >= 1);

        let plot_rect = Rect::new(20.0, 20.0, 260.0, 180.0);
        // Crowd all 4 corners + center-right so Best scans every candidate without early break.
        let mut occupied = Vec::new();
        for x in [30.0, 50.0, 250.0, 270.0] {
            for y in [30.0, 50.0, 100.0, 110.0, 170.0, 190.0] {
                occupied.push([x, y]);
            }
        }
        let lay = def.layout(&entries, plot_rect.width);
        let placed = def.place_rect(&lay, plot_rect, &occupied, 0.0);
        assert!(placed.width > 0.0);
    }
}
