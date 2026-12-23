//! Single 2D plot axes: data scaling, automatic margins, ticks, grids, series, bars,
//! histograms, contours, slope icons, insets, overlays, and legend.

use std::path::Path;

use crate::annotate;
use crate::canvas::{Anchor, Canvas, Transform};
use crate::diagram::MeshStyle;
use crate::geom::{Pt, Rect};
use crate::math::estimate_rich_width;
use crate::plot::bar::{BarLabelPos, BarPlot};
use crate::plot::contour::{ColorbarPos, ContourPlot};
use crate::plot::hist::{HistStyle, Histogram};
use crate::plot::inset::InsetSpec;
use crate::plot::legend::{Legend, LegendEntry, LegendPos, LegendSwatch};
use crate::plot::series::{FillBetween, LinePlot, RayEndpoint, RefKind, RefLine, Span, SpanKind};
use crate::plot::shapes::{CurveSeg, DataShape};
use crate::plot::slope_icon::SlopeIcon;
use crate::plot::ticks::{generate_ticks_with_break, scale_forward, symlog_forward, symlog_inverse, AxisBreak, Scale, TickSet, TickSpec};
use crate::style::{Color, Fill, LineStyle, Marker, Stroke, GRAY_LIGHT, GRAY_MID, LABEL_PX, PALETTE, TICK_PX};

/// Length of major tick marks, in pixels.
const MAJOR_TICK_PX: f64 = 3.5;

/// Length of minor tick marks, in pixels.
const MINOR_TICK_PX: f64 = 2.0;

/// Default visual width reserved for a horizontal axis break band, in pixels.
const DEFAULT_X_BREAK_GAP_PX: f64 = 26.0;

/// Default visual height reserved for a vertical axis break band, in pixels.
const DEFAULT_Y_BREAK_GAP_PX: f64 = 22.0;

/// Horizontal alignment of an [`Axes`] title relative to the plot frame.
///
/// Long titles are not wrapped or clipped and may extend beyond the figure edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TitleAlign {
    /// Aligns the title flush with the left spine (`Anchor::StartBaseline`).
    Left,
    /// Centers the title above the plot frame (`Anchor::MiddleBaseline`, default).
    #[default]
    Center,
    /// Aligns the title flush with the right spine (`Anchor::EndBaseline`).
    Right,
}

/// Visibility of the four border spines around an [`Axes`] plot box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameSpines {
    /// Draw the left spine.
    pub left: bool,
    /// Draw the right spine.
    pub right: bool,
    /// Draw the bottom spine.
    pub bottom: bool,
    /// Draw the top spine.
    pub top: bool,
}

impl Default for FrameSpines {
    fn default() -> Self {
        Self::boxed()
    }
}

impl FrameSpines {
    /// All four spines visible (standard boxed frame).
    pub const fn boxed() -> Self {
        Self {
            left: true,
            right: true,
            bottom: true,
            top: true,
        }
    }

    /// Only left and bottom spines visible (clean journal / Tufte style).
    pub const fn open() -> Self {
        Self {
            left: true,
            right: false,
            bottom: true,
            top: false,
        }
    }

    /// No spines visible.
    pub const fn none() -> Self {
        Self {
            left: false,
            right: false,
            bottom: false,
            top: false,
        }
    }
}

/// Mapping between data coordinates `(x, y)` and SVG page coordinates `[px_x, px_y]`.
///
/// Passed to custom [`Axes::draw_overlay`] callbacks so annotations, meshes, circles, and
/// diagrams can be positioned directly in plot data space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DataMap {
    plot_rect: Rect,
    xmin: f64,
    xmax: f64,
    ymin: f64,
    ymax: f64,
    x_scale: Scale,
    y_scale: Scale,
    x_break: Option<AxisBreak>,
    x_break_gap_frac: f64,
    y_break: Option<AxisBreak>,
    y_break_gap_frac: f64,
    invert_x: bool,
    invert_y: bool,
}

impl DataMap {
    /// Returns the inner plot box in SVG page coordinates.
    pub const fn plot_rect(&self) -> Rect {
        self.plot_rect
    }

    /// Returns the resolved horizontal data limits `(xmin, xmax)`.
    pub const fn xlim(&self) -> (f64, f64) {
        (self.xmin, self.xmax)
    }

    /// Returns the resolved vertical data limits `(ymin, ymax)`.
    pub const fn ylim(&self) -> (f64, f64) {
        (self.ymin, self.ymax)
    }

    /// Returns the active horizontal [`AxisBreak`], if one overlaps `(xmin, xmax)`.
    pub const fn x_break(&self) -> Option<AxisBreak> {
        self.x_break
    }

    /// Returns the active vertical [`AxisBreak`], if one overlaps `(ymin, ymax)`.
    pub const fn y_break(&self) -> Option<AxisBreak> {
        self.y_break
    }

    /// Returns whether either axis carries an active break.
    pub(crate) const fn has_break(&self) -> bool {
        self.x_break.is_some() || self.y_break.is_some()
    }

    /// Returns `(center_px, band_width_px)` of the horizontal break band, if active.
    pub(crate) fn x_break_band_px(&self) -> Option<(f64, f64)> {
        let brk = self.x_break?;
        let p0 = self.x_to_px(brk.from)?;
        let p1 = self.x_to_px(brk.to)?;
        Some((0.5 * (p0 + p1), (p1 - p0).abs()))
    }

    /// Returns `(center_px, band_height_px)` of the vertical break band, if active.
    pub(crate) fn y_break_band_px(&self) -> Option<(f64, f64)> {
        let brk = self.y_break?;
        let p0 = self.y_to_px(brk.from)?;
        let p1 = self.y_to_px(brk.to)?;
        Some((0.5 * (p0 + p1), (p1 - p0).abs()))
    }

    /// Maps a data `x` coordinate to an SVG page `x` pixel, or `None` if non-finite or non-positive on log scale.
    pub fn x_to_px(&self, x: f64) -> Option<f64> {
        let t = axis_fraction_with_break(x, self.xmin, self.xmax, self.x_scale, self.x_break, self.x_break_gap_frac)?;
        let t = if self.invert_x { 1.0 - t } else { t };
        Some(self.plot_rect.x + t * self.plot_rect.width)
    }

    /// Maps a data `y` coordinate to an SVG page `y` pixel, or `None` if non-finite or non-positive on log scale.
    pub fn y_to_px(&self, y: f64) -> Option<f64> {
        let t = axis_fraction_with_break(y, self.ymin, self.ymax, self.y_scale, self.y_break, self.y_break_gap_frac)?;
        let t = if self.invert_y { t } else { 1.0 - t };
        Some(self.plot_rect.y + t * self.plot_rect.height)
    }

    /// Maps a data point `(x, y)` to SVG page coordinates `[px_x, px_y]`.
    pub fn to_px(&self, x: f64, y: f64) -> Option<Pt> {
        Some([self.x_to_px(x)?, self.y_to_px(y)?])
    }
}

fn axis_fraction_with_break(value: f64, min: f64, max: f64, scale: Scale, active_break: Option<AxisBreak>, gap_frac: f64) -> Option<f64> {
    let Some(brk) = active_break else {
        return axis_fraction(value, min, max, scale);
    };
    if !min.is_finite() || !max.is_finite() || min >= max {
        return None;
    }
    let u = scale_forward(value, scale)?;
    let u_min = scale_forward(min, scale)?;
    let u_max = scale_forward(max, scale)?;
    let u0 = scale_forward(brk.from, scale)?;
    let u1 = scale_forward(brk.to, scale)?;
    let d1 = (u0 - u_min).max(0.0);
    let d2 = (u_max - u1).max(0.0);
    let d_act = d1 + d2;
    let break_span = u1 - u0;
    if !d_act.is_finite() || d_act <= 0.0 || !break_span.is_finite() || break_span <= 0.0 {
        return axis_fraction(value, min, max, scale);
    }
    let g = if gap_frac.is_finite() { gap_frac.clamp(0.02, 0.45) } else { 0.10 };
    let k = (1.0 - g) / d_act;
    let w1 = (1.0 - g) * (d1 / d_act);
    let t = if u <= u0 {
        k * (u - u_min)
    } else if u < u1 {
        w1 + g * ((u - u0) / break_span)
    } else {
        w1 + g + k * (u - u1)
    };
    t.is_finite().then_some(t)
}

fn axis_fraction(value: f64, min: f64, max: f64, scale: Scale) -> Option<f64> {
    if !value.is_finite() || !min.is_finite() || !max.is_finite() || min >= max {
        return None;
    }
    match scale {
        Scale::Linear => {
            let span = max - min;
            if span.is_finite() {
                Some((value - min) / span)
            } else {
                let half_span = max * 0.5 - min * 0.5;
                if half_span > 0.0 && half_span.is_finite() {
                    Some((value * 0.5 - min * 0.5) / half_span)
                } else {
                    None
                }
            }
        }
        Scale::Log10 => {
            if value <= 0.0 || min <= 0.0 || max <= 0.0 {
                return None;
            }
            let lmin = min.log10();
            let lmax = max.log10();
            let span = lmax - lmin;
            if span <= 0.0 {
                None
            } else {
                Some((value.log10() - lmin) / span)
            }
        }
        Scale::Symlog { linthresh, linscale } => {
            let tval = symlog_forward(value, linthresh, linscale)?;
            let tmin = symlog_forward(min, linthresh, linscale)?;
            let tmax = symlog_forward(max, linthresh, linscale)?;
            let span = tmax - tmin;
            if span <= 0.0 || !span.is_finite() {
                None
            } else {
                Some((tval - tmin) / span)
            }
        }
    }
}

/// Coordinate space for a [`PlotText`] annotation.
#[derive(Clone, Copy, Debug, PartialEq)]
enum TextCoords {
    Data(f64, f64),
    Axes(f64, f64),
}

/// An inline or boxed multi-line text annotation placed inside an [`Axes`].
#[derive(Clone, Debug, PartialEq)]
pub struct PlotText {
    coords: TextCoords,
    text: String,
    font_size: f64,
    color: Color,
    anchor: Anchor,
    rotation: f64,
    boxed: bool,
    box_fill: Fill,
    box_border: Stroke,
    box_radius: f64,
    box_pad_x: f64,
    box_pad_y: f64,
}

impl PlotText {
    fn new(coords: TextCoords, text: &str) -> Self {
        Self {
            coords,
            text: text.to_string(),
            font_size: TICK_PX,
            color: Color::BLACK,
            anchor: Anchor::MiddleBaseline,
            rotation: 0.0,
            boxed: false,
            box_fill: Color::WHITE.fill_alpha(0.92),
            box_border: Stroke::hairline().with_color(GRAY_LIGHT),
            box_radius: 3.0,
            box_pad_x: 5.5,
            box_pad_y: 4.0,
        }
    }

    /// Sets the font size in pixels.
    pub fn font_size(&mut self, size_px: f64) -> &mut Self {
        if size_px.is_finite() && size_px > 0.0 {
            self.font_size = size_px;
        }
        self
    }

    /// Sets the text ink color.
    pub fn color(&mut self, color: Color) -> &mut Self {
        self.color = color;
        self
    }

    /// Sets the SVG text anchor (`Anchor::StartBaseline`, `MiddleBaseline`, `EndBaseline`, etc.).
    pub fn anchor(&mut self, anchor: Anchor) -> &mut Self {
        self.anchor = anchor;
        self
    }

    /// Rotates the text (and optional callout box) by `deg` degrees about its anchor (positive clockwise in SVG).
    pub fn rotation(&mut self, deg: f64) -> &mut Self {
        if deg.is_finite() {
            self.rotation = deg;
        }
        self
    }

    /// Wraps the annotation in a crisp rounded white callout frame.
    pub fn boxed(&mut self) -> &mut Self {
        self.boxed = true;
        self
    }

    /// Sets the callout box fill (also enables `boxed`).
    pub fn box_fill(&mut self, fill: Fill) -> &mut Self {
        self.boxed = true;
        self.box_fill = fill;
        self
    }

    /// Sets the callout box border stroke (also enables `boxed`).
    pub fn box_border(&mut self, stroke: Stroke) -> &mut Self {
        self.boxed = true;
        self.box_border = stroke;
        self
    }

    /// Sets the callout box background opacity in `[0, 1]` (also enables `boxed`).
    pub fn box_alpha(&mut self, alpha: f64) -> &mut Self {
        self.boxed = true;
        self.box_fill = Fill::new(self.box_fill.color, alpha);
        self
    }

    /// Sets the callout box corner radius in pixels (`0.0` for sharp corners; also enables `boxed`).
    pub fn box_radius(&mut self, radius_px: f64) -> &mut Self {
        if radius_px.is_finite() && radius_px >= 0.0 {
            self.boxed = true;
            self.box_radius = radius_px;
        }
        self
    }

    /// Sets horizontal and vertical padding inside the callout box in pixels (also enables `boxed`).
    pub fn box_pad(&mut self, pad_x: f64, pad_y: f64) -> &mut Self {
        if pad_x.is_finite() && pad_x >= 0.0 {
            self.boxed = true;
            self.box_pad_x = pad_x;
        }
        if pad_y.is_finite() && pad_y >= 0.0 {
            self.boxed = true;
            self.box_pad_y = pad_y;
        }
        self
    }
}

/// A data-coordinate annotation arrow drawn inside an [`Axes`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotArrow {
    from: Pt,
    to: Pt,
    stroke: Stroke,
}

impl PlotArrow {
    fn new(from: Pt, to: Pt) -> Self {
        Self {
            from,
            to,
            stroke: Stroke::medium().with_color(Color::BLACK),
        }
    }

    /// Sets the arrow color.
    pub fn color(&mut self, color: Color) -> &mut Self {
        self.stroke = self.stroke.with_color(color);
        self
    }

    /// Sets the arrow shaft width in pixels.
    pub fn width(&mut self, width_px: f64) -> &mut Self {
        self.stroke = self.stroke.with_width(width_px);
        self
    }

    /// Sets the full arrow stroke.
    pub fn stroke(&mut self, stroke: Stroke) -> &mut Self {
        self.stroke = stroke;
        self
    }
}

type OverlayFn = Box<dyn Fn(&mut Canvas, &DataMap)>;

/// A single 2D plot panel rendered directly onto a [`Canvas`].
///
/// `Axes` stores structured plot state (lines, shaded bands, bars, histograms, contours,
/// reference lines, slope icons, insets, scales, ticks, and legend), so methods can be called
/// in any order and margins, ticks, equal aspect ratio, colorbars, and legend placement are
/// resolved deterministically at render time.
pub struct Axes {
    lines: Vec<LinePlot>,
    fills: Vec<FillBetween>,
    spans: Vec<Span>,
    bars: Vec<BarPlot>,
    hists: Vec<Histogram>,
    contours: Vec<ContourPlot>,
    shapes: Vec<DataShape>,
    ref_lines: Vec<RefLine>,
    slope_icons: Vec<SlopeIcon>,
    insets: Vec<InsetSpec>,
    annotations: Vec<PlotText>,
    arrows: Vec<PlotArrow>,
    overlays: Vec<OverlayFn>,
    title: String,
    title_align: Option<TitleAlign>,
    xlabel: String,
    ylabel: String,
    xlabel_color: Color,
    ylabel_color: Color,
    xlabel_pad_px: f64,
    ylabel_pad_px: f64,
    ylabel_twinx: String,
    ylabel_twinx_color: Color,
    xmin: Option<f64>,
    xmax: Option<f64>,
    ymin: Option<f64>,
    ymax: Option<f64>,
    ymin_twinx: Option<f64>,
    ymax_twinx: Option<f64>,
    margin_x: f64,
    margin_y: f64,
    x_scale: Scale,
    y_scale: Scale,
    y_scale_twinx: Scale,
    x_break: Option<AxisBreak>,
    y_break: Option<AxisBreak>,
    y_break_twinx: Option<AxisBreak>,
    x_break_gap_px: Option<f64>,
    y_break_gap_px: Option<f64>,
    y_break_twinx_gap_px: Option<f64>,
    invert_x: bool,
    invert_y: bool,
    invert_y_twinx: bool,
    equal_axes: bool,
    ticks_x: TickSpec,
    ticks_y: TickSpec,
    ticks_y_twinx: TickSpec,
    ticks_x_rotation: f64,
    ticks_y_rotation: f64,
    hide_xticks: bool,
    hide_yticks: bool,
    show_grid: bool,
    show_minor_grid: bool,
    grid_stroke: Stroke,
    minor_grid_stroke: Stroke,
    frame: FrameSpines,
    origin_axes: Option<(f64, f64)>,
    origin_x_bounds: Option<(f64, f64)>,
    origin_y_bounds: Option<(f64, f64)>,
    hide_axes: bool,
    inward_ticks: bool,
    background: Option<Color>,
    plot_background: Option<Color>,
    tick_font_size: f64,
    tick_font_size_x: Option<f64>,
    tick_font_size_y: Option<f64>,
    label_font_size: f64,
    xlabel_font_size: Option<f64>,
    ylabel_font_size: Option<f64>,
    title_font_size: f64,
    legend: Option<Legend>,
}

impl Default for Axes {
    fn default() -> Self {
        Self::new()
    }
}

impl Axes {
    /// Creates an empty 2D plot panel with publication defaults.
    pub fn new() -> Self {
        Self {
            lines: Vec::new(),
            fills: Vec::new(),
            spans: Vec::new(),
            bars: Vec::new(),
            hists: Vec::new(),
            contours: Vec::new(),
            shapes: Vec::new(),
            ref_lines: Vec::new(),
            slope_icons: Vec::new(),
            insets: Vec::new(),
            annotations: Vec::new(),
            arrows: Vec::new(),
            overlays: Vec::new(),
            title: String::new(),
            title_align: None,
            xlabel: String::new(),
            ylabel: String::new(),
            xlabel_color: Color::BLACK,
            ylabel_color: Color::BLACK,
            xlabel_pad_px: 0.0,
            ylabel_pad_px: 0.0,
            ylabel_twinx: String::new(),
            ylabel_twinx_color: Color::BLACK,
            xmin: None,
            xmax: None,
            ymin: None,
            ymax: None,
            ymin_twinx: None,
            ymax_twinx: None,
            margin_x: 0.05,
            margin_y: 0.05,
            x_scale: Scale::Linear,
            y_scale: Scale::Linear,
            y_scale_twinx: Scale::Linear,
            x_break: None,
            y_break: None,
            y_break_twinx: None,
            x_break_gap_px: None,
            y_break_gap_px: None,
            y_break_twinx_gap_px: None,
            invert_x: false,
            invert_y: false,
            invert_y_twinx: false,
            equal_axes: false,
            ticks_x: TickSpec::Auto,
            ticks_y: TickSpec::Auto,
            ticks_y_twinx: TickSpec::Auto,
            ticks_x_rotation: 0.0,
            ticks_y_rotation: 0.0,
            hide_xticks: false,
            hide_yticks: false,
            show_grid: false,
            show_minor_grid: false,
            grid_stroke: Stroke::hairline().with_color(Color::new(0xdc, 0xdc, 0xdc)).with_width(0.55),
            minor_grid_stroke: Stroke::hairline().with_color(Color::new(0xeb, 0xeb, 0xeb)).with_width(0.4),
            frame: FrameSpines::boxed(),
            origin_axes: None,
            origin_x_bounds: None,
            origin_y_bounds: None,
            hide_axes: false,
            inward_ticks: false,
            background: Some(Color::WHITE),
            plot_background: None,
            tick_font_size: TICK_PX,
            tick_font_size_x: None,
            tick_font_size_y: None,
            label_font_size: LABEL_PX,
            xlabel_font_size: None,
            ylabel_font_size: None,
            title_font_size: LABEL_PX + 0.8,
            legend: None,
        }
    }

    // --- Series builders ----------------------------------------------------

    /// Adds a 2D line series from `(x, y)` and returns a mutable handle for chained styling.
    pub fn plot(&mut self, x: &[f64], y: &[f64]) -> &mut LinePlot {
        self.lines.push(LinePlot::new(x, y));
        let last = self.lines.len() - 1;
        &mut self.lines[last]
    }

    /// Adds a 2D marker-only scatter series (`no_line`, `Marker::Circle`) and returns a mutable handle.
    pub fn scatter(&mut self, x: &[f64], y: &[f64]) -> &mut LinePlot {
        let mut lp = LinePlot::new(x, y);
        lp.no_line().marker(Marker::Circle);
        self.lines.push(lp);
        let last = self.lines.len() - 1;
        &mut self.lines[last]
    }

    /// Adds a 2D line series plotted against the secondary (right-hand) y-axis.
    pub fn plot_twinx(&mut self, x: &[f64], y: &[f64]) -> &mut LinePlot {
        let mut lp = LinePlot::new(x, y);
        lp.twinx(true);
        self.lines.push(lp);
        let last = self.lines.len() - 1;
        &mut self.lines[last]
    }

