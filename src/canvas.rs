//! A deterministic SVG canvas: page setup, primitives, text, groups, and file output.
//!
//! The canvas emits a standalone SVG document with no background rectangle, so the page is
//! transparent. Presentation attributes are written on every element rather than inherited
//! from the root, which keeps each fragment self-contained.
//!
//! Numeric attributes are rounded to three decimal places with trailing zeros removed.
//! A non-finite coordinate (`NaN` or an infinity) causes the whole primitive to be skipped,
//! in both debug and release builds, so the output never contains `NaN` or `inf`. This
//! choice keeps debug and release output identical and makes the guard testable. The number
//! formatter still carries a `debug_assert!` for the finite-input invariant that the public
//! methods establish, and clamps defensively if that invariant is ever broken.
//!
//! The 2D layout, bounds, and boundary-segment ideas are adapted from `pedroso_mesher`'s
//! MIT-licensed `src/core/io/svg.rs`.

use crate::geom::Pt;
use crate::style::{Color, Stroke};

/// Horizontal and vertical placement of text relative to its anchor point.
///
/// The horizontal axis uses SVG `text-anchor`; the vertical axis uses
/// `dominant-baseline`. `Baseline` places the alphabetic baseline at the anchor point,
/// `Top` places the top of the text there, and `Bottom` places the bottom there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// Left edge at the anchor, baseline on the anchor point.
    StartBaseline,
    /// Horizontal center at the anchor, baseline on the anchor point.
    MiddleBaseline,
    /// Right edge at the anchor, baseline on the anchor point.
    EndBaseline,
    /// Left edge at the anchor, top of the text on the anchor point.
    StartTop,
    /// Horizontal center at the anchor, top of the text on the anchor point.
    MiddleTop,
    /// Right edge at the anchor, top of the text on the anchor point.
    EndTop,
    /// Left edge at the anchor, bottom of the text on the anchor point.
    StartBottom,
    /// Horizontal center at the anchor, bottom of the text on the anchor point.
    MiddleBottom,
    /// Right edge at the anchor, bottom of the text on the anchor point.
    EndBottom,
}

impl Anchor {
    fn horizontal(self) -> &'static str {
        match self {
            Self::StartBaseline | Self::StartTop | Self::StartBottom => "start",
            Self::MiddleBaseline | Self::MiddleTop | Self::MiddleBottom => "middle",
            Self::EndBaseline | Self::EndTop | Self::EndBottom => "end",
        }
    }

    fn vertical(self) -> &'static str {
        match self {
            Self::StartBaseline | Self::MiddleBaseline | Self::EndBaseline => "auto",
            Self::StartTop | Self::MiddleTop | Self::EndTop => "hanging",
            Self::StartBottom | Self::MiddleBottom | Self::EndBottom => "text-after-edge",
        }
    }
}

/// An optional translation, rotation, and uniform scale for the contents of a group.
///
/// The string form is `translate(dx,dy)`, `rotate(deg cx cy)`, and `scale(s)`, written
/// in that order and separated by spaces; each function is present only when set, so a
/// transform may carry any non-empty subset of the three. Rotation turns the contents
/// by `deg` degrees about `(cx, cy)`. There is deliberately no skew and no non-uniform
/// scale: the type does not offer them. Non-finite values are clamped to zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    translate: Option<(f64, f64)>,
    rotate: Option<(f64, f64, f64)>,
    scale: Option<f64>,
}

impl Transform {
    /// Creates a translation by `(dx, dy)`.
    ///
    /// A non-finite offset is clamped to zero.
    pub fn translate(dx: f64, dy: f64) -> Self {
        Self {
            translate: Some((finite_or_zero(dx), finite_or_zero(dy))),
            rotate: None,
            scale: None,
        }
    }

    /// Creates a rotation by `deg` degrees about `(cx, cy)`.
    ///
    /// The string form is `rotate(deg cx cy)`. A non-finite angle or center is clamped
    /// to zero.
    pub fn rotate(deg: f64, cx: f64, cy: f64) -> Self {
        Self {
            translate: None,
            rotate: Some((finite_or_zero(deg), finite_or_zero(cx), finite_or_zero(cy))),
            scale: None,
        }
    }

    /// Creates a uniform scale by `s`.
    ///
    /// The same factor applies to both axes; the type has no non-uniform scale and no
    /// skew. A non-finite factor is clamped to zero.
    pub fn scale(s: f64) -> Self {
        Self {
            translate: None,
            rotate: None,
            scale: Some(finite_or_zero(s)),
        }
    }

    /// Creates a translation by `(dx, dy)` followed by a uniform scale by `s`.
    ///
    /// The string form is `translate(dx,dy) scale(s)`, so a content point `(x, y)` maps
    /// to `(s*x + dx, s*y + dy)`. Non-finite offsets and factors are clamped to zero.
    pub fn translate_scale(dx: f64, dy: f64, s: f64) -> Self {
        Self {
            translate: Some((finite_or_zero(dx), finite_or_zero(dy))),
            rotate: None,
            scale: Some(finite_or_zero(s)),
        }
    }

    /// Creates a translation by `(dx, dy)`, then a rotation by `deg` degrees about
    /// `(cx, cy)`, then a uniform scale by `s`.
    ///
    /// The string form is `translate(dx,dy) rotate(deg cx cy) scale(s)`, so scale is
    /// applied first to a content point, then rotation, then translation. Non-finite
    /// values are clamped to zero.
    pub fn translate_rotate_scale(dx: f64, dy: f64, deg: f64, cx: f64, cy: f64, s: f64) -> Self {
        Self {
            translate: Some((finite_or_zero(dx), finite_or_zero(dy))),
            rotate: Some((finite_or_zero(deg), finite_or_zero(cx), finite_or_zero(cy))),
            scale: Some(finite_or_zero(s)),
        }
    }

