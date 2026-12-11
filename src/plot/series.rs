//! Plotted data series: line/scatter series, shaded bands (`FillBetween`), and reference lines.

use crate::style::{Color, Fill, LineStyle, Marker, MarkerStyle, Stroke, CURVE_PX, GRAY_MID, MEDIUM_PX};

/// A 2D line and/or marker data series.
///
/// Created directly through [`Axes::plot`](crate::plot::Axes::plot) or
/// [`Axes::scatter`](crate::plot::Axes::scatter), or constructed standalone with [`LinePlot::new`]
/// and added via [`Axes::add_line`](crate::plot::Axes::add_line).
#[derive(Clone, Debug, PartialEq)]
pub struct LinePlot {
    pub(crate) x: Vec<f64>,
    pub(crate) y: Vec<f64>,
    pub(crate) label: String,
    pub(crate) color: Option<Color>,
    pub(crate) line_width: f64,
    pub(crate) line_style: LineStyle,
    pub(crate) line_alpha: f64,
    pub(crate) marker: Marker,
    pub(crate) marker_size: f64,
    pub(crate) marker_every: usize,
    pub(crate) marker_hollow: bool,
    pub(crate) marker_fill: Option<Color>,
    pub(crate) marker_edge_color: Option<Color>,
    pub(crate) marker_edge_width: f64,
    pub(crate) clip: bool,
    pub(crate) twinx: bool,
    pub(crate) zorder: i32,
}

impl LinePlot {
    /// Creates a new line series from equal-length `(x, y)` slices (truncating to the shorter length).
    pub fn new(x: &[f64], y: &[f64]) -> Self {
        let n = x.len().min(y.len());
        Self {
            x: x[..n].to_vec(),
            y: y[..n].to_vec(),
            label: String::new(),
            color: None,
            line_width: CURVE_PX,
            line_style: LineStyle::Solid,
            line_alpha: 1.0,
            marker: Marker::None,
            marker_size: 5.0,
            marker_every: 1,
            marker_hollow: false,
            marker_fill: None,
            marker_edge_color: None,
            marker_edge_width: MEDIUM_PX,
            clip: true,
            twinx: false,
            zorder: 0,
        }
    }

    /// Sets the legend label for this series (supports inline `$...$` math).
    pub fn label(&mut self, label: &str) -> &mut Self {
        self.label = label.to_string();
        self
    }

    /// Sets the primary color of the line (and default marker color).
    pub fn color(&mut self, color: Color) -> &mut Self {
        self.color = Some(color);
        self
    }

    /// Sets the primary color from a `#rrggbb` hex string or color name; invalid strings are ignored.
    pub fn color_str(&mut self, spec: &str) -> &mut Self {
        if let Ok(c) = Color::parse(spec) {
            self.color = Some(c);
        }
        self
    }

    /// Sets the line width in pixels (`0.0` disables the connecting line).
    pub fn width(&mut self, width_px: f64) -> &mut Self {
        if width_px.is_finite() && width_px >= 0.0 {
            self.line_width = width_px;
        }
        self
    }

    /// Sets the draw order for this line series (default `0`; higher values render on top).
    pub fn zorder(&mut self, z: i32) -> &mut Self {
        self.zorder = z;
        self
    }

    /// Disables the connecting line (for marker-only scatter plots).
    pub fn no_line(&mut self) -> &mut Self {
        self.line_width = 0.0;
        self
    }

    /// Sets the dash pattern of the line.
    pub fn style(&mut self, style: LineStyle) -> &mut Self {
        self.line_style = style;
        self
    }

    /// Sets a solid line style (`-`).
    pub fn solid(&mut self) -> &mut Self {
        self.line_style = LineStyle::Solid;
        self
    }

    /// Sets a dashed line style (`--`).
    pub fn dashed(&mut self) -> &mut Self {
        self.line_style = LineStyle::Dashed;
        self
    }

    /// Sets a dotted line style (`:`).
    pub fn dotted(&mut self) -> &mut Self {
        self.line_style = LineStyle::Dotted;
        self
    }