    /// Adds a 2D scatter series plotted against the secondary (right-hand) y-axis.
    pub fn scatter_twinx(&mut self, x: &[f64], y: &[f64]) -> &mut LinePlot {
        let mut lp = LinePlot::new(x, y);
        lp.no_line().marker(Marker::Circle).twinx(true);
        self.lines.push(lp);
        let last = self.lines.len() - 1;
        &mut self.lines[last]
    }

    /// Adds a pre-built [`LinePlot`] series.
    pub fn add_line(&mut self, line: LinePlot) -> &mut Self {
        self.lines.push(line);
        self
    }

    /// Adds a shaded region between `y1` and `y2` (or `y = 0` when `y2` is `None`).
    pub fn fill_between(&mut self, x: &[f64], y1: &[f64], y2: Option<&[f64]>) -> &mut FillBetween {
        self.fills.push(FillBetween::new(x, y1, y2));
        let last = self.fills.len() - 1;
        &mut self.fills[last]
    }

    /// Adds a pre-built [`FillBetween`] band.
    pub fn add_fill_between(&mut self, fill: FillBetween) -> &mut Self {
        self.fills.push(fill);
        self
    }

    /// Adds a numeric bar series at `positions` with bar heights/lengths `values`.
    pub fn bar(&mut self, positions: &[f64], values: &[f64]) -> &mut BarPlot {
        self.bars.push(BarPlot::new(positions, values));
        let last = self.bars.len() - 1;
        &mut self.bars[last]
    }

    /// Adds a categorical bar series at `0, 1, 2, ...` with automatic category tick labels.
    pub fn bar_labels(&mut self, categories: &[&str], values: &[f64]) -> &mut BarPlot {
        self.bars.push(BarPlot::from_categories(categories, values));
        let last = self.bars.len() - 1;
        &mut self.bars[last]
    }

    /// Adds a side-by-side grouped bar chart over `categories` for each `(series_label, values)` pair.
    pub fn bar_grouped(&mut self, categories: &[&str], groups: &[(&str, &[f64])]) -> &mut Self {
        let n_cat = categories.len();
        let n_grp = groups.len();
        if n_cat == 0 || n_grp == 0 {
            return self;
        }
        let total_w = 0.78;
        let single_w = total_w / n_grp as f64;
        for (g, &(name, vals)) in groups.iter().enumerate() {
            let offset = (g as f64 - (n_grp as f64 - 1.0) * 0.5) * single_w;
            let positions: Vec<f64> = (0..n_cat).map(|i| i as f64 + offset).collect();
            let mut bp = BarPlot::new(&positions, vals);
            bp.label(name).bar_width(single_w * 0.94).color(PALETTE[g % PALETTE.len()]);
            if g == 0 {
                bp.categories = categories.iter().map(|s| (*s).to_string()).collect();
            }
            self.bars.push(bp);
        }
        self
    }

    /// Adds a side-by-side grouped horizontal bar chart over `categories` for each `(label, values, color)` group.
    ///
    /// Category labels containing `'\n'` render as stacked multi-line tick labels, with the widest
    /// line determining the left margin.
    pub fn barh_grouped(&mut self, categories: &[&str], groups: &[(&str, &[f64], Color)], value_labels: BarLabelPos, decimals: usize) -> &mut Self {
        let n_cat = categories.len();
        let n_grp = groups.len();
        if n_cat == 0 || n_grp == 0 {
            return self;
        }
        let total_h = 0.78;
        let single_h = total_h / n_grp as f64;
        for (g, &(name, vals, color)) in groups.iter().enumerate() {
            let offset = (g as f64 - (n_grp as f64 - 1.0) * 0.5) * single_h;
            let positions: Vec<f64> = (0..n_cat).map(|i| i as f64 + offset).collect();
            let mut bp = BarPlot::new(&positions, vals);
            bp.horizontal(true)
                .label(name)
                .bar_width(single_h * 0.96)
                .color(color)
                .value_labels(value_labels)
                .label_decimals(decimals);
            if g == 0 {
                bp.categories = categories.iter().map(|s| (*s).to_string()).collect();
            }
            self.bars.push(bp);
        }
        self
    }

    /// Adds a vertical shaded band spanning the full height between `x0` and `x1`.
    pub fn vspan(&mut self, x0: f64, x1: f64) -> &mut Span {
        self.spans.push(Span::vertical(x0, x1));
        let idx = self.spans.len() - 1;
        &mut self.spans[idx]
    }

    /// Adds a horizontal shaded band spanning the full width between `y0` and `y1`.
    pub fn hspan(&mut self, y0: f64, y1: f64) -> &mut Span {
        self.spans.push(Span::horizontal(y0, y1));
        let idx = self.spans.len() - 1;
        &mut self.spans[idx]
    }

    /// Adds a pre-built [`BarPlot`] series.
    pub fn add_bar(&mut self, bar: BarPlot) -> &mut Self {
        self.bars.push(bar);
        self
    }

    /// Adds a single-series histogram from raw sample `values`.
    pub fn hist(&mut self, values: &[f64]) -> &mut Histogram {
        self.hists.push(Histogram::new(values));
        let last = self.hists.len() - 1;
        &mut self.hists[last]
    }

    /// Adds a multi-series histogram sharing common bin edges.
    pub fn hist_multi(&mut self, series: &[&[f64]], labels: &[&str]) -> &mut Histogram {
        self.hists.push(Histogram::multi(series, labels));
        let last = self.hists.len() - 1;
        &mut self.hists[last]
    }

    /// Adds a pre-built [`Histogram`].
    pub fn add_hist(&mut self, hist: Histogram) -> &mut Self {
        self.hists.push(hist);
        self
    }

    /// Adds a 2D contour plot on a rectilinear grid `(xs, ys)` with row-major `zs[iy * nx + ix]`.
    pub fn contour(&mut self, xs: &[f64], ys: &[f64], zs: &[f64]) -> &mut ContourPlot {
        self.contours.push(ContourPlot::from_grid(xs, ys, zs));
        let last = self.contours.len() - 1;
        &mut self.contours[last]
    }

    /// Adds a 2D contour plot on an unstructured triangulation `(xs, ys, zs, triangles)`.
    pub fn contour_tri(&mut self, xs: &[f64], ys: &[f64], zs: &[f64], triangles: &[[usize; 3]]) -> &mut ContourPlot {
        self.contours.push(ContourPlot::from_tri(xs, ys, zs, triangles));
        let last = self.contours.len() - 1;
        &mut self.contours[last]
    }

    /// Adds a pre-built [`ContourPlot`].
    pub fn add_contour(&mut self, contour: ContourPlot) -> &mut Self {
        self.contours.push(contour);
        self
    }

    /// Adds an infinite horizontal reference line at `y` and returns a mutable handle.
    pub fn hline(&mut self, y: f64) -> &mut RefLine {
        self.ref_lines.push(RefLine::horizontal(y));
        let last = self.ref_lines.len() - 1;
        &mut self.ref_lines[last]
    }

    /// Adds an infinite vertical reference line at `x` and returns a mutable handle.
    pub fn vline(&mut self, x: f64) -> &mut RefLine {
        self.ref_lines.push(RefLine::vertical(x));
        let last = self.ref_lines.len() - 1;
        &mut self.ref_lines[last]
    }

    /// Adds an infinite reference ray through `(x0, y0)` defined by `endpoint`.
    pub fn ray(&mut self, x0: f64, y0: f64, endpoint: RayEndpoint) -> &mut RefLine {
        self.ref_lines.push(RefLine::ray(x0, y0, endpoint));
        let last = self.ref_lines.len() - 1;
        &mut self.ref_lines[last]
    }

    /// Adds subtle horizontal and vertical reference lines crossing at `(x, y)`.
    pub fn cross(&mut self, x: f64, y: f64) -> &mut Self {
        let stroke = Stroke::hairline().with_color(GRAY_MID).with_style(LineStyle::Solid);
        self.hline(y).stroke(stroke);
        self.vline(x).stroke(stroke);
        self
    }

    /// Adds a slope indicator triangle (`run = 1`, `rise = slope`) centered near `(x_center, y_center)`.
    pub fn slope_icon(&mut self, slope: f64, x_center: f64, y_center: f64) -> &mut SlopeIcon {
        self.slope_icons.push(SlopeIcon::new(slope, x_center, y_center));
        let last = self.slope_icons.len() - 1;
        &mut self.slope_icons[last]
    }

    /// Adds a magnified inset [`Axes`] at normalized `(u0, v0, width, height)` inside the plot box.
    pub fn inset(&mut self, u0: f64, v0: f64, width: f64, height: f64) -> &mut InsetSpec {
        self.insets.push(InsetSpec::new(u0, v0, width, height));
        let last = self.insets.len() - 1;
        &mut self.insets[last]
    }

    /// Adds an inline or boxed text annotation at data coordinates `(x, y)` (supports `\n` and `$...$`).
    pub fn text(&mut self, x: f64, y: f64, text: &str) -> &mut PlotText {
        self.annotations.push(PlotText::new(TextCoords::Data(x, y), text));
        let last = self.annotations.len() - 1;
        &mut self.annotations[last]
    }

    /// Adds an inline or boxed text annotation at normalized plot coordinates `(u, v)` (`u=0` left, `v=0` bottom).
    pub fn text_axes(&mut self, u: f64, v: f64, text: &str) -> &mut PlotText {
        self.annotations.push(PlotText::new(TextCoords::Axes(u, v), text));
        let last = self.annotations.len() - 1;
        &mut self.annotations[last]
    }

    /// Adds a data-coordinate annotation arrow from `from` to `to`.
    pub fn annotate_arrow(&mut self, from: Pt, to: Pt) -> &mut PlotArrow {
        self.arrows.push(PlotArrow::new(from, to));
        let last = self.arrows.len() - 1;
        &mut self.arrows[last]
    }

    /// Adds a data-coordinate circle centered at `center` with `radius`.
    pub fn circle_data(&mut self, center: Pt, radius: f64) -> &mut DataShape {
        self.shapes.push(DataShape::circle(center, radius));
        let last = self.shapes.len() - 1;
        &mut self.shapes[last]
    }

    /// Adds a data-coordinate axis-aligned ellipse centered at `center` with radii `(rx, ry)`.
    pub fn ellipse_data(&mut self, center: Pt, rx: f64, ry: f64) -> &mut DataShape {
        self.shapes.push(DataShape::ellipse(center, rx, ry));
        let last = self.shapes.len() - 1;
        &mut self.shapes[last]
    }

    /// Adds a data-coordinate circular arc from `start_deg` to `end_deg` (counter-clockwise).
    pub fn arc_data(&mut self, center: Pt, radius: f64, start_deg: f64, end_deg: f64) -> &mut DataShape {
        self.shapes.push(DataShape::arc(center, radius, start_deg, end_deg));
        let last = self.shapes.len() - 1;
        &mut self.shapes[last]
    }

    /// Adds a data-coordinate rectangle with lower-left corner `(x, y)` and size `(width, height)`.
    pub fn rect_data(&mut self, x: f64, y: f64, width: f64, height: f64) -> &mut DataShape {
        self.shapes.push(DataShape::rect(x, y, width, height));
        let last = self.shapes.len() - 1;
        &mut self.shapes[last]
    }

    /// Adds a closed data-coordinate polygon.
    pub fn polygon_data(&mut self, points: &[Pt]) -> &mut DataShape {
        self.shapes.push(DataShape::polygon(points));
        let last = self.shapes.len() - 1;
        &mut self.shapes[last]
    }

    /// Adds an open data-coordinate polyline.
    pub fn polyline_data(&mut self, points: &[Pt]) -> &mut DataShape {
        self.shapes.push(DataShape::polyline(points));
        let last = self.shapes.len() - 1;
        &mut self.shapes[last]
    }

    /// Adds a data-coordinate Bézier polycurve from `segments`.
    pub fn polycurve_data(&mut self, segments: &[CurveSeg]) -> &mut DataShape {
        self.shapes.push(DataShape::polycurve(segments));
        let last = self.shapes.len() - 1;
        &mut self.shapes[last]
    }

    /// Adds a styled data-coordinate arrow (optionally double-headed) from `from` to `to`.
    pub fn arrow_data(&mut self, from: Pt, to: Pt) -> &mut DataShape {
        self.shapes.push(DataShape::arrow(from, to));
        let last = self.shapes.len() - 1;
        &mut self.shapes[last]
    }

    /// Adds a regular `nx` × `ny` 2D grid covering `[xmin, xmax] × [ymin, ymax]` in data space.
    pub fn grid_2d(&mut self, xmin: f64, xmax: f64, ymin: f64, ymax: f64, nx: usize, ny: usize) -> &mut DataShape {
        self.shapes.push(DataShape::grid_2d(xmin, xmax, ymin, ymax, nx, ny));
        let last = self.shapes.len() - 1;
        &mut self.shapes[last]
    }

    /// Adds an unstructured 2D polygonal mesh rendered directly in data space.
    pub fn mesh_2d(&mut self, nodes: &[Pt], cells: &[&[usize]], style: MeshStyle) -> &mut DataShape {
        self.shapes.push(DataShape::mesh_2d(nodes, cells, style));
        let last = self.shapes.len() - 1;
        &mut self.shapes[last]
    }

    /// Adds a pre-built data-space [`DataShape`].
    pub fn add_shape(&mut self, shape: DataShape) -> &mut Self {
        self.shapes.push(shape);
        self
    }

    /// Registers a custom drawing callback invoked with the resolved [`DataMap`] after series are drawn.
    pub fn draw_overlay<F>(&mut self, draw: F) -> &mut Self
    where
        F: Fn(&mut Canvas, &DataMap) + 'static,
    {
        self.overlays.push(Box::new(draw));
        self
    }

    // --- Axis configuration -------------------------------------------------

    /// Sets the panel title (supports inline `$...$` math).
    pub fn title(&mut self, title: &str) -> &mut Self {
        self.title = title.to_string();
        self
    }

    /// Sets the horizontal alignment of this panel's title relative to the plot frame.
    ///
    /// Long titles are not wrapped or clipped and may extend beyond the figure edges.
    pub fn title_align(&mut self, align: TitleAlign) -> &mut Self {
        self.title_align = Some(align);
        self
    }

    /// Sets the x-axis label (supports inline `$...$` math).
    pub fn xlabel(&mut self, label: &str) -> &mut Self {
        self.xlabel = label.to_string();
        self
    }

    /// Sets the y-axis label (supports inline `$...$` math).
    pub fn ylabel(&mut self, label: &str) -> &mut Self {
        self.ylabel = label.to_string();
        self
    }

    /// Sets the x-axis label ink color.
    pub fn xlabel_color(&mut self, color: Color) -> &mut Self {
        self.xlabel_color = color;
        self
    }

    /// Sets the primary y-axis spine, tick, and label color.
    pub fn ylabel_color(&mut self, color: Color) -> &mut Self {
        self.ylabel_color = color;
        self
    }

    /// Sets extra padding between x-tick labels and the x-axis label in pixels.
    pub fn xlabel_pad(&mut self, pad_px: f64) -> &mut Self {
        if pad_px.is_finite() {
            self.xlabel_pad_px = pad_px;
        }
        self
    }

    /// Sets extra padding between y-tick labels and the y-axis label in pixels.
    pub fn ylabel_pad(&mut self, pad_px: f64) -> &mut Self {
        if pad_px.is_finite() {
            self.ylabel_pad_px = pad_px;
        }
        self
    }

    /// Sets the secondary (right-hand) y-axis label (also enables the right y-axis).
    pub fn ylabel_twinx(&mut self, label: &str) -> &mut Self {
        self.ylabel_twinx = label.to_string();
        self
    }

    /// Sets the secondary (right-hand) y-axis spine, tick, and label color.
    pub fn ylabel_twinx_color(&mut self, color: Color) -> &mut Self {
        self.ylabel_twinx_color = color;
        self
    }

    /// Sets explicit limits `(ymin, ymax)` for the secondary (right-hand) y-axis.
    ///
    /// If `ymin > ymax` the pair is swapped, and if they are equal the range expands by 0.5 on each side (linear) or by a factor of two around the value (log).
    pub fn ylim_twinx(&mut self, ymin: f64, ymax: f64) -> &mut Self {
        self.ymin_twinx = ymin.is_finite().then_some(ymin);
        self.ymax_twinx = ymax.is_finite().then_some(ymax);
        self
    }

    /// Switches the secondary (right-hand) y-axis between base-10 log (`true`) and linear (`false`).
    pub fn log_y_twinx(&mut self, log: bool) -> &mut Self {
        self.y_scale_twinx = if log { Scale::Log10 } else { Scale::Linear };
        self
    }

    /// Inverts the secondary (right-hand) y-axis direction when `true`.
    pub fn invert_y_twinx(&mut self, invert: bool) -> &mut Self {
        self.invert_y_twinx = invert;
        self
    }

    /// Sets the tick generator for the secondary (right-hand) y-axis.
    pub fn ticks_y_twinx(&mut self, spec: TickSpec) -> &mut Self {
        self.ticks_y_twinx = spec;
        self
    }

    /// Collapses the secondary (right-hand) y-axis interval between `from` and `to` into a compact
    /// break band marked by a `"Z"` indicator on the right spine.
    ///
    /// If `from > to` the pair is swapped; non-finite or equal endpoints are ignored.
    pub fn y_break_twinx(&mut self, from: f64, to: f64) -> &mut Self {
        if let Some(mut brk) = AxisBreak::new(from, to) {
            brk.gap_px = self.y_break_twinx_gap_px;
            self.y_break_twinx = Some(brk);
        }
        self
    }

    /// Sets the visual pixel height reserved for an active [`y_break_twinx`](Self::y_break_twinx) band (default `22.0` px).
    pub fn y_break_twinx_gap_px(&mut self, gap_px: f64) -> &mut Self {
        if gap_px.is_finite() && gap_px > 0.0 {
            self.y_break_twinx_gap_px = Some(gap_px);
            if let Some(brk) = &mut self.y_break_twinx {
                brk.gap_px = Some(gap_px);
            }
        }
        self
    }

    /// Sets both x-axis and y-axis labels (supports inline `$...$` math).
    pub fn labels(&mut self, xlabel: &str, ylabel: &str) -> &mut Self {
        self.xlabel = xlabel.to_string();
        self.ylabel = ylabel.to_string();
        self
    }

    /// Enables the grid and sets both axis labels (convenience shorthand).
    pub fn grid_and_labels(&mut self, xlabel: &str, ylabel: &str) -> &mut Self {
        self.show_grid = true;
        self.labels(xlabel, ylabel)
    }

    /// Enables the grid, sets both axis labels, and enables the automatic `Best` legend.
    pub fn grid_labels_legend(&mut self, xlabel: &str, ylabel: &str) -> &mut Self {
        self.show_grid = true;
        self.labels(xlabel, ylabel);
        self.legend(LegendPos::Best);
        self
    }

    /// Sets explicit x-axis limits `(xmin, xmax)`.
    ///
    /// If `xmin > xmax` the pair is swapped, and if they are equal the range expands by 0.5 on each side (linear) or by a factor of two around the value (log).
    pub fn xlim(&mut self, xmin: f64, xmax: f64) -> &mut Self {
        self.xmin = xmin.is_finite().then_some(xmin);
        self.xmax = xmax.is_finite().then_some(xmax);
        self
    }

    /// Sets explicit y-axis limits `(ymin, ymax)`.
    ///
    /// If `ymin > ymax` the pair is swapped, and if they are equal the range expands by 0.5 on each side (linear) or by a factor of two around the value (log).
    pub fn ylim(&mut self, ymin: f64, ymax: f64) -> &mut Self {
        self.ymin = ymin.is_finite().then_some(ymin);
        self.ymax = ymax.is_finite().then_some(ymax);
        self
    }

    /// Sets explicit limits for both axes.
    pub fn range(&mut self, xmin: f64, xmax: f64, ymin: f64, ymax: f64) -> &mut Self {
        self.xlim(xmin, xmax).ylim(ymin, ymax)
    }

    /// Sets the lower x-axis limit.
    pub fn xmin(&mut self, xmin: f64) -> &mut Self {
        self.xmin = xmin.is_finite().then_some(xmin);
        self
    }

    /// Sets the upper x-axis limit.
    pub fn xmax(&mut self, xmax: f64) -> &mut Self {
        self.xmax = xmax.is_finite().then_some(xmax);
        self
    }

    /// Sets the lower y-axis limit.
    pub fn ymin(&mut self, ymin: f64) -> &mut Self {
        self.ymin = ymin.is_finite().then_some(ymin);
        self
    }

    /// Sets the upper y-axis limit.
    pub fn ymax(&mut self, ymax: f64) -> &mut Self {
        self.ymax = ymax.is_finite().then_some(ymax);
        self
    }

    /// Sets the fractional auto-range padding added on each side of the data (default `0.05`).
    pub fn margins(&mut self, mx: f64, my: f64) -> &mut Self {
        if mx.is_finite() && mx >= 0.0 {
            self.margin_x = mx;
        }
        if my.is_finite() && my >= 0.0 {
            self.margin_y = my;
        }
        self
    }

