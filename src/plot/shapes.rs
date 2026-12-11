//! Data-coordinate 2D geometric shapes, Bézier polycurves, grids, and meshes for [`Axes`](crate::Axes).

use std::f64::consts::PI;

use crate::annotate;
use crate::canvas::{Anchor, Canvas, PathBuilder};
use crate::diagram::{draw_mesh_2d_data, MeshStyle};
use crate::geom::Pt;
use crate::plot::axes::DataMap;
use crate::plot::legend::{LegendEntry, LegendSwatch};
use crate::style::{Color, Fill, LineStyle, Stroke, GRAY_MID, TICK_PX};

/// A single drawing command in a data-coordinate Bézier polycurve ([`Axes::polycurve_data`](crate::Axes::polycurve_data)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CurveSeg {
    /// Moves the current point without drawing.
    MoveTo(Pt),
    /// Draws a straight line segment to the given data point.
    LineTo(Pt),
    /// Draws a quadratic Bézier curve using `(control, end)` in data coordinates.
    QuadTo(Pt, Pt),
    /// Draws a cubic Bézier curve using `(control1, control2, end)` in data coordinates.
    CubicTo(Pt, Pt, Pt),
    /// Closes the current subpath back to its starting point.
    Close,
}

#[derive(Clone, Debug)]
enum ShapeKind {
    Circle {
        center: Pt,
        radius: f64,
    },
    Ellipse {
        center: Pt,
        rx: f64,
        ry: f64,
    },
    Arc {
        center: Pt,
        radius: f64,
        start_deg: f64,
        end_deg: f64,
    },
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    },
    Polygon {
        points: Vec<Pt>,
    },
    Polyline {
        points: Vec<Pt>,
    },
    Polycurve {
        segments: Vec<CurveSeg>,
    },
    Arrow {
        from: Pt,
        to: Pt,
        double_headed: bool,
    },
    Grid2d {
        xmin: f64,
        xmax: f64,
        ymin: f64,
        ymax: f64,
        nx: usize,
        ny: usize,
        show_cell_ids: bool,
        show_node_ids: bool,
    },
    Mesh2d {
        nodes: Vec<Pt>,
        cells: Vec<Vec<usize>>,
        style: MeshStyle,
    },
}

/// A 2D geometric shape, Bézier polycurve, regular grid, or FEM mesh placed in [`Axes`](crate::Axes) data space.
#[derive(Clone, Debug)]
pub struct DataShape {
    kind: ShapeKind,
    stroke: Stroke,
    fill: Option<Fill>,
    label: String,
    pub(crate) clip: bool,
}

impl DataShape {
    fn new(kind: ShapeKind) -> Self {
        Self {
            kind,
            stroke: Stroke::medium(),
            fill: None,
            label: String::new(),
            clip: true,
        }
    }

    /// Creates a data-coordinate circle centered at `center` with `radius`.
    pub(crate) fn circle(center: Pt, radius: f64) -> Self {
        Self::new(ShapeKind::Circle { center, radius })
    }

    /// Creates a data-coordinate axis-aligned ellipse centered at `center` with radii `(rx, ry)`.
    pub(crate) fn ellipse(center: Pt, rx: f64, ry: f64) -> Self {
        Self::new(ShapeKind::Ellipse { center, rx, ry })
    }

    /// Creates a circular arc in data coordinates from `start_deg` to `end_deg` (counter-clockwise).
    pub(crate) fn arc(center: Pt, radius: f64, start_deg: f64, end_deg: f64) -> Self {
        Self::new(ShapeKind::Arc {
            center,
            radius,
            start_deg,
            end_deg,
        })
    }

    /// Creates a data-coordinate rectangle with lower-left corner `(x, y)` and size `(width, height)`.
    pub(crate) fn rect(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self::new(ShapeKind::Rect { x, y, width, height })
    }

    /// Creates a closed data-coordinate polygon.
    pub(crate) fn polygon(points: &[Pt]) -> Self {
        Self::new(ShapeKind::Polygon { points: points.to_vec() })
    }

