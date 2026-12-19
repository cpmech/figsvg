//! Plot legend layout, automatic least-overlap placement, and rendering.

use crate::canvas::{Anchor, Canvas};
use crate::geom::{Pt, Rect};
use crate::math::estimate_rich_width;
use crate::style::{Color, Fill, MarkerStyle, Stroke, GRAY_MID, TICK_PX};

/// Corner or edge of a legend box anchored to a [`LegendPos::Fractional`] point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoxAnchor {
    /// Lower-left corner of the legend box.
    LowerLeft,
    /// Lower-center edge of the legend box.
    LowerCenter,
    /// Lower-right corner of the legend box.
    LowerRight,
    /// Center-left edge of the legend box.
    CenterLeft,
    /// Center of the legend box.
    #[default]
    Center,
    /// Center-right edge of the legend box.
    CenterRight,
    /// Upper-left corner of the legend box.
    UpperLeft,
    /// Upper-center edge of the legend box.
    UpperCenter,
    /// Upper-right corner of the legend box.
    UpperRight,
}

/// Placement of a plot legend relative to the axes frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum LegendPos {
    /// Automatically picks the inside position with the least overlap against plotted data.
    #[default]
    Best,
    /// Upper-right corner inside the axes frame.
    UpperRight,
    /// Upper-left corner inside the axes frame.
    UpperLeft,
    /// Upper-center edge inside the axes frame.
    UpperCenter,
    /// Lower-right corner inside the axes frame.
    LowerRight,
    /// Lower-left corner inside the axes frame.
    LowerLeft,
    /// Lower-center edge inside the axes frame.
    LowerCenter,
    /// Vertically centered on the right inside the axes frame.
    CenterRight,
    /// Vertically centered on the left inside the axes frame.
    CenterLeft,
    /// Positioned at normalized axes-fraction coordinates `(u, v)` (where `(0, 0)` is lower-left
    /// and `(1, 1)` is upper-right; values outside `[0, 1]` are allowed). Never reserves outer margin.
    Fractional {
        /// Horizontal axes fraction (`0.0` = left spine, `1.0` = right spine).
        u: f64,
        /// Vertical axes fraction (`0.0` = bottom spine, `1.0` = top spine).
        v: f64,
        /// Which corner or edge of the legend box sits at `(u, v)`.
        anchor: BoxAnchor,
    },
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
    pub(crate) pos: LegendPos,
    pub(crate) num_col: usize,
    pub(crate) num_row: usize,
    pub(crate) col_gap: f64,
    pub(crate) frame: bool,
    pub(crate) font_size: f64,
    pub(crate) handle_len: f64,
    pub(crate) title: Option<String>,
    pub(crate) background: Fill,
    pub(crate) border: Stroke,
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
            num_row: 0,
            col_gap: 12.0,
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

    /// Sets the target number of rows (`0` = automatic; derives columns when `num_col == 0`).
    pub fn num_row(&mut self, rows: usize) -> &mut Self {
        self.num_row = rows;
        self
    }

    /// Sets a grid pattern of `(rows, cols)` for legend entries (for example `2 x 3`, `2 x 4`, or `3 x 3`).
    ///
    /// When `cols > 0`, entries wrap row-by-row across `cols` columns (clamped to the entry count).
    /// When `cols == 0` and `rows > 0`, the column count is computed as `ceil(entries / rows)`.
    pub fn grid(&mut self, rows: usize, cols: usize) -> &mut Self {
        self.num_row = rows;
        self.num_col = cols;
        self
    }

    /// Sets the horizontal gap in pixels between legend columns (default `12.0`).
    pub fn col_gap(&mut self, gap_px: f64) -> &mut Self {
        if gap_px.is_finite() && gap_px >= 0.0 {
            self.col_gap = gap_px;
        }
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
        let col_gap = self.col_gap;
        let row_h = (self.font_size * 1.45).max(9.0);

        let item_widths: Vec<f64> = entries
            .iter()
            .map(|e| self.handle_len + handle_gap + estimate_rich_width(&e.label, self.font_size) * 1.15 + 3.5)
            .collect();

        let cols = if entries.is_empty() {
            1
        } else if self.num_col > 0 {
            self.num_col.min(entries.len())
        } else if self.num_row > 0 {
            entries.len().div_ceil(self.num_row).min(entries.len()).max(1)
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
        let max_w = if matches!(self.pos, LegendPos::OutsideTop | LegendPos::OutsideBottom) {
            (page_rect.width - 8.0).max(80.0)
        } else if self.pos.is_outside() {
            page_rect.width
        } else {
            plot_rect.width
        };
        let layout = self.layout(entries, max_w);
        let rect = self.place_rect(&layout, plot_rect, page_rect, occupied_points, outside_anchor_y);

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

    fn place_rect(&self, layout: &LegendLayout, plot_rect: Rect, page_rect: Rect, occupied_points: &[Pt], outside_anchor_y: f64) -> Rect {
        let inset = 6.0;
        let clamp_outside_x = |centered_x: f64| -> f64 {
            let min_x = page_rect.left() + 4.0;
            let max_x = (page_rect.right() - 4.0 - layout.width).max(min_x);
            centered_x.clamp(min_x, max_x)
        };
        let candidate = |pos: LegendPos| -> Rect {
            match pos {
                LegendPos::UpperRight | LegendPos::Best => Rect::new(
                    plot_rect.right() - inset - layout.width,
                    plot_rect.top() + inset,
                    layout.width,
                    layout.height,
                ),
                LegendPos::UpperLeft => Rect::new(plot_rect.left() + inset, plot_rect.top() + inset, layout.width, layout.height),
                LegendPos::UpperCenter => Rect::new(
                    plot_rect.center()[0] - layout.width * 0.5,
                    plot_rect.top() + inset,
                    layout.width,
                    layout.height,
                ),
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
                LegendPos::LowerCenter => Rect::new(
                    plot_rect.center()[0] - layout.width * 0.5,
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
                LegendPos::Fractional { u, v, anchor } => {
                    let uu = if u.is_finite() { u } else { 0.5 };
                    let vv = if v.is_finite() { v } else { 0.5 };
                    let ax_x = plot_rect.left() + uu * plot_rect.width;
                    let ax_y = plot_rect.bottom() - vv * plot_rect.height;
                    let x = match anchor {
                        BoxAnchor::LowerLeft | BoxAnchor::CenterLeft | BoxAnchor::UpperLeft => ax_x,
                        BoxAnchor::LowerCenter | BoxAnchor::Center | BoxAnchor::UpperCenter => ax_x - layout.width * 0.5,
                        BoxAnchor::LowerRight | BoxAnchor::CenterRight | BoxAnchor::UpperRight => ax_x - layout.width,
                    };
                    let y = match anchor {
                        BoxAnchor::UpperLeft | BoxAnchor::UpperCenter | BoxAnchor::UpperRight => ax_y,
                        BoxAnchor::CenterLeft | BoxAnchor::Center | BoxAnchor::CenterRight => ax_y - layout.height * 0.5,
                        BoxAnchor::LowerLeft | BoxAnchor::LowerCenter | BoxAnchor::LowerRight => ax_y - layout.height,
                    };
                    Rect::new(x, y, layout.width, layout.height)
                }
                LegendPos::OutsideTop => Rect::new(
                    clamp_outside_x(plot_rect.center()[0] - layout.width * 0.5),
                    outside_anchor_y,
                    layout.width,
                    layout.height,
                ),
                LegendPos::OutsideBottom => Rect::new(
                    clamp_outside_x(plot_rect.center()[0] - layout.width * 0.5),
                    outside_anchor_y,
                    layout.width,
                    layout.height,
                ),
                LegendPos::OutsideRight => Rect::new(plot_rect.right() + 8.0, plot_rect.top(), layout.width, layout.height),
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
        let rect = legend.place_rect(&layout, plot_rect, plot_rect, &occupied, 0.0);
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
        let placed = def.place_rect(&lay, plot_rect, plot_rect, &occupied, 0.0);
        assert!(placed.width > 0.0);
    }

    #[test]
    fn lower_center_upper_center_fractional_and_outside_right_placement() {
        let entries = vec![LegendEntry {
            label: "series".to_string(),
            swatch: LegendSwatch::Line {
                stroke: Stroke::curve(STEEL_BLUE),
                marker: None,
            },
        }];
        let plot_rect = Rect::new(40.0, 20.0, 200.0, 100.0);
        let mut leg = Legend::new();
        let lay = leg.layout(&entries, plot_rect.width);

        leg.pos(LegendPos::UpperCenter);
        let uc = leg.place_rect(&lay, plot_rect, plot_rect, &[], 0.0);
        assert!((uc.center()[0] - plot_rect.center()[0]).abs() < 1e-9);
        assert!((uc.top() - (plot_rect.top() + 6.0)).abs() < 1e-9);

        leg.pos(LegendPos::LowerCenter);
        let lc = leg.place_rect(&lay, plot_rect, plot_rect, &[], 0.0);
        assert!((lc.center()[0] - plot_rect.center()[0]).abs() < 1e-9);
        assert!((lc.bottom() - (plot_rect.bottom() - 6.0)).abs() < 1e-9);

        // Fractional anchor arithmetic across all 9 BoxAnchor variants.
        assert!(!LegendPos::Fractional {
            u: 0.5,
            v: 0.02,
            anchor: BoxAnchor::LowerCenter,
        }
        .is_outside());
        for anchor in [
            BoxAnchor::LowerLeft,
            BoxAnchor::LowerCenter,
            BoxAnchor::LowerRight,
            BoxAnchor::CenterLeft,
            BoxAnchor::Center,
            BoxAnchor::CenterRight,
            BoxAnchor::UpperLeft,
            BoxAnchor::UpperCenter,
            BoxAnchor::UpperRight,
        ] {
            leg.pos(LegendPos::Fractional { u: 0.5, v: 0.5, anchor });
            let r = leg.place_rect(&lay, plot_rect, plot_rect, &[], 0.0);
            assert_eq!(r.width, lay.width);
            assert_eq!(r.height, lay.height);
        }
        leg.pos(LegendPos::Fractional {
            u: 0.5,
            v: 0.0,
            anchor: BoxAnchor::LowerCenter,
        });
        let fr = leg.place_rect(&lay, plot_rect, plot_rect, &[], 0.0);
        assert!((fr.center()[0] - plot_rect.center()[0]).abs() < 1e-9);
        assert!((fr.bottom() - plot_rect.bottom()).abs() < 1e-9);

        // OutsideRight regression: stays right of plot_rect.
        assert!(LegendPos::OutsideRight.is_outside());
        leg.pos(LegendPos::OutsideRight);
        let or = leg.place_rect(&lay, plot_rect, plot_rect, &[], 0.0);
        assert!((or.left() - (plot_rect.right() + 8.0)).abs() < 1e-9);
    }

    #[test]
    fn outside_top_grid_and_page_clamping() {
        let entries: Vec<LegendEntry> = (1..=8)
            .map(|i| LegendEntry {
                label: format!("Long Series Label {i}"),
                swatch: LegendSwatch::Line {
                    stroke: Stroke::curve(STEEL_BLUE),
                    marker: None,
                },
            })
            .collect();
        let page_rect = Rect::new(0.0, 0.0, 385.0, 236.0);
        let plot_rect = Rect::new(62.0, 44.0, 315.0, 152.0);

        // 2x4 explicit grid via grid(2, 4) and compact col_gap.
        let mut leg = Legend::new();
        leg.pos(LegendPos::OutsideTop).grid(2, 4).col_gap(8.0).font_size(8.0);
        let lay_2x4 = leg.layout(&entries, page_rect.width - 8.0);
        assert_eq!(lay_2x4.cols, 4);
        let placed = leg.place_rect(&lay_2x4, plot_rect, page_rect, &[], 6.0);
        assert!(placed.left() >= page_rect.left() + 4.0 - 1e-9);
        assert!(placed.right() <= page_rect.right() - 4.0 + 1e-9 || lay_2x4.width > page_rect.width - 8.0);

        // 3x3 layout via num_row(3) with num_col(0) on 9 entries.
        let mut entries9 = entries.clone();
        entries9.push(entries[0].clone());
        let mut leg_row = Legend::new();
        leg_row.pos(LegendPos::OutsideTop).num_row(3).col_gap(-2.0).col_gap(f64::NAN);
        assert!((leg_row.col_gap - 12.0).abs() < 1e-9);
        let lay_3x3 = leg_row.layout(&entries9, page_rect.width - 8.0);
        assert_eq!(lay_3x3.cols, 3);
    }
}