    /// Sets the x-axis coordinate [`Scale`]. Invalid parameters (such as non-positive symlog
    /// `linthresh` or `linscale`) are ignored.
    pub fn x_scale(&mut self, scale: Scale) -> &mut Self {
        if scale.is_valid() {
            self.x_scale = scale;
        }
        self
    }

    /// Sets the y-axis coordinate [`Scale`]. Invalid parameters (such as non-positive symlog
    /// `linthresh` or `linscale`) are ignored.
    pub fn y_scale(&mut self, scale: Scale) -> &mut Self {
        if scale.is_valid() {
            self.y_scale = scale;
        }
        self
    }

    /// Switches the x-axis between base-10 logarithmic (`true`) and linear (`false`).
    pub fn log_x(&mut self, log: bool) -> &mut Self {
        self.x_scale = if log { Scale::Log10 } else { Scale::Linear };
        self
    }

    /// Switches the y-axis between base-10 logarithmic (`true`) and linear (`false`).
    pub fn log_y(&mut self, log: bool) -> &mut Self {
        self.y_scale = if log { Scale::Log10 } else { Scale::Linear };
        self
    }

    /// Collapses the x-axis interval between `from` and `to` into a compact break band marked by a
    /// `"Z"` break indicator on the horizontal spine(s), hiding ticks inside `(from, to)`.
    ///
    /// If `from > to` the pair is swapped; non-finite or equal endpoints are ignored.
    pub fn x_break(&mut self, from: f64, to: f64) -> &mut Self {
        if let Some(mut brk) = AxisBreak::new(from, to) {
            brk.gap_px = self.x_break_gap_px;
            self.x_break = Some(brk);
        }
        self
    }

    /// Collapses the y-axis interval between `from` and `to` into a compact break band marked by a
    /// `"Z"` break indicator on the vertical spine(s), hiding ticks inside `(from, to)`.
    ///
    /// For example, `.ylim(0.0, 70.0).y_break(0.0, 20.0)` (or `.y_break(0.0, 20.0)` with data above `20`)
    /// anchors `0` at the bottom of the y-axis, compresses `[0, 20]` into a small break band with a `"Z"`
    /// spine glyph, and displays `[20, 70]` without compression. If `from > to` the pair is swapped;
    /// non-finite or equal endpoints are ignored.
    pub fn y_break(&mut self, from: f64, to: f64) -> &mut Self {
        if let Some(mut brk) = AxisBreak::new(from, to) {
            brk.gap_px = self.y_break_gap_px;
            self.y_break = Some(brk);
        }
        self
    }

    /// Sets the visual pixel width reserved for an active [`x_break`](Self::x_break) band (default `26.0` px).
    pub fn x_break_gap_px(&mut self, gap_px: f64) -> &mut Self {
        if gap_px.is_finite() && gap_px > 0.0 {
            self.x_break_gap_px = Some(gap_px);
            if let Some(brk) = &mut self.x_break {
                brk.gap_px = Some(gap_px);
            }
        }
        self
    }

    /// Sets the visual pixel height reserved for an active [`y_break`](Self::y_break) band (default `22.0` px).
    pub fn y_break_gap_px(&mut self, gap_px: f64) -> &mut Self {
        if gap_px.is_finite() && gap_px > 0.0 {
            self.y_break_gap_px = Some(gap_px);
            if let Some(brk) = &mut self.y_break {
                brk.gap_px = Some(gap_px);
            }
        }
        self
    }

    /// Inverts the x-axis direction when `true`.
    pub fn invert_x(&mut self, invert: bool) -> &mut Self {
        self.invert_x = invert;
        self
    }

    /// Inverts the y-axis direction when `true`.
    pub fn invert_y(&mut self, invert: bool) -> &mut Self {
        self.invert_y = invert;
        self
    }

    /// Enforces equal data-to-pixel scaling along x and y when `true` (linear scales).
    pub fn equal_axes(&mut self, equal: bool) -> &mut Self {
        self.equal_axes = equal;
        self
    }

    /// Shows or hides major grid lines.
    pub fn grid(&mut self, show: bool) -> &mut Self {
        self.show_grid = show;
        self
    }

    /// Shows or hides minor grid lines (also enables the major grid when `true`).
    pub fn minor_grid(&mut self, show: bool) -> &mut Self {
        self.show_minor_grid = show;
        if show {
            self.show_grid = true;
        }
        self
    }

    /// Customizes the stroke used for major grid lines.
    pub fn grid_stroke(&mut self, stroke: Stroke) -> &mut Self {
        self.grid_stroke = stroke;
        self
    }

    /// Configures which border spines around the plot box are visible.
    pub fn frame(&mut self, left: bool, right: bool, bottom: bool, top: bool) -> &mut Self {
        self.frame = FrameSpines { left, right, bottom, top };
        self
    }

    /// Uses an open journal frame (left and bottom spines only).
    pub fn open_frame(&mut self) -> &mut Self {
        self.frame = FrameSpines::open();
        self
    }

    /// Draws axes spines crossing at data coordinates `(x0, y0)` instead of on the plot border.
    ///
    /// Useful for centered mathematical curves such as `tanhc(z)`. Combine with
    /// [`origin_x_bounds`](Self::origin_x_bounds) and [`origin_y_bounds`](Self::origin_y_bounds)
    /// to trim spine lengths cleanly.
    pub fn origin_axes(&mut self, x0: f64, y0: f64) -> &mut Self {
        if x0.is_finite() && y0.is_finite() {
            self.origin_axes = Some((x0, y0));
        }
        self
    }

    /// Sets explicit data-coordinate start and end bounds for the horizontal spine in [`origin_axes`](Self::origin_axes) mode.
    pub fn origin_x_bounds(&mut self, lo: f64, hi: f64) -> &mut Self {
        if lo.is_finite() && hi.is_finite() && hi > lo {
            self.origin_x_bounds = Some((lo, hi));
        }
        self
    }

    /// Sets explicit data-coordinate start and end bounds for the vertical spine in [`origin_axes`](Self::origin_axes) mode.
    pub fn origin_y_bounds(&mut self, lo: f64, hi: f64) -> &mut Self {
        if lo.is_finite() && hi.is_finite() && hi > lo {
            self.origin_y_bounds = Some((lo, hi));
        }
        self
    }

    /// Hides all axes spines, ticks, and axis labels when `true` (useful for geometric diagrams).
    pub fn hide_axes(&mut self, hide: bool) -> &mut Self {
        self.hide_axes = hide;
        self
    }

    /// Draws tick marks pointing inward (`true`) or outward (`false`, default).
    pub fn inward_ticks(&mut self, inward: bool) -> &mut Self {
        self.inward_ticks = inward;
        self
    }

    /// Sets an optional opaque page background color when rendered standalone (`Some(Color::WHITE)` by default; pass `None` for transparent).
    pub fn background(&mut self, color: Option<Color>) -> &mut Self {
        self.background = color;
        self
    }

    /// Sets an optional background fill inside the plot box.
    pub fn plot_background(&mut self, color: Option<Color>) -> &mut Self {
        self.plot_background = color;
        self
    }

    /// Sets the x-axis tick generator.
    pub fn ticks_x(&mut self, spec: TickSpec) -> &mut Self {
        self.ticks_x = spec;
        self
    }

    /// Sets the y-axis tick generator.
    pub fn ticks_y(&mut self, spec: TickSpec) -> &mut Self {
        self.ticks_y = spec;
        self
    }

    /// Sets x-axis ticks to multiples of `pi / 2`, with optional minor subdivisions per `pi / 2`.
    pub fn ticks_x_pi(&mut self, minor_subdivisions: Option<usize>) -> &mut Self {
        self.ticks_x = TickSpec::MultipleOfPi { minor_subdivisions };
        self
    }

    /// Sets y-axis ticks to multiples of `pi / 2`, with optional minor subdivisions per `pi / 2`.
    pub fn ticks_y_pi(&mut self, minor_subdivisions: Option<usize>) -> &mut Self {
        self.ticks_y = TickSpec::MultipleOfPi { minor_subdivisions };
        self
    }

    /// Sets explicit x-axis tick positions and string labels.
    pub fn ticks_x_labels(&mut self, positions: &[f64], labels: &[&str]) -> &mut Self {
        let entries = positions.iter().zip(labels.iter()).map(|(&v, &s)| (v, s.to_string())).collect();
        self.ticks_x = TickSpec::Custom(entries);
        self
    }

    /// Sets explicit y-axis tick positions and string labels.
    pub fn ticks_y_labels(&mut self, positions: &[f64], labels: &[&str]) -> &mut Self {
        let entries = positions.iter().zip(labels.iter()).map(|(&v, &s)| (v, s.to_string())).collect();
        self.ticks_y = TickSpec::Custom(entries);
        self
    }

    /// Sets tick, axis-label, and title font sizes in pixels.
    pub fn font_sizes(&mut self, tick_px: f64, label_px: f64, title_px: f64) -> &mut Self {
        if tick_px.is_finite() && tick_px > 0.0 {
            self.tick_font_size = tick_px;
        }
        if label_px.is_finite() && label_px > 0.0 {
            self.label_font_size = label_px;
        }
        if title_px.is_finite() && title_px > 0.0 {
            self.title_font_size = title_px;
        }
        self
    }

    /// Sets the rotation angle in SVG degrees for x-axis tick labels (e.g. `-45.0` tilts upward-right).
    pub fn ticks_x_rotation(&mut self, deg: f64) -> &mut Self {
        if deg.is_finite() {
            self.ticks_x_rotation = deg;
        }
        self
    }

    /// Sets the rotation angle in SVG degrees for y-axis tick labels.
    pub fn ticks_y_rotation(&mut self, deg: f64) -> &mut Self {
        if deg.is_finite() {
            self.ticks_y_rotation = deg;
        }
        self
    }

    /// Hides x-axis tick marks and tick labels while keeping frame spines intact when `true`.
    pub fn hide_xticks(&mut self, hide: bool) -> &mut Self {
        self.hide_xticks = hide;
        self
    }

    /// Hides y-axis tick marks and tick labels while keeping frame spines intact when `true`.
    pub fn hide_yticks(&mut self, hide: bool) -> &mut Self {
        self.hide_yticks = hide;
        self
    }

    /// Overrides the x-axis tick label font size in pixels.
    pub fn ticks_x_font_size(&mut self, size_px: f64) -> &mut Self {
        if size_px.is_finite() && size_px > 0.0 {
            self.tick_font_size_x = Some(size_px);
        }
        self
    }

    /// Overrides the y-axis tick label font size in pixels.
    pub fn ticks_y_font_size(&mut self, size_px: f64) -> &mut Self {
        if size_px.is_finite() && size_px > 0.0 {
            self.tick_font_size_y = Some(size_px);
        }
        self
    }

    /// Overrides the x-axis label font size in pixels.
    pub fn xlabel_font_size(&mut self, size_px: f64) -> &mut Self {
        if size_px.is_finite() && size_px > 0.0 {
            self.xlabel_font_size = Some(size_px);
        }
        self
    }

    /// Overrides the y-axis label font size in pixels.
    pub fn ylabel_font_size(&mut self, size_px: f64) -> &mut Self {
        if size_px.is_finite() && size_px > 0.0 {
            self.ylabel_font_size = Some(size_px);
        }
        self
    }

    /// Enables the legend at `pos` and returns a mutable reference for further customization.
    pub fn legend(&mut self, pos: LegendPos) -> &mut Legend {
        let legend = self.legend.get_or_insert_with(Legend::new);
        legend.pos(pos);
        legend
    }

    /// Disables the legend.
    pub fn no_legend(&mut self) -> &mut Self {
        self.legend = None;
        self
    }

    // --- Rendering ----------------------------------------------------------

    /// Returns whether this panel has an active secondary (right-hand) y-axis.
    fn has_twinx(&self) -> bool {
        !self.ylabel_twinx.is_empty() || self.lines.iter().any(|l| l.twinx)
    }

    /// Returns the first contour plot requesting a colorbar (for `Figure::shared_colorbar`).
    pub(crate) fn primary_colorbar_contour(&self) -> Option<&ContourPlot> {
        self.contours.iter().find(|c| c.wants_colorbar())
    }

    /// Returns all contour plots on this panel (for shared colorbar range unification).
    pub(crate) fn contour_plots(&self) -> &[ContourPlot] {
        &self.contours
    }

    /// Returns whether the caller set explicit x-axis limits.
    pub(crate) fn has_explicit_xlim(&self) -> bool {
        self.xmin.is_some() || self.xmax.is_some()
    }

    /// Returns whether the caller set explicit y-axis limits.
    pub(crate) fn has_explicit_ylim(&self) -> bool {
        self.ymin.is_some() || self.ymax.is_some()
    }

    /// Returns the coordinate scale used by the x-axis.
    pub(crate) fn current_x_scale(&self) -> Scale {
        self.x_scale
    }

    /// Returns the coordinate scale used by the y-axis.
    pub(crate) fn current_y_scale(&self) -> Scale {
        self.y_scale
    }

    /// Returns the configured x-axis break, if any.
    pub(crate) fn current_x_break(&self) -> Option<AxisBreak> {
        self.x_break
    }

    /// Returns the configured y-axis break, if any.
    pub(crate) fn current_y_break(&self) -> Option<AxisBreak> {
        self.y_break
    }

    fn generate_x_ticks(&self, xmin: f64, xmax: f64, spec: &TickSpec, axis_px: f64) -> TickSet {
        let active = self.x_break.and_then(|b| b.resolve_on(xmin, xmax, self.x_scale));
        let gap_frac = active.map_or(0.0, |b| b.resolved_gap_frac(axis_px, DEFAULT_X_BREAK_GAP_PX));
        generate_ticks_with_break(xmin, xmax, self.x_scale, spec, axis_px, false, active, gap_frac)
    }

    fn generate_y_ticks(&self, ymin: f64, ymax: f64, spec: &TickSpec, axis_px: f64) -> TickSet {
        let active = self.y_break.and_then(|b| b.resolve_on(ymin, ymax, self.y_scale));
        let gap_frac = active.map_or(0.0, |b| b.resolved_gap_frac(axis_px, DEFAULT_Y_BREAK_GAP_PX));
        generate_ticks_with_break(ymin, ymax, self.y_scale, spec, axis_px, true, active, gap_frac)
    }

    fn generate_twinx_ticks(&self, ymin: f64, ymax: f64, axis_px: f64) -> TickSet {
        let active = self.y_break_twinx.and_then(|b| b.resolve_on(ymin, ymax, self.y_scale_twinx));
        let gap_frac = active.map_or(0.0, |b| b.resolved_gap_frac(axis_px, DEFAULT_Y_BREAK_GAP_PX));
        generate_ticks_with_break(ymin, ymax, self.y_scale_twinx, &self.ticks_y_twinx, axis_px, true, active, gap_frac)
    }

    fn resolved_xtick_font(&self) -> f64 {
        self.tick_font_size_x.unwrap_or(self.tick_font_size)
    }

    fn resolved_ytick_font(&self) -> f64 {
        self.tick_font_size_y.unwrap_or(self.tick_font_size)
    }

    fn resolved_xlabel_font(&self) -> f64 {
        self.xlabel_font_size.unwrap_or(self.label_font_size)
    }

    fn resolved_ylabel_font(&self) -> f64 {
        self.ylabel_font_size.unwrap_or(self.label_font_size)
    }

    /// Computes this panel's natural `(left, bottom)` margins for `Figure::align_labels`.
    pub(crate) fn compute_natural_margins(&self, rect: Rect, opts: RenderOptions<'_>) -> (f64, f64) {
        if rect.width <= 1.0 || rect.height <= 1.0 {
            return (0.0, 0.0);
        }
        let entries = self.collect_legend_entries();
        let (mut xmin, mut xmax, mut ymin, mut ymax) = self.resolve_bounds();
        if let Some((sx0, sx1)) = opts.shared_xlim {
            if sx0.is_finite() && sx1.is_finite() && sx1 > sx0 {
                xmin = sx0;
                xmax = sx1;
            }
        }
        if let Some((sy0, sy1)) = opts.shared_ylim {
            if sy0.is_finite() && sy1.is_finite() && sy1 > sy0 {
                ymin = sy0;
                ymax = sy1;
            }
        }
        let (eff_ticks_x, eff_ticks_y) = self.effective_tick_specs();
        let prelim_w = (rect.width - 56.0).max(40.0);
        let prelim_h = (rect.height - 46.0).max(40.0);
        let prelim_xt = if self.hide_axes || self.hide_xticks || opts.suppress_x {
            TickSet::default()
        } else {
            self.generate_x_ticks(xmin, xmax, &eff_ticks_x, prelim_w)
        };
        let prelim_yt = if self.hide_axes || self.hide_yticks || opts.suppress_y {
            TickSet::default()
        } else {
            self.generate_y_ticks(ymin, ymax, &eff_ticks_y, prelim_h)
        };
        let prelim_yt2 = if self.hide_axes || !self.has_twinx() {
            TickSet::default()
        } else {
            let (y2_min, y2_max) = self.resolve_twinx_y_bounds();
            self.generate_twinx_ticks(y2_min, y2_max, prelim_h)
        };
        let m = self.compute_margins(&prelim_xt, &prelim_yt, &prelim_yt2, &entries, rect, opts);
        (m.left, m.bottom)
    }

    /// Renders this `Axes` inside `rect` on `canvas`.
    pub fn render_to(&self, canvas: &mut Canvas, rect: Rect) {
        self.render_to_with_options(canvas, rect, RenderOptions::default());
    }