    /// Sets a dash-dot line style (`-.`).
    pub fn dash_dot(&mut self) -> &mut Self {
        self.line_style = LineStyle::DashDot;
        self
    }

    /// Sets the line opacity in `[0, 1]`.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        if alpha.is_finite() {
            self.line_alpha = alpha.clamp(0.0, 1.0);
        }
        self
    }

    /// Sets the marker shape drawn on data points.
    pub fn marker(&mut self, shape: Marker) -> &mut Self {
        self.marker = shape;
        self
    }

    /// Sets the marker diameter/span in pixels.
    pub fn marker_size(&mut self, size_px: f64) -> &mut Self {
        if size_px.is_finite() && size_px > 0.0 {
            self.marker_size = size_px;
        }
        self
    }

    /// Draws a marker on every `stride`-th data point (`1` draws all points).
    pub fn marker_every(&mut self, stride: usize) -> &mut Self {
        self.marker_every = stride.max(1);
        self
    }

    /// Spaces markers evenly so roughly `count` markers appear along the series.
    pub fn marker_count(&mut self, count: usize) -> &mut Self {
        let n = self.x.len();
        let c = count.max(1);
        self.marker_every = if n <= c { 1 } else { (n / c).max(1) };
        self
    }

    /// Draws hollow (white-filled) markers with a colored outline when `true`.
    pub fn marker_hollow(&mut self, hollow: bool) -> &mut Self {
        self.marker_hollow = hollow;
        self
    }

    /// Overrides the marker interior fill color.
    pub fn marker_fill(&mut self, color: Color) -> &mut Self {
        self.marker_fill = Some(color);
        self.marker_hollow = false;
        self
    }

    /// Overrides the marker outline color.
    pub fn marker_edge_color(&mut self, color: Color) -> &mut Self {
        self.marker_edge_color = Some(color);
        self
    }

    /// Sets the marker outline stroke width in pixels.
    pub fn marker_edge_width(&mut self, width_px: f64) -> &mut Self {
        if width_px.is_finite() && width_px >= 0.0 {
            self.marker_edge_width = width_px;
        }
        self
    }

    /// Disables clipping to the axes frame when `true` (useful for markers on the boundary).
    pub fn stop_clip(&mut self, flag: bool) -> &mut Self {
        self.clip = !flag;
        self
    }

    /// Associates this series with the secondary (right-hand) y-axis when `true`.
    pub fn twinx(&mut self, flag: bool) -> &mut Self {
        self.twinx = flag;
        self
    }

    /// Resolves the line stroke using `fallback_color` if no explicit color was chosen.
    pub(crate) fn resolved_stroke(&self, fallback_color: Color) -> Stroke {
        let color = self.color.unwrap_or(fallback_color);
        Stroke {
            width: self.line_width,
            color,
            style: self.line_style,
            opacity: self.line_alpha,
        }
    }

    /// Resolves the marker style using `fallback_color`, returning `None` when markers are off.
    pub(crate) fn resolved_marker(&self, fallback_color: Color) -> Option<MarkerStyle> {
        if matches!(self.marker, Marker::None) {
            return None;
        }
        let base = self.color.unwrap_or(fallback_color);
        let fill = if matches!(self.marker, Marker::Cross | Marker::Plus) {
            None
        } else if self.marker_hollow {
            Some(Fill::solid(Color::WHITE))
        } else {
            Some(Fill::new(self.marker_fill.unwrap_or(base), self.line_alpha))
        };
        let edge_color = self.marker_edge_color.unwrap_or(base);
        Some(MarkerStyle {
            shape: self.marker,
            size_px: self.marker_size,
            fill,
            stroke: Stroke {
                width: self.marker_edge_width,
                color: edge_color,
                style: LineStyle::Solid,
                opacity: self.line_alpha,
            },
        })
    }
}