    /// Creates an open data-coordinate polyline.
    pub(crate) fn polyline(points: &[Pt]) -> Self {
        Self::new(ShapeKind::Polyline { points: points.to_vec() })
    }

    /// Creates a data-coordinate Bézier polycurve from `segments`.
    pub(crate) fn polycurve(segments: &[CurveSeg]) -> Self {
        Self::new(ShapeKind::Polycurve { segments: segments.to_vec() })
    }

    /// Creates a data-coordinate arrow from `from` to `to`.
    pub(crate) fn arrow(from: Pt, to: Pt) -> Self {
        Self::new(ShapeKind::Arrow {
            from,
            to,
            double_headed: false,
        })
    }

    /// Creates a regular `nx` × `ny` 2D grid covering `[xmin, xmax] × [ymin, ymax]`.
    pub(crate) fn grid_2d(xmin: f64, xmax: f64, ymin: f64, ymax: f64, nx: usize, ny: usize) -> Self {
        Self::new(ShapeKind::Grid2d {
            xmin,
            xmax,
            ymin,
            ymax,
            nx: nx.max(1),
            ny: ny.max(1),
            show_cell_ids: false,
            show_node_ids: false,
        })
    }

    /// Creates an unstructured 2D polygonal mesh rendered in data space.
    pub(crate) fn mesh_2d(nodes: &[Pt], cells: &[&[usize]], style: MeshStyle) -> Self {
        Self::new(ShapeKind::Mesh2d {
            nodes: nodes.to_vec(),
            cells: cells.iter().map(|c| c.to_vec()).collect(),
            style,
        })
    }

    /// Sets the outline stroke.
    pub fn stroke(&mut self, stroke: Stroke) -> &mut Self {
        self.stroke = stroke;
        self
    }

    /// Sets the outline stroke color.
    pub fn color(&mut self, color: Color) -> &mut Self {
        self.stroke = self.stroke.with_color(color);
        self
    }

    /// Sets the outline stroke width in pixels.
    pub fn width(&mut self, width_px: f64) -> &mut Self {
        if width_px.is_finite() && width_px >= 0.0 {
            self.stroke = self.stroke.with_width(width_px);
        }
        self
    }

    /// Sets the outline dash style.
    pub fn style(&mut self, style: LineStyle) -> &mut Self {
        self.stroke = self.stroke.with_style(style);
        self
    }

    /// Uses a dashed outline.
    pub fn dashed(&mut self) -> &mut Self {
        self.style(LineStyle::Dashed)
    }

    /// Uses a dotted outline.
    pub fn dotted(&mut self) -> &mut Self {
        self.style(LineStyle::Dotted)
    }

    /// Sets a solid interior fill color.
    pub fn fill(&mut self, color: Color) -> &mut Self {
        self.fill = Some(Fill::solid(color));
        self
    }

    /// Sets a semi-transparent interior fill color with opacity in `[0, 1]`.
    pub fn fill_alpha(&mut self, color: Color, alpha: f64) -> &mut Self {
        self.fill = Some(Fill::new(color, alpha));
        self
    }

    /// Removes any interior fill.
    pub fn no_fill(&mut self) -> &mut Self {
        self.fill = None;
        self
    }

    /// Sets an optional legend label for this shape.
    pub fn label(&mut self, label: &str) -> &mut Self {
        self.label = label.to_string();
        self
    }

    /// Disables clipping to the plot frame when `true`.
    pub fn stop_clip(&mut self, flag: bool) -> &mut Self {
        self.clip = !flag;
        self
    }

    /// Draws arrowheads at both ends when this shape is an arrow.
    pub fn double_headed(&mut self, flag: bool) -> &mut Self {
        if let ShapeKind::Arrow { double_headed, .. } = &mut self.kind {
            *double_headed = flag;
        }
        self
    }

    /// Displays 0-based cell IDs at cell centers when this shape is a `grid_2d`.
    pub fn show_cell_ids(&mut self, flag: bool) -> &mut Self {
        if let ShapeKind::Grid2d { show_cell_ids, .. } = &mut self.kind {
            *show_cell_ids = flag;
        }
        self
    }

