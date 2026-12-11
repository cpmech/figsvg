//! Technical diagrams: 2D FEM meshes, geometry domains, and publication flowcharts.
//!
//! All helpers draw directly onto a [`Canvas`] using the frozen publication style table and
//! inline `$...$` math text, and mesh helpers also support data-coordinate [`DataMap`] overlays
//! inside any [`Axes`](crate::plot::Axes).

use std::collections::BTreeMap;

use crate::annotate;
use crate::canvas::{Anchor, Canvas};
use crate::geom::{Pt, Rect};
use crate::plot::axes::DataMap;
use crate::style::{
    Color, Fill, Marker, MarkerStyle, Stroke, GRAY_MID, GRAY_TINT, HAIRLINE_PX, HEAVY_PX, LABEL_PX, MEDIUM_PX, STEEL_BLUE, STEEL_BLUE_TINT,
};

// ---------------------------------------------------------------------------
// 2D FEM Mesh & Geometry Domain drawing
// ---------------------------------------------------------------------------

/// Styling options for drawing a 2D polygonal/triangular/quad mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshStyle {
    /// Optional fill painted inside every element.
    pub element_fill: Option<Fill>,
    /// Stroke for interior element edges.
    pub edge_stroke: Stroke,
    /// Optional emphasized stroke for outer boundary edges (edges shared by only one cell).
    pub boundary_stroke: Option<Stroke>,
    /// Draw node circles when `true`.
    pub show_nodes: bool,
    /// Node marker radius, in pixels.
    pub node_radius: f64,
    /// Node fill color.
    pub node_color: Color,
    /// Draw 0-based node indices beside vertices when `true`.
    pub show_node_ids: bool,
    /// Draw 0-based cell indices at element centroids when `true`.
    pub show_cell_ids: bool,
    /// Font size for node and cell ID labels, in pixels.
    pub id_font_size: f64,
}

impl Default for MeshStyle {
    fn default() -> Self {
        Self::new()
    }
}

impl MeshStyle {
    /// Creates a crisp technical mesh style (soft blue-tint elements, hairline interior edges, heavy boundary).
    pub fn new() -> Self {
        Self {
            element_fill: Some(STEEL_BLUE_TINT.fill()),
            edge_stroke: Stroke::hairline().with_color(STEEL_BLUE).with_width(0.65),
            boundary_stroke: Some(Stroke::heavy().with_color(Color::BLACK).with_width(HEAVY_PX)),
            show_nodes: true,
            node_radius: 1.8,
            node_color: Color::BLACK,
            show_node_ids: false,
            show_cell_ids: false,
            id_font_size: 7.5,
        }
    }

    /// Sets the element interior fill (`None` for wireframe only).
    pub fn element_fill(mut self, fill: Option<Fill>) -> Self {
        self.element_fill = fill;
        self
    }

    /// Sets the interior edge stroke.
    pub fn edge_stroke(mut self, stroke: Stroke) -> Self {
        self.edge_stroke = stroke;
        self
    }

    /// Sets an optional boundary-edge highlight stroke.
    pub fn boundary_stroke(mut self, stroke: Option<Stroke>) -> Self {
        self.boundary_stroke = stroke;
        self
    }

    /// Enables or disables node dots.
    pub fn show_nodes(mut self, show: bool) -> Self {
        self.show_nodes = show;
        self
    }

    /// Enables or disables node ID labels.
    pub fn show_node_ids(mut self, show: bool) -> Self {
        self.show_node_ids = show;
        self
    }

    /// Enables or disables cell ID labels at centroids.
    pub fn show_cell_ids(mut self, show: bool) -> Self {
        self.show_cell_ids = show;
        self
    }

    /// Sets the node dot radius in pixels.
    pub fn node_radius(mut self, radius_px: f64) -> Self {
        if radius_px.is_finite() && radius_px > 0.0 {
            self.node_radius = radius_px;
        }
        self
    }

    /// Sets the node dot fill color.
    pub fn node_color(mut self, color: Color) -> Self {
        self.node_color = color;
        self
    }

    /// Sets the font size in pixels for node and cell ID labels.
    pub fn id_font_size(mut self, size_px: f64) -> Self {
        if size_px.is_finite() && size_px > 0.0 {
            self.id_font_size = size_px;
        }
        self
    }
}

