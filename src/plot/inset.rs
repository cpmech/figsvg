//! Magnified inset axes with zoom indicator box and corner connectors.

use crate::canvas::Canvas;
use crate::geom::{Pt, Rect};
use crate::plot::axes::{Axes, DataMap};
use crate::style::{Color, LineStyle, Stroke, GRAY_MID};

/// Corner of a rectangle used by [`InsetSpec::connector_corners`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    /// Bottom-left corner (`[left, bottom]`).
    LowerLeft,
    /// Bottom-right corner (`[right, bottom]`).
    LowerRight,
    /// Top-left corner (`[left, top]`).
    UpperLeft,
    /// Top-right corner (`[right, top]`).
    UpperRight,
}

impl Corner {
    fn of(self, r: Rect) -> Pt {
        match self {
            Self::LowerLeft => [r.left(), r.bottom()],
            Self::LowerRight => [r.right(), r.bottom()],
            Self::UpperLeft => [r.left(), r.top()],
            Self::UpperRight => [r.right(), r.top()],
        }
    }
}

/// A magnified sub-[`Axes`] placed inside a parent [`Axes`] at normalized plot coordinates `(u0, v0, width, height)`.
///
/// `(u0, v0)` is the **lower-left** corner of the inset in `[0, 1] × [0, 1]` axes coordinates
/// (matching Matplotlib/plotpy: `u0 = 0` is left, `v0 = 0` is bottom, `v0 = 1` is top).
pub struct InsetSpec {
    pub(crate) u0: f64,
    pub(crate) v0: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) axes: Axes,
    pub(crate) show_indicator: bool,
    pub(crate) indicator_stroke: Stroke,
    pub(crate) connector_corners: Option<(Corner, Corner)>,
}

impl InsetSpec {
    /// Creates an inset at normalized `(u0, v0, width, height)` inside the parent plot box.
    pub fn new(u0: f64, v0: f64, width: f64, height: f64) -> Self {
        let mut axes = Axes::new();
        axes.plot_background(Some(Color::WHITE)).font_sizes(7.5, 8.5, 8.5).margins(0.0, 0.0);
        let finite_clamp = |v: f64, lo: f64, hi: f64, fallback: f64| -> f64 {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                fallback
            }
        };
        Self {
            u0: finite_clamp(u0, 0.0, 0.95, 0.55),
            v0: finite_clamp(v0, 0.0, 0.95, 0.55),
            width: finite_clamp(width, 0.05, 1.0, 0.35),
            height: finite_clamp(height, 0.05, 1.0, 0.35),
            axes,
            show_indicator: true,
            indicator_stroke: Stroke::hairline().with_color(GRAY_MID).with_style(LineStyle::Dashed),
            connector_corners: None,
        }
    }

    /// Returns a mutable reference to the inset's inner [`Axes`] for plotting and styling.
    pub fn axes_mut(&mut self) -> &mut Axes {
        &mut self.axes
    }

    /// Enables or disables the zoom indicator rectangle and connector lines (default `true`).
    pub fn indicator(&mut self, show: bool) -> &mut Self {
        self.show_indicator = show;
        self
    }

    /// Sets the stroke for the zoom indicator rectangle and connector lines.
    pub fn indicator_stroke(&mut self, stroke: Stroke) -> &mut Self {
        self.indicator_stroke = stroke;
        self
    }

    /// Overrides the automatic connector pair by connecting the given two corners of the zoom
    /// window to the matching corners of the inset plot frame.
    pub fn connector_corners(&mut self, first: Corner, second: Corner) -> &mut Self {
        self.connector_corners = Some((first, second));
        self
    }

    /// Renders the indicator box/connectors and the inset `Axes` onto `canvas`.
    pub(crate) fn render(&self, canvas: &mut Canvas, parent_map: &DataMap) {
        let pr = parent_map.plot_rect();
        let ix = pr.left() + self.u0 * pr.width;
        let iw = self.width * pr.width;
        let ih = self.height * pr.height;
        let iy = pr.bottom() - (self.v0 + self.height) * pr.height;
        let inset_rect = Rect::new(ix, iy, iw, ih);

        // Paint crisp white backdrop behind the inset (including its ticks) first so parent lines do not bleed through.
        canvas.rounded_rect(
            inset_rect.x - 1.0,
            inset_rect.y - 1.0,
            inset_rect.width + 2.0,
            inset_rect.height + 2.0,
            2.0,
            &Stroke::none(),
            Some(Color::WHITE.fill_alpha(0.95)),
        );

        // Draw indicator rectangle and two clean connecting lines from parent data zoom window to the inset's inner plot frame.
        let target_rect = self.axes.resolve_plot_rect(inset_rect).unwrap_or(inset_rect);
        if self.show_indicator {
            let (zxmin, zxmax, zymin, zymax) = self.axes.resolve_bounds();
            if let (Some(bl), Some(tr)) = (parent_map.to_px(zxmin, zymin), parent_map.to_px(zxmax, zymax)) {
                let rx = bl[0].min(tr[0]);
                let ry = bl[1].min(tr[1]);
                let rw = (tr[0] - bl[0]).abs();
                let rh = (tr[1] - bl[1]).abs();
                let zoom_rect = Rect::new(rx, ry, rw, rh);
                canvas.rect(rx, ry, rw, rh, &self.indicator_stroke, None);

                // Connect explicit corners when requested; otherwise pick the two clean facing-edge pairs.
                let pairs = if let Some((c1, c2)) = self.connector_corners {
                    [(c1.of(zoom_rect), c1.of(target_rect)), (c2.of(zoom_rect), c2.of(target_rect))]
                } else if target_rect.left() >= zoom_rect.right() {
                    [
                        ([zoom_rect.right(), zoom_rect.top()], [target_rect.left(), target_rect.top()]),
                        ([zoom_rect.right(), zoom_rect.bottom()], [target_rect.left(), target_rect.bottom()]),
                    ]
                } else if target_rect.right() <= zoom_rect.left() {
                    [
                        ([zoom_rect.left(), zoom_rect.top()], [target_rect.right(), target_rect.top()]),
                        ([zoom_rect.left(), zoom_rect.bottom()], [target_rect.right(), target_rect.bottom()]),
                    ]
                } else if target_rect.bottom() <= zoom_rect.top() {
                    [
                        ([zoom_rect.left(), zoom_rect.top()], [target_rect.left(), target_rect.bottom()]),
                        ([zoom_rect.right(), zoom_rect.top()], [target_rect.right(), target_rect.bottom()]),
                    ]
                } else {
                    [
                        ([zoom_rect.left(), zoom_rect.bottom()], [target_rect.left(), target_rect.top()]),
                        ([zoom_rect.right(), zoom_rect.bottom()], [target_rect.right(), target_rect.top()]),
                    ]
                };
                for (a, b) in pairs {
                    canvas.line(a, b, &self.indicator_stroke);
                }
            }
        }

        self.axes.render_to(canvas, inset_rect);
    }
}