    /// Displays 0-based node IDs at grid vertices when this shape is a `grid_2d`.
    pub fn show_node_ids(&mut self, flag: bool) -> &mut Self {
        if let ShapeKind::Grid2d { show_node_ids, .. } = &mut self.kind {
            *show_node_ids = flag;
        }
        self
    }

    /// Returns an optional legend entry when `label` is non-empty.
    pub(crate) fn legend_entry(&self) -> Option<LegendEntry> {
        if self.label.is_empty() {
            return None;
        }
        let swatch = if let Some(fill) = self.fill {
            LegendSwatch::Patch {
                fill: Some(fill),
                stroke: self.stroke,
            }
        } else {
            LegendSwatch::Line {
                stroke: self.stroke,
                marker: None,
            }
        };
        Some(LegendEntry {
            label: self.label.clone(),
            swatch,
        })
    }

    /// Returns the spatial `(xmin, xmax, ymin, ymax)` bounding box of this shape in data space.
    pub(crate) fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        let mut xmin = f64::INFINITY;
        let mut xmax = f64::NEG_INFINITY;
        let mut ymin = f64::INFINITY;
        let mut ymax = f64::NEG_INFINITY;
        let mut push = |x: f64, y: f64| {
            if x.is_finite() && y.is_finite() {
                xmin = xmin.min(x);
                xmax = xmax.max(x);
                ymin = ymin.min(y);
                ymax = ymax.max(y);
            }
        };
        match &self.kind {
            ShapeKind::Circle { center, radius } if radius.is_finite() && *radius >= 0.0 => {
                push(center[0] - radius, center[1] - radius);
                push(center[0] + radius, center[1] + radius);
            }
            ShapeKind::Ellipse { center, rx, ry } if rx.is_finite() && ry.is_finite() && *rx >= 0.0 && *ry >= 0.0 => {
                push(center[0] - rx, center[1] - ry);
                push(center[0] + rx, center[1] + ry);
            }
            ShapeKind::Arc {
                center,
                radius,
                start_deg,
                end_deg,
            } if radius.is_finite() && *radius >= 0.0 && start_deg.is_finite() && end_deg.is_finite() => {
                let steps = ((end_deg - start_deg).abs() / 15.0).ceil().clamp(4.0, 64.0) as usize;
                for i in 0..=steps {
                    let deg = start_deg + (end_deg - start_deg) * (i as f64 / steps as f64);
                    let rad = deg * PI / 180.0;
                    push(center[0] + radius * rad.cos(), center[1] + radius * rad.sin());
                }
            }
            ShapeKind::Rect { x, y, width, height } => {
                push(*x, *y);
                push(x + width, y + height);
            }
            ShapeKind::Polygon { points } | ShapeKind::Polyline { points } => {
                for &p in points {
                    push(p[0], p[1]);
                }
            }
            ShapeKind::Polycurve { segments } => {
                for seg in segments {
                    match *seg {
                        CurveSeg::MoveTo(p) | CurveSeg::LineTo(p) => push(p[0], p[1]),
                        CurveSeg::QuadTo(c, e) => {
                            push(c[0], c[1]);
                            push(e[0], e[1]);
                        }
                        CurveSeg::CubicTo(c1, c2, e) => {
                            push(c1[0], c1[1]);
                            push(c2[0], c2[1]);
                            push(e[0], e[1]);
                        }
                        CurveSeg::Close => {}
                    }
                }
            }
            ShapeKind::Arrow { from, to, .. } => {
                push(from[0], from[1]);
                push(to[0], to[1]);
            }
            ShapeKind::Grid2d { xmin, xmax, ymin, ymax, .. } => {
                push(*xmin, *ymin);
                push(*xmax, *ymax);
            }
            ShapeKind::Mesh2d { nodes, .. } => {
                for &p in nodes {
                    push(p[0], p[1]);
                }
            }
            _ => {}
        }
        if xmin.is_finite() && xmax.is_finite() && ymin.is_finite() && ymax.is_finite() {
            Some((xmin, xmax, ymin, ymax))
        } else {
            None
        }
    }

    /// Renders this shape onto `canvas` using `map`.
    pub(crate) fn render(&self, canvas: &mut Canvas, map: &DataMap) {
        match &self.kind {
            ShapeKind::Circle { center, radius } => {
                if !radius.is_finite() || *radius <= 0.0 {
                    return;
                }
                if let (Some(pc), Some(px), Some(py)) = (
                    map.to_px(center[0], center[1]),
                    map.to_px(center[0] + radius, center[1]),
                    map.to_px(center[0], center[1] + radius),
                ) {
                    let rx = (px[0] - pc[0]).abs();
                    let ry = (py[1] - pc[1]).abs();
                    if (rx - ry).abs() < 1e-4 {
                        canvas.circle(pc, rx, &self.stroke, self.fill);
                    } else {
                        canvas.ellipse(pc, rx, ry, &self.stroke, self.fill);
                    }
                }
            }
            ShapeKind::Ellipse { center, rx, ry } => {
                if !rx.is_finite() || !ry.is_finite() || *rx <= 0.0 || *ry <= 0.0 {
                    return;
                }
                if let (Some(pc), Some(px), Some(py)) = (
                    map.to_px(center[0], center[1]),
                    map.to_px(center[0] + rx, center[1]),
                    map.to_px(center[0], center[1] + ry),
                ) {
                    canvas.ellipse(pc, (px[0] - pc[0]).abs(), (py[1] - pc[1]).abs(), &self.stroke, self.fill);
                }
            }
            ShapeKind::Arc {
                center,
                radius,
                start_deg,
                end_deg,
            } => {
                if !radius.is_finite() || *radius <= 0.0 || !start_deg.is_finite() || !end_deg.is_finite() {
                    return;
                }
                let span = end_deg - start_deg;
                if span.abs() < 1e-9 {
                    return;
                }
                let steps = (span.abs() / 4.0).ceil().clamp(8.0, 128.0) as usize;
                let mut pts = Vec::with_capacity(steps + 1);
                for i in 0..=steps {
                    let rad = (start_deg + span * (i as f64 / steps as f64)) * PI / 180.0;
                    if let Some(p) = map.to_px(center[0] + radius * rad.cos(), center[1] + radius * rad.sin()) {
                        pts.push(p);
                    }
                }
                canvas.polyline(&pts, &self.stroke);
            }
            ShapeKind::Rect { x, y, width, height } => {
                if let (Some(p0), Some(p1)) = (map.to_px(*x, *y), map.to_px(x + width, y + height)) {
                    let rx = p0[0].min(p1[0]);
                    let ry = p0[1].min(p1[1]);
                    let rw = (p1[0] - p0[0]).abs();
                    let rh = (p1[1] - p0[1]).abs();
                    canvas.rect(rx, ry, rw, rh, &self.stroke, self.fill);
                }
            }
            ShapeKind::Polygon { points } => {
                let px: Vec<Pt> = points.iter().filter_map(|p| map.to_px(p[0], p[1])).collect();
                canvas.polygon(&px, &self.stroke, self.fill);
            }
            ShapeKind::Polyline { points } => {
                let px: Vec<Pt> = points.iter().filter_map(|p| map.to_px(p[0], p[1])).collect();
                canvas.polyline(&px, &self.stroke);
            }
            ShapeKind::Polycurve { segments } => {
                let mut pb = PathBuilder::new();
                for seg in segments {
                    match *seg {
                        CurveSeg::MoveTo(p) => {
                            if let Some(q) = map.to_px(p[0], p[1]) {
                                pb.move_to(q);
                            }
                        }
                        CurveSeg::LineTo(p) => {
                            if let Some(q) = map.to_px(p[0], p[1]) {
                                pb.line_to(q);
                            }
                        }
                        CurveSeg::QuadTo(c, e) => {
                            if let (Some(qc), Some(qe)) = (map.to_px(c[0], c[1]), map.to_px(e[0], e[1])) {
                                pb.quad_to(qc, qe);
                            }
                        }
                        CurveSeg::CubicTo(c1, c2, e) => {
                            if let (Some(q1), Some(q2), Some(qe)) = (map.to_px(c1[0], c1[1]), map.to_px(c2[0], c2[1]), map.to_px(e[0], e[1])) {
                                pb.cubic_to(q1, q2, qe);
                            }
                        }
                        CurveSeg::Close => {
                            pb.close();
                        }
                    }
                }
                canvas.draw_path(&pb, &self.stroke, self.fill);
            }
            ShapeKind::Arrow { from, to, double_headed } => {
                if let (Some(p0), Some(p1)) = (map.to_px(from[0], from[1]), map.to_px(to[0], to[1])) {
                    if *double_headed {
                        let mid = [(p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5];
                        annotate::arrow_polyline(canvas, &[mid, p1], &self.stroke);
                        annotate::arrow_polyline(canvas, &[mid, p0], &self.stroke);
                    } else {
                        annotate::arrow_polyline(canvas, &[p0, p1], &self.stroke);
                    }
                }
            }
            ShapeKind::Grid2d {
                xmin,
                xmax,
                ymin,
                ymax,
                nx,
                ny,
                show_cell_ids,
                show_node_ids,
            } => {
                if !xmin.is_finite() || !xmax.is_finite() || !ymin.is_finite() || !ymax.is_finite() {
                    return;
                }
                let dx = (xmax - xmin) / *nx as f64;
                let dy = (ymax - ymin) / *ny as f64;
                if let Some(fill) = self.fill {
                    if let (Some(p0), Some(p1)) = (map.to_px(*xmin, *ymin), map.to_px(*xmax, *ymax)) {
                        canvas.rect(
                            p0[0].min(p1[0]),
                            p0[1].min(p1[1]),
                            (p1[0] - p0[0]).abs(),
                            (p1[1] - p0[1]).abs(),
                            &Stroke::none(),
                            Some(fill),
                        );
                    }
                }
                for ix in 0..=*nx {
                    let x = xmin + ix as f64 * dx;
                    if let (Some(p0), Some(p1)) = (map.to_px(x, *ymin), map.to_px(x, *ymax)) {
                        canvas.line(p0, p1, &self.stroke);
                    }
                }
                for iy in 0..=*ny {
                    let y = ymin + iy as f64 * dy;
                    if let (Some(p0), Some(p1)) = (map.to_px(*xmin, y), map.to_px(*xmax, y)) {
                        canvas.line(p0, p1, &self.stroke);
                    }
                }
                if *show_cell_ids {
                    let mut id = 0usize;
                    for iy in 0..*ny {
                        for ix in 0..*nx {
                            let cx = xmin + (ix as f64 + 0.5) * dx;
                            let cy = ymin + (iy as f64 + 0.5) * dy;
                            if let Some(pc) = map.to_px(cx, cy) {
                                canvas.text(&id.to_string(), [pc[0], pc[1] + 2.5], TICK_PX - 1.0, Anchor::MiddleBaseline, GRAY_MID);
                            }
                            id += 1;
                        }
                    }
                }
                if *show_node_ids {
                    let mut id = 0usize;
                    for iy in 0..=*ny {
                        for ix in 0..=*nx {
                            let x = xmin + ix as f64 * dx;
                            let y = ymin + iy as f64 * dy;
                            if let Some(p) = map.to_px(x, y) {
                                canvas.text(
                                    &id.to_string(),
                                    [p[0] + 2.5, p[1] - 2.5],
                                    TICK_PX - 1.5,
                                    Anchor::StartBaseline,
                                    Color::BLACK,
                                );
                            }
                            id += 1;
                        }
                    }
                }
            }
            ShapeKind::Mesh2d { nodes, cells, style } => {
                let slices: Vec<&[usize]> = cells.iter().map(Vec::as_slice).collect();
                draw_mesh_2d_data(canvas, map, nodes, &slices, style);
            }
        }
    }
}