    /// Renders this `Axes` inside `rect` on `canvas` with layout overrides from [`Figure`](crate::Figure).
    pub(crate) fn render_to_with_options(&self, canvas: &mut Canvas, rect: Rect, opts: RenderOptions<'_>) {
        if rect.width <= 1.0 || rect.height <= 1.0 {
            return;
        }
        let entries = self.collect_legend_entries();
        let (mut xmin, mut xmax, mut ymin, mut ymax) = self.resolve_bounds();
        if let Some((sx0, sx1)) = opts.shared_xlim {
            if sx0.is_finite() && sx1.is_finite() && sx1 > sx0 {
                xmin = sx0;
                xmax = sx1;
            }
        }
        if let Some((sy0, sy1)) = opts.shared_ylim {
            if sy0.is_finite() && sy1.is_finite() && sy1 > sy0 {
                ymin = sy0;
                ymax = sy1;
            }
        }
        let (eff_ticks_x, eff_ticks_y) = self.effective_tick_specs();
        let hide_x = self.hide_axes || self.hide_xticks || opts.suppress_x;
        let hide_y = self.hide_axes || self.hide_yticks || opts.suppress_y;
        let has_twinx = self.has_twinx();
        let (y2_min, y2_max) = if has_twinx { self.resolve_twinx_y_bounds() } else { (0.0, 1.0) };

        // First pass: estimate ticks to size margins accurately so labels never clip.
        let prelim_w = (rect.width - 56.0).max(40.0);
        let prelim_h = (rect.height - 46.0).max(40.0);
        let prelim_xt = if hide_x {
            TickSet::default()
        } else {
            self.generate_x_ticks(xmin, xmax, &eff_ticks_x, prelim_w)
        };
        let prelim_yt = if hide_y {
            TickSet::default()
        } else {
            self.generate_y_ticks(ymin, ymax, &eff_ticks_y, prelim_h)
        };
        let prelim_yt2 = if self.hide_axes || !has_twinx {
            TickSet::default()
        } else {
            self.generate_twinx_ticks(y2_min, y2_max, prelim_h)
        };

        let mut margins = self.compute_margins(&prelim_xt, &prelim_yt, &prelim_yt2, &entries, rect, opts);
        if opts.min_left_margin > margins.left {
            margins.left = opts.min_left_margin.min(rect.width * 0.46);
        }
        if opts.min_bottom_margin > margins.bottom {
            margins.bottom = opts.min_bottom_margin.min(rect.height * 0.46);
        }
        let mut plot_rect = rect.inset(margins.left, margins.top, margins.right, margins.bottom);
        if plot_rect.width <= 4.0 || plot_rect.height <= 4.0 {
            return;
        }

        let active_xb = self.x_break.and_then(|b| b.resolve_on(xmin, xmax, self.x_scale));
        let active_yb = self.y_break.and_then(|b| b.resolve_on(ymin, ymax, self.y_scale));
        let active_yb2 = if has_twinx {
            self.y_break_twinx.and_then(|b| b.resolve_on(y2_min, y2_max, self.y_scale_twinx))
        } else {
            None
        };

        // Enforce equal data-to-pixel aspect ratio by fitting the plot box tightly to the data range.
        if self.equal_axes && self.x_scale == Scale::Linear && self.y_scale == Scale::Linear && active_xb.is_none() && active_yb.is_none() {
            plot_rect = fit_equal_plot_rect(plot_rect, xmin, xmax, ymin, ymax);
        }

        let xb_gap_frac = active_xb.map_or(0.0, |b| b.resolved_gap_frac(plot_rect.width, DEFAULT_X_BREAK_GAP_PX));
        let yb_gap_frac = active_yb.map_or(0.0, |b| b.resolved_gap_frac(plot_rect.height, DEFAULT_Y_BREAK_GAP_PX));
        let yb2_gap_frac = active_yb2.map_or(0.0, |b| b.resolved_gap_frac(plot_rect.height, DEFAULT_Y_BREAK_GAP_PX));

        let map = DataMap {
            plot_rect,
            xmin,
            xmax,
            ymin,
            ymax,
            x_scale: self.x_scale,
            y_scale: self.y_scale,
            x_break: active_xb,
            x_break_gap_frac: xb_gap_frac,
            y_break: active_yb,
            y_break_gap_frac: yb_gap_frac,
            invert_x: self.invert_x,
            invert_y: self.invert_y,
        };
        let map_twinx = DataMap {
            plot_rect,
            xmin,
            xmax,
            ymin: y2_min,
            ymax: y2_max,
            x_scale: self.x_scale,
            y_scale: self.y_scale_twinx,
            x_break: active_xb,
            x_break_gap_frac: xb_gap_frac,
            y_break: active_yb2,
            y_break_gap_frac: yb2_gap_frac,
            invert_x: self.invert_x,
            invert_y: self.invert_y_twinx,
        };

        let xticks = if self.hide_axes {
            TickSet::default()
        } else {
            self.generate_x_ticks(xmin, xmax, &eff_ticks_x, plot_rect.width)
        };
        let yticks = if self.hide_axes {
            TickSet::default()
        } else {
            self.generate_y_ticks(ymin, ymax, &eff_ticks_y, plot_rect.height)
        };
        let yticks_twinx = if self.hide_axes || !has_twinx {
            TickSet::default()
        } else {
            self.generate_twinx_ticks(y2_min, y2_max, plot_rect.height)
        };

        // 1. Optional plot-area background.
        if let Some(bg) = self.plot_background {
            canvas.rect(
                plot_rect.x,
                plot_rect.y,
                plot_rect.width,
                plot_rect.height,
                &Stroke::none(),
                Some(bg.fill()),
            );
        }

        // 2. Grid lines behind non-contour data.
        let has_filled_contour = self.contours.iter().any(|c| c.filled);
        if self.show_grid && !self.hide_axes && !has_filled_contour {
            self.draw_grid(canvas, &map, &xticks, &yticks);
        }

        // 3. Clipped data layer (spans, contours, bands, histograms, bars, shapes, reference lines, curves, clipped markers).
        let clip = canvas.clip_rect(plot_rect.left(), plot_rect.top(), plot_rect.right(), plot_rect.bottom());
        let mut occupied_points: Vec<Pt> = Vec::new();
        canvas.group(None, Some(clip), |c| {
            self.draw_spans(c, &map);
            for contour in &self.contours {
                contour.render_field(c, &map, opts.shared_contour_levels);
            }
            if self.show_grid && !self.hide_axes && has_filled_contour {
                self.draw_grid(c, &map, &xticks, &yticks);
            }
            self.draw_fills(c, &map);
            self.draw_histograms(c, &map, &mut occupied_points);
            self.draw_bars(c, &map, &mut occupied_points);
            for shape in &self.shapes {
                if shape.clip {
                    shape.render(c, &map);
                }
            }
            self.draw_ref_lines(c, &map);
            self.draw_lines(c, &map, &map_twinx, true, &mut occupied_points);
        });

        // 4. Unclipped shapes and markers (for items with `stop_clip(true)`).
        for shape in &self.shapes {
            if !shape.clip {
                shape.render(canvas, &map);
            }
        }
        let mut scratch = Vec::new();
        self.draw_lines(canvas, &map, &map_twinx, false, &mut scratch);

        // 5. Slope icons, arrows, text annotations, and custom data-coordinate overlays.
        for icon in &self.slope_icons {
            icon.render(canvas, &map, self.x_scale, self.y_scale);
        }
        for arrow in &self.arrows {
            if let (Some(p0), Some(p1)) = (map.to_px(arrow.from[0], arrow.from[1]), map.to_px(arrow.to[0], arrow.to[1])) {
                annotate::arrow_polyline(canvas, &[p0, p1], &arrow.stroke);
            }
        }
        for ann in &self.annotations {
            draw_plot_text(canvas, &map, ann);
        }
        for overlay in &self.overlays {
            overlay(canvas, &map);
        }

        // 6. Frame spines, ticks, tick labels, axis labels, and title.
        let drawn_xt = if hide_x { TickSet::default() } else { xticks };
        let drawn_yt = if hide_y { TickSet::default() } else { yticks };
        if !self.hide_axes {
            self.draw_frame_and_ticks(canvas, &map, &map_twinx, &drawn_xt, &drawn_yt, &yticks_twinx, has_twinx);
            self.draw_labels(canvas, &map, &margins, opts, has_twinx);
        } else if !self.title.is_empty() {
            let title_y = rect.top() + 4.0 + self.title_font_size * 0.85;
            let (tx, t_anchor) = self.title_x_and_anchor(plot_rect, opts);
            canvas.rich_text(&self.title, [tx, title_y], self.title_font_size, t_anchor, Color::BLACK);
        }

        // 7. Colorbar (for the first contour that requests one, unless suppressed by Figure::shared_colorbar).
        if !opts.suppress_colorbar {
            if let Some(contour) = self.contours.iter().find(|c| c.wants_colorbar()) {
                let offset = match contour.colorbar_pos {
                    ColorbarPos::Right => margins.twinx_space,
                    ColorbarPos::Left => margins.ytick_space + margins.ylabel_space,
                    ColorbarPos::Bottom => margins.xtick_space + margins.xlabel_space,
                    ColorbarPos::Top => 0.0,
                };
                contour.render_colorbar_at(canvas, plot_rect, contour.colorbar_pos, offset, None);
            }
        }

        // 8. Magnified insets.
        for inset in &self.insets {
            inset.render(canvas, &map);
        }

        // 9. Legend on top.
        if let Some(legend) = &self.legend {
            let outside_y = match legend.pos {
                LegendPos::OutsideTop => margins.outside_top_y,
                LegendPos::OutsideBottom => margins.outside_bottom_y,
                _ => plot_rect.top(),
            };
            legend.draw(canvas, &entries, plot_rect, rect, &occupied_points, outside_y);
        }
    }

    /// Computes the inner plot rectangle that [`render_to`](Self::render_to) will use inside `rect`.
    pub(crate) fn resolve_plot_rect(&self, rect: Rect) -> Option<Rect> {
        if rect.width <= 4.0 || rect.height <= 4.0 {
            return None;
        }
        let entries = self.collect_legend_entries();
        let (xmin, xmax, ymin, ymax) = self.resolve_bounds();
        let prelim_w = (rect.width - 56.0).max(40.0);
        let prelim_h = (rect.height - 46.0).max(40.0);
        let (eff_ticks_x, eff_ticks_y) = self.effective_tick_specs();
        let prelim_xt = if self.hide_axes || self.hide_xticks {
            TickSet::default()
        } else {
            self.generate_x_ticks(xmin, xmax, &eff_ticks_x, prelim_w)
        };
        let prelim_yt = if self.hide_axes || self.hide_yticks {
            TickSet::default()
        } else {
            self.generate_y_ticks(ymin, ymax, &eff_ticks_y, prelim_h)
        };
        let prelim_yt2 = if self.hide_axes || !self.has_twinx() {
            TickSet::default()
        } else {
            let (y2_min, y2_max) = self.resolve_twinx_y_bounds();
            self.generate_twinx_ticks(y2_min, y2_max, prelim_h)
        };
        let margins = self.compute_margins(&prelim_xt, &prelim_yt, &prelim_yt2, &entries, rect, RenderOptions::default());
        let mut plot_rect = rect.inset(margins.left, margins.top, margins.right, margins.bottom);
        if plot_rect.width <= 4.0 || plot_rect.height <= 4.0 {
            return None;
        }
        let active_xb = self.x_break.and_then(|b| b.resolve_on(xmin, xmax, self.x_scale));
        let active_yb = self.y_break.and_then(|b| b.resolve_on(ymin, ymax, self.y_scale));
        if self.equal_axes && self.x_scale == Scale::Linear && self.y_scale == Scale::Linear && active_xb.is_none() && active_yb.is_none() {
            plot_rect = fit_equal_plot_rect(plot_rect, xmin, xmax, ymin, ymax);
        }
        Some(plot_rect)
    }

    /// Renders this standalone `Axes` to an SVG document string of `(width_px, height_px)`.
    pub fn finish(&self, width_px: f64, height_px: f64) -> String {
        let mut canvas = Canvas::new(width_px, height_px);
        canvas.set_background(self.background);
        self.render_to(&mut canvas, Rect::new(0.0, 0.0, width_px, height_px));
        canvas.finish()
    }

    /// Saves this standalone `Axes` directly to `path` at `(width_px, height_px)`.
    pub fn save(&self, path: &Path, width_px: f64, height_px: f64) -> std::io::Result<()> {
        let mut canvas = Canvas::new(width_px, height_px);
        canvas.set_background(self.background);
        self.render_to(&mut canvas, Rect::new(0.0, 0.0, width_px, height_px));
        canvas.save(path)
    }

    fn effective_tick_specs(&self) -> (TickSpec, TickSpec) {
        let mut tx = self.ticks_x.clone();
        let mut ty = self.ticks_y.clone();
        if let Some(bar) = self.bars.iter().find(|b| !b.categories.is_empty()) {
            let entries: Vec<(f64, String)> = bar.categories.iter().enumerate().map(|(i, s)| (i as f64, s.clone())).collect();
            if bar.horizontal {
                if matches!(ty, TickSpec::Auto) {
                    ty = TickSpec::Custom(entries);
                }
            } else if matches!(tx, TickSpec::Auto) {
                tx = TickSpec::Custom(entries);
            }
        }
        (tx, ty)
    }

    fn collect_legend_entries(&self) -> Vec<LegendEntry> {
        let mut entries = Vec::new();
        for (idx, line) in self.lines.iter().enumerate() {
            if !line.label.is_empty() {
                let fallback = PALETTE[idx % PALETTE.len()];
                entries.push(LegendEntry {
                    label: line.label.clone(),
                    swatch: LegendSwatch::Line {
                        stroke: line.resolved_stroke(fallback),
                        marker: line.resolved_marker(fallback),
                    },
                });
            }
        }
        for span in &self.spans {
            if !span.label.is_empty() {
                entries.push(LegendEntry {
                    label: span.label.clone(),
                    swatch: LegendSwatch::Patch {
                        fill: Some(span.resolved_fill()),
                        stroke: span.stroke,
                    },
                });
            }
        }
        for (idx, fill) in self.fills.iter().enumerate() {
            if !fill.label.is_empty() {
                let color = fill.color.unwrap_or(PALETTE[idx % PALETTE.len()]);
                entries.push(LegendEntry {
                    label: fill.label.clone(),
                    swatch: LegendSwatch::Patch {
                        fill: Some(color.fill_alpha(fill.alpha)),
                        stroke: fill.edge.unwrap_or_else(Stroke::none),
                    },
                });
            }
        }
        for (idx, bar) in self.bars.iter().enumerate() {
            if !bar.label.is_empty() {
                let color = bar.bar_color(0, PALETTE[idx % PALETTE.len()]);
                entries.push(LegendEntry {
                    label: bar.label.clone(),
                    swatch: LegendSwatch::Patch {
                        fill: Some(color.fill_alpha(bar.alpha)),
                        stroke: bar.edge,
                    },
                });
            }
        }
        for hist in &self.hists {
            for (s_idx, lbl) in hist.labels.iter().enumerate() {
                if lbl.is_empty() {
                    continue;
                }
                let color = hist.colors.get(s_idx).copied().unwrap_or(PALETTE[s_idx % PALETTE.len()]);
                let stroke = hist.resolved_stroke(color);
                let swatch = if hist.style == HistStyle::Step {
                    LegendSwatch::Line { stroke, marker: None }
                } else {
                    LegendSwatch::Patch {
                        fill: Some(color.fill_alpha(hist.alpha)),
                        stroke,
                    }
                };
                entries.push(LegendEntry { label: lbl.clone(), swatch });
            }
        }
        for rline in &self.ref_lines {
            if !rline.label.is_empty() {
                entries.push(LegendEntry {
                    label: rline.label.clone(),
                    swatch: LegendSwatch::Line {
                        stroke: rline.stroke,
                        marker: None,
                    },
                });
            }
        }
        for shape in &self.shapes {
            if let Some(entry) = shape.legend_entry() {
                entries.push(entry);
            }
        }
        entries
    }

    fn resolve_twinx_y_bounds(&self) -> (f64, f64) {
        let mut y_lo = f64::INFINITY;
        let mut y_hi = f64::NEG_INFINITY;
        let accept = |v: f64, scale: Scale| -> bool { v.is_finite() && (scale != Scale::Log10 || v > 0.0) };
        for line in &self.lines {
            if !line.twinx {
                continue;
            }
            for (&x, &y) in line.x.iter().zip(&line.y) {
                if accept(x, self.x_scale) && accept(y, self.y_scale_twinx) {
                    y_lo = y_lo.min(y);
                    y_hi = y_hi.max(y);
                }
            }
        }
        if !y_lo.is_finite() || !y_hi.is_finite() {
            (y_lo, y_hi) = if self.y_scale_twinx == Scale::Log10 { (0.1, 10.0) } else { (0.0, 1.0) };
        }
        let (mut ymin, mut ymax) = pad_range_with_break(y_lo, y_hi, self.y_scale_twinx, self.margin_y, self.y_break_twinx);
        if let Some(v) = self.ymin_twinx {
            ymin = v;
        }
        if let Some(v) = self.ymax_twinx {
            ymax = v;
        }
        if ymin > ymax {
            std::mem::swap(&mut ymin, &mut ymax);
        }
        if ymin == ymax {
            if self.y_scale_twinx == Scale::Log10 {
                let base = ymin.max(1e-6);
                ymin = base * 0.5;
                ymax = base * 2.0;
            } else {
                ymin -= 0.5;
                ymax += 0.5;
            }
        }
        (ymin, ymax)
    }

    pub(crate) fn resolve_bounds(&self) -> (f64, f64, f64, f64) {
        let mut x_lo = f64::INFINITY;
        let mut x_hi = f64::NEG_INFINITY;
        let mut y_lo = f64::INFINITY;
        let mut y_hi = f64::NEG_INFINITY;

        let accept = |v: f64, scale: Scale| -> bool { v.is_finite() && (scale != Scale::Log10 || v > 0.0) };

        for line in &self.lines {
            for (&x, &y) in line.x.iter().zip(&line.y) {
                if line.twinx {
                    if accept(x, self.x_scale) && accept(y, self.y_scale_twinx) {
                        x_lo = x_lo.min(x);
                        x_hi = x_hi.max(x);
                    }
                } else if accept(x, self.x_scale) && accept(y, self.y_scale) {
                    x_lo = x_lo.min(x);
                    x_hi = x_hi.max(x);
                    y_lo = y_lo.min(y);
                    y_hi = y_hi.max(y);
                }
            }
        }
        for fb in &self.fills {
            for i in 0..fb.x.len() {
                let x = fb.x[i];
                if accept(x, self.x_scale) {
                    if accept(fb.y1[i], self.y_scale) {
                        x_lo = x_lo.min(x);
                        x_hi = x_hi.max(x);
                        y_lo = y_lo.min(fb.y1[i]);
                        y_hi = y_hi.max(fb.y1[i]);
                    }
                    if accept(fb.y2[i], self.y_scale) {
                        x_lo = x_lo.min(x);
                        x_hi = x_hi.max(x);
                        y_lo = y_lo.min(fb.y2[i]);
                        y_hi = y_hi.max(fb.y2[i]);
                    }
                }
            }
        }
        let mut pin_y_zero = false;
        let mut pin_x_zero = false;
        for bar in &self.bars {
            let half = bar.bar_width * 0.55;
            for i in 0..bar.positions.len() {
                let p = bar.positions[i];
                let v = bar.values[i];
                if !p.is_finite() || !v.is_finite() {
                    continue;
                }
                let b = bar.base_at(i);
                let top = b + v;
                let err = bar.error_at(i).unwrap_or(0.0);
                if bar.horizontal {
                    y_lo = y_lo.min(p - half);
                    y_hi = y_hi.max(p + half);
                    if self.x_scale == Scale::Log10 {
                        if top > 0.0 {
                            x_lo = x_lo.min((top - err).max(top * 0.5));
                            x_hi = x_hi.max(top + err);
                        }
                    } else {
                        let val_lo = b.min(top - err).min(0.0);
                        let val_hi = b.max(top + err).max(0.0);
                        let extra_tip = if bar.value_labels == BarLabelPos::Edge {
                            (val_hi - val_lo).abs() * 0.08
                        } else {
                            0.0
                        };
                        x_lo = x_lo.min(val_lo);
                        x_hi = x_hi.max(val_hi + extra_tip);
                        if val_lo >= 0.0 {
                            pin_x_zero = true;
                        }
                    }
                } else {
                    x_lo = x_lo.min(p - half);
                    x_hi = x_hi.max(p + half);
                    if self.y_scale == Scale::Log10 {
                        if top > 0.0 {
                            y_lo = y_lo.min((top - err).max(top * 0.5));
                            y_hi = y_hi.max(top + err);
                        }
                    } else {
                        let val_lo = b.min(top - err).min(0.0);
                        let val_hi = b.max(top + err).max(0.0);
                        let extra_tip = if bar.value_labels == BarLabelPos::Edge {
                            (val_hi - val_lo).abs() * 0.08
                        } else {
                            0.0
                        };
                        y_lo = y_lo.min(val_lo);
                        y_hi = y_hi.max(val_hi + extra_tip);
                        if val_lo >= 0.0 {
                            pin_y_zero = true;
                        }
                    }
                }
            }
        }
        for hist in &self.hists {
            let comp = hist.compute();
            if comp.edges.len() >= 2 {
                x_lo = x_lo.min(comp.edges[0]);
                x_hi = x_hi.max(comp.edges[comp.edges.len() - 1]);
                if self.y_scale != Scale::Log10 {
                    y_lo = y_lo.min(0.0);
                    pin_y_zero = true;
                }
                let n_bins = comp.edges.len() - 1;
                for b in 0..n_bins {
                    let h_bin = if hist.style == HistStyle::BarStacked {
                        comp.heights.iter().map(|s| s[b]).sum::<f64>()
                    } else {
                        comp.heights.iter().map(|s| s[b]).fold(0.0_f64, f64::max)
                    };
                    if self.y_scale == Scale::Log10 {
                        if h_bin > 0.0 {
                            y_lo = y_lo.min(h_bin * 0.5);
                            y_hi = y_hi.max(h_bin);
                        }
                    } else {
                        y_hi = y_hi.max(h_bin);
                    }
                }
            }
        }
        for contour in &self.contours {
            if let Some((cx0, cx1, cy0, cy1)) = contour.xy_bounds() {
                x_lo = x_lo.min(cx0);
                x_hi = x_hi.max(cx1);
                y_lo = y_lo.min(cy0);
                y_hi = y_hi.max(cy1);
            }
        }
        for shape in &self.shapes {
            if let Some((sx0, sx1, sy0, sy1)) = shape.bounds() {
                if accept(sx0, self.x_scale) && accept(sx1, self.x_scale) {
                    x_lo = x_lo.min(sx0);
                    x_hi = x_hi.max(sx1);
                }
                if accept(sy0, self.y_scale) && accept(sy1, self.y_scale) {
                    y_lo = y_lo.min(sy0);
                    y_hi = y_hi.max(sy1);
                }
            }
        }

        if !x_lo.is_finite() || !x_hi.is_finite() {
            (x_lo, x_hi) = if self.x_scale == Scale::Log10 { (0.1, 10.0) } else { (0.0, 1.0) };
        }
        if !y_lo.is_finite() || !y_hi.is_finite() {
            (y_lo, y_hi) = if self.y_scale == Scale::Log10 { (0.1, 10.0) } else { (0.0, 1.0) };
        }

        // Contour-only plots sit flush against the frame without artificial blank whitespace.
        let only_contours = !self.contours.is_empty() && self.lines.is_empty() && self.bars.is_empty() && self.hists.is_empty();
        let mx = if only_contours { 0.0 } else { self.margin_x };
        let my = if only_contours { 0.0 } else { self.margin_y };

        let (mut xmin, mut xmax) = pad_range_with_break(x_lo, x_hi, self.x_scale, mx, self.x_break);
        let (mut ymin, mut ymax) = pad_range_with_break(y_lo, y_hi, self.y_scale, my, self.y_break);

        if pin_y_zero && y_lo >= 0.0 && self.y_scale != Scale::Log10 {
            ymin = 0.0;
        }
        if pin_x_zero && x_lo >= 0.0 && self.x_scale != Scale::Log10 {
            xmin = 0.0;
        }

        if let Some(v) = self.xmin {
            xmin = v;
        }
        if let Some(v) = self.xmax {
            xmax = v;
        }
        if let Some(v) = self.ymin {
            ymin = v;
        }
        if let Some(v) = self.ymax {
            ymax = v;
        }

        if xmin > xmax {
            std::mem::swap(&mut xmin, &mut xmax);
        }
        if xmin == xmax {
            if self.x_scale == Scale::Log10 {
                let base = xmin.max(1e-6);
                xmin = base * 0.5;
                xmax = base * 2.0;
            } else {
                xmin -= 0.5;
                xmax += 0.5;
            }
        }
        if ymin > ymax {
            std::mem::swap(&mut ymin, &mut ymax);
        }
        if ymin == ymax {
            if self.y_scale == Scale::Log10 {
                let base = ymin.max(1e-6);
                ymin = base * 0.5;
                ymax = base * 2.0;
            } else {
                ymin -= 0.5;
                ymax += 0.5;
            }
        }

        (xmin, xmax, ymin, ymax)
    }