/// Draws a 2D mesh (triangles, quads, or arbitrary polygons) directly in page coordinates.
///
/// `nodes` gives `[x, y]` in pixels; `cells` lists vertex indices for each element.
pub fn draw_mesh_2d(canvas: &mut Canvas, nodes: &[Pt], cells: &[&[usize]], style: &MeshStyle) {
    let n = nodes.len();
    let mut edge_counts: BTreeMap<(usize, usize), usize> = BTreeMap::new();

    // 1. Filled element interiors + edge incidence counts.
    for cell in cells {
        if cell.len() < 3 || cell.iter().any(|&i| i >= n) {
            continue;
        }
        let pts: Vec<Pt> = cell.iter().map(|&i| nodes[i]).collect();
        if let Some(fill) = style.element_fill {
            canvas.polygon(&pts, &Stroke::none(), Some(fill));
        }
        for k in 0..cell.len() {
            let a = cell[k];
            let b = cell[(k + 1) % cell.len()];
            if a == b {
                continue;
            }
            let key = if a < b { (a, b) } else { (b, a) };
            *edge_counts.entry(key).or_insert(0) += 1;
        }
    }

    // 2. Interior edges first, then boundary edges on top.
    for (&(a, b), &count) in &edge_counts {
        if count > 1 || style.boundary_stroke.is_none() {
            canvas.line(nodes[a], nodes[b], &style.edge_stroke);
        }
    }
    if let Some(b_stroke) = style.boundary_stroke {
        for (&(a, b), &count) in &edge_counts {
            if count == 1 {
                canvas.line(nodes[a], nodes[b], &b_stroke);
            }
        }
    }

    // 3. Nodes and optional node IDs.
    if style.show_nodes {
        let m = MarkerStyle::filled(Marker::Circle, style.node_color);
        let m = MarkerStyle {
            size_px: style.node_radius * 2.0,
            stroke: Stroke::none(),
            ..m
        };
        for &pt in nodes {
            canvas.marker(pt, &m);
        }
    }
    if style.show_node_ids {
        for (i, &pt) in nodes.iter().enumerate() {
            canvas.text(
                &i.to_string(),
                [pt[0] + style.node_radius + 2.0, pt[1] - style.node_radius - 1.0],
                style.id_font_size,
                Anchor::StartBaseline,
                Color::BLACK,
            );
        }
    }

    // 4. Optional cell IDs at element centroids.
    if style.show_cell_ids {
        for (cid, cell) in cells.iter().enumerate() {
            if cell.len() < 3 || cell.iter().any(|&i| i >= n) {
                continue;
            }
            let inv = 1.0 / cell.len() as f64;
            let cx = cell.iter().map(|&i| nodes[i][0]).sum::<f64>() * inv;
            let cy = cell.iter().map(|&i| nodes[i][1]).sum::<f64>() * inv;
            canvas.text(
                &cid.to_string(),
                [cx, cy + style.id_font_size * 0.30],
                style.id_font_size,
                Anchor::MiddleBaseline,
                STEEL_BLUE,
            );
        }
    }
}

/// Draws a 2D mesh in plot data coordinates using `map` (for use inside [`Axes::draw_overlay`](crate::plot::Axes::draw_overlay)).
pub fn draw_mesh_2d_data(canvas: &mut Canvas, map: &DataMap, nodes_xy: &[Pt], cells: &[&[usize]], style: &MeshStyle) {
    let mut px_nodes = Vec::with_capacity(nodes_xy.len());
    for &[x, y] in nodes_xy {
        match map.to_px(x, y) {
            Some(p) => px_nodes.push(p),
            None => px_nodes.push([f64::NAN, f64::NAN]),
        }
    }
    draw_mesh_2d(canvas, &px_nodes, cells, style);
}

// ---------------------------------------------------------------------------
// Publication Flowchart primitives
// ---------------------------------------------------------------------------

/// Visual shape of a flowchart block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlowShape {
    /// Rounded rectangle (standard process step).
    #[default]
    RoundedRect,
    /// Sharp-cornered rectangle (subroutine or data block).
    Rect,
    /// Stadium/pill shape (start or end terminator).
    Pill,
    /// Diamond (decision branch).
    Diamond,
}

/// Visual styling of a flowchart node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowStyle {
    /// Node shape.
    pub shape: FlowShape,
    /// Interior fill.
    pub fill: Fill,
    /// Outline stroke.
    pub stroke: Stroke,
    /// Text font size in pixels.
    pub font_size: f64,
    /// Text color.
    pub text_color: Color,
    /// Corner radius for [`FlowShape::RoundedRect`].
    pub corner_radius: f64,
}

