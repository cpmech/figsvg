//! Slope indicator triangles for linear and log-log convergence plots.

use crate::canvas::{Anchor, Canvas};
use crate::plot::axes::DataMap;
use crate::plot::ticks::Scale;
use crate::style::{Color, Stroke, GRAY_TINT, TICK_PX};

/// A right-triangle slope icon displaying `run : rise` (for example `1 : 2` on a log-log convergence plot).
#[derive(Clone, Debug, PartialEq)]
pub struct SlopeIcon {
    pub(crate) slope: f64,
    pub(crate) x_center: f64,
    pub(crate) y_center: f64,
    pub(crate) above: bool,
    pub(crate) length_frac: f64,
    pub(crate) length_px: Option<f64>,
    pub(crate) offset_px: f64,
    pub(crate) stroke: Stroke,
    pub(crate) fill: Color,
    pub(crate) font_size: f64,
    pub(crate) text_h: String,
    pub(crate) text_v: Option<String>,
    pub(crate) show_text: bool,
}

impl SlopeIcon {
    /// Creates a slope icon for `slope` centered near data coordinates `(x_center, y_center)`.
    pub fn new(slope: f64, x_center: f64, y_center: f64) -> Self {
        Self {
            slope,
            x_center,
            y_center,
            above: false,
            length_frac: 0.11,
            length_px: None,
            offset_px: 6.0,
            stroke: Stroke::hairline().with_color(Color::BLACK).with_width(0.8),
            fill: GRAY_TINT,
            font_size: TICK_PX - 0.5,
            text_h: "1".to_string(),
            text_v: None,
            show_text: true,
        }
    }

    /// Places the triangle above the line when `true`, or below when `false` (default).
    pub fn above(&mut self, flag: bool) -> &mut Self {
        self.above = flag;
        self
    }

    /// Sets the horizontal leg length as a fraction of the plot box width in `(0.02, 0.6)` (default `0.11`).
    pub fn length(&mut self, fraction: f64) -> &mut Self {
        if fraction.is_finite() && fraction > 0.02 && fraction < 0.6 {
            self.length_frac = fraction;
            self.length_px = None;
        }
        self
    }

    /// Sets an explicit horizontal leg length in page pixels (clamped to `14.0..=120.0`).
    pub fn length_px(&mut self, px: f64) -> &mut Self {
        if px.is_finite() && px > 0.0 {
            self.length_px = Some(px.clamp(14.0, 120.0));
        }
        self
    }

    /// Sets the vertical pixel offset away from the curve (default `6.0`).
    pub fn offset_px(&mut self, px: f64) -> &mut Self {
        if px.is_finite() {
            self.offset_px = px;
        }
        self
    }

    /// Sets the triangle fill color.
    pub fn fill(&mut self, color: Color) -> &mut Self {
        self.fill = color;
        self
    }

    /// Sets the triangle outline stroke.
    pub fn stroke(&mut self, stroke: Stroke) -> &mut Self {
        self.stroke = stroke;
        self
    }

    /// Overrides the horizontal ("run") label (default `"1"`).
    pub fn text_h(&mut self, text: &str) -> &mut Self {
        self.text_h = text.to_string();
        self
    }

    /// Overrides the vertical ("rise") label (default is `|slope|`).
    pub fn text_v(&mut self, text: &str) -> &mut Self {
        self.text_v = Some(text.to_string());
        self
    }

    /// Shows or hides the run/rise text labels.
    pub fn show_text(&mut self, show: bool) -> &mut Self {
        self.show_text = show;
        self
    }