    fn compute_margins(
        &self,
        xticks: &TickSet,
        yticks: &TickSet,
        yticks_twinx: &TickSet,
        entries: &[LegendEntry],
        rect: Rect,
        opts: RenderOptions<'_>,
    ) -> Margins {
        let outer = 4.5;
        let tick_gap = if self.inward_ticks { 3.5 } else { MAJOR_TICK_PX + 3.0 };
        let xtick_fs = self.resolved_xtick_font();
        let ytick_fs = self.resolved_ytick_font();
        let xlabel_fs = self.resolved_xlabel_font();
        let ylabel_fs = self.resolved_ylabel_font();
        let title_space = if self.title.is_empty() { 0.0 } else { self.title_font_size * 1.45 + 4.0 };

        // Compact margins when spines cross inside the plot box (`origin_axes` mode).
        if self.origin_axes.is_some() && !self.hide_axes {
            let x_end_w = if self.xlabel.is_empty() || opts.suppress_x {
                0.0
            } else {
                estimate_rich_width(&self.xlabel, xlabel_fs) + 8.0
            };
            let y_end_h = if self.ylabel.is_empty() || opts.suppress_y {
                0.0
            } else {
                ylabel_fs * 1.45 + 4.0
            };
            let first_xtick_half_w = xticks.major.first().map_or(0.0, |t| multiline_rich_width(&t.label, xtick_fs) * 0.56);
            let last_xtick_half_w = xticks.major.last().map_or(0.0, |t| multiline_rich_width(&t.label, xtick_fs) * 0.56);
            let left = (outer + first_xtick_half_w).max(outer + 6.0);
            let right = (outer + last_xtick_half_w).max(outer + x_end_w).max(outer + 6.0);
            let top = outer + title_space.max(y_end_h) + 4.0;
            let bottom = outer + tick_gap + xtick_fs * 1.25;
            return Margins {
                left,
                right,
                top,
                bottom,
                tick_gap,
                ytick_space: 0.0,
                ylabel_space: 0.0,
                xtick_space: tick_gap + xtick_fs * 1.15,
                xlabel_space: 0.0,
                twinx_tick_space: 0.0,
                twinx_space: 0.0,
                top_colorbar_space: 0.0,
                outside_top_y: rect.top() + outer + title_space,
                outside_bottom_y: rect.bottom() - outer,
            };
        }

        let max_ytick_w = if self.hide_axes || yticks.major.is_empty() {
            0.0
        } else {
            let sin_y = self.ticks_y_rotation.to_radians().sin().abs();
            let cos_y = self.ticks_y_rotation.to_radians().cos().abs();
            yticks
                .major
                .iter()
                .map(|t| {
                    let w = multiline_rich_width(&t.label, ytick_fs) * 1.08;
                    if self.ticks_y_rotation == 0.0 {
                        w
                    } else {
                        w * cos_y + ytick_fs * 1.15 * sin_y
                    }
                })
                .fold(0.0_f64, f64::max)
        };
        let max_xtick_lines = if self.hide_axes || xticks.major.is_empty() {
            1
        } else {
            xticks.major.iter().map(|t| t.label.lines().count().max(1)).max().unwrap_or(1)
        };
        let max_xtick_rot_h = if self.hide_axes || xticks.major.is_empty() || self.ticks_x_rotation == 0.0 {
            0.0
        } else {
            let sin_x = self.ticks_x_rotation.to_radians().sin().abs();
            let cos_x = self.ticks_x_rotation.to_radians().cos().abs();
            xticks
                .major
                .iter()
                .map(|t| multiline_rich_width(&t.label, xtick_fs) * 1.06 * sin_x + xtick_fs * 1.15 * cos_x)
                .fold(0.0_f64, f64::max)
        };
        let last_xtick_half_w = if self.hide_axes {
            0.0
        } else {
            xticks.major.last().map_or(0.0, |t| multiline_rich_width(&t.label, xtick_fs) * 0.56)
        };
        let first_xtick_half_w = if self.hide_axes {
            0.0
        } else {
            xticks.major.first().map_or(0.0, |t| multiline_rich_width(&t.label, xtick_fs) * 0.56)
        };

        let ylabel_space = if self.hide_axes || opts.suppress_y || self.ylabel.is_empty() {
            0.0
        } else {
            ylabel_fs * 1.45 + 4.0 + self.ylabel_pad_px.max(0.0)
        };
        let xlabel_space = if self.hide_axes || opts.suppress_x || self.xlabel.is_empty() {
            0.0
        } else {
            xlabel_fs * 1.35 + 4.0 + self.xlabel_pad_px.max(0.0)
        };
        let xtick_space = if self.hide_axes || xticks.major.is_empty() {
            0.0
        } else if self.ticks_x_rotation != 0.0 {
            tick_gap + max_xtick_rot_h + 2.0
        } else {
            tick_gap + xtick_fs * (1.15 + 1.20 * (max_xtick_lines - 1) as f64)
        };
        let ytick_space = if self.hide_axes || yticks.major.is_empty() {
            0.0
        } else {
            tick_gap + max_ytick_w + 3.0
        };

        // Secondary right-hand y-axis (twinx) margin.
        let twinx_tick_space = if self.hide_axes || yticks_twinx.major.is_empty() {
            0.0
        } else {
            let max_w2 = yticks_twinx
                .major
                .iter()
                .map(|t| multiline_rich_width(&t.label, ytick_fs) * 1.08)
                .fold(0.0_f64, f64::max);
            tick_gap + max_w2 + 3.0
        };
        let twinx_label_space = if self.hide_axes || self.ylabel_twinx.is_empty() {
            0.0
        } else {
            ylabel_fs * 1.45 + 4.0
        };
        let twinx_space = twinx_tick_space + twinx_label_space;

        let mut left = (outer + ylabel_space + ytick_space).max(outer + first_xtick_half_w);
        let mut right = (outer + last_xtick_half_w).max(outer + 4.0).max(outer + twinx_space);
        let mut top = outer + title_space + if self.hide_axes { 0.0 } else { 4.0 };
        let mut bottom = outer + xtick_space + xlabel_space;
        if !self.hide_axes {
            if self.y_break.is_some() {
                left = left.max(outer + 1.0);
            }
            if self.x_break.is_some() {
                bottom = bottom.max(outer + 1.0);
            }
        }

        // Reserve space for contour colorbar according to its position.
        let mut top_colorbar_space = 0.0;
        if !opts.suppress_colorbar {
            if let Some(contour) = self.contours.iter().find(|c| c.wants_colorbar()) {
                let cb = contour.colorbar_margin_px();
                match contour.colorbar_pos {
                    ColorbarPos::Right => right = right.max(outer + twinx_space + cb),
                    ColorbarPos::Left => left += cb,
                    ColorbarPos::Bottom => bottom += cb,
                    ColorbarPos::Top => {
                        top += cb;
                        top_colorbar_space = cb;
                    }
                }
            }
        }

        let mut outside_top_y = rect.top() + outer + title_space;
        let mut outside_bottom_y = rect.bottom() - outer;
        let mut has_outside_right = false;

        if let Some(legend) = &self.legend {
            if !entries.is_empty() {
                match legend.pos {
                    LegendPos::OutsideTop => {
                        let layout = legend.layout(entries, (rect.width - 8.0).max(80.0));
                        outside_top_y = rect.top() + outer + title_space;
                        top += layout.height + 6.0;
                    }
                    LegendPos::OutsideBottom => {
                        let layout = legend.layout(entries, (rect.width - 8.0).max(80.0));
                        outside_bottom_y = rect.bottom() - outer - layout.height;
                        bottom += layout.height + 6.0;
                    }
                    LegendPos::OutsideRight => {
                        let layout = legend.layout(entries, rect.width * 0.55);
                        right = right.max(outer + 8.0 + layout.width);
                        has_outside_right = true;
                    }
                    _ => {}
                }
            }
        }

        let max_h_margin = rect.width * 0.46;
        let max_right_margin = if has_outside_right { rect.width * 0.55 } else { max_h_margin };
        let max_v_margin = rect.height * 0.46;
        if left > max_h_margin {
            left = max_h_margin;
        }
        if right > max_right_margin {
            right = max_right_margin;
        }
        if top > max_v_margin {
            top = max_v_margin;
        }
        if bottom > max_v_margin {
            bottom = max_v_margin;
        }

        Margins {
            left,
            right,
            top,
            bottom,
            tick_gap,
            ytick_space,
            ylabel_space,
            xtick_space,
            xlabel_space,
            twinx_tick_space,
            twinx_space,
            top_colorbar_space,
            outside_top_y,
            outside_bottom_y,
        }
    }

    fn draw_grid(&self, canvas: &mut Canvas, map: &DataMap, xticks: &TickSet, yticks: &TickSet) {
        let r = map.plot_rect;
        if self.show_minor_grid {
            for &xv in &xticks.minor {
                if let Some(px) = map.x_to_px(xv) {
                    if px > r.left() + 0.5 && px < r.right() - 0.5 {
                        canvas.line([px, r.top()], [px, r.bottom()], &self.minor_grid_stroke);
                    }
                }
            }
            for &yv in &yticks.minor {
                if let Some(py) = map.y_to_px(yv) {
                    if py > r.top() + 0.5 && py < r.bottom() - 0.5 {
                        canvas.line([r.left(), py], [r.right(), py], &self.minor_grid_stroke);
                    }
                }
            }
        }
        for t in &xticks.major {
            if let Some(px) = map.x_to_px(t.value) {
                if px > r.left() + 0.5 && px < r.right() - 0.5 {
                    canvas.line([px, r.top()], [px, r.bottom()], &self.grid_stroke);
                }
            }
        }
        for t in &yticks.major {
            if let Some(py) = map.y_to_px(t.value) {
                if py > r.top() + 0.5 && py < r.bottom() - 0.5 {
                    canvas.line([r.left(), py], [r.right(), py], &self.grid_stroke);
                }
            }
        }
    }

    fn draw_spans(&self, canvas: &mut Canvas, map: &DataMap) {
        let r = map.plot_rect;
        let (xmin, xmax) = map.xlim();
        let (ymin, ymax) = map.ylim();
        for span in &self.spans {
            let fill = Some(span.resolved_fill());
            match span.kind {
                SpanKind::Vertical(x0, x1) => {
                    if !x0.is_finite() || !x1.is_finite() {
                        continue;
                    }
                    let (lo, hi) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
                    let eff_lo = lo.clamp(xmin, xmax);
                    let eff_hi = hi.clamp(xmin, xmax);
                    if eff_hi <= eff_lo {
                        continue;
                    }
                    if let (Some(p0), Some(p1)) = (map.x_to_px(eff_lo), map.x_to_px(eff_hi)) {
                        let left = p0.min(p1);
                        let width = (p1 - p0).abs();
                        if width > 0.0 {
                            canvas.rect(left, r.top(), width, r.height, &span.stroke, fill);
                        }
                    }
                }
                SpanKind::Horizontal(y0, y1) => {
                    if !y0.is_finite() || !y1.is_finite() {
                        continue;
                    }
                    let (lo, hi) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
                    let eff_lo = lo.clamp(ymin, ymax);
                    let eff_hi = hi.clamp(ymin, ymax);
                    if eff_hi <= eff_lo {
                        continue;
                    }
                    if let (Some(p0), Some(p1)) = (map.y_to_px(eff_lo), map.y_to_px(eff_hi)) {
                        let top = p0.min(p1);
                        let height = (p1 - p0).abs();
                        if height > 0.0 {
                            canvas.rect(r.left(), top, r.width, height, &span.stroke, fill);
                        }
                    }
                }
            }
        }
    }

    fn draw_fills(&self, canvas: &mut Canvas, map: &DataMap) {
        for (idx, fb) in self.fills.iter().enumerate() {
            let color = fb.color.unwrap_or(PALETTE[idx % PALETTE.len()]);
            let fill = Some(color.fill_alpha(fb.alpha));
            let stroke = fb.edge.unwrap_or_else(Stroke::none);
            for poly in fb.polygons() {
                let pts: Vec<Pt> = poly.iter().filter_map(|&[x, y]| map.to_px(x, y)).collect();
                if pts.len() >= 3 {
                    canvas.polygon(&pts, &stroke, fill);
                }
            }
        }
    }

    fn draw_bars(&self, canvas: &mut Canvas, map: &DataMap, occupied: &mut Vec<Pt>) {
        let cap_half = 3.0;
        let err_stroke = BarPlot::error_stroke();
        let label_size = (self.tick_font_size - 0.5).max(7.5);

        for (b_idx, bar) in self.bars.iter().enumerate() {
            let fallback = PALETTE[b_idx % PALETTE.len()];
            let half = bar.bar_width * 0.5;
            for i in 0..bar.positions.len() {
                let p = bar.positions[i];
                let v = bar.values[i];
                if !p.is_finite() || !v.is_finite() {
                    continue;
                }
                let base = bar.base_at(i);
                let tip = base + v;
                let fill_color = bar.bar_color(i, fallback);
                let fill = Some(fill_color.fill_alpha(bar.alpha));

                if bar.horizontal {
                    let eff_base = if self.x_scale == Scale::Log10 && base <= 0.0 {
                        map.xlim().0
                    } else {
                        base
                    };
                    let (Some(x0), Some(x1), Some(y0), Some(y1)) =
                        (map.x_to_px(eff_base), map.x_to_px(tip), map.y_to_px(p - half), map.y_to_px(p + half))
                    else {
                        continue;
                    };
                    let rx = x0.min(x1);
                    let ry = y0.min(y1);
                    let rw = (x1 - x0).abs();
                    let rh = (y1 - y0).abs();
                    canvas.rect(rx, ry, rw, rh, &bar.edge, fill);
                    occupied.push([x1, 0.5 * (y0 + y1)]);

                    let mid_y = 0.5 * (y0 + y1);
                    if let Some(err) = bar.error_at(i) {
                        if let (Some(ex0), Some(ex1)) = (map.x_to_px(tip - err), map.x_to_px(tip + err)) {
                            canvas.line([ex0, mid_y], [ex1, mid_y], &err_stroke);
                            canvas.line([ex0, mid_y - cap_half], [ex0, mid_y + cap_half], &err_stroke);
                            canvas.line([ex1, mid_y - cap_half], [ex1, mid_y + cap_half], &err_stroke);
                        }
                    }

                    let val_text = bar.format_value(v);
                    match bar.value_labels {
                        BarLabelPos::None => {}
                        BarLabelPos::Center => {
                            let text_color = contrast_text_color(fill_color);
                            canvas.text(
                                &val_text,
                                [rx + rw * 0.5, mid_y + label_size * 0.30],
                                label_size,
                                Anchor::MiddleBaseline,
                                text_color,
                            );
                        }
                        BarLabelPos::Edge => {
                            let err_shift = bar
                                .error_at(i)
                                .and_then(|e| map.x_to_px(tip + e).map(|ex| (ex - x1).abs()))
                                .unwrap_or(0.0);
                            let (lx, anchor) = if v >= 0.0 {
                                (x1 + err_shift + 3.5, Anchor::StartBaseline)
                            } else {
                                (x1 - err_shift - 3.5, Anchor::EndBaseline)
                            };
                            canvas.text(&val_text, [lx, mid_y + label_size * 0.30], label_size, anchor, Color::BLACK);
                        }
                    }
                } else {
                    let eff_base = if self.y_scale == Scale::Log10 && base <= 0.0 {
                        map.ylim().0
                    } else {
                        base
                    };
                    let (Some(x0), Some(x1), Some(y0), Some(y1)) =
                        (map.x_to_px(p - half), map.x_to_px(p + half), map.y_to_px(eff_base), map.y_to_px(tip))
                    else {
                        continue;
                    };
                    let rx = x0.min(x1);
                    let ry = y0.min(y1);
                    let rw = (x1 - x0).abs();
                    let rh = (y1 - y0).abs();
                    canvas.rect(rx, ry, rw, rh, &bar.edge, fill);
                    occupied.push([0.5 * (x0 + x1), y1]);

                    let mid_x = 0.5 * (x0 + x1);
                    if let Some(err) = bar.error_at(i) {
                        if let (Some(ey0), Some(ey1)) = (map.y_to_px(tip - err), map.y_to_px(tip + err)) {
                            canvas.line([mid_x, ey0], [mid_x, ey1], &err_stroke);
                            canvas.line([mid_x - cap_half, ey0], [mid_x + cap_half, ey0], &err_stroke);
                            canvas.line([mid_x - cap_half, ey1], [mid_x + cap_half, ey1], &err_stroke);
                        }
                    }

                    let val_text = bar.format_value(v);
                    match bar.value_labels {
                        BarLabelPos::None => {}
                        BarLabelPos::Center => {
                            let text_color = contrast_text_color(fill_color);
                            canvas.text(
                                &val_text,
                                [mid_x, ry + rh * 0.5 + label_size * 0.30],
                                label_size,
                                Anchor::MiddleBaseline,
                                text_color,
                            );
                        }
                        BarLabelPos::Edge => {
                            let err_shift = bar
                                .error_at(i)
                                .and_then(|e| map.y_to_px(tip + e).map(|ey| (ey - y1).abs()))
                                .unwrap_or(0.0);
                            let ly = if v >= 0.0 {
                                y1 - err_shift - 3.5
                            } else {
                                y1 + err_shift + label_size + 2.5
                            };
                            canvas.text(&val_text, [mid_x, ly], label_size, Anchor::MiddleBaseline, Color::BLACK);
                        }
                    }
                }
            }
        }
    }

    fn draw_histograms(&self, canvas: &mut Canvas, map: &DataMap, occupied: &mut Vec<Pt>) {
        for hist in &self.hists {
            let comp = hist.compute();
            if comp.edges.len() < 2 || comp.heights.is_empty() {
                continue;
            }
            let n_bins = comp.edges.len() - 1;
            let n_series = comp.heights.len();

            let y_floor = if self.y_scale == Scale::Log10 { map.ylim().0 } else { 0.0 };
            match hist.style {
                HistStyle::Bar => {
                    let sub_frac = 0.92 / n_series as f64;
                    let pad_frac = 0.04;
                    for s_idx in 0..n_series {
                        let color = hist.colors.get(s_idx).copied().unwrap_or(PALETTE[s_idx % PALETTE.len()]);
                        let stroke = hist.resolved_stroke(color);
                        let fill = Some(color.fill_alpha(hist.alpha));
                        for b in 0..n_bins {
                            let h = comp.heights[s_idx][b];
                            if h <= 0.0 {
                                continue;
                            }
                            let bw = comp.edges[b + 1] - comp.edges[b];
                            let x_start = comp.edges[b] + bw * (pad_frac + s_idx as f64 * sub_frac);
                            let x_end = x_start + bw * sub_frac;
                            if let (Some(px0), Some(px1), Some(py0), Some(py1)) =
                                (map.x_to_px(x_start), map.x_to_px(x_end), map.y_to_px(y_floor), map.y_to_px(h))
                            {
                                canvas.rect(px0.min(px1), py0.min(py1), (px1 - px0).abs(), (py1 - py0).abs(), &stroke, fill);
                                occupied.push([0.5 * (px0 + px1), py1]);
                            }
                        }
                    }
                }
                HistStyle::BarStacked => {
                    let mut cumulative = vec![0.0_f64; n_bins];
                    for s_idx in 0..n_series {
                        let color = hist.colors.get(s_idx).copied().unwrap_or(PALETTE[s_idx % PALETTE.len()]);
                        let stroke = hist.resolved_stroke(color);
                        let fill = Some(color.fill_alpha(hist.alpha));
                        for b in 0..n_bins {
                            let h = comp.heights[s_idx][b];
                            if h <= 0.0 {
                                continue;
                            }
                            let base = cumulative[b];
                            let eff_base = if self.y_scale == Scale::Log10 && base <= 0.0 { y_floor } else { base };
                            let top = base + h;
                            cumulative[b] = top;
                            if let (Some(px0), Some(px1), Some(py0), Some(py1)) = (
                                map.x_to_px(comp.edges[b]),
                                map.x_to_px(comp.edges[b + 1]),
                                map.y_to_px(eff_base),
                                map.y_to_px(top),
                            ) {
                                canvas.rect(px0.min(px1), py0.min(py1), (px1 - px0).abs(), (py1 - py0).abs(), &stroke, fill);
                                occupied.push([0.5 * (px0 + px1), py1]);
                            }
                        }
                    }
                }
                HistStyle::Step | HistStyle::StepFilled => {
                    for s_idx in 0..n_series {
                        let color = hist.colors.get(s_idx).copied().unwrap_or(PALETTE[s_idx % PALETTE.len()]);
                        let stroke = hist.resolved_stroke(color);
                        let mut pts: Vec<Pt> = Vec::with_capacity(n_bins * 2 + 2);
                        if let Some(p0) = map.to_px(comp.edges[0], y_floor) {
                            pts.push(p0);
                        }
                        for b in 0..n_bins {
                            let h = comp.heights[s_idx][b];
                            let eff_h = if self.y_scale == Scale::Log10 && h <= 0.0 { y_floor } else { h };
                            if let (Some(pl), Some(pr)) = (map.to_px(comp.edges[b], eff_h), map.to_px(comp.edges[b + 1], eff_h)) {
                                pts.push(pl);
                                pts.push(pr);
                                occupied.push([0.5 * (pl[0] + pr[0]), pl[1]]);
                            }
                        }
                        if let Some(pe) = map.to_px(comp.edges[n_bins], y_floor) {
                            pts.push(pe);
                        }
                        if pts.len() >= 3 {
                            if hist.style == HistStyle::StepFilled {
                                canvas.polygon(&pts, &stroke, Some(color.fill_alpha(hist.alpha * 0.45)));
                            } else {
                                canvas.polyline(&pts, &stroke);
                            }
                        }
                    }
                }
            }
        }
    }