    fn attribute(self) -> String {
        let mut parts = Vec::new();
        if let Some((dx, dy)) = self.translate {
            parts.push(format!("translate({},{})", fmt_number(dx), fmt_number(dy)));
        }
        if let Some((deg, cx, cy)) = self.rotate {
            parts.push(format!("rotate({} {} {})", fmt_number(deg), fmt_number(cx), fmt_number(cy)));
        }
        if let Some(scale) = self.scale {
            parts.push(format!("scale({})", fmt_number(scale)));
        }
        parts.join(" ")
    }
}

/// A label ready to be placed on a [`Canvas`].
///
/// The fragment is an SVG fragment drawn in page pixels with its origin on the label's
/// baseline. The three dimensions describe the same origin: [`Label::width_px`] is the
/// advance width, [`Label::height_px`] the height above the baseline, and
/// [`Label::depth_px`] the depth below it.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    /// The SVG fragment to draw.
    pub fragment: String,
    /// Advance width, in page pixels.
    pub width_px: f64,
    /// Height above the baseline, in page pixels.
    pub height_px: f64,
    /// Depth below the baseline, in page pixels.
    pub depth_px: f64,
}

/// A clip path created by one canvas and meaningful only for that canvas.
///
/// The identifier refers to an entry in the canvas's `<defs>` block (`clip0`, `clip1`,
/// and so on). Passing it to a different canvas is harmless: `group` skips an
/// out-of-range clip instead of panicking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipId(usize);

/// A transparent SVG page that accumulates drawing commands.
///
/// Elements are stored in insertion order, so two canvases built from the same commands
/// produce byte-identical documents. Extra `end_group` calls are ignored; groups left open
/// are closed by `finish`.
pub struct Canvas {
    width_px: f64,
    height_px: f64,
    parts: Vec<String>,
    clips: Vec<String>,
    group_depth: usize,
}

impl Canvas {
    /// Creates a transparent page of the given size with view box `0 0 width height`.
    ///
    /// Non-finite or negative sizes are clamped to zero.
    pub fn new(width_px: f64, height_px: f64) -> Self {
        Self {
            width_px: page_dimension(width_px),
            height_px: page_dimension(height_px),
            parts: Vec::new(),
            clips: Vec::new(),
            group_depth: 0,
        }
    }