/// A shaded region between two curves `y1(x)` and `y2(x)` (or between `y1(x)` and `y = 0`).
#[derive(Clone, Debug, PartialEq)]
pub struct FillBetween {
    pub(crate) x: Vec<f64>,
    pub(crate) y1: Vec<f64>,
    pub(crate) y2: Vec<f64>,
    pub(crate) mask: Option<Vec<bool>>,
    pub(crate) interpolate: bool,
    pub(crate) color: Option<Color>,
    pub(crate) alpha: f64,
    pub(crate) edge: Option<Stroke>,
    pub(crate) label: String,
}

impl FillBetween {
    /// Creates a shaded band between `y1` and `y2` (or `y = 0.0` when `y2` is `None`).
    pub fn new(x: &[f64], y1: &[f64], y2: Option<&[f64]>) -> Self {
        let n = match y2 {
            Some(y2s) => x.len().min(y1.len()).min(y2s.len()),
            None => x.len().min(y1.len()),
        };
        let y2_vec = match y2 {
            Some(y2s) => y2s[..n].to_vec(),
            None => vec![0.0; n],
        };
        Self {
            x: x[..n].to_vec(),
            y1: y1[..n].to_vec(),
            y2: y2_vec,
            mask: None,
            interpolate: true,
            color: None,
            alpha: 0.22,
            edge: None,
            label: String::new(),
        }
    }

    /// Sets the legend label for this shaded region.
    pub fn label(&mut self, label: &str) -> &mut Self {
        self.label = label.to_string();
        self
    }

    /// Sets the fill color.
    pub fn color(&mut self, color: Color) -> &mut Self {
        self.color = Some(color);
        self
    }

    /// Sets the fill opacity in `[0, 1]` (default `0.22`).
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        if alpha.is_finite() {
            self.alpha = alpha.clamp(0.0, 1.0);
        }
        self
    }

    /// Sets an optional border stroke around the shaded polygon.
    pub fn edge(&mut self, stroke: Stroke) -> &mut Self {
        self.edge = Some(stroke);
        self
    }

    /// Restricts filling to samples where `predicate(x, y1, y2)` is `true`.
    pub fn where_fn<F>(&mut self, mut predicate: F) -> &mut Self
    where
        F: FnMut(f64, f64, f64) -> bool,
    {
        let mask = (0..self.x.len()).map(|i| predicate(self.x[i], self.y1[i], self.y2[i])).collect();
        self.mask = Some(mask);
        self
    }

    /// Interpolates crossing points where `y1` and `y2` meet when using `where_fn` (default `true`).
    pub fn interpolate(&mut self, flag: bool) -> &mut Self {
        self.interpolate = flag;
        self
    }

    /// Splits the band into contiguous closed data-coordinate polygons honoring finiteness and `mask`.
    pub(crate) fn polygons(&self) -> Vec<Vec<[f64; 2]>> {
        let n = self.x.len();
        if n < 2 {
            return Vec::new();
        }
        let active = |i: usize| -> bool {
            let finite = self.x[i].is_finite() && self.y1[i].is_finite() && self.y2[i].is_finite();
            finite && self.mask.as_ref().is_none_or(|m| m.get(i).copied().unwrap_or(false))
        };

        let mut polys = Vec::new();
        let mut upper: Vec<[f64; 2]> = Vec::new();
        let mut lower: Vec<[f64; 2]> = Vec::new();

        let flush = |upper: &mut Vec<[f64; 2]>, lower: &mut Vec<[f64; 2]>, polys: &mut Vec<Vec<[f64; 2]>>| {
            if upper.len() >= 2 {
                let mut ring = Vec::with_capacity(upper.len() + lower.len());
                ring.extend(upper.iter().copied());
                ring.extend(lower.iter().rev().copied());
                if ring.len() >= 3 {
                    polys.push(ring);
                }
            }
            upper.clear();
            lower.clear();
        };

        for i in 0..n {
            if active(i) {
                if upper.is_empty() && i > 0 && self.interpolate && self.mask.is_some() {
                    if let Some(pt) = crossing_point(self.x[i - 1], self.y1[i - 1], self.y2[i - 1], self.x[i], self.y1[i], self.y2[i]) {
                        upper.push(pt);
                        lower.push(pt);
                    }
                }
                upper.push([self.x[i], self.y1[i]]);
                lower.push([self.x[i], self.y2[i]]);
            } else if !upper.is_empty() {
                if self.interpolate && self.mask.is_some() {
                    if let Some(pt) = crossing_point(self.x[i - 1], self.y1[i - 1], self.y2[i - 1], self.x[i], self.y1[i], self.y2[i]) {
                        upper.push(pt);
                        lower.push(pt);
                    }
                }
                flush(&mut upper, &mut lower, &mut polys);
            }
        }
        flush(&mut upper, &mut lower, &mut polys);
        polys
    }
}