    /// Renders the slope triangle and its run/rise labels using `map`.
    pub(crate) fn render(&self, canvas: &mut Canvas, map: &DataMap, x_scale: Scale, y_scale: Scale) {
        if !self.slope.is_finite() || !self.x_center.is_finite() || !self.y_center.is_finite() {
            return;
        }
        let Some(pc) = map.to_px(self.x_center, self.y_center) else {
            return;
        };

        // Compute the visual pixel slope `m_px = d(py)/d(px)` accurately for both linear and log scales.
        let p_step = match (x_scale, y_scale) {
            (Scale::Linear, Scale::Linear) => map.to_px(self.x_center + 1.0, self.y_center + self.slope),
            (Scale::Log10, Scale::Log10) => map.to_px(self.x_center * 10.0, self.y_center * 10.0_f64.powf(self.slope)),
            (Scale::Log10, Scale::Linear) => map.to_px(self.x_center * 10.0, self.y_center + self.slope),
            (Scale::Linear, Scale::Log10) => map.to_px(self.x_center + 1.0, self.y_center * 10.0_f64.powf(self.slope)),
        };
        let Some(p1) = p_step else {
            return;
        };
        let dpx = p1[0] - pc[0];
        let dpy = p1[1] - pc[1];
        if dpx.abs() < 1e-9 {
            return;
        }
        let m_px = dpy / dpx;

        let half_w = match self.length_px {
            Some(px) => px * 0.5,
            None => (map.plot_rect().width * self.length_frac * 0.5).clamp(7.0, 42.0),
        };
        let half_h = (m_px * half_w).clamp(-map.plot_rect().height * 0.28, map.plot_rect().height * 0.28);
        let shift_y = if self.above { -self.offset_px } else { self.offset_px };

        let cx = pc[0];
        let cy = pc[1] + shift_y;

        // Hypotenuse endpoints in page pixels: p_left at cx - half_w, p_right at cx + half_w.
        let p_left = [cx - half_w, cy - half_h];
        let p_right = [cx + half_w, cy + half_h];

        // Choose the right-angle corner from the visual pixel slope `m_px` so `above`/`below`
        // remains accurate even when either axis is inverted.
        // In SVG, +y is downward; `m_px <= 0` means the curve rises from left to right.
        let corner_on_left = if m_px <= 0.0 { self.above } else { !self.above };
        let corner = if corner_on_left {
            [p_left[0], p_right[1]]
        } else {
            [p_right[0], p_left[1]]
        };

        canvas.polygon(&[p_left, corner, p_right], &self.stroke, Some(self.fill.fill()));

        if !self.show_text {
            return;
        }

        let rise_text = self.text_v.clone().unwrap_or_else(|| format_slope(self.slope.abs()));

        // Horizontal leg midpoint & vertical leg midpoint.
        let horiz_x = cx;
        let horiz_y = corner[1];
        let horiz_above = corner[1] < (p_left[1] + p_right[1]) * 0.5;
        let h_label_y = if horiz_above {
            horiz_y - 3.0
        } else {
            horiz_y + self.font_size * 0.92 + 2.0
        };
        canvas.rich_text(&self.text_h, [horiz_x, h_label_y], self.font_size, Anchor::MiddleBaseline, Color::BLACK);

        let vert_x = corner[0];
        let vert_y = cy + self.font_size * 0.30;
        if corner_on_left {
            canvas.rich_text(&rise_text, [vert_x - 3.5, vert_y], self.font_size, Anchor::EndBaseline, Color::BLACK);
        } else {
            canvas.rich_text(&rise_text, [vert_x + 3.5, vert_y], self.font_size, Anchor::StartBaseline, Color::BLACK);
        }
    }
}

fn format_slope(v: f64) -> String {
    if v.abs() < 1e15 && (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else if v.abs() >= 1e15 {
        format!("{v:.2e}")
    } else {
        let mut s = format!("{v:.2}");
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slope_icon_formats_integer_and_decimal_slopes() {
        assert_eq!(format_slope(2.0), "2");
        assert_eq!(format_slope(1.5), "1.5");
        assert_eq!(format_slope(0.75), "0.75");
        assert_eq!(format_slope(2.001), "2");
    }
}