    /// Draws a straight segment from `a` to `b`.
    ///
    /// The element is skipped if a coordinate or stroke value is not finite, or if a
    /// stroke length is negative.
    pub fn line(&mut self, a: Pt, b: Pt, stroke: &Stroke) {
        if !all_finite(&[a[0], a[1], b[0], b[1]]) || !stroke_valid(stroke) {
            return;
        }
        let element = format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"{}{} />",
            fmt_number(a[0]),
            fmt_number(a[1]),
            fmt_number(b[0]),
            fmt_number(b[1]),
            stroke_attributes(stroke),
            fill_attribute(None)
        );
        self.push(element);
    }

    /// Draws a connected open line through `pts`.
    ///
    /// The element is skipped if there are fewer than two points, any coordinate or
    /// stroke value is not finite, or a stroke length is negative.
    pub fn polyline(&mut self, pts: &[Pt], stroke: &Stroke) {
        if pts.len() < 2 || !points_finite(pts) || !stroke_valid(stroke) {
            return;
        }
        let element = format!(
            "<polyline points=\"{}\"{}{} />",
            fmt_points(pts),
            stroke_attributes(stroke),
            fill_attribute(None)
        );
        self.push(element);
    }

    /// Draws a closed polygon through `pts`, optionally filled.
    ///
    /// The element is skipped if there are fewer than three points, any coordinate or
    /// stroke value is not finite, or a stroke length is negative.
    pub fn polygon(&mut self, pts: &[Pt], stroke: &Stroke, fill: Option<Color>) {
        if pts.len() < 3 || !points_finite(pts) || !stroke_valid(stroke) {
            return;
        }
        let element = format!(
            "<polygon points=\"{}\"{}{} />",
            fmt_points(pts),
            stroke_attributes(stroke),
            fill_attribute(fill)
        );
        self.push(element);
    }

    /// Appends raw SVG path data, optionally filled.
    ///
    /// The data is escaped for XML but otherwise emitted verbatim; the caller supplies
    /// valid path syntax with finite numbers. The element is skipped if `d` is empty, a
    /// stroke value is not finite, or a stroke length is negative.
    pub fn path(&mut self, d: &str, stroke: &Stroke, fill: Option<Color>) {
        if d.is_empty() || !stroke_valid(stroke) {
            return;
        }
        let element = format!("<path d=\"{}\"{}{} />", escape(d), stroke_attributes(stroke), fill_attribute(fill));
        self.push(element);
    }

    /// Draws an axis-aligned rectangle with its top-left corner at `(x, y)`.
    ///
    /// The element is skipped if a coordinate, dimension, or stroke value is not finite,
    /// if `w` or `h` is negative, or if a stroke length is negative.
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, stroke: &Stroke, fill: Option<Color>) {
        if !all_finite(&[x, y, w, h]) || w < 0.0 || h < 0.0 || !stroke_valid(stroke) {
            return;
        }
        let element = format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{}{} />",
            fmt_number(x),
            fmt_number(y),
            fmt_number(w),
            fmt_number(h),
            stroke_attributes(stroke),
            fill_attribute(fill)
        );
        self.push(element);
    }

    /// Draws an axis-aligned rectangle with rounded corners of `radius` at `(x, y)`.
    ///
    /// The corner radius is clamped to half the shorter side. A zero radius emits a plain
    /// rectangle without `rx`/`ry` attributes. The element is skipped if a coordinate,
    /// dimension, radius, or stroke value is not finite, if `w`, `h`, or `radius` is
    /// negative, or if a stroke length is negative.
    #[allow(clippy::too_many_arguments)]
    pub fn rounded_rect(&mut self, x: f64, y: f64, w: f64, h: f64, radius: f64, stroke: &Stroke, fill: Option<Color>) {
        if !all_finite(&[x, y, w, h, radius]) || w < 0.0 || h < 0.0 || radius < 0.0 || !stroke_valid(stroke) {
            return;
        }
        let r = radius.min(w * 0.5).min(h * 0.5);
        if r == 0.0 {
            self.rect(x, y, w, h, stroke, fill);
            return;
        }
        let r_text = fmt_number(r);
        let element = format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" ry=\"{}\"{}{} />",
            fmt_number(x),
            fmt_number(y),
            fmt_number(w),
            fmt_number(h),
            r_text,
            r_text,
            stroke_attributes(stroke),
            fill_attribute(fill)
        );
        self.push(element);
    }

    /// Draws a circle centered at `c` with radius `r`.
    ///
    /// The element is skipped if the center, radius, or stroke is not finite, if the
    /// radius is negative, or if a stroke length is negative.
    pub fn circle(&mut self, c: Pt, r: f64, stroke: &Stroke, fill: Option<Color>) {
        if !all_finite(&[c[0], c[1], r]) || r < 0.0 || !stroke_valid(stroke) {
            return;
        }
        let element = format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\"{}{} />",
            fmt_number(c[0]),
            fmt_number(c[1]),
            fmt_number(r),
            stroke_attributes(stroke),
            fill_attribute(fill)
        );
        self.push(element);
    }

    /// Defines a circular clip path and returns its identifier.
    ///
    /// The circle is fixed in canvas coordinates: it is not affected by a group
    /// transform. A non-finite center coordinate is clamped to zero, and a non-finite
    /// or negative radius is clamped to zero, so an invalid window hides its contents
    /// instead of exposing them unclipped. The definition is written into the document's
    /// `<defs>` block in creation order as `clip0`, `clip1`, and so on.
    pub fn clip_circle(&mut self, center: Pt, radius: f64) -> ClipId {
        let cx = finite_or_zero(center[0]);
        let cy = finite_or_zero(center[1]);
        let r = if radius.is_finite() && radius > 0.0 { radius } else { 0.0 };
        self.clips.push(format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" />",
            fmt_number(cx),
            fmt_number(cy),
            fmt_number(r)
        ));
        ClipId(self.clips.len() - 1)
    }

    /// Defines a rectangular clip path from two opposite corners and returns its identifier.
    ///
    /// The corners are normalized by swapping each pair, so the width and height are never
    /// negative; the stored rectangle has its top-left corner at the componentwise minimum
    /// of the two inputs. The rectangle is fixed in canvas coordinates: it is not affected
    /// by a group transform. A non-finite coordinate is clamped to zero. The definition is
    /// written into the document's `<defs>` block in creation order as `clip0`, `clip1`,
    /// and so on.
    pub fn clip_rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) -> ClipId {
        let x0 = finite_or_zero(x0);
        let y0 = finite_or_zero(y0);
        let x1 = finite_or_zero(x1);
        let y1 = finite_or_zero(y1);
        let (x, width) = if x0 <= x1 { (x0, x1 - x0) } else { (x1, x0 - x1) };
        let (y, height) = if y0 <= y1 { (y0, y1 - y0) } else { (y1, y0 - y1) };
        self.clips.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" />",
            fmt_number(x),
            fmt_number(y),
            fmt_number(width),
            fmt_number(height)
        ));
        ClipId(self.clips.len() - 1)
    }

    /// Draws text in Libertinus Serif, the plain-text face for the figures.
    ///
    /// XML special characters are escaped. The element is skipped if the anchor point
    /// or the font size is not finite, or if `size_px` is not positive.
    pub fn text(&mut self, s: &str, at: Pt, size_px: f64, anchor: Anchor, color: Color) {
        if !all_finite(&[at[0], at[1], size_px]) || size_px <= 0.0 {
            return;
        }
        let element = format!(
            "<text x=\"{}\" y=\"{}\" font-family=\"Libertinus Serif\" font-size=\"{}\" fill=\"{}\" text-anchor=\"{}\" dominant-baseline=\"{}\">{}</text>",
            fmt_number(at[0]),
            fmt_number(at[1]),
            fmt_number(size_px),
            color.to_hex(),
            anchor.horizontal(),
            anchor.vertical(),
            escape(s)
        );
        self.push(element);
    }

    /// Places a label's fragment by its baseline at `at`.
    ///
    /// Horizontal anchors shift the label by `-width_px / 2` for `Middle` and
    /// `-width_px` for `End`. A `Top` anchor places the top edge at `at_y`, which puts
    /// the baseline at `at_y + height_px`; a `Bottom` anchor places the bottom edge at
    /// `at_y`, which puts the baseline at `at_y - depth_px`. The fragment is wrapped in a
    /// translated group, so its origin lands on the shifted baseline point. The label is
    /// skipped if the anchor point or any reported dimension is not finite, or if the
    /// fragment is empty.
    pub fn label(&mut self, label: &Label, at: Pt, anchor: Anchor) {
        if label.fragment.is_empty()
            || !all_finite(&[at[0], at[1]])
            || !label.width_px.is_finite()
            || !label.height_px.is_finite()
            || !label.depth_px.is_finite()
        {
            return;
        }
        let dx = match anchor {
            Anchor::StartBaseline | Anchor::StartTop | Anchor::StartBottom => 0.0,
            Anchor::MiddleBaseline | Anchor::MiddleTop | Anchor::MiddleBottom => -label.width_px * 0.5,
            Anchor::EndBaseline | Anchor::EndTop | Anchor::EndBottom => -label.width_px,
        };
        let dy = match anchor {
            Anchor::StartBaseline | Anchor::MiddleBaseline | Anchor::EndBaseline => 0.0,
            Anchor::StartTop | Anchor::MiddleTop | Anchor::EndTop => label.height_px,
            Anchor::StartBottom | Anchor::MiddleBottom | Anchor::EndBottom => -label.depth_px,
        };
        self.push(format!(
            "<g transform=\"translate({} {})\">",
            fmt_number(at[0] + dx),
            fmt_number(at[1] + dy)
        ));
        for line in label.fragment.lines() {
            self.push(line.to_string());
        }
        self.push("</g>".to_string());
    }

    /// Opens a group. `Some(id)` writes `<g id="...">`, `None` writes `<g>`.
    ///
    /// The identifier is escaped for XML. Groups nest in the order they are opened.
    pub fn begin_group(&mut self, id: Option<&str>) {
        let tag = match id {
            Some(id) => format!("<g id=\"{}\">", escape(id)),
            None => "<g>".to_string(),
        };
        self.push(tag);
        self.group_depth += 1;
    }

    /// Closes the innermost open group by writing `</g>`.
    ///
    /// A call at depth zero is ignored, so unbalanced calls do not panic. Groups still
    /// open when `finish` is called are closed there.
    pub fn end_group(&mut self) {
        if self.group_depth == 0 {
            return;
        }
        self.group_depth -= 1;
        self.push("</g>".to_string());
    }

    /// Wraps a drawing callback in one or two nested `<g>` elements.
    ///
    /// When a clip is given and it belongs to this canvas, the clip is the outer group:
    /// `<g clip-path="url(#clipN)">`. When a transform is given, the transform is the
    /// inner group: `<g transform="...">`, which lists `translate(...)`, `rotate(...)`,
    /// and `scale(...)` in that order and writes only the functions that are set. The
    /// clip therefore stays fixed in canvas coordinates while the transform applies to
    /// the contents only. This ordering is
    /// what makes a zoom inset unambiguous: a fixed circular window in canvas
    /// coordinates with magnified content inside it. When only one of the two is given,
    /// only that group is written; when neither is given, a plain `<g>` pair is written.
    ///
    /// `draw` runs between the opening and closing tags, and the tags close in reverse
    /// order. Calls to `group` inside `draw` nest normally, with the same indentation as
    /// `begin_group` and `end_group`. Strokes inside a transformed group scale with it,
    /// following SVG semantics.
    ///
    /// A `ClipId` from another canvas is out of range here: the `clip-path` attribute is
    /// skipped and the group is drawn without clipping. An out-of-range id never panics.
    pub fn group<F>(&mut self, transform: Option<Transform>, clip: Option<ClipId>, draw: F)
    where
        F: FnOnce(&mut Canvas),
    {
        let clip_index = clip.map(|id| id.0).filter(|index| *index < self.clips.len());
        let mut depth_added = 0;
        if let Some(index) = clip_index {
            self.push(format!("<g clip-path=\"url(#clip{index})\">"));
            self.group_depth += 1;
            depth_added += 1;
        }
        if let Some(transform) = transform {
            self.push(format!("<g transform=\"{}\">", transform.attribute()));
            self.group_depth += 1;
            depth_added += 1;
        }
        if depth_added == 0 {
            self.begin_group(None);
            depth_added = 1;
        }
        draw(self);
        for _ in 0..depth_added {
            self.end_group();
        }
    }

    /// Returns the finished SVG document and consumes the canvas.
    ///
    /// Groups left open are closed here. The result ends with a newline and is
    /// byte-identical for identical canvases.
    pub fn finish(self) -> String {
        self.render()
    }

    /// Writes the same bytes that `finish` returns to `path`.
    ///
    /// The parent directory must already exist.
    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        std::fs::write(path, self.render())
    }

    fn push(&mut self, element: String) {
        let mut line = indent(self.group_depth);
        line.push_str(&element);
        self.parts.push(line);
    }

    fn render(&self) -> String {
        let width = fmt_number(self.width_px);
        let height = fmt_number(self.height_px);
        let mut out = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" height=\"{height}\">\n");
        if !self.clips.is_empty() {
            out.push_str("<defs>\n");
            for (index, definition) in self.clips.iter().enumerate() {
                out.push_str(&format!("  <clipPath id=\"clip{index}\">{definition}</clipPath>\n"));
            }
            out.push_str("</defs>\n");
        }
        for part in &self.parts {
            out.push_str(part);
            out.push('\n');
        }
        for level in (0..self.group_depth).rev() {
            out.push_str(&indent(level));
            out.push_str("</g>\n");
        }
        out.push_str("</svg>\n");
        out
    }
}