/// Computes the crossing point where `y1 == y2` between two finite samples if the sign changes.
fn crossing_point(x0: f64, y10: f64, y20: f64, x1: f64, y11: f64, y21: f64) -> Option<[f64; 2]> {
    if ![x0, y10, y20, x1, y11, y21].iter().all(|v| v.is_finite()) {
        return None;
    }
    let d0 = y10 - y20;
    let d1 = y11 - y21;
    let denom = d0 - d1;
    if d0 * d1 < 0.0 && denom.abs() > 1e-30 {
        let t = (d0 / denom).clamp(0.0, 1.0);
        let xc = x0 + (x1 - x0) * t;
        let yc = y10 + (y11 - y10) * t;
        Some([xc, yc])
    } else {
        None
    }
}

/// Direction specification for an infinite reference ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RayEndpoint {
    /// Passes through a second data point `(x1, y1)`.
    Coords(f64, f64),
    /// Passes through `(x0, y0)` with slope `dy / dx`.
    Slope(f64),
    /// Horizontal line at `y0`.
    Horizontal,
    /// Vertical line at `x0`.
    Vertical,
}

/// Internal geometry of a [`RefLine`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RefKind {
    Horizontal(f64),
    Vertical(f64),
    Ray { x0: f64, y0: f64, endpoint: RayEndpoint },
}

/// Internal geometry of a [`Span`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SpanKind {
    Vertical(f64, f64),
    Horizontal(f64, f64),
}

/// A vertical or horizontal shaded band spanning the full height or width of an [`Axes`](crate::Axes).
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub(crate) kind: SpanKind,
    pub(crate) fill: Fill,
    pub(crate) alpha: Option<f64>,
    pub(crate) stroke: Stroke,
    pub(crate) label: String,
}

impl Span {
    /// Creates a vertical shaded span covering `x` between `x0` and `x1`.
    pub fn vertical(x0: f64, x1: f64) -> Self {
        Self::new(SpanKind::Vertical(x0, x1))
    }

    /// Creates a horizontal shaded span covering `y` between `y0` and `y1`.
    pub fn horizontal(y0: f64, y1: f64) -> Self {
        Self::new(SpanKind::Horizontal(y0, y1))
    }

    fn new(kind: SpanKind) -> Self {
        Self {
            kind,
            fill: GRAY_MID.fill_alpha(0.15),
            alpha: None,
            stroke: Stroke::none(),
            label: String::new(),
        }
    }

    /// Sets the fill color and opacity of the span.
    pub fn fill(&mut self, fill: Fill) -> &mut Self {
        self.fill = fill;
        self
    }

    /// Overrides the fill opacity (`0.0..=1.0`); non-finite values are ignored.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        if alpha.is_finite() {
            self.alpha = Some(alpha.clamp(0.0, 1.0));
        }
        self
    }

    /// Sets an optional border stroke around the span.
    pub fn stroke(&mut self, stroke: Stroke) -> &mut Self {
        self.stroke = stroke;
        self
    }

    /// Sets the legend label for this span.
    pub fn label(&mut self, label: &str) -> &mut Self {
        self.label = label.to_string();
        self
    }

    /// Returns the effective fill combining [`Self::fill`] and any [`Self::alpha`] override.
    pub(crate) fn resolved_fill(&self) -> Fill {
        Fill {
            color: self.fill.color,
            opacity: self.alpha.unwrap_or(self.fill.opacity),
        }
    }
}