impl Default for FlowStyle {
    fn default() -> Self {
        Self::step()
    }
}

impl FlowStyle {
    /// Standard process step box (soft gray tint, medium black border).
    pub const fn step() -> Self {
        Self {
            shape: FlowShape::RoundedRect,
            fill: Fill::solid(GRAY_TINT),
            stroke: Stroke::medium(),
            font_size: LABEL_PX - 1.0,
            text_color: Color::BLACK,
            corner_radius: 5.0,
        }
    }

    /// Highlighted step box using `accent` border and `tint` fill.
    pub const fn tinted(tint: Color, accent: Color) -> Self {
        Self {
            shape: FlowShape::RoundedRect,
            fill: Fill::solid(tint),
            stroke: Stroke::medium().with_color(accent),
            font_size: LABEL_PX - 1.0,
            text_color: Color::BLACK,
            corner_radius: 5.0,
        }
    }

    /// Start/end pill terminator.
    pub const fn terminator(tint: Color, accent: Color) -> Self {
        Self {
            shape: FlowShape::Pill,
            fill: Fill::solid(tint),
            stroke: Stroke::medium().with_color(accent),
            font_size: LABEL_PX - 1.0,
            text_color: Color::BLACK,
            corner_radius: 999.0,
        }
    }

    /// Decision diamond.
    pub const fn decision(tint: Color, accent: Color) -> Self {
        Self {
            shape: FlowShape::Diamond,
            fill: Fill::solid(tint),
            stroke: Stroke::medium().with_color(accent),
            font_size: LABEL_PX - 1.2,
            text_color: Color::BLACK,
            corner_radius: 0.0,
        }
    }
}

/// Geometry handle of a drawn flowchart node, exposing clean anchor points for connectors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowNode {
    /// Bounding box of the node in page pixels.
    pub rect: Rect,
}

impl FlowNode {
    /// Top-center anchor point.
    pub fn top(self) -> Pt {
        [self.rect.center()[0], self.rect.top()]
    }

    /// Bottom-center anchor point.
    pub fn bottom(self) -> Pt {
        [self.rect.center()[0], self.rect.bottom()]
    }

    /// Left-center anchor point.
    pub fn left(self) -> Pt {
        [self.rect.left(), self.rect.center()[1]]
    }

    /// Right-center anchor point.
    pub fn right(self) -> Pt {
        [self.rect.right(), self.rect.center()[1]]
    }

    /// Center point.
    pub fn center(self) -> Pt {
        self.rect.center()
    }
}

/// Draws a flowchart node centered at `center` with size `(width, height)` and multi-line text (`\n`-separated).
///
/// Each text line supports inline `$...$` math typography. Returns a [`FlowNode`] handle for wiring connectors.
pub fn flow_node(canvas: &mut Canvas, center: Pt, width: f64, height: f64, text: &str, style: &FlowStyle) -> FlowNode {
    let rect = Rect::new(center[0] - width * 0.5, center[1] - height * 0.5, width, height);
    match style.shape {
        FlowShape::RoundedRect => {
            canvas.rounded_rect(
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                style.corner_radius,
                &style.stroke,
                Some(style.fill),
            );
        }
        FlowShape::Rect => {
            canvas.rect(rect.x, rect.y, rect.width, rect.height, &style.stroke, Some(style.fill));
        }
        FlowShape::Pill => {
            let r = rect.height * 0.5;
            canvas.rounded_rect(rect.x, rect.y, rect.width, rect.height, r, &style.stroke, Some(style.fill));
        }
        FlowShape::Diamond => {
            let pts = [
                [center[0], rect.top()],
                [rect.right(), center[1]],
                [center[0], rect.bottom()],
                [rect.left(), center[1]],
            ];
            canvas.polygon(&pts, &style.stroke, Some(style.fill));
        }
    }

    let lines: Vec<&str> = text.lines().collect();
    if !lines.is_empty() {
        let line_h = style.font_size * 1.32;
        let total_h = line_h * lines.len() as f64;
        let start_y = center[1] - total_h * 0.5 + line_h * 0.5 + style.font_size * 0.30;
        for (i, line) in lines.iter().enumerate() {
            canvas.rich_text(
                line,
                [center[0], start_y + i as f64 * line_h],
                style.font_size,
                Anchor::MiddleBaseline,
                style.text_color,
            );
        }
    }

    FlowNode { rect }
}