    fn draw_ref_lines(&self, canvas: &mut Canvas, map: &DataMap) {
        let r = map.plot_rect;
        for rline in &self.ref_lines {
            match rline.kind {
                RefKind::Horizontal(y) => {
                    if let Some(py) = map.y_to_px(y) {
                        canvas.line([r.left(), py], [r.right(), py], &rline.stroke);
                    }
                }
                RefKind::Vertical(x) => {
                    if let Some(px) = map.x_to_px(x) {
                        canvas.line([px, r.top()], [px, r.bottom()], &rline.stroke);
                    }
                }
                RefKind::Ray { x0, y0, endpoint } => match endpoint {
                    RayEndpoint::Horizontal => {
                        if let Some(py) = map.y_to_px(y0) {
                            canvas.line([r.left(), py], [r.right(), py], &rline.stroke);
                        }
                    }
                    RayEndpoint::Vertical => {
                        if let Some(px) = map.x_to_px(x0) {
                            canvas.line([px, r.top()], [px, r.bottom()], &rline.stroke);
                        }
                    }
                    RayEndpoint::Coords(x1, y1) => {
                        if let (Some(p0), Some(p1)) = (map.to_px(x0, y0), map.to_px(x1, y1)) {
                            if let Some((a, b)) = clip_infinite_line(p0, p1, r) {
                                canvas.line(a, b, &rline.stroke);
                            }
                        }
                    }
                    RayEndpoint::Slope(m) => {
                        if m.is_finite() {
                            let span_x = (map.xmax - map.xmin).abs().max(1.0);
                            let dx = if map.has_break() { span_x * 1e-4 } else { span_x };
                            let step_pt = map.to_px(x0 + dx, y0 + m * dx).or_else(|| map.to_px(x0 - dx, y0 - m * dx));
                            if let (Some(p0), Some(p1)) = (map.to_px(x0, y0), step_pt) {
                                if let Some((a, b)) = clip_infinite_line(p0, p1, r) {
                                    canvas.line(a, b, &rline.stroke);
                                }
                            }
                        }
                    }
                },
            }
        }
    }

    fn draw_lines(&self, canvas: &mut Canvas, map: &DataMap, map_twinx: &DataMap, clipped_pass: bool, occupied: &mut Vec<Pt>) {
        let mut order: Vec<usize> = (0..self.lines.len()).collect();
        order.sort_by_key(|&i| self.lines[i].zorder);
        for idx in order {
            let line = &self.lines[idx];
            let active_map = if line.twinx { map_twinx } else { map };
            let fallback = PALETTE[idx % PALETTE.len()];
            let stroke = line.resolved_stroke(fallback);
            let marker = line.resolved_marker(fallback);

            if clipped_pass {
                let mut segment: Vec<Pt> = Vec::new();
                for (&x, &y) in line.x.iter().zip(&line.y) {
                    if let Some(pt) = active_map.to_px(x, y) {
                        segment.push(pt);
                        if active_map.plot_rect.contains(pt) {
                            occupied.push(pt);
                        }
                    } else if segment.len() >= 2 {
                        if stroke.width > 0.0 {
                            canvas.polyline(&segment, &stroke);
                        }
                        segment.clear();
                    } else {
                        segment.clear();
                    }
                }
                if segment.len() >= 2 && stroke.width > 0.0 {
                    canvas.polyline(&segment, &stroke);
                }
            }

            if let Some(m) = marker {
                if line.clip == clipped_pass {
                    let stride = line.marker_every.max(1);
                    for (i, (&x, &y)) in line.x.iter().zip(&line.y).enumerate() {
                        if i % stride != 0 {
                            continue;
                        }
                        if let Some(pt) = active_map.to_px(x, y) {
                            canvas.marker(pt, &m);
                        }
                    }
                }
            }
        }
    }

    fn draw_frame_and_ticks(
        &self,
        canvas: &mut Canvas,
        map: &DataMap,
        map_twinx: &DataMap,
        xticks: &TickSet,
        yticks: &TickSet,
        yticks_twinx: &TickSet,
        has_twinx: bool,
    ) {
        let r = map.plot_rect;
        let spine = Stroke::medium();
        let left_spine = Stroke::medium().with_color(self.ylabel_color);
        let right_spine = Stroke::medium().with_color(if has_twinx { self.ylabel_twinx_color } else { Color::BLACK });
        let tick_stroke = Stroke::hairline().with_width(0.75);
        let left_tick_stroke = tick_stroke.with_color(self.ylabel_color);
        let right_tick_stroke = tick_stroke.with_color(self.ylabel_twinx_color);
        let xtick_fs = self.resolved_xtick_font();
        let ytick_fs = self.resolved_ytick_font();
        let dir = if self.inward_ticks { -1.0 } else { 1.0 };

        if let Some((ox, oy)) = self.origin_axes {
            let axis_x = map.x_to_px(ox).unwrap_or_else(|| r.left()).clamp(r.left(), r.right());
            let axis_y = map.y_to_px(oy).unwrap_or_else(|| r.bottom()).clamp(r.top(), r.bottom());
            let x_lo_px = self.origin_x_bounds.and_then(|(lo, _)| map.x_to_px(lo)).unwrap_or_else(|| r.left());
            let x_hi_px = self.origin_x_bounds.and_then(|(_, hi)| map.x_to_px(hi)).unwrap_or_else(|| r.right());
            let y_lo_px = self.origin_y_bounds.and_then(|(lo, _)| map.y_to_px(lo)).unwrap_or_else(|| r.bottom());
            let y_hi_px = self.origin_y_bounds.and_then(|(_, hi)| map.y_to_px(hi)).unwrap_or_else(|| r.top());

            let origin_spine = Stroke::medium().with_color(Color::new(0x44, 0x44, 0x44)).with_width(0.85);
            let origin_tick = Stroke::hairline().with_color(Color::new(0x44, 0x44, 0x44)).with_width(0.75);
            let origin_minor = Stroke::hairline().with_color(Color::new(0x66, 0x66, 0x66)).with_width(0.60);
            draw_horizontal_spine(canvas, axis_y, x_lo_px, x_hi_px, map.x_break_band_px(), &origin_spine);
            draw_vertical_spine(canvas, axis_x, y_lo_px, y_hi_px, map.y_break_band_px(), &origin_spine);

            for &xv in &xticks.minor {
                if let Some(px) = map.x_to_px(xv) {
                    if px >= x_lo_px.min(x_hi_px) - 0.5 && px <= x_lo_px.max(x_hi_px) + 0.5 {
                        canvas.line([px, axis_y], [px, axis_y + dir * MINOR_TICK_PX], &origin_minor);
                    }
                }
            }
            for t in &xticks.major {
                if let Some(px) = map.x_to_px(t.value) {
                    canvas.line([px, axis_y], [px, axis_y + dir * MAJOR_TICK_PX], &origin_tick);
                    let label_y = axis_y + (if self.inward_ticks { 3.5 } else { MAJOR_TICK_PX + 3.5 }) + self.tick_font_size * 0.78;
                    draw_multiline_rich(
                        canvas,
                        &t.label,
                        [px, label_y],
                        self.tick_font_size,
                        Anchor::MiddleBaseline,
                        Color::BLACK,
                        false,
                    );
                }
            }
            for &yv in &yticks.minor {
                if let Some(py) = map.y_to_px(yv) {
                    if py >= y_lo_px.min(y_hi_px) - 0.5 && py <= y_lo_px.max(y_hi_px) + 0.5 {
                        canvas.line([axis_x, py], [axis_x - dir * MINOR_TICK_PX, py], &origin_minor);
                    }
                }
            }
            for t in &yticks.major {
                if let Some(py) = map.y_to_px(t.value) {
                    canvas.line([axis_x, py], [axis_x - dir * MAJOR_TICK_PX, py], &origin_tick);
                    let label_x = axis_x - (if self.inward_ticks { 3.5 } else { MAJOR_TICK_PX + 3.5 });
                    // Subtle white pill halo so the curve never clashes with y-tick numerals.
                    let tw = multiline_rich_width(&t.label, self.tick_font_size) + 2.5;
                    let th = self.tick_font_size * 1.15;
                    canvas.rounded_rect(
                        label_x - tw + 1.0,
                        py - th * 0.5,
                        tw,
                        th,
                        1.5,
                        &Stroke::none(),
                        Some(Color::WHITE.fill_alpha(0.92)),
                    );
                    draw_multiline_rich(
                        canvas,
                        &t.label,
                        [label_x, py],
                        self.tick_font_size,
                        Anchor::EndBaseline,
                        Color::BLACK,
                        true,
                    );
                }
            }
            return;
        }

        let x_break_px = map.x_break_band_px();
        let y_break_px = map.y_break_band_px();
        let right_y_break_px = if has_twinx { map_twinx.y_break_band_px() } else { y_break_px };

        if self.frame.left {
            draw_vertical_spine(canvas, r.left(), r.top(), r.bottom(), y_break_px, &left_spine);
        }
        if self.frame.right || has_twinx {
            draw_vertical_spine(canvas, r.right(), r.top(), r.bottom(), right_y_break_px, &right_spine);
        }
        if self.frame.bottom {
            draw_horizontal_spine(canvas, r.bottom(), r.left(), r.right(), x_break_px, &spine);
        }
        if self.frame.top {
            draw_horizontal_spine(canvas, r.top(), r.left(), r.right(), x_break_px, &spine);
        }

        if self.frame.bottom {
            for &xv in &xticks.minor {
                if let Some(px) = map.x_to_px(xv) {
                    canvas.line([px, r.bottom()], [px, r.bottom() + dir * MINOR_TICK_PX], &tick_stroke);
                }
            }
            for t in &xticks.major {
                if let Some(px) = map.x_to_px(t.value) {
                    canvas.line([px, r.bottom()], [px, r.bottom() + dir * MAJOR_TICK_PX], &tick_stroke);
                    let label_y = r.bottom() + (if self.inward_ticks { 3.5 } else { MAJOR_TICK_PX + 3.0 }) + xtick_fs * 0.78;
                    if self.ticks_x_rotation != 0.0 {
                        let anchor = if self.ticks_x_rotation < 0.0 {
                            Anchor::EndBaseline
                        } else {
                            Anchor::StartBaseline
                        };
                        canvas.rich_text_rotated(&t.label, [px, label_y], self.ticks_x_rotation, xtick_fs, anchor, Color::BLACK);
                    } else {
                        draw_multiline_rich(canvas, &t.label, [px, label_y], xtick_fs, Anchor::MiddleBaseline, Color::BLACK, false);
                    }
                }
            }
        }

        if self.frame.left {
            for &yv in &yticks.minor {
                if let Some(py) = map.y_to_px(yv) {
                    canvas.line([r.left(), py], [r.left() - dir * MINOR_TICK_PX, py], &left_tick_stroke);
                }
            }
            for t in &yticks.major {
                if let Some(py) = map.y_to_px(t.value) {
                    canvas.line([r.left(), py], [r.left() - dir * MAJOR_TICK_PX, py], &left_tick_stroke);
                    let label_x = r.left() - (if self.inward_ticks { 3.5 } else { MAJOR_TICK_PX + 3.0 });
                    if self.ticks_y_rotation != 0.0 {
                        canvas.rich_text_rotated(
                            &t.label,
                            [label_x, py + ytick_fs * 0.30],
                            self.ticks_y_rotation,
                            ytick_fs,
                            Anchor::EndBaseline,
                            self.ylabel_color,
                        );
                    } else {
                        draw_multiline_rich(canvas, &t.label, [label_x, py], ytick_fs, Anchor::EndBaseline, self.ylabel_color, true);
                    }
                }
            }
        }

        if has_twinx {
            for &yv in &yticks_twinx.minor {
                if let Some(py) = map_twinx.y_to_px(yv) {
                    canvas.line([r.right(), py], [r.right() + dir * MINOR_TICK_PX, py], &right_tick_stroke);
                }
            }
            for t in &yticks_twinx.major {
                if let Some(py) = map_twinx.y_to_px(t.value) {
                    canvas.line([r.right(), py], [r.right() + dir * MAJOR_TICK_PX, py], &right_tick_stroke);
                    let label_x = r.right() + (if self.inward_ticks { 3.5 } else { MAJOR_TICK_PX + 3.0 });
                    draw_multiline_rich(
                        canvas,
                        &t.label,
                        [label_x, py],
                        ytick_fs,
                        Anchor::StartBaseline,
                        self.ylabel_twinx_color,
                        true,
                    );
                }
            }
        }
    }

    fn draw_labels(&self, canvas: &mut Canvas, map: &DataMap, margins: &Margins, opts: RenderOptions<'_>, has_twinx: bool) {
        let r = map.plot_rect;
        let xlabel_fs = self.resolved_xlabel_font();
        let ylabel_fs = self.resolved_ylabel_font();
        if let Some((ox, oy)) = self.origin_axes {
            let axis_x = map.x_to_px(ox).unwrap_or_else(|| r.left()).clamp(r.left(), r.right());
            let axis_y = map.y_to_px(oy).unwrap_or_else(|| r.bottom()).clamp(r.top(), r.bottom());
            let x_hi_px = self.origin_x_bounds.and_then(|(_, hi)| map.x_to_px(hi)).unwrap_or_else(|| r.right());
            let y_hi_px = self.origin_y_bounds.and_then(|(_, hi)| map.y_to_px(hi)).unwrap_or_else(|| r.top());
            if !self.xlabel.is_empty() && !opts.suppress_x {
                canvas.rich_text(
                    &self.xlabel,
                    [x_hi_px + 4.5, axis_y + xlabel_fs * 0.30],
                    xlabel_fs,
                    Anchor::StartBaseline,
                    self.xlabel_color,
                );
            }
            if !self.ylabel.is_empty() && !opts.suppress_y {
                canvas.rich_text(
                    &self.ylabel,
                    [axis_x, y_hi_px - 5.5],
                    ylabel_fs,
                    Anchor::MiddleBaseline,
                    self.ylabel_color,
                );
            }
            if !self.title.is_empty() {
                let (tx, t_anchor) = self.title_x_and_anchor(r, opts);
                canvas.rich_text(&self.title, [tx, r.top() - 7.0], self.title_font_size, t_anchor, Color::BLACK);
            }
            return;
        }
        if !self.xlabel.is_empty() && !opts.suppress_x {
            let y = r.bottom() + margins.xtick_space + self.xlabel_pad_px + xlabel_fs * 0.95;
            canvas.rich_text(&self.xlabel, [r.center()[0], y], xlabel_fs, Anchor::MiddleBaseline, self.xlabel_color);
        }
        if !self.ylabel.is_empty() && !opts.suppress_y {
            let x = r.left() - margins.ytick_space - self.ylabel_pad_px - ylabel_fs * 0.55;
            canvas.rich_text_rotated(
                &self.ylabel,
                [x, r.center()[1]],
                -90.0,
                ylabel_fs,
                Anchor::MiddleBaseline,
                self.ylabel_color,
            );
        }
        if has_twinx && !self.ylabel_twinx.is_empty() {
            let x = r.right() + margins.twinx_tick_space + ylabel_fs * 1.05;
            canvas.rich_text_rotated(
                &self.ylabel_twinx,
                [x, r.center()[1]],
                -90.0,
                ylabel_fs,
                Anchor::MiddleBaseline,
                self.ylabel_twinx_color,
            );
        }
        if !self.title.is_empty() {
            let has_top_legend = self
                .legend
                .as_ref()
                .is_some_and(|l| l.pos == LegendPos::OutsideTop && !self.collect_legend_entries().is_empty());
            let y = if has_top_legend {
                margins.outside_top_y - 5.0
            } else {
                r.top() - margins.top_colorbar_space - 7.0
            };
            let (tx, t_anchor) = self.title_x_and_anchor(r, opts);
            canvas.rich_text(&self.title, [tx, y], self.title_font_size, t_anchor, Color::BLACK);
        }
    }

    fn title_x_and_anchor(&self, r: Rect, opts: RenderOptions<'_>) -> (f64, Anchor) {
        match self.title_align.unwrap_or(opts.default_title_align) {
            TitleAlign::Left => (r.left(), Anchor::StartBaseline),
            TitleAlign::Center => (r.center()[0], Anchor::MiddleBaseline),
            TitleAlign::Right => (r.right(), Anchor::EndBaseline),
        }
    }
}

/// Optional layout overrides supplied by [`Figure`](crate::Figure) during multi-panel composition.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RenderOptions<'a> {
    pub(crate) min_left_margin: f64,
    pub(crate) min_bottom_margin: f64,
    pub(crate) suppress_colorbar: bool,
    pub(crate) suppress_x: bool,
    pub(crate) suppress_y: bool,
    pub(crate) shared_xlim: Option<(f64, f64)>,
    pub(crate) shared_ylim: Option<(f64, f64)>,
    pub(crate) shared_contour_levels: Option<&'a [f64]>,
    pub(crate) default_title_align: TitleAlign,
}

struct Margins {
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    #[allow(dead_code)]
    tick_gap: f64,
    ytick_space: f64,
    ylabel_space: f64,
    xtick_space: f64,
    xlabel_space: f64,
    twinx_tick_space: f64,
    twinx_space: f64,
    top_colorbar_space: f64,
    outside_top_y: f64,
    outside_bottom_y: f64,
}

/// Returns the maximum line width of a possibly multi-line (`\n`-separated) rich-text string.
fn multiline_rich_width(label: &str, size_px: f64) -> f64 {
    label.lines().map(|line| estimate_rich_width(line, size_px)).fold(0.0_f64, f64::max)
}

/// Draws a possibly multi-line (`\n`-separated) rich-text label.
///
/// When `center_vertically` is `true`, lines are centered vertically around `at[1]`.
/// Otherwise, `at[1]` is the baseline of the first line and subsequent lines stack downward.
fn draw_multiline_rich(canvas: &mut Canvas, label: &str, at: Pt, size_px: f64, anchor: Anchor, color: Color, center_vertically: bool) {
    let lines: Vec<&str> = label.lines().collect();
    if lines.is_empty() {
        return;
    }
    let line_h = size_px * 1.22;
    let first_baseline = if center_vertically {
        let total_h = line_h * lines.len() as f64;
        at[1] - total_h * 0.5 + line_h * 0.5 + size_px * 0.30
    } else {
        at[1]
    };
    for (i, line) in lines.iter().enumerate() {
        canvas.rich_text(line, [at[0], first_baseline + i as f64 * line_h], size_px, anchor, color);
    }
}