fn page_dimension(value: f64) -> f64 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        0.0
    }
}

fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

fn indent(level: usize) -> String {
    "  ".repeat(level)
}

fn all_finite(values: &[f64]) -> bool {
    values.iter().all(|value| value.is_finite())
}

fn points_finite(pts: &[Pt]) -> bool {
    pts.iter().all(|point| point[0].is_finite() && point[1].is_finite())
}

fn stroke_valid(stroke: &Stroke) -> bool {
    if !stroke.width.is_finite() || stroke.width < 0.0 {
        return false;
    }
    match stroke.dash {
        None => true,
        Some((on, off)) => on.is_finite() && off.is_finite() && on >= 0.0 && off >= 0.0,
    }
}

/// Formats a finite number for an SVG attribute.
///
/// The value is rounded to three decimals, trailing zeros are removed, and negative
/// zero is written as `0`. A non-finite value is clamped to zero defensively; public
/// drawing methods reject non-finite input before they reach this function.
pub(crate) fn fmt_number(value: f64) -> String {
    debug_assert!(value.is_finite(), "SVG numeric attributes must be finite");
    let value = if value.is_finite() { value } else { 0.0 };
    let mut text = format!("{value:.3}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    if text == "-0" {
        "0".to_string()
    } else {
        text
    }
}

fn fmt_point(point: Pt) -> String {
    let x = fmt_number(point[0]);
    let y = fmt_number(point[1]);
    format!("{x},{y}")
}