/// Draws a flowchart connector polyline ending with an arrowhead, with an optional label at `label_at`.
pub fn flow_connect(canvas: &mut Canvas, pts: &[Pt], stroke: &Stroke, label: Option<(&str, Pt, Anchor)>) {
    annotate::arrow_polyline(canvas, pts, stroke);
    if let Some((text, pos, anchor)) = label {
        if !text.is_empty() {
            canvas.rich_text(text, pos, LABEL_PX - 1.5, anchor, Color::BLACK);
        }
    }
}

/// Draws a standard medium black straight arrow between two flowchart anchors, with an optional label.
pub fn flow_arrow(canvas: &mut Canvas, from: Pt, to: Pt, label: Option<&str>) {
    let stroke = Stroke::medium().with_width(MEDIUM_PX);
    annotate::arrow_polyline(canvas, &[from, to], &stroke);
    if let Some(text) = label {
        if !text.is_empty() {
            let mid = [(from[0] + to[0]) * 0.5, (from[1] + to[1]) * 0.5];
            let horiz = (to[0] - from[0]).abs() >= (to[1] - from[1]).abs();
            let (pos, anchor) = if horiz {
                ([mid[0], mid[1] - 4.0], Anchor::MiddleBaseline)
            } else {
                ([mid[0] + 5.0, mid[1] + 3.0], Anchor::StartBaseline)
            };
            canvas.rich_text(text, pos, LABEL_PX - 1.5, anchor, Color::BLACK);
        }
    }
}

/// Draws a hairline dashed container box with a top-left title to group flowchart steps or algorithm phases.
pub fn flow_group_box(canvas: &mut Canvas, rect: Rect, title: &str) {
    let stroke = Stroke::hairline().with_color(GRAY_MID).with_dash(4.0, 3.0).with_width(HAIRLINE_PX * 1.4);
    canvas.rounded_rect(rect.x, rect.y, rect.width, rect.height, 6.0, &stroke, None);
    if !title.is_empty() {
        canvas.rich_text(title, [rect.left() + 8.0, rect.top() + 12.0], 8.5, Anchor::StartBaseline, GRAY_MID);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{TERRACOTTA, TERRACOTTA_TINT};

    #[test]
    fn mesh_2d_draws_boundary_edges_and_ids() {
        let mut canvas = Canvas::new(120.0, 120.0);
        let nodes = [[10.0, 10.0], [100.0, 10.0], [100.0, 100.0], [10.0, 100.0]];
        let c0: &[usize] = &[0, 1, 2];
        let c1: &[usize] = &[0, 2, 3];
        let style = MeshStyle::new().show_node_ids(true).show_cell_ids(true);
        draw_mesh_2d(&mut canvas, &nodes, &[c0, c1], &style);
        let svg = canvas.finish();
        // 4 boundary edges (heavy) + 1 interior diagonal edge + 4 node dots + 4 node IDs + 2 cell IDs.
        assert_eq!(svg.matches("stroke-width=\"1.33\"").count(), 4);
        assert_eq!(svg.matches("stroke-width=\"0.65\"").count(), 1);
        assert_eq!(svg.matches("<circle ").count(), 4);
        assert_eq!(svg.matches("<text ").count(), 6);
    }

    #[test]
    fn flowchart_nodes_and_arrows_render_with_math() {
        let mut canvas = Canvas::new(260.0, 180.0);
        let start = flow_node(
            &mut canvas,
            [130.0, 30.0],
            110.0,
            26.0,
            "Start",
            &FlowStyle::terminator(STEEL_BLUE_TINT, STEEL_BLUE),
        );
        let dec = flow_node(
            &mut canvas,
            [130.0, 110.0],
            120.0,
            46.0,
            r"$\|r\| \le \mathrm{TOL}$?",
            &FlowStyle::decision(TERRACOTTA_TINT, TERRACOTTA),
        );
        flow_arrow(&mut canvas, start.bottom(), dec.top(), Some("step"));
        let svg = canvas.finish();
        assert!(svg.contains("<polygon "));
        assert!(svg.contains(">Start</text>"));
        assert!(svg.contains("TOL"));
    }
}