/// Draws a [`PlotText`] annotation (inline or framed callout box) onto `canvas`.
fn draw_plot_text(canvas: &mut Canvas, map: &DataMap, ann: &PlotText) {
    let Some(pos) = (match ann.coords {
        TextCoords::Data(x, y) => map.to_px(x, y),
        TextCoords::Axes(u, v) => {
            let pr = map.plot_rect;
            Some([pr.left() + u * pr.width, pr.bottom() - v * pr.height])
        }
    }) else {
        return;
    };
    let lines: Vec<&str> = ann.text.lines().collect();
    if lines.is_empty() {
        return;
    }
    let line_h = ann.font_size * 1.28;
    let max_w = multiline_rich_width(&ann.text, ann.font_size) * 1.20;
    let total_h = line_h * lines.len() as f64;

    let draw_inner = |c: &mut Canvas| {
        if ann.boxed {
            let pad_x = ann.box_pad_x;
            let pad_y = ann.box_pad_y;
            let box_w = max_w + 2.0 * pad_x;
            let box_h = total_h + 2.0 * pad_y;
            let bx = match ann.anchor {
                Anchor::StartBaseline | Anchor::StartTop | Anchor::StartBottom => pos[0],
                Anchor::MiddleBaseline | Anchor::MiddleTop | Anchor::MiddleBottom => pos[0] - box_w * 0.5,
                Anchor::EndBaseline | Anchor::EndTop | Anchor::EndBottom => pos[0] - box_w,
            };
            let by = match ann.anchor {
                Anchor::StartTop | Anchor::MiddleTop | Anchor::EndTop => pos[1],
                Anchor::StartBottom | Anchor::MiddleBottom | Anchor::EndBottom => pos[1] - box_h,
                Anchor::StartBaseline | Anchor::MiddleBaseline | Anchor::EndBaseline => pos[1] - box_h * 0.5,
            };
            if ann.box_radius <= 0.0 {
                c.rect(bx, by, box_w, box_h, &ann.box_border, Some(ann.box_fill));
            } else {
                c.rounded_rect(bx, by, box_w, box_h, ann.box_radius, &ann.box_border, Some(ann.box_fill));
            }
            let cx = bx + box_w * 0.5;
            let cy = by + box_h * 0.5;
            draw_multiline_rich(c, &ann.text, [cx, cy], ann.font_size, Anchor::MiddleBaseline, ann.color, true);
        } else {
            let center_v = matches!(ann.anchor, Anchor::StartBaseline | Anchor::MiddleBaseline | Anchor::EndBaseline);
            let y_ref = match ann.anchor {
                Anchor::StartTop | Anchor::MiddleTop | Anchor::EndTop => pos[1] + ann.font_size * 0.82,
                Anchor::StartBottom | Anchor::MiddleBottom | Anchor::EndBottom => pos[1] - total_h + line_h * 0.8,
                _ => pos[1],
            };
            let horiz_anchor = match ann.anchor {
                Anchor::StartBaseline | Anchor::StartTop | Anchor::StartBottom => Anchor::StartBaseline,
                Anchor::EndBaseline | Anchor::EndTop | Anchor::EndBottom => Anchor::EndBaseline,
                _ => Anchor::MiddleBaseline,
            };
            draw_multiline_rich(c, &ann.text, [pos[0], y_ref], ann.font_size, horiz_anchor, ann.color, center_v);
        }
    };
    if ann.rotation != 0.0 {
        canvas.group(Some(Transform::rotate(ann.rotation, pos[0], pos[1])), None, draw_inner);
    } else {
        draw_inner(canvas);
    }
}

/// Chooses white or black text for legible contrast over `bg`.
fn contrast_text_color(bg: Color) -> Color {
    let luma = 0.299 * f64::from(bg.r) + 0.587 * f64::from(bg.g) + 0.114 * f64::from(bg.b);
    if luma < 145.0 {
        Color::WHITE
    } else {
        Color::BLACK
    }
}

/// Draws a vertical axis spine at `x_spine` from `y_start` to `y_end`, interrupted by a `"Z"`
/// break glyph when `break_band` (`(y_center_px, band_height_px)`) falls inside the spine span.
fn draw_vertical_spine(canvas: &mut Canvas, x_spine: f64, y_start: f64, y_end: f64, break_band: Option<(f64, f64)>, stroke: &Stroke) {
    let y_top = y_start.min(y_end);
    let y_bot = y_start.max(y_end);
    let Some((y_c, band_px)) = break_band else {
        canvas.line([x_spine, y_start], [x_spine, y_end], stroke);
        return;
    };
    if y_c <= y_top + 2.0 || y_c >= y_bot - 2.0 {
        canvas.line([x_spine, y_start], [x_spine, y_end], stroke);
        return;
    }
    let avail = (y_c - y_top).min(y_bot - y_c).min((band_px * 0.5).max(3.0));
    let s = ((avail * 0.48) / 4.6).clamp(0.35, 1.0);
    let dx = 4.2 * s;
    let h_out = 3.3 * s;
    let h_in = 1.5 * s;
    let h_gap = (4.6 * s).min((y_c - y_top - 0.5).max(0.0)).min((y_bot - y_c - 0.5).max(0.0));

    if y_c - h_gap > y_top + 0.2 {
        canvas.line([x_spine, y_top], [x_spine, y_c - h_gap], stroke);
    }
    canvas.polyline(
        &[
            [x_spine - dx, y_c - h_out],
            [x_spine + dx, y_c - h_in],
            [x_spine - dx, y_c + h_in],
            [x_spine + dx, y_c + h_out],
        ],
        stroke,
    );
    if y_bot > y_c + h_gap + 0.2 {
        canvas.line([x_spine, y_c + h_gap], [x_spine, y_bot], stroke);
    }
}

/// Draws a horizontal axis spine at `y_spine` from `x_start` to `x_end`, interrupted by a 90°-rotated
/// `"Z"` break glyph when `break_band` (`(x_center_px, band_width_px)`) falls inside the spine span.
fn draw_horizontal_spine(canvas: &mut Canvas, y_spine: f64, x_start: f64, x_end: f64, break_band: Option<(f64, f64)>, stroke: &Stroke) {
    let x_left = x_start.min(x_end);
    let x_right = x_start.max(x_end);
    let Some((x_c, band_px)) = break_band else {
        canvas.line([x_start, y_spine], [x_end, y_spine], stroke);
        return;
    };
    if x_c <= x_left + 2.0 || x_c >= x_right - 2.0 {
        canvas.line([x_start, y_spine], [x_end, y_spine], stroke);
        return;
    }
    let avail = (x_c - x_left).min(x_right - x_c).min((band_px * 0.5).max(3.0));
    let s = ((avail * 0.48) / 4.6).clamp(0.35, 1.0);
    let dy = 4.2 * s;
    let w_out = 3.3 * s;
    let w_in = 1.5 * s;
    let w_gap = (4.6 * s).min((x_c - x_left - 0.5).max(0.0)).min((x_right - x_c - 0.5).max(0.0));

    if x_c - w_gap > x_left + 0.2 {
        canvas.line([x_left, y_spine], [x_c - w_gap, y_spine], stroke);
    }
    canvas.polyline(
        &[
            [x_c - w_out, y_spine + dy],
            [x_c - w_in, y_spine - dy],
            [x_c + w_in, y_spine + dy],
            [x_c + w_out, y_spine - dy],
        ],
        stroke,
    );
    if x_right > x_c + w_gap + 0.2 {
        canvas.line([x_c + w_gap, y_spine], [x_right, y_spine], stroke);
    }
}

fn pad_range_with_break(lo: f64, hi: f64, scale: Scale, margin: f64, brk: Option<AxisBreak>) -> (f64, f64) {
    let Some(b) = brk else {
        return pad_range(lo, hi, scale, margin);
    };
    if scale == Scale::Log10 && b.from <= 0.0 {
        return pad_range(lo, hi, scale, margin);
    }
    match scale {
        Scale::Linear => {
            let active_span = (b.from.min(hi) - lo).max(0.0) + (hi - b.to.max(lo)).max(0.0);
            if !active_span.is_finite() || active_span <= lo.abs().max(hi.abs()).max(f64::MIN_POSITIVE) * 1e-12 {
                let (p_lo, p_hi) = pad_range(lo, hi, scale, margin);
                return (p_lo.min(b.from), p_hi.max(b.to));
            }
            let pad = active_span * margin;
            let new_lo = if lo < b.from { (lo - pad).clamp(-f64::MAX, f64::MAX) } else { b.from };
            let new_hi = if hi > b.to { (hi + pad).clamp(-f64::MAX, f64::MAX) } else { b.to };
            (new_lo, new_hi)
        }
        Scale::Log10 | Scale::Symlog { .. } => {
            let (p_lo, p_hi) = pad_range(lo, hi, scale, margin);
            let new_lo = if lo < b.from { p_lo.min(b.from) } else { b.from };
            let new_hi = if hi > b.to { p_hi.max(b.to) } else { b.to };
            (new_lo, new_hi)
        }
    }
}

fn pad_range(lo: f64, hi: f64, scale: Scale, margin: f64) -> (f64, f64) {
    match scale {
        Scale::Linear => {
            let span = hi - lo;
            if span.is_finite() && span.abs() <= lo.abs().max(hi.abs()).max(f64::MIN_POSITIVE) * 1e-12 {
                let delta = if lo.abs() > 0.0 {
                    lo.abs() * 0.1
                } else if hi.abs() > 0.0 {
                    hi.abs() * 0.1
                } else {
                    1.0
                };
                ((lo - delta).clamp(-f64::MAX, f64::MAX), (hi + delta).clamp(-f64::MAX, f64::MAX))
            } else {
                let pad = if span.is_finite() {
                    span * margin
                } else {
                    (hi * 0.5 - lo * 0.5) * (2.0 * margin)
                };
                ((lo - pad).clamp(-f64::MAX, f64::MAX), (hi + pad).clamp(-f64::MAX, f64::MAX))
            }
        }
        Scale::Log10 => {
            let llo = lo.max(1e-300).log10();
            let lhi = hi.max(1e-300).log10();
            let span = lhi - llo;
            if span <= 1e-12 {
                (10.0_f64.powf(llo - 0.5), 10.0_f64.powf(lhi + 0.5))
            } else {
                let pad = (span * margin).max(0.05);
                (10.0_f64.powf(llo - pad), 10.0_f64.powf(lhi + pad))
            }
        }
        Scale::Symlog { linthresh, linscale } => {
            let (Some(tlo), Some(thi)) = (symlog_forward(lo, linthresh, linscale), symlog_forward(hi, linthresh, linscale)) else {
                return (lo, hi);
            };
            let span = thi - tlo;
            let (new_tlo, new_thi) = if span <= 1e-12 {
                let delta = linthresh * 0.5;
                (tlo - delta, thi + delta)
            } else {
                let pad = span * margin;
                (tlo - pad, thi + pad)
            };
            match (symlog_inverse(new_tlo, linthresh, linscale), symlog_inverse(new_thi, linthresh, linscale)) {
                (Some(nlo), Some(nhi)) => (nlo, nhi),
                _ => (lo, hi),
            }
        }
    }
}

fn fit_equal_plot_rect(plot_rect: Rect, xmin: f64, xmax: f64, ymin: f64, ymax: f64) -> Rect {
    let dx = (xmax - xmin).abs();
    let dy = (ymax - ymin).abs();
    if dx <= 1e-15 || dy <= 1e-15 || plot_rect.width <= 4.0 || plot_rect.height <= 4.0 {
        return plot_rect;
    }
    let data_aspect = dx / dy;
    let box_aspect = plot_rect.width / plot_rect.height;
    if box_aspect > data_aspect {
        let new_w = plot_rect.height * data_aspect;
        let x = plot_rect.x + (plot_rect.width - new_w) * 0.5;
        Rect::new(x, plot_rect.y, new_w, plot_rect.height)
    } else {
        let new_h = plot_rect.width / data_aspect;
        let y = plot_rect.y + (plot_rect.height - new_h) * 0.5;
        Rect::new(plot_rect.x, y, plot_rect.width, new_h)
    }
}