/// An infinite horizontal, vertical, or sloped reference line clipped to the axes frame.
#[derive(Clone, Debug, PartialEq)]
pub struct RefLine {
    pub(crate) kind: RefKind,
    pub(crate) stroke: Stroke,
    pub(crate) label: String,
}

impl RefLine {
    /// Creates a horizontal reference line at `y`.
    pub fn horizontal(y: f64) -> Self {
        Self {
            kind: RefKind::Horizontal(y),
            stroke: Stroke::hairline().with_color(GRAY_MID).with_style(LineStyle::Dashed),
            label: String::new(),
        }
    }

    /// Creates a vertical reference line at `x`.
    pub fn vertical(x: f64) -> Self {
        Self {
            kind: RefKind::Vertical(x),
            stroke: Stroke::hairline().with_color(GRAY_MID).with_style(LineStyle::Dashed),
            label: String::new(),
        }
    }

    /// Creates a ray passing through `(x0, y0)` defined by `endpoint`.
    pub fn ray(x0: f64, y0: f64, endpoint: RayEndpoint) -> Self {
        Self {
            kind: RefKind::Ray { x0, y0, endpoint },
            stroke: Stroke::hairline().with_color(GRAY_MID).with_style(LineStyle::Dashed),
            label: String::new(),
        }
    }

    /// Sets the legend label (omitted from the legend when empty).
    pub fn label(&mut self, label: &str) -> &mut Self {
        self.label = label.to_string();
        self
    }

    /// Sets the stroke directly.
    pub fn stroke(&mut self, stroke: Stroke) -> &mut Self {
        self.stroke = stroke;
        self
    }

    /// Sets the line color.
    pub fn color(&mut self, color: Color) -> &mut Self {
        self.stroke = self.stroke.with_color(color);
        self
    }

    /// Sets the line width in pixels.
    pub fn width(&mut self, width_px: f64) -> &mut Self {
        if width_px.is_finite() && width_px >= 0.0 {
            self.stroke = self.stroke.with_width(width_px);
        }
        self
    }

    /// Sets the line dash style.
    pub fn style(&mut self, style: LineStyle) -> &mut Self {
        self.stroke = self.stroke.with_style(style);
        self
    }

    /// Sets a solid line style.
    pub fn solid(&mut self) -> &mut Self {
        self.style(LineStyle::Solid)
    }

    /// Sets a dashed line style.
    pub fn dashed(&mut self) -> &mut Self {
        self.style(LineStyle::Dashed)
    }

    /// Sets a dotted line style.
    pub fn dotted(&mut self) -> &mut Self {
        self.style(LineStyle::Dotted)
    }

    /// Sets the stroke opacity in `[0, 1]`.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.stroke = self.stroke.with_opacity(alpha);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::STEEL_BLUE;

    #[test]
    fn fill_between_splits_masked_regions_and_interpolates_crossings() {
        let x = [0.0, 1.0, 2.0, 3.0];
        let y1 = [-1.0, 1.0, 1.0, -1.0];
        let y2 = [0.0, 0.0, 0.0, 0.0];
        let mut fb = FillBetween::new(&x, &y1, Some(&y2));
        fb.color(STEEL_BLUE).where_fn(|_, a, b| a > b);
        let polys = fb.polygons();
        assert_eq!(polys.len(), 1);
        assert!((polys[0][0][0] - 0.5).abs() < 1e-12);
        assert!((polys[0][0][1] - 0.0).abs() < 1e-12);
    }

    #[test]
    fn line_plot_resolves_hollow_and_filled_markers() {
        let mut lp = LinePlot::new(&[0.0, 1.0], &[0.0, 1.0]);
        lp.marker(Marker::Circle).marker_hollow(true);
        let m = lp.resolved_marker(STEEL_BLUE).expect("marker present");
        assert_eq!(m.fill, Some(Fill::solid(Color::WHITE)));
        assert_eq!(m.stroke.color, STEEL_BLUE);
    }
}