fn fmt_points(pts: &[Pt]) -> String {
    pts.iter().map(|point| fmt_point(*point)).collect::<Vec<String>>().join(" ")
}

fn stroke_attributes(stroke: &Stroke) -> String {
    let mut attributes = format!(" stroke=\"{}\" stroke-width=\"{}\"", stroke.color.to_hex(), fmt_number(stroke.width));
    if let Some((on, off)) = stroke.dash {
        attributes.push_str(&format!(" stroke-dasharray=\"{} {}\"", fmt_number(on), fmt_number(off)));
    }
    attributes.push_str(" stroke-linecap=\"round\" stroke-linejoin=\"round\"");
    attributes
}

fn fill_attribute(fill: Option<Color>) -> String {
    match fill {
        Some(color) => format!(" fill=\"{}\"", color.to_hex()),
        None => " fill=\"none\"".to_string(),
    }
}

/// Escapes XML special characters for element text and attribute values.
pub(crate) fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 50\" width=\"100\" height=\"50\">\n";

    fn svg_with(parts: &[&str]) -> String {
        let mut out = String::from(HEADER);
        for part in parts {
            out.push_str(part);
            out.push('\n');
        }
        out.push_str("</svg>\n");
        out
    }

    fn svg_with_defs(definitions: &[&str], parts: &[&str]) -> String {
        let mut out = String::from(HEADER);
        out.push_str("<defs>\n");
        for definition in definitions {
            out.push_str("  ");
            out.push_str(definition);
            out.push('\n');
        }
        out.push_str("</defs>\n");
        for part in parts {
            out.push_str(part);
            out.push('\n');
        }
        out.push_str("</svg>\n");
        out
    }

    #[test]
    fn line_writes_the_exact_element() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.line([0.0, 0.0], [100.0, 50.0], &Stroke::medium());
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<line x1=\"0\" y1=\"0\" x2=\"100\" y2=\"50\" stroke=\"#000000\" stroke-width=\"0.93\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />"
            ])
        );
    }

    #[test]
    fn dashed_stroke_writes_the_dash_array() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.line([0.0, 0.0], [1.5, 2.25], &Stroke::dashed());
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<line x1=\"0\" y1=\"0\" x2=\"1.5\" y2=\"2.25\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-dasharray=\"4 3\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />"
            ])
        );
    }

    #[test]
    fn polyline_writes_the_exact_element() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.polyline(&[[0.0, 0.0], [3.5, 4.25], [10.0, 0.0]], &Stroke::hairline());
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<polyline points=\"0,0 3.5,4.25 10,0\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />"
            ])
        );
    }

    #[test]
    fn polygon_writes_the_exact_element_and_fill() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.polygon(&[[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]], &Stroke::heavy(), Some(Color::WHITE));
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<polygon points=\"0,0 10,0 0,10\" stroke=\"#000000\" stroke-width=\"1.33\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"#ffffff\" />"
            ])
        );
    }

    #[test]
    fn path_writes_the_exact_element() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.path("M 0 0 L 10 10", &Stroke::hairline(), Some(Color::BLACK));
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<path d=\"M 0 0 L 10 10\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"#000000\" />"
            ])
        );
    }

    #[test]
    fn rect_writes_the_exact_element() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.rect(1.0, 2.5, 10.0, 20.0, &Stroke::medium(), None);
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<rect x=\"1\" y=\"2.5\" width=\"10\" height=\"20\" stroke=\"#000000\" stroke-width=\"0.93\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />"
            ])
        );
    }

    #[test]
    fn rounded_rect_clamps_radius_and_skips_invalid_inputs() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.rounded_rect(2.0, 4.0, 20.0, 10.0, 8.0, &Stroke::medium(), Some(Color::WHITE));
        canvas.rounded_rect(0.0, 0.0, 10.0, 10.0, 0.0, &Stroke::hairline(), None);
        canvas.rounded_rect(0.0, 0.0, 10.0, 10.0, -1.0, &Stroke::hairline(), None);
        canvas.rounded_rect(0.0, 0.0, 10.0, 10.0, f64::NAN, &Stroke::hairline(), None);
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<rect x=\"2\" y=\"4\" width=\"20\" height=\"10\" rx=\"5\" ry=\"5\" stroke=\"#000000\" stroke-width=\"0.93\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"#ffffff\" />",
                "<rect x=\"0\" y=\"0\" width=\"10\" height=\"10\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />",
            ])
        );
    }

    #[test]
    fn circle_writes_the_exact_element() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.circle([5.5, 6.25], 2.6, &Stroke::hairline(), None);
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<circle cx=\"5.5\" cy=\"6.25\" r=\"2.6\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />"
            ])
        );
    }

    #[test]
    fn text_escapes_xml_and_writes_the_exact_element() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.text("a & b < c > d \" e ' f", [1.0, 2.0], 10.7, Anchor::MiddleBaseline, Color::BLACK);
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<text x=\"1\" y=\"2\" font-family=\"Libertinus Serif\" font-size=\"10.7\" fill=\"#000000\" text-anchor=\"middle\" dominant-baseline=\"auto\">a &amp; b &lt; c &gt; d &quot; e &apos; f</text>"
            ])
        );
    }

    #[test]
    fn anchors_map_to_both_axes() {
        let cases = [
            (Anchor::StartBaseline, "start", "auto"),
            (Anchor::MiddleBaseline, "middle", "auto"),
            (Anchor::EndBaseline, "end", "auto"),
            (Anchor::StartTop, "start", "hanging"),
            (Anchor::MiddleTop, "middle", "hanging"),
            (Anchor::EndTop, "end", "hanging"),
            (Anchor::StartBottom, "start", "text-after-edge"),
            (Anchor::MiddleBottom, "middle", "text-after-edge"),
            (Anchor::EndBottom, "end", "text-after-edge"),
        ];
        for (anchor, horizontal, vertical) in cases {
            let mut canvas = Canvas::new(100.0, 50.0);
            canvas.text("x", [0.0, 0.0], 10.7, anchor, Color::BLACK);
            let expected = format!(
                "<text x=\"0\" y=\"0\" font-family=\"Libertinus Serif\" font-size=\"10.7\" fill=\"#000000\" text-anchor=\"{horizontal}\" dominant-baseline=\"{vertical}\">x</text>"
            );
            assert_eq!(canvas.finish(), svg_with(&[expected.as_str()]));
        }
    }

    fn fixture_label(width_px: f64, height_px: f64, depth_px: f64) -> Label {
        Label {
            fragment: "<text x=\"0\" y=\"0\">x</text>".to_string(),
            width_px,
            height_px,
            depth_px,
        }
    }

    #[test]
    fn top_anchors_place_the_top_edge_on_the_anchor() {
        let label = fixture_label(10.0, 8.0, 2.0);
        assert_eq!(label.height_px, 8.0);
        assert_eq!(label.depth_px, 2.0);
        let cases = [(Anchor::StartTop, 100.0), (Anchor::MiddleTop, 95.0), (Anchor::EndTop, 90.0)];
        for (anchor, x) in cases {
            let mut canvas = Canvas::new(200.0, 200.0);
            canvas.label(&label, [100.0, 120.0], anchor);
            let svg = canvas.finish();
            let expected = format!("translate({} {})", fmt_number(x), fmt_number(120.0 + label.height_px));
            assert!(svg.contains(&expected), "missing {expected:?} in {svg}");
        }
    }

    #[test]
    fn baseline_anchors_place_the_origin_on_the_anchor() {
        let label = fixture_label(10.0, 8.0, 2.0);
        let cases = [
            (Anchor::StartBaseline, 100.0),
            (Anchor::MiddleBaseline, 95.0),
            (Anchor::EndBaseline, 90.0),
        ];
        for (anchor, x) in cases {
            let mut canvas = Canvas::new(200.0, 200.0);
            canvas.label(&label, [100.0, 120.0], anchor);
            let svg = canvas.finish();
            let expected = format!("translate({} 120)", fmt_number(x));
            assert!(svg.contains(&expected), "missing {expected:?} in {svg}");
            assert!(svg.contains("<text x=\"0\" y=\"0\">x</text>"), "missing fragment in {svg}");
        }
    }

    #[test]
    fn bottom_anchors_place_the_bottom_edge_on_the_anchor() {
        let label = fixture_label(10.0, 8.0, 2.0);
        let cases = [(Anchor::StartBottom, 100.0), (Anchor::MiddleBottom, 95.0), (Anchor::EndBottom, 90.0)];
        for (anchor, x) in cases {
            let mut canvas = Canvas::new(200.0, 200.0);
            canvas.label(&label, [100.0, 120.0], anchor);
            let svg = canvas.finish();
            let expected = format!("translate({} {})", fmt_number(x), fmt_number(120.0 - label.depth_px));
            assert!(svg.contains(&expected), "missing {expected:?} in {svg}");
        }
    }

    #[test]
    fn empty_or_non_finite_labels_are_skipped() {
        let mut empty = fixture_label(10.0, 8.0, 2.0);
        empty.fragment.clear();
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.label(&empty, [10.0, 10.0], Anchor::StartBaseline);
        canvas.label(&fixture_label(f64::NAN, 8.0, 2.0), [10.0, 10.0], Anchor::StartBaseline);
        canvas.label(&fixture_label(10.0, f64::INFINITY, 2.0), [10.0, 10.0], Anchor::StartBaseline);
        canvas.label(&fixture_label(10.0, 8.0, f64::NAN), [10.0, 10.0], Anchor::StartBaseline);
        canvas.label(&fixture_label(10.0, 8.0, 2.0), [f64::NAN, 10.0], Anchor::StartBaseline);
        let svg = canvas.finish();
        assert_eq!(svg, svg_with(&[]));
    }

    #[test]
    fn groups_nest_elements() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.begin_group(Some("outer"));
        canvas.begin_group(None);
        canvas.line([0.0, 0.0], [1.0, 1.0], &Stroke::hairline());
        canvas.end_group();
        canvas.end_group();
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<g id=\"outer\">",
                "  <g>",
                "    <line x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />",
                "  </g>",
                "</g>",
            ])
        );
    }

    #[test]
    fn group_identifiers_are_escaped() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.begin_group(Some("a&b"));
        canvas.end_group();
        assert_eq!(canvas.finish(), svg_with(&["<g id=\"a&amp;b\">", "</g>"]));
    }

    #[test]
    fn unbalanced_groups_do_not_panic() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.end_group();
        canvas.begin_group(Some("open"));
        canvas.line([0.0, 0.0], [1.0, 1.0], &Stroke::hairline());
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<g id=\"open\">",
                "  <line x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />",
                "</g>",
            ])
        );
    }

    #[test]
    fn transform_forms_write_translate_and_scale_in_order() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.group(Some(Transform::translate(1.5, -2.0)), None, |_| {});
        canvas.group(Some(Transform::scale(3.0)), None, |_| {});
        assert_eq!(
            canvas.finish(),
            svg_with(&["<g transform=\"translate(1.5,-2)\">", "</g>", "<g transform=\"scale(3)\">", "</g>",])
        );
    }

    #[test]
    fn group_writes_translate_then_scale_and_nests_contents() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.group(Some(Transform::translate_scale(10.0, 20.0, 2.0)), None, |canvas| {
            canvas.line([0.0, 0.0], [1.0, 1.0], &Stroke::hairline());
        });
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<g transform=\"translate(10,20) scale(2)\">",
                "  <line x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />",
                "</g>",
            ])
        );
    }

    #[test]
    fn group_writes_a_plain_rotation_and_nests_contents() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.group(Some(Transform::rotate(30.0, 10.0, 20.0)), None, |canvas| {
            canvas.line([0.0, 0.0], [1.0, 1.0], &Stroke::hairline());
        });
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<g transform=\"rotate(30 10 20)\">",
                "  <line x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />",
                "</g>",
            ])
        );
    }

    #[test]
    fn group_writes_translate_then_rotate_then_scale_in_order() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.group(Some(Transform::translate_rotate_scale(10.0, 20.0, 45.0, 5.0, 6.0, 2.0)), None, |canvas| {
            canvas.line([0.0, 0.0], [1.0, 1.0], &Stroke::hairline());
        });
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<g transform=\"translate(10,20) rotate(45 5 6) scale(2)\">",
                "  <line x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />",
                "</g>",
            ])
        );
    }

    #[test]
    fn rotated_text_sits_inside_the_group() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.group(Some(Transform::rotate(90.0, 50.0, 25.0)), None, |canvas| {
            canvas.text("hi", [1.0, 2.0], 10.7, Anchor::StartBaseline, Color::BLACK);
        });
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<g transform=\"rotate(90 50 25)\">",
                "  <text x=\"1\" y=\"2\" font-family=\"Libertinus Serif\" font-size=\"10.7\" fill=\"#000000\" text-anchor=\"start\" dominant-baseline=\"auto\">hi</text>",
                "</g>",
            ])
        );
    }

    #[test]
    fn identical_rotated_groups_finish_byte_identically() {
        fn draw() -> String {
            let mut canvas = Canvas::new(100.0, 50.0);
            canvas.group(
                Some(Transform::translate_rotate_scale(10.0, 20.0, -30.0, 5.0, 6.0, 2.0)),
                None,
                |canvas| {
                    canvas.text("label", [1.0, 2.0], 10.7, Anchor::StartBaseline, Color::BLACK);
                },
            );
            canvas.finish()
        }
        assert_eq!(draw(), draw());
    }

    #[test]
    fn non_finite_rotation_values_are_clamped_to_zero() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.group(Some(Transform::rotate(f64::NAN, f64::INFINITY, 0.0)), None, |_| {});
        assert_eq!(canvas.finish(), svg_with(&["<g transform=\"rotate(0 0 0)\">", "</g>"]));
    }

    #[test]
    fn clip_circle_wraps_the_transform_group() {
        let mut canvas = Canvas::new(100.0, 50.0);
        let clip = canvas.clip_circle([50.0, 25.0], 10.0);
        canvas.group(Some(Transform::translate_scale(5.0, 6.0, 2.0)), Some(clip), |canvas| {
            canvas.circle([0.0, 0.0], 1.0, &Stroke::hairline(), None);
        });
        assert_eq!(
            canvas.finish(),
            svg_with_defs(
                &["<clipPath id=\"clip0\"><circle cx=\"50\" cy=\"25\" r=\"10\" /></clipPath>"],
                &[
                    "<g clip-path=\"url(#clip0)\">",
                    "  <g transform=\"translate(5,6) scale(2)\">",
                    "    <circle cx=\"0\" cy=\"0\" r=\"1\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />",
                    "  </g>",
                    "</g>",
                ],
            )
        );
    }

    #[test]
    fn clip_rect_normalizes_the_corners() {
        let mut canvas = Canvas::new(100.0, 50.0);
        let clip = canvas.clip_rect(80.0, 40.0, 20.0, 10.0);
        canvas.group(None, Some(clip), |canvas| {
            canvas.rect(20.0, 10.0, 60.0, 30.0, &Stroke::hairline(), None);
        });
        assert_eq!(
            canvas.finish(),
            svg_with_defs(
                &["<clipPath id=\"clip0\"><rect x=\"20\" y=\"10\" width=\"60\" height=\"30\" /></clipPath>"],
                &[
                    "<g clip-path=\"url(#clip0)\">",
                    "  <rect x=\"20\" y=\"10\" width=\"60\" height=\"30\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />",
                    "</g>",
                ],
            )
        );
    }

    #[test]
    fn two_clips_keep_creation_order() {
        let mut canvas = Canvas::new(100.0, 50.0);
        let first = canvas.clip_circle([10.0, 20.0], 5.0);
        let second = canvas.clip_rect(0.0, 0.0, 30.0, 40.0);
        canvas.group(None, Some(first), |_| {});
        canvas.group(None, Some(second), |_| {});
        assert_eq!(
            canvas.finish(),
            svg_with_defs(
                &[
                    "<clipPath id=\"clip0\"><circle cx=\"10\" cy=\"20\" r=\"5\" /></clipPath>",
                    "<clipPath id=\"clip1\"><rect x=\"0\" y=\"0\" width=\"30\" height=\"40\" /></clipPath>",
                ],
                &["<g clip-path=\"url(#clip0)\">", "</g>", "<g clip-path=\"url(#clip1)\">", "</g>",],
            )
        );
    }

    #[test]
    fn groups_nest_with_correct_indentation_and_closing_order() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.group(Some(Transform::translate(1.0, 2.0)), None, |canvas| {
            canvas.group(Some(Transform::scale(2.0)), None, |canvas| {
                canvas.line([0.0, 0.0], [1.0, 1.0], &Stroke::hairline());
            });
        });
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<g transform=\"translate(1,2)\">",
                "  <g transform=\"scale(2)\">",
                "    <line x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />",
                "  </g>",
                "</g>",
            ])
        );
    }

    #[test]
    fn foreign_clip_ids_are_skipped_without_panicking() {
        let mut source = Canvas::new(100.0, 50.0);
        let foreign = source.clip_circle([0.0, 0.0], 1.0);
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.group(Some(Transform::scale(1.0)), Some(foreign), |canvas| {
            canvas.line([0.0, 0.0], [1.0, 1.0], &Stroke::hairline());
        });
        let out = canvas.finish();
        assert_eq!(
            out,
            svg_with(&[
                "<g transform=\"scale(1)\">",
                "  <line x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />",
                "</g>",
            ])
        );
        assert!(!out.contains("clip-path"));
    }

    #[test]
    fn non_finite_clip_values_are_clamped_to_zero() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.clip_circle([f64::NAN, 3.0], -2.0);
        canvas.clip_rect(f64::INFINITY, f64::NAN, 2.0, -1.0);
        assert_eq!(
            canvas.finish(),
            svg_with_defs(
                &[
                    "<clipPath id=\"clip0\"><circle cx=\"0\" cy=\"3\" r=\"0\" /></clipPath>",
                    "<clipPath id=\"clip1\"><rect x=\"0\" y=\"-1\" width=\"2\" height=\"1\" /></clipPath>",
                ],
                &[],
            )
        );
    }

    #[test]
    fn identical_clipped_groups_finish_byte_identically() {
        fn draw() -> String {
            let mut canvas = Canvas::new(100.0, 50.0);
            let clip = canvas.clip_circle([50.0, 25.0], 10.0);
            canvas.group(Some(Transform::translate_scale(50.0, 25.0, 2.0)), Some(clip), |canvas| {
                canvas.circle([0.0, 0.0], 1.0, &Stroke::hairline(), None);
            });
            canvas.finish()
        }
        assert_eq!(draw(), draw());
    }

    #[test]
    fn non_finite_coordinates_are_skipped() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.line([f64::NAN, 0.0], [1.0, 1.0], &Stroke::hairline());
        canvas.polyline(&[[0.0, 0.0], [f64::INFINITY, 1.0]], &Stroke::hairline());
        canvas.polygon(&[[0.0, 0.0], [1.0, 0.0], [f64::NEG_INFINITY, 1.0]], &Stroke::hairline(), None);
        canvas.circle([0.0, 0.0], f64::NAN, &Stroke::hairline(), None);
        canvas.rect(f64::NAN, 0.0, 1.0, 1.0, &Stroke::hairline(), None);
        canvas.text("x", [0.0, f64::NAN], 10.7, Anchor::StartBaseline, Color::BLACK);
        let out = canvas.finish();
        assert_eq!(out, svg_with(&[]));
        assert!(!out.contains("NaN"));
        assert!(!out.contains("inf"));
    }

    #[test]
    fn non_finite_page_size_is_clamped() {
        let canvas = Canvas::new(f64::NAN, f64::INFINITY);
        assert_eq!(
            canvas.finish(),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 0 0\" width=\"0\" height=\"0\">\n</svg>\n"
        );
    }

    #[test]
    fn numbers_trim_zeros_and_avoid_negative_zero() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.line([1.0, -0.0], [1.23456, 2.5], &Stroke::hairline());
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<line x1=\"1\" y1=\"0\" x2=\"1.235\" y2=\"2.5\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />"
            ])
        );
    }

    #[test]
    fn identical_canvases_finish_byte_identically() {
        fn draw() -> Canvas {
            let mut canvas = Canvas::new(100.0, 50.0);
            canvas.begin_group(Some("sample"));
            canvas.line([0.0, 0.0], [10.0, 5.0], &Stroke::medium());
            canvas.circle([5.0, 5.0], 2.6, &Stroke::hairline(), None);
            canvas.text("label", [1.0, 2.0], 10.7, Anchor::StartBaseline, Color::BLACK);
            canvas.end_group();
            canvas
        }
        assert_eq!(draw().finish(), draw().finish());
    }

    #[test]
    fn invalid_strokes_empty_paths_and_negative_sizes_are_skipped() {
        let nan_width = Stroke::hairline().with_width(f64::NAN);
        let neg_width = Stroke::hairline().with_width(-0.5);
        let nan_dash = Stroke::hairline().with_dash(f64::NAN, 2.0);
        let neg_dash = Stroke::hairline().with_dash(2.0, -1.0);
        let zero_width = Stroke::hairline().with_width(0.0);

        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.line([0.0, 0.0], [10.0, 10.0], &nan_width);
        canvas.line([0.0, 0.0], [10.0, 10.0], &neg_width);
        canvas.line([0.0, 0.0], [10.0, 10.0], &nan_dash);
        canvas.line([0.0, 0.0], [10.0, 10.0], &neg_dash);
        canvas.polyline(&[[0.0, 0.0], [1.0, 1.0]], &nan_width);
        canvas.polygon(&[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]], &neg_width, None);
        canvas.path("", &Stroke::hairline(), None);
        canvas.path("M 0 0 L 1 1", &nan_width, None);
        canvas.rect(0.0, 0.0, -5.0, 10.0, &Stroke::hairline(), None);
        canvas.rect(0.0, 0.0, 10.0, -5.0, &Stroke::hairline(), None);
        canvas.circle([5.0, 5.0], 2.0, &nan_dash, None);
        canvas.text("x", [0.0, 0.0], 0.0, Anchor::StartBaseline, Color::BLACK);
        canvas.text("x", [0.0, 0.0], -5.0, Anchor::StartBaseline, Color::BLACK);
        canvas.group(None, None, |inner| {
            inner.circle([5.0, 5.0], 2.0, &zero_width, Some(Color::BLACK));
        });
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<g>",
                "  <circle cx=\"5\" cy=\"5\" r=\"2\" stroke=\"#000000\" stroke-width=\"0\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"#000000\" />",
                "</g>",
            ])
        );
    }

    #[test]
    fn save_writes_the_same_bytes_as_finish() {
        let mut canvas = Canvas::new(40.0, 20.0);
        canvas.line([0.0, 0.0], [40.0, 20.0], &Stroke::hairline());
        let path = std::env::temp_dir().join(format!("figsvg-save-test-{}.svg", std::process::id()));
        canvas.save(&path).expect("temp file must write");
        let saved = std::fs::read_to_string(&path).expect("temp file must read");
        let _ = std::fs::remove_file(&path);
        assert_eq!(saved, canvas.finish());
    }
}