/// Intersects the infinite line through `p0` and `p1` with `rect`, returning its two endpoints.
fn clip_infinite_line(p0: Pt, p1: Pt, rect: Rect) -> Option<(Pt, Pt)> {
    let dx = p1[0] - p0[0];
    let dy = p1[1] - p0[1];
    if dx.hypot(dy) < 1e-12 {
        return None;
    }
    let mut hits: Vec<Pt> = Vec::with_capacity(4);
    let eps = 1e-6;
    if dx.abs() > 1e-12 {
        for x in [rect.left(), rect.right()] {
            let t = (x - p0[0]) / dx;
            let y = p0[1] + t * dy;
            if y >= rect.top() - eps && y <= rect.bottom() + eps {
                hits.push([x, y.clamp(rect.top(), rect.bottom())]);
            }
        }
    }
    if dy.abs() > 1e-12 {
        for y in [rect.top(), rect.bottom()] {
            let t = (y - p0[1]) / dy;
            let x = p0[0] + t * dx;
            if x >= rect.left() - eps && x <= rect.right() + eps {
                hits.push([x.clamp(rect.left(), rect.right()), y]);
            }
        }
    }
    let mut best: Option<(Pt, Pt, f64)> = None;
    for i in 0..hits.len() {
        for j in (i + 1)..hits.len() {
            let d = (hits[i][0] - hits[j][0]).hypot(hits[i][1] - hits[j][1]);
            if d > 1e-4 && best.is_none_or(|(_, _, bd)| d > bd) {
                best = Some((hits[i], hits[j], d));
            }
        }
    }
    best.map(|(a, b, _)| (a, b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{linspace, sample_grid};
    use crate::plot::colormap::Colormap;
    use crate::style::{STEEL_BLUE, TERRACOTTA};

    #[test]
    fn basic_line_plot_with_legend_and_math_labels_is_deterministic() {
        let x = linspace(0.0, 2.0, 21);
        let y1: Vec<f64> = x.iter().map(|v| v * v).collect();
        let y2: Vec<f64> = x.iter().map(|v| 2.0 * v).collect();

        let make = || {
            let mut ax = Axes::new();
            ax.plot(&x, &y1).label(r"$y = x^2$").color(STEEL_BLUE);
            ax.plot(&x, &y2)
                .label(r"$y = 2x$")
                .color(TERRACOTTA)
                .dashed()
                .marker(Marker::Circle)
                .marker_every(4);
            ax.grid_labels_legend(r"Strain $\varepsilon_{zz}$", r"Stress $\sigma_{zz}$ (kPa)");
            ax.title("Quadratic vs. Linear");
            ax.finish(360.0, 240.0)
        };
        let svg1 = make();
        let svg2 = make();
        assert_eq!(svg1, svg2);
        assert!(svg1.contains("<polyline "));
        assert!(svg1.contains("<clipPath id=\"clip0\">"));
        assert!(svg1.contains("font-style=\"italic\">σ</tspan>"));
        assert!(svg1.contains("font-style=\"italic\">ε</tspan>"));
        assert!(!svg1.contains("NaN"));
        assert!(!svg1.contains("inf"));
    }

    #[test]
    fn bar_hist_contour_slope_and_inset_all_render_cleanly() {
        let mut bar_ax = Axes::new();
        bar_ax
            .bar_labels(&["A", "B", "C"], &[10.0, 20.0, 15.0])
            .errors(&[1.5, 2.0, 1.0])
            .value_labels(BarLabelPos::Edge);
        let bar_svg = bar_ax.finish(280.0, 200.0);
        assert!(bar_svg.contains(">A</text>"));
        assert!(bar_svg.contains(">20</text>"));

        let mut hist_ax = Axes::new();
        hist_ax
            .hist_multi(&[&[1.0, 2.0, 2.0, 3.0, 4.0], &[2.0, 3.0, 3.0, 4.0, 5.0]], &["S1", "S2"])
            .style(HistStyle::BarStacked)
            .bins(4);
        hist_ax.legend(LegendPos::UpperRight);
        let hist_svg = hist_ax.finish(280.0, 200.0);
        assert!(hist_svg.contains(">S1</text>"));
        assert!(hist_svg.contains(">S2</text>"));

        let (xs, ys, zs) = sample_grid(-1.0, 1.0, -1.0, 1.0, 11, 11, |x, y| x * x - y * y);
        let mut c_ax = Axes::new();
        c_ax.contour(&xs, &ys, &zs)
            .colormap(Colormap::Viridis)
            .selected_level(0.0)
            .inline_labels(true)
            .colorbar_label(r"$f(x, y)$");
        let c_svg = c_ax.finish(320.0, 240.0);
        assert!(c_svg.contains("<path "));
        assert!(c_svg.contains("<polyline "));
        assert!(!c_svg.contains("NaN"));

        let mut inset_ax = Axes::new();
        inset_ax.plot(&[0.0, 1.0, 2.0], &[0.0, 1.0, 4.0]);
        inset_ax.slope_icon(2.0, 1.0, 1.0);
        inset_ax.inset(0.5, 0.5, 0.4, 0.35).axes_mut().xlim(0.5, 1.5).ylim(0.25, 2.25);
        let i_svg = inset_ax.finish(320.0, 220.0);
        assert_eq!(i_svg.matches("<clipPath ").count(), 2);
    }

    #[test]
    fn nan_values_split_polylines_without_emitting_nan() {
        let x = [0.0, 1.0, 2.0, 3.0, 4.0];
        let y = [0.0, 1.0, f64::NAN, 1.0, 0.0];
        let mut ax = Axes::new();
        ax.plot(&x, &y);
        let svg = ax.finish(240.0, 160.0);
        assert_eq!(svg.matches("<polyline ").count(), 2);
        assert!(!svg.contains("NaN"));
    }

    #[test]
    fn log_scale_and_equal_axes_work() {
        let x = [1.0, 10.0, 100.0, 1000.0];
        let y = [0.01, 0.1, 1.0, 10.0];
        let mut ax = Axes::new();
        ax.log_x(true).log_y(true).grid(true).minor_grid(true);
        ax.plot(&x, &y);
        let svg = ax.finish(280.0, 200.0);
        assert!(svg.contains("10"));
        assert!(!svg.contains("NaN"));

        let mut eq = Axes::new();
        eq.equal_axes(true).xlim(-1.0, 1.0).ylim(-1.0, 1.0);
        eq.plot(&[-1.0, 1.0], &[-1.0, 1.0]);
        let eq_svg = eq.finish(400.0, 200.0);
        assert!(eq_svg.contains("<polyline "));
    }

    #[test]
    fn internal_axis_fraction_and_rect_helpers_handle_degenerate_cases() {
        assert!(axis_fraction(1.0, 2.0, 1.0, Scale::Linear).is_none());
        assert!(axis_fraction(1.0, -1.0, 10.0, Scale::Log10).is_none());
        assert!(axis_fraction(f64::NAN, 0.0, 1.0, Scale::Linear).is_none());
        assert!(axis_fraction(1e10, 10.0, 10.0, Scale::Log10).is_none());

        let r = Rect::new(0.0, 0.0, 100.0, 100.0);
        assert_eq!(fit_equal_plot_rect(r, 1.0, 1.0, 0.0, 1.0), r);
        assert_eq!(fit_equal_plot_rect(r, 0.0, 1.0, 2.0, 2.0), r);

        let mut ax = Axes::default();
        assert!(ax.resolve_plot_rect(Rect::new(0.0, 0.0, 2.0, 2.0)).is_none());
        assert!(ax.resolve_plot_rect(Rect::new(0.0, 0.0, 10.0, 10.0)).is_none());
        ax.hide_axes(true).equal_axes(true).xlim(0.0, 2.0).ylim(0.0, 1.0);
        assert!(ax.resolve_plot_rect(Rect::new(0.0, 0.0, 120.0, 100.0)).is_some());

        let mut ax2 = Axes::new();
        ax2.hide_xticks(true).hide_yticks(true).ylabel_twinx("R");
        ax2.plot(&[0.0, 1.0], &[0.0, 1.0]);
        let pr = ax2.resolve_plot_rect(Rect::new(0.0, 0.0, 300.0, 200.0)).expect("valid rect");
        assert!(pr.width > 100.0 && pr.height > 100.0);
        let mut ax = Axes::new();
        ax.background(None);
        assert!(!ax.finish(120.0, 80.0).contains("fill=\"#ffffff\""));
        ax.background(Some(Color::WHITE));
        assert!(ax.finish(120.0, 80.0).contains("fill=\"#ffffff\""));
    }

    #[test]
    fn degenerate_margin_and_clip_helpers_are_covered() {
        let ax = Axes::new();
        assert_eq!(
            ax.compute_natural_margins(Rect::new(0.0, 0.0, 1.0, 1.0), RenderOptions::default()),
            (0.0, 0.0)
        );

        let opts = RenderOptions {
            shared_xlim: Some((f64::NAN, 1.0)),
            shared_ylim: Some((1.0, 0.0)),
            ..RenderOptions::default()
        };
        let _ = ax.compute_natural_margins(Rect::new(0.0, 0.0, 100.0, 80.0), opts);
        let mut canvas = Canvas::new(120.0, 100.0);
        ax.render_to_with_options(&mut canvas, Rect::new(0.0, 0.0, 100.0, 80.0), opts);

        let (lo, hi) = pad_range(0.0, f64::MIN_POSITIVE, Scale::Linear, 0.05);
        assert!(lo <= 0.0 && hi > 0.0);

        let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
        assert_eq!(clip_infinite_line([-10.0, 50.0], [110.0, 50.0], rect), Some(([0.0, 50.0], [100.0, 50.0])));

        let mut blank = Canvas::new(80.0, 60.0);
        draw_multiline_rich(&mut blank, "", [10.0, 10.0], 9.0, Anchor::StartBaseline, Color::BLACK, false);
        assert!(!blank.finish().contains("<text "));
    }

    #[test]
    fn symlog_axes_padding_grid_and_invalid_params() {
        let mut ax = Axes::new();
        // Invalid linthresh = 0 is ignored and keeps the linear scale.
        ax.x_scale(Scale::Symlog {
            linthresh: 0.0,
            linscale: 1.0,
        });
        assert_eq!(ax.x_scale, Scale::Linear);
        ax.y_scale(Scale::Symlog {
            linthresh: 0.2,
            linscale: -1.0,
        });
        assert_eq!(ax.y_scale, Scale::Linear);

        let scale = Scale::Symlog {
            linthresh: 0.2,
            linscale: 1.15,
        };
        ax.x_scale(scale).grid(true);
        ax.plot(&[-0.3, 0.0, 0.2, 1.0, 10.0, 100.0, 1000.0], &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        let (xmin, xmax, _, _) = ax.resolve_bounds();
        assert!(xmin < -0.3 && xmax > 1000.0);

        let mut canvas = Canvas::new(360.0, 220.0);
        ax.render_to(&mut canvas, Rect::new(0.0, 0.0, 360.0, 220.0));
        let svg = canvas.finish();
        assert!(svg.contains("<polyline "));
        // Grid lines are emitted for each major symlog tick.
        assert!(svg.matches("<line ").count() >= 7);

        // Degenerate symlog bounds (constant value) still pad cleanly.
        let (plo, phi) = pad_range(0.0, 0.0, scale, 0.05);
        assert!(plo < 0.0 && phi > 0.0);
        assert_eq!(
            pad_range(
                0.0,
                1.0,
                Scale::Symlog {
                    linthresh: 0.0,
                    linscale: 1.0
                },
                0.05
            ),
            (0.0, 1.0)
        );
        assert!(axis_fraction(
            1.0,
            0.0,
            10.0,
            Scale::Symlog {
                linthresh: 0.0,
                linscale: 1.0
            }
        )
        .is_none());
    }

    #[test]
    fn vspan_and_hspan_render_under_curves_with_clipping_and_legend() {
        let mut ax = Axes::new();
        ax.xlim(0.0, 10.0).ylim(0.0, 10.0);
        ax.plot(&[0.0, 10.0], &[1.0, 9.0]).label("curve");
        // Reversed bounds and out-of-range clipping at both ends.
        ax.vspan(12.0, 6.0)
            .fill(Fill::solid(Color::new(0x11, 0x22, 0x33)))
            .alpha(0.2)
            .stroke(Stroke::hairline())
            .label("vband");
        ax.hspan(-2.0, 4.0)
            .fill(Fill::solid(Color::new(0x44, 0x55, 0x66)))
            .alpha(0.25)
            .label("hband");
        // Out-of-bounds and NaN spans are silently skipped.
        ax.vspan(20.0, 30.0);
        ax.hspan(f64::NAN, 2.0);
        ax.legend(LegendPos::UpperLeft);

        let svg = ax.finish(320.0, 220.0);
        let span_pos = svg.find("#112233").expect("vspan fill present");
        let hspan_pos = svg.find("#445566").expect("hspan fill present");
        let curve_pos = svg.find("<polyline ").expect("curve present");
        assert!(span_pos < curve_pos, "vspan must be drawn before curves");
        assert!(hspan_pos < curve_pos, "hspan must be drawn before curves");
        assert!(svg.contains("vband"));
        assert!(svg.contains("hband"));
    }

    #[test]
    fn title_align_zorder_multiline_barh_and_inset_corners() {
        use crate::plot::{Corner, Figure};

        // C1: TitleAlign Left, Center, Right + Figure::title_align default.
        let mut fig = Figure::new(600.0, 200.0);
        fig.grid(1, 3).title_align(TitleAlign::Left);
        fig.axes(0, 0).title("LeftTitle").plot(&[0.0, 1.0], &[0.0, 1.0]);
        fig.axes(0, 1)
            .title("CenterTitle")
            .title_align(TitleAlign::Center)
            .plot(&[0.0, 1.0], &[0.0, 1.0]);
        fig.axes(0, 2)
            .title("RightTitle")
            .title_align(TitleAlign::Right)
            .plot(&[0.0, 1.0], &[0.0, 1.0]);
        let fsvg = fig.finish();
        assert!(fsvg.contains("text-anchor=\"start\"") && fsvg.contains("LeftTitle"));
        assert!(fsvg.contains("text-anchor=\"middle\"") && fsvg.contains("CenterTitle"));
        assert!(fsvg.contains("text-anchor=\"end\"") && fsvg.contains("RightTitle"));

        // Hidden axes title honors TitleAlign::Left too.
        let mut hidden_ax = Axes::new();
        hidden_ax.hide_axes(true).title("HiddenLeft").title_align(TitleAlign::Left);
        hidden_ax.plot(&[0.0, 1.0], &[0.0, 1.0]);
        let hsvg = hidden_ax.finish(240.0, 160.0);
        assert!(hsvg.contains("text-anchor=\"start\"") && hsvg.contains("HiddenLeft"));

        // C3: Multi-line tick labels on barh_grouped.
        let mut bar_ax = Axes::new();
        bar_ax.barh_grouped(
            &["Short", "First line\nMuch wider second line"],
            &[("A", &[1.0, 2.0], Color::new(0x11, 0x33, 0x55))],
            BarLabelPos::Edge,
            1,
        );
        let bsvg = bar_ax.finish(360.0, 220.0);
        assert!(bsvg.contains("First line"));
        assert!(bsvg.contains("Much wider second line"));
        // Verify widest line widened the left margin compared to single short labels.
        let mut short_ax = Axes::new();
        short_ax.barh_grouped(&["A", "B"], &[("A", &[1.0, 2.0], Color::new(0x11, 0x33, 0x55))], BarLabelPos::Edge, 1);
        let wide_rect = bar_ax.resolve_plot_rect(Rect::new(0.0, 0.0, 360.0, 220.0)).unwrap();
        let short_rect = short_ax.resolve_plot_rect(Rect::new(0.0, 0.0, 360.0, 220.0)).unwrap();
        assert!(wide_rect.left() > short_rect.left());

        // C5: LinePlot::zorder places higher zorder after lower zorder; equal zorder keeps insertion order.
        let mut zax = Axes::new();
        zax.plot(&[0.0, 1.0], &[0.0, 1.0]).color(Color::new(0xaa, 0x00, 0x00)).zorder(5);
        zax.plot(&[0.0, 1.0], &[1.0, 0.0]).color(Color::new(0x00, 0xaa, 0x00)).zorder(1);
        let zsvg = zax.finish(240.0, 160.0);
        let pos_red = zsvg.find("#aa0000").unwrap();
        let pos_green = zsvg.find("#00aa00").unwrap();
        assert!(pos_green < pos_red, "lower zorder must be emitted before higher zorder");

        let mut eq1 = Axes::new();
        eq1.plot(&[0.0, 1.0], &[0.0, 1.0]).color(Color::new(0x11, 0x22, 0x33));
        eq1.plot(&[0.0, 1.0], &[1.0, 0.0]).color(Color::new(0x44, 0x55, 0x66));
        let mut eq2 = Axes::new();
        eq2.plot(&[0.0, 1.0], &[0.0, 1.0]).color(Color::new(0x11, 0x22, 0x33)).zorder(0);
        eq2.plot(&[0.0, 1.0], &[1.0, 0.0]).color(Color::new(0x44, 0x55, 0x66)).zorder(0);
        assert_eq!(eq1.finish(240.0, 160.0), eq2.finish(240.0, 160.0));

        // TitleAlign::Left and Right place text x at the exact left/right spine x.
        for (align, anchor, use_left) in [(TitleAlign::Left, "start", true), (TitleAlign::Right, "end", false)] {
            let mut tax = Axes::new();
            tax.title("AlignedSpine").title_align(align).plot(&[0.0, 1.0], &[0.0, 1.0]);
            let rect = tax.resolve_plot_rect(Rect::new(0.0, 0.0, 320.0, 220.0)).unwrap();
            let tsvg = tax.finish(320.0, 220.0);
            let title_tag = tsvg.lines().find(|l| l.contains("AlignedSpine")).unwrap();
            assert!(title_tag.contains(&format!("text-anchor=\"{anchor}\"")));
            let x_str = title_tag.split("x=\"").nth(1).unwrap().split('"').next().unwrap();
            let x_val: f64 = x_str.parse().unwrap();
            let expected_x = if use_left { rect.left() } else { rect.right() };
            assert!((x_val - expected_x).abs() < 0.05, "title x={x_val} != spine x={expected_x}");
        }

        // Spans render beneath filled contours.
        let mut span_c = Axes::new();
        span_c.vspan(0.2, 0.8).fill(Color::new(0x12, 0x34, 0x56).fill_alpha(0.3));
        span_c
            .contour(&[0.0, 1.0], &[0.0, 1.0], &[0.0, 0.5, 0.5, 1.0])
            .num_levels(4)
            .colorbar(false);
        let sc_svg = span_c.finish(240.0, 160.0);
        let span_pos = sc_svg.find("#123456").unwrap();
        let contour_pos = sc_svg.find("<path ").unwrap();
        assert!(span_pos < contour_pos, "vspan must be drawn beneath filled contours");

        // LinePlot::zorder preserves default palette colors by insertion index when .color() is omitted.
        let mut pal_ax = Axes::new();
        pal_ax.plot(&[0.0, 1.0], &[0.0, 1.0]).zorder(5);
        pal_ax.plot(&[0.0, 1.0], &[1.0, 0.0]).zorder(1);
        let pal_svg = pal_ax.finish(240.0, 160.0);
        let c0 = PALETTE[0].to_hex();
        let c1 = PALETTE[1].to_hex();
        let pos0 = pal_svg.find(&c0).unwrap();
        let pos1 = pal_svg.find(&c1).unwrap();
        assert!(
            pos1 < pos0,
            "series 1 (zorder 1, PALETTE[1]) must render before series 0 (zorder 5, PALETTE[0])"
        );

        // C6: InsetSpec::connector_corners emits exact corner-to-corner endpoints; automatic mode still works.
        {
            let mut iax = Axes::new();
            iax.xlim(0.0, 10.0).ylim(0.0, 10.0);
            iax.plot(&[0.0, 10.0], &[0.0, 10.0]);
            let inset = iax.inset(0.5, 0.5, 0.4, 0.4);
            inset.connector_corners(Corner::LowerLeft, Corner::UpperRight);
            inset.axes_mut().xlim(1.0, 3.0).ylim(1.0, 3.0).plot(&[1.0, 3.0], &[1.0, 3.0]);
            let rect = iax.resolve_plot_rect(Rect::new(0.0, 0.0, 320.0, 220.0)).unwrap();
            let map = DataMap {
                plot_rect: rect,
                xmin: 0.0,
                xmax: 10.0,
                ymin: 0.0,
                ymax: 10.0,
                x_scale: Scale::Linear,
                y_scale: Scale::Linear,
                x_break: None,
                x_break_gap_frac: 0.0,
                y_break: None,
                y_break_gap_frac: 0.0,
                invert_x: false,
                invert_y: false,
            };
            let z0 = map.to_px(1.0, 1.0).unwrap(); // zoom lower-left
            let z1 = map.to_px(3.0, 3.0).unwrap(); // zoom upper-right
            let ins_x = rect.left() + 0.5 * rect.width;
            let ins_w = 0.4 * rect.width;
            let ins_h = 0.4 * rect.height;
            let ins_y = rect.bottom() - (0.5 + 0.4) * rect.height;
            let inset_rect = Rect::new(ins_x, ins_y, ins_w, ins_h);
            let target_rect = iax.insets[0].axes_mut().resolve_plot_rect(inset_rect).unwrap();
            let isvg = iax.finish(320.0, 220.0);
            let expect_ll = format!(
                "x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"",
                crate::canvas::fmt_number(z0[0]),
                crate::canvas::fmt_number(z0[1]),
                crate::canvas::fmt_number(target_rect.left()),
                crate::canvas::fmt_number(target_rect.bottom()),
            );
            let expect_ur = format!(
                "x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"",
                crate::canvas::fmt_number(z1[0]),
                crate::canvas::fmt_number(z1[1]),
                crate::canvas::fmt_number(target_rect.right()),
                crate::canvas::fmt_number(target_rect.top()),
            );
            assert!(isvg.contains(&expect_ll), "missing lower-left connector {expect_ll}");
            assert!(isvg.contains(&expect_ur), "missing upper-right connector {expect_ur}");

            // LowerRight and UpperLeft corners also map cleanly.
            let mut iax2 = Axes::new();
            iax2.xlim(0.0, 10.0).ylim(0.0, 10.0);
            iax2.plot(&[0.0, 10.0], &[0.0, 10.0]);
            let inset2 = iax2.inset(0.5, 0.5, 0.4, 0.4);
            inset2.connector_corners(Corner::LowerRight, Corner::UpperLeft);
            inset2.axes_mut().xlim(1.0, 3.0).ylim(1.0, 3.0).plot(&[1.0, 3.0], &[1.0, 3.0]);
            assert!(iax2.finish(320.0, 220.0).matches("<line ").count() >= 2);

            // Automatic mode (no connector_corners) still renders two connector lines cleanly.
            let mut auto_ax = Axes::new();
            auto_ax.xlim(0.0, 10.0).ylim(0.0, 10.0);
            auto_ax.plot(&[0.0, 10.0], &[0.0, 10.0]);
            let auto_ins = auto_ax.inset(0.5, 0.5, 0.4, 0.4);
            auto_ins.axes_mut().xlim(1.0, 3.0).ylim(1.0, 3.0).plot(&[1.0, 3.0], &[1.0, 3.0]);
            let asvg = auto_ax.finish(320.0, 220.0);
            assert!(asvg.matches("<line ").count() >= 2);
        }
    }

    #[test]
    fn axis_breaks_map_piecewise_and_render_z_spine_indicators() {
        use std::cell::Cell;
        use std::rc::Rc;

        // Baseline break [0, 20] with data only in [23, 61]: auto-range anchors ymin at exact 0.0.
        let mut ax = Axes::new();
        ax.log_x(true)
            .y_break_gap_px(24.0)
            .y_break(0.0, 20.0)
            .open_frame()
            .grid(true)
            .labels("Cost", "Intelligence Index");
        ax.plot(&[0.2, 0.5, 1.0, 2.0], &[25.0, 40.0, 50.0, 61.0]).marker(Marker::Diamond);
        let (xmin, xmax, ymin, ymax) = ax.resolve_bounds();
        assert_eq!(ymin, 0.0);
        assert!(ymax > 61.0 && xmin < 0.2 && xmax > 2.0);

        let captured = Rc::new(Cell::new(None));
        let captured_clone = Rc::clone(&captured);
        ax.draw_overlay(move |_c, map| {
            captured_clone.set(Some(*map));
        });
        let svg = ax.finish(420.0, 300.0);
        assert!(svg.contains(">0</text>"));
        assert!(svg.contains(">20</text>"));
        assert!(!svg.contains(">10</text>"), "tick 10 inside hidden (0, 20) break must not appear");
        assert!(!svg.contains("NaN"));

        let map = captured.get().expect("overlay invoked");
        assert_eq!(map.y_break().map(|b| (b.from, b.to)), Some((0.0, 20.0)));
        assert_eq!(map.x_break(), None);
        let py0 = map.y_to_px(0.0).unwrap();
        let py20 = map.y_to_px(20.0).unwrap();
        let py30 = map.y_to_px(30.0).unwrap();
        let py40 = map.y_to_px(40.0).unwrap();
        assert!((py0 - py20 - 24.0).abs() < 0.05, "break band height must match gap_px=24");
        assert!(((py20 - py30) - (py30 - py40)).abs() < 1e-9, "active region must remain strictly linear");

        // Interior x_break and y_break on boxed frame + twinx + slope ray + slope icon + inverted axes.
        let mut boxed = Axes::new();
        boxed
            .xlim(0.0, 100.0)
            .ylim(0.0, 100.0)
            .x_break(20.0, 70.0)
            .x_break_gap_px(28.0)
            .y_break(80.0, 20.0) // reversed order normalized to (20, 80)
            .y_break_gap_px(22.0)
            .y_break_twinx(10.0, 50.0)
            .y_break_twinx_gap_px(20.0)
            .ylim_twinx(0.0, 100.0)
            .ylabel_twinx("Right");
        // Invalid break calls are ignored without disturbing the active break.
        boxed.x_break(5.0, 5.0).y_break(f64::NAN, 10.0);
        boxed.plot(&[5.0, 15.0, 80.0, 95.0], &[5.0, 15.0, 85.0, 95.0]);
        boxed.plot_twinx(&[5.0, 90.0], &[5.0, 80.0]);
        boxed.ray(80.0, 85.0, RayEndpoint::Slope(0.5));
        boxed.slope_icon(1.0, 85.0, 90.0);

        let check_map = Rc::new(Cell::new(None));
        let check_clone = Rc::clone(&check_map);
        boxed.draw_overlay(move |_c, m| check_clone.set(Some(*m)));
        let bsvg = boxed.finish(440.0, 300.0);
        let m2 = check_map.get().unwrap();
        // Equal active slopes below and above the interior break: 10 units in [0, 20] == 10 units in [80, 100].
        let dy_lo = (m2.y_to_px(0.0).unwrap() - m2.y_to_px(10.0).unwrap()).abs();
        let dy_hi = (m2.y_to_px(80.0).unwrap() - m2.y_to_px(90.0).unwrap()).abs();
        assert!((dy_lo - dy_hi).abs() < 1e-9);
        // Five spine Z polylines (left, right-twinx, bottom, top) plus 2 curve polylines = 6 polylines.
        assert_eq!(bsvg.matches("<polyline ").count(), 6);

        // Inverted axes, origin_axes (both inside and outside origin bounds), hidden ticks, and log/symlog breaks.
        let mut inv = Axes::new();
        inv.invert_x(true)
            .invert_y(true)
            .hide_xticks(true)
            .hide_yticks(true)
            .x_break(0.0, 10.0)
            .y_break(20.0, 50.0);
        inv.plot(&[12.0, 20.0], &[5.0, 15.0]);
        let inv_svg = inv.finish(260.0, 180.0);
        assert!(inv_svg.contains("<polyline "));

        let mut orig = Axes::new();
        orig.origin_axes(0.0, 0.0)
            .origin_x_bounds(-5.0, 50.0)
            .origin_y_bounds(-5.0, 50.0)
            .xlim(-5.0, 50.0)
            .ylim(-5.0, 50.0)
            .x_break(10.0, 35.0)
            .y_break(10.0, 35.0);
        orig.plot(&[-4.0, 4.0, 40.0, 48.0], &[-4.0, 4.0, 40.0, 48.0]);
        assert!(orig.finish(300.0, 220.0).matches("<polyline ").count() >= 3);

        // Break outside shortened origin spine bounds falls back to solid origin spine lines.
        let mut orig_out = Axes::new();
        orig_out
            .origin_axes(0.0, 0.0)
            .origin_x_bounds(-5.0, 5.0)
            .origin_y_bounds(-5.0, 5.0)
            .xlim(-5.0, 50.0)
            .ylim(-5.0, 50.0)
            .x_break(10.0, 35.0)
            .y_break(10.0, 35.0);
        orig_out.plot(&[-4.0, 4.0], &[-4.0, 4.0]);
        assert_eq!(orig_out.finish(260.0, 180.0).matches("<polyline ").count(), 1);

        // Data entirely inside break, Log10 break with non-positive start, and Symlog break auto-padding.
        let mut inside_only = Axes::new();
        inside_only.y_break(0.0, 20.0).plot(&[0.0, 1.0], &[5.0, 15.0]);
        let (_, _, iy0, iy1) = inside_only.resolve_bounds();
        assert!(iy0 <= 0.0 && iy1 >= 20.0);

        let mut log_b = Axes::new();
        log_b.log_y(true).y_break(0.0, 10.0).plot(&[1.0, 2.0], &[1.0, 100.0]);
        assert!(log_b.finish(240.0, 160.0).contains("<polyline "));

        let mut symlog_b = Axes::new();
        symlog_b
            .y_scale(Scale::Symlog {
                linthresh: 1.0,
                linscale: 1.0,
            })
            .y_break(2.0, 50.0)
            .plot(&[0.0, 1.0], &[0.0, 100.0]);
        assert!(symlog_b.finish(240.0, 160.0).contains("<polyline "));
    }
}
