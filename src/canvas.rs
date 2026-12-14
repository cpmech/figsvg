//! A deterministic SVG canvas: page setup, primitives, paths, markers, text, groups, and file output.
//!
//! The canvas emits a standalone SVG document with an opaque white background rectangle by
//! default (`Some(Color::WHITE)`), which can be changed or cleared to transparent via
//! [`Canvas::set_background`]. Presentation attributes are
//! written on every element rather than inherited from the root, which keeps each fragment
//! self-contained.
//!
//! Numeric attributes are rounded to three decimal places with trailing zeros removed.
//! A non-finite coordinate (`NaN` or an infinity) causes the whole primitive to be skipped,
//! in both debug and release builds, so the output never contains `NaN` or `inf`.

use crate::geom::Pt;
use crate::math::render_rich_text;
use crate::style::{Color, Fill, LineStyle, Marker, MarkerStyle, Stroke, SYMMETRY_DASH};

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
    pub(crate) fn horizontal(self) -> &'static str {
        match self {
            Self::StartBaseline | Self::StartTop | Self::StartBottom => "start",
            Self::MiddleBaseline | Self::MiddleTop | Self::MiddleBottom => "middle",
            Self::EndBaseline | Self::EndTop | Self::EndBottom => "end",
        }
    }

    pub(crate) fn vertical(self) -> &'static str {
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
/// in that order and separated by spaces; each function is present only when set.
/// Non-finite values are clamped to zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    translate: Option<(f64, f64)>,
    rotate: Option<(f64, f64, f64)>,
    scale: Option<f64>,
}

impl Transform {
    /// Creates a translation by `(dx, dy)`.
    pub fn translate(dx: f64, dy: f64) -> Self {
        Self {
            translate: Some((finite_or_zero(dx), finite_or_zero(dy))),
            rotate: None,
            scale: None,
        }
    }

    /// Creates a rotation by `deg` degrees about `(cx, cy)`.
    pub fn rotate(deg: f64, cx: f64, cy: f64) -> Self {
        Self {
            translate: None,
            rotate: Some((finite_or_zero(deg), finite_or_zero(cx), finite_or_zero(cy))),
            scale: None,
        }
    }

    /// Creates a uniform scale by `s`.
    pub fn scale(s: f64) -> Self {
        Self {
            translate: None,
            rotate: None,
            scale: Some(finite_or_zero(s)),
        }
    }

    /// Creates a translation by `(dx, dy)` followed by a uniform scale by `s`.
    pub fn translate_scale(dx: f64, dy: f64, s: f64) -> Self {
        Self {
            translate: Some((finite_or_zero(dx), finite_or_zero(dy))),
            rotate: None,
            scale: Some(finite_or_zero(s)),
        }
    }

    /// Creates a translation by `(dx, dy)`, then a rotation by `deg` degrees about
    /// `(cx, cy)`, then a uniform scale by `s`.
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

/// A typed, finite-checked builder for SVG `<path d="...">` data.
///
/// Supports straight segments, quadratic and cubic Bezier curves, elliptical arcs, and
/// closed subpaths. Commands with any non-finite coordinate are skipped.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PathBuilder {
    commands: Vec<String>,
}

impl PathBuilder {
    /// Creates an empty path builder.
    pub fn new() -> Self {
        Self { commands: Vec::new() }
    }

    /// Moves the pen to `p` (`M x y`).
    pub fn move_to(&mut self, p: Pt) -> &mut Self {
        if all_finite(&[p[0], p[1]]) {
            self.commands.push(format!("M {} {}", fmt_number(p[0]), fmt_number(p[1])));
        }
        self
    }

    /// Draws a straight segment to `p` (`L x y`); ignored if no initial `move_to` was recorded.
    pub fn line_to(&mut self, p: Pt) -> &mut Self {
        if !self.commands.is_empty() && all_finite(&[p[0], p[1]]) {
            self.commands.push(format!("L {} {}", fmt_number(p[0]), fmt_number(p[1])));
        }
        self
    }

    /// Draws a quadratic Bezier curve with control point `ctrl` to `to` (`Q cx cy x y`).
    pub fn quad_to(&mut self, ctrl: Pt, to: Pt) -> &mut Self {
        if !self.commands.is_empty() && all_finite(&[ctrl[0], ctrl[1], to[0], to[1]]) {
            self.commands.push(format!(
                "Q {} {} {} {}",
                fmt_number(ctrl[0]),
                fmt_number(ctrl[1]),
                fmt_number(to[0]),
                fmt_number(to[1])
            ));
        }
        self
    }

    /// Draws a cubic Bezier curve with control points `c1`, `c2` to `to` (`C c1x c1y c2x c2y x y`).
    pub fn cubic_to(&mut self, c1: Pt, c2: Pt, to: Pt) -> &mut Self {
        if !self.commands.is_empty() && all_finite(&[c1[0], c1[1], c2[0], c2[1], to[0], to[1]]) {
            self.commands.push(format!(
                "C {} {} {} {} {} {}",
                fmt_number(c1[0]),
                fmt_number(c1[1]),
                fmt_number(c2[0]),
                fmt_number(c2[1]),
                fmt_number(to[0]),
                fmt_number(to[1])
            ));
        }
        self
    }

    /// Draws an elliptical arc to `to` (`A rx ry x_rot large_arc sweep x y`).
    pub fn arc_to(&mut self, rx: f64, ry: f64, x_rot_deg: f64, large_arc: bool, sweep: bool, to: Pt) -> &mut Self {
        if !self.commands.is_empty() && all_finite(&[rx, ry, x_rot_deg, to[0], to[1]]) && rx >= 0.0 && ry >= 0.0 {
            self.commands.push(format!(
                "A {} {} {} {} {} {} {}",
                fmt_number(rx),
                fmt_number(ry),
                fmt_number(x_rot_deg),
                u8::from(large_arc),
                u8::from(sweep),
                fmt_number(to[0]),
                fmt_number(to[1])
            ));
        }
        self
    }

    /// Closes the current subpath (`Z`); ignored if no initial `move_to` was recorded.
    pub fn close(&mut self) -> &mut Self {
        if !self.commands.is_empty() {
            self.commands.push("Z".to_string());
        }
        self
    }

    /// Returns `true` when no valid commands have been recorded.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Returns the formatted SVG `d` string.
    pub fn finish(&self) -> String {
        self.commands.join(" ")
    }
}

/// An SVG page that accumulates drawing commands (opaque white background by default).
///
/// Elements are stored in insertion order, so two canvases built from the same commands
/// produce byte-identical documents. Extra `end_group` calls are ignored; groups left open
/// are closed by `finish`.
pub struct Canvas {
    width_px: f64,
    height_px: f64,
    background: Option<Color>,
    parts: Vec<String>,
    clips: Vec<String>,
    group_depth: usize,
}

impl Canvas {
    /// Creates an SVG page of the given size with view box `0 0 width height` and an opaque white background.
    ///
    /// Non-finite or negative sizes are clamped to zero. Call [`Canvas::set_background`] with
    /// `None` for a transparent background.
    pub fn new(width_px: f64, height_px: f64) -> Self {
        Self {
            width_px: page_dimension(width_px),
            height_px: page_dimension(height_px),
            background: Some(Color::WHITE),
            parts: Vec::new(),
            clips: Vec::new(),
            group_depth: 0,
        }
    }

    /// Returns the page width in pixels.
    pub const fn width_px(&self) -> f64 {
        self.width_px
    }

    /// Returns the page height in pixels.
    pub const fn height_px(&self) -> f64 {
        self.height_px
    }

    /// Sets an optional opaque page background color painted behind all elements.
    ///
    /// By default the page has a solid white background (`Some(Color::WHITE)`). Pass `None` for a
    /// transparent background.
    pub fn set_background(&mut self, color: Option<Color>) -> &mut Self {
        self.background = color;
        self
    }

    /// Draws a straight segment from `a` to `b`.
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
    pub fn polygon(&mut self, pts: &[Pt], stroke: &Stroke, fill: Option<Fill>) {
        if pts.len() < 3 || !points_finite(pts) || !stroke_valid(stroke) || !fill_valid(fill) {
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
    pub fn path(&mut self, d: &str, stroke: &Stroke, fill: Option<Fill>) {
        if d.is_empty() || !stroke_valid(stroke) || !fill_valid(fill) {
            return;
        }
        let element = format!("<path d=\"{}\"{}{} />", escape(d), stroke_attributes(stroke), fill_attribute(fill));
        self.push(element);
    }

    /// Draws a path constructed with [`PathBuilder`], optionally filled.
    pub fn draw_path(&mut self, builder: &PathBuilder, stroke: &Stroke, fill: Option<Fill>) {
        let d = builder.finish();
        self.path(&d, stroke, fill);
    }

    /// Draws an axis-aligned rectangle with its top-left corner at `(x, y)`.
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, stroke: &Stroke, fill: Option<Fill>) {
        if !all_finite(&[x, y, w, h]) || w < 0.0 || h < 0.0 || !stroke_valid(stroke) || !fill_valid(fill) {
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
    /// rectangle without `rx`/`ry` attributes.
    pub fn rounded_rect(&mut self, x: f64, y: f64, w: f64, h: f64, radius: f64, stroke: &Stroke, fill: Option<Fill>) {
        if !all_finite(&[x, y, w, h, radius]) || w < 0.0 || h < 0.0 || radius < 0.0 || !stroke_valid(stroke) || !fill_valid(fill) {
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
    pub fn circle(&mut self, c: Pt, r: f64, stroke: &Stroke, fill: Option<Fill>) {
        if !all_finite(&[c[0], c[1], r]) || r < 0.0 || !stroke_valid(stroke) || !fill_valid(fill) {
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

    /// Draws an axis-aligned ellipse centered at `c` with radii `rx` and `ry`.
    pub fn ellipse(&mut self, c: Pt, rx: f64, ry: f64, stroke: &Stroke, fill: Option<Fill>) {
        if !all_finite(&[c[0], c[1], rx, ry]) || rx < 0.0 || ry < 0.0 || !stroke_valid(stroke) || !fill_valid(fill) {
            return;
        }
        let element = format!(
            "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\"{}{} />",
            fmt_number(c[0]),
            fmt_number(c[1]),
            fmt_number(rx),
            fmt_number(ry),
            stroke_attributes(stroke),
            fill_attribute(fill)
        );
        self.push(element);
    }

    /// Draws a circular arc centered at `c` with `radius` from `start_deg` to `end_deg`.
    ///
    /// Angles are measured clockwise in degrees from the positive `x` axis (standard SVG
    /// coordinates). Spans of 360 degrees or more draw a full circle.
    pub fn arc(&mut self, c: Pt, radius: f64, start_deg: f64, end_deg: f64, stroke: &Stroke) {
        if !all_finite(&[c[0], c[1], radius, start_deg, end_deg]) || radius <= 0.0 || !stroke_valid(stroke) {
            return;
        }
        let span = end_deg - start_deg;
        if span.abs() >= 360.0 {
            self.circle(c, radius, stroke, None);
            return;
        }
        if span == 0.0 {
            return;
        }
        let a0 = start_deg.to_radians();
        let a1 = end_deg.to_radians();
        let p0 = [c[0] + radius * a0.cos(), c[1] + radius * a0.sin()];
        let p1 = [c[0] + radius * a1.cos(), c[1] + radius * a1.sin()];
        let large_arc = span.abs() > 180.0;
        if large_arc && fmt_number(p0[0]) == fmt_number(p1[0]) && fmt_number(p0[1]) == fmt_number(p1[1]) {
            self.circle(c, radius, stroke, None);
            return;
        }
        let sweep = span > 0.0;
        let mut pb = PathBuilder::new();
        pb.move_to(p0).arc_to(radius, radius, 0.0, large_arc, sweep, p1);
        self.draw_path(&pb, stroke, None);
    }

    /// Draws a point marker centered at `at` with the given [`MarkerStyle`].
    pub fn marker(&mut self, at: Pt, style: &MarkerStyle) {
        if matches!(style.shape, Marker::None) || !all_finite(&[at[0], at[1], style.size_px]) || style.size_px <= 0.0 {
            return;
        }
        let r = style.size_px * 0.5;
        let [cx, cy] = at;
        match style.shape {
            Marker::None => {}
            Marker::Circle => self.circle(at, r, &style.stroke, style.fill),
            Marker::Square => self.rect(cx - r, cy - r, style.size_px, style.size_px, &style.stroke, style.fill),
            Marker::TriangleUp => {
                let pts = [[cx, cy - r * 1.15], [cx - r, cy + r * 0.78], [cx + r, cy + r * 0.78]];
                self.polygon(&pts, &style.stroke, style.fill);
            }
            Marker::TriangleDown => {
                let pts = [[cx, cy + r * 1.15], [cx - r, cy - r * 0.78], [cx + r, cy - r * 0.78]];
                self.polygon(&pts, &style.stroke, style.fill);
            }
            Marker::Diamond => {
                let pts = [[cx, cy - r * 1.15], [cx + r, cy], [cx, cy + r * 1.15], [cx - r, cy]];
                self.polygon(&pts, &style.stroke, style.fill);
            }
            Marker::Cross => {
                let d = r * 0.85;
                self.line([cx - d, cy - d], [cx + d, cy + d], &style.stroke);
                self.line([cx - d, cy + d], [cx + d, cy - d], &style.stroke);
            }
            Marker::FilledCross => {
                let l = r * 1.15;
                let t = r * 0.38;
                let c = std::f64::consts::FRAC_1_SQRT_2;
                let raw = [
                    [t, t],
                    [l, t],
                    [l, -t],
                    [t, -t],
                    [t, -l],
                    [-t, -l],
                    [-t, -t],
                    [-l, -t],
                    [-l, t],
                    [-t, t],
                    [-t, l],
                    [t, l],
                ];
                let mut pts = [[0.0; 2]; 12];
                for (dst, [px, py]) in pts.iter_mut().zip(raw) {
                    *dst = [cx + (px - py) * c, cy + (px + py) * c];
                }
                self.polygon(&pts, &style.stroke, style.fill);
            }
            Marker::Plus => {
                self.line([cx - r, cy], [cx + r, cy], &style.stroke);
                self.line([cx, cy - r], [cx, cy + r], &style.stroke);
            }
            Marker::Star => {
                let outer = r * 1.2;
                let inner = outer * 0.42;
                let mut pts = [[0.0; 2]; 10];
                for i in 0..10 {
                    let angle = -std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::PI / 5.0;
                    let rad = if i % 2 == 0 { outer } else { inner };
                    pts[i] = [cx + rad * angle.cos(), cy + rad * angle.sin()];
                }
                self.polygon(&pts, &style.stroke, style.fill);
            }
        }
    }

    /// Defines a circular clip path and returns its identifier.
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

    /// Draws plain text in Libertinus Serif, XML-escaped.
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

    /// Draws text in Libertinus Serif with automatic inline `$...$` math typesetting.
    ///
    /// Escaped `\$` writes a literal dollar sign. Plain strings without `$` produce the exact
    /// same `<text>` element as [`Canvas::text`]. Empty strings, non-finite coordinates, or
    /// non-positive `size_px` draw nothing.
    pub fn rich_text(&mut self, s: &str, at: Pt, size_px: f64, anchor: Anchor, color: Color) {
        if s.is_empty() || !all_finite(&[at[0], at[1], size_px]) || size_px <= 0.0 {
            return;
        }
        self.push(render_rich_text(s, at, size_px, anchor, color));
    }

    /// Draws rich text (supporting inline `$...$` math) rotated by `deg` degrees about `at`.
    pub fn rich_text_rotated(&mut self, s: &str, at: Pt, deg: f64, size_px: f64, anchor: Anchor, color: Color) {
        if s.is_empty() || !all_finite(&[at[0], at[1], deg, size_px]) || size_px <= 0.0 {
            return;
        }
        if deg == 0.0 {
            self.rich_text(s, at, size_px, anchor, color);
            return;
        }
        self.group(Some(Transform::rotate(deg, at[0], at[1])), None, |canvas| {
            canvas.rich_text(s, at, size_px, anchor, color);
        });
    }

    /// Places a label's fragment by its baseline at `at`.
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
    pub fn begin_group(&mut self, id: Option<&str>) {
        let tag = match id {
            Some(id) => format!("<g id=\"{}\">", escape(id)),
            None => "<g>".to_string(),
        };
        self.push(tag);
        self.group_depth += 1;
    }

    /// Closes the innermost open group by writing `</g>`.
    pub fn end_group(&mut self) {
        if self.group_depth == 0 {
            return;
        }
        self.group_depth -= 1;
        self.push("</g>".to_string());
    }

    /// Wraps a drawing callback in one or two nested `<g>` elements.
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
    pub fn finish(self) -> String {
        self.render()
    }

    /// Writes the same bytes that `finish` returns to `path`.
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
        if let Some(bg) = self.background {
            out.push_str(&format!(
                "<rect x=\"0\" y=\"0\" width=\"{width}\" height=\"{height}\" stroke=\"none\" fill=\"{}\" />\n",
                bg.to_hex()
            ));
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
    stroke.width.is_finite() && stroke.width >= 0.0 && stroke.opacity.is_finite() && (0.0..=1.0).contains(&stroke.opacity) && stroke.style.is_valid()
}

fn fill_valid(fill: Option<Fill>) -> bool {
    match fill {
        None => true,
        Some(f) => f.opacity.is_finite() && (0.0..=1.0).contains(&f.opacity),
    }
}

/// Formats a finite number for an SVG attribute.
///
/// The value is rounded to three decimals, trailing zeros are removed, and negative
/// zero is written as `0`.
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
    if stroke.width == 0.0 || stroke.opacity == 0.0 {
        return " stroke=\"none\"".to_string();
    }
    let mut attributes = format!(" stroke=\"{}\" stroke-width=\"{}\"", stroke.color.to_hex(), fmt_number(stroke.width));
    if stroke.opacity < 1.0 {
        attributes.push_str(&format!(" stroke-opacity=\"{}\"", fmt_number(stroke.opacity)));
    }
    match stroke.style {
        LineStyle::Solid => {}
        LineStyle::Dashed => {
            attributes.push_str(&format!(
                " stroke-dasharray=\"{} {}\"",
                fmt_number(SYMMETRY_DASH.0),
                fmt_number(SYMMETRY_DASH.1)
            ));
        }
        LineStyle::Dotted => {
            attributes.push_str(" stroke-dasharray=\"1.2 2.4\"");
        }
        LineStyle::DashDot => {
            attributes.push_str(" stroke-dasharray=\"5 2.5 1.2 2.5\"");
        }
        LineStyle::Pair(on, off) => {
            attributes.push_str(&format!(" stroke-dasharray=\"{} {}\"", fmt_number(on), fmt_number(off)));
        }
        LineStyle::Quad(a, b, c, d) => {
            attributes.push_str(&format!(
                " stroke-dasharray=\"{} {} {} {}\"",
                fmt_number(a),
                fmt_number(b),
                fmt_number(c),
                fmt_number(d)
            ));
        }
    }
    attributes.push_str(" stroke-linecap=\"round\" stroke-linejoin=\"round\"");
    attributes
}

fn fill_attribute(fill: Option<Fill>) -> String {
    match fill {
        Some(f) if f.opacity >= 1.0 => format!(" fill=\"{}\"", f.color.to_hex()),
        Some(f) if f.opacity > 0.0 => format!(" fill=\"{}\" fill-opacity=\"{}\"", f.color.to_hex(), fmt_number(f.opacity)),
        _ => " fill=\"none\"".to_string(),
    }
}

/// Escapes XML 1.0 special characters and strips XML-illegal control characters.
pub(crate) fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(ch),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::STEEL_BLUE;

    const HEADER: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 50\" width=\"100\" height=\"50\">\n";

    const BG: &str = "<rect x=\"0\" y=\"0\" width=\"100\" height=\"50\" stroke=\"none\" fill=\"#ffffff\" />\n";

    fn svg_with(parts: &[&str]) -> String {
        let mut out = String::from(HEADER);
        out.push_str(BG);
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
        out.push_str(BG);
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
    fn dashed_and_dotted_strokes_write_dash_arrays() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.line([0.0, 0.0], [1.5, 2.25], &Stroke::dashed());
        canvas.line([0.0, 10.0], [10.0, 10.0], &Stroke::medium().with_style(LineStyle::Dotted));
        canvas.line([0.0, 20.0], [10.0, 20.0], &Stroke::medium().with_style(LineStyle::DashDot));
        let svg = canvas.finish();
        assert!(svg.contains("stroke-dasharray=\"4 3\""));
        assert!(svg.contains("stroke-dasharray=\"1.2 2.4\""));
        assert!(svg.contains("stroke-dasharray=\"5 2.5 1.2 2.5\""));
    }

    #[test]
    fn polyline_and_polygon_with_alpha_write_expected_elements() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.polyline(&[[0.0, 0.0], [3.5, 4.25], [10.0, 0.0]], &Stroke::hairline());
        canvas.polygon(
            &[[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]],
            &Stroke::heavy().with_opacity(0.6),
            Some(STEEL_BLUE.fill_alpha(0.25)),
        );
        let svg = canvas.finish();
        assert!(svg.contains("<polyline points=\"0,0 3.5,4.25 10,0\""));
        assert!(svg.contains("stroke-opacity=\"0.6\""));
        assert!(svg.contains("fill=\"#2f6f9f\" fill-opacity=\"0.25\""));
    }

    #[test]
    fn path_builder_and_arc_and_markers_render() {
        let mut pb = PathBuilder::new();
        pb.move_to([0.0, 0.0]).line_to([10.0, 0.0]).quad_to([15.0, 5.0], [10.0, 10.0]).close();
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.draw_path(&pb, &Stroke::medium(), Some(Color::WHITE.fill()));
        canvas.arc([50.0, 25.0], 10.0, 0.0, 90.0, &Stroke::hairline());
        canvas.ellipse([20.0, 20.0], 8.0, 4.0, &Stroke::hairline(), None);
        canvas.marker([30.0, 30.0], &MarkerStyle::filled(Marker::Star, STEEL_BLUE));
        canvas.marker([40.0, 30.0], &MarkerStyle::hollow(Marker::Circle, Color::BLACK));
        canvas.marker([50.0, 30.0], &MarkerStyle::filled(Marker::Cross, Color::BLACK));
        let svg = canvas.finish();
        assert!(svg.contains("d=\"M 0 0 L 10 0 Q 15 5 10 10 Z\""));
        assert!(svg.contains("A 10 10 0 0 1 50 35"));
        assert!(svg.contains("<ellipse cx=\"20\" cy=\"20\" rx=\"8\" ry=\"4\""));
        assert!(svg.contains("<polygon points="));
        assert!(svg.contains("<circle cx=\"40\" cy=\"30\""));
    }

    #[test]
    fn rect_and_rounded_rect_work() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.rounded_rect(2.0, 4.0, 20.0, 10.0, 8.0, &Stroke::medium(), Some(Color::WHITE.fill()));
        canvas.rounded_rect(0.0, 0.0, 10.0, 10.0, 0.0, &Stroke::hairline(), None);
        canvas.rounded_rect(0.0, 0.0, 10.0, 10.0, -1.0, &Stroke::hairline(), None);
        assert_eq!(
            canvas.finish(),
            svg_with(&[
                "<rect x=\"2\" y=\"4\" width=\"20\" height=\"10\" rx=\"5\" ry=\"5\" stroke=\"#000000\" stroke-width=\"0.93\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"#ffffff\" />",
                "<rect x=\"0\" y=\"0\" width=\"10\" height=\"10\" stroke=\"#000000\" stroke-width=\"0.53\" stroke-linecap=\"round\" stroke-linejoin=\"round\" fill=\"none\" />",
            ])
        );
    }

    #[test]
    fn text_and_rich_text_and_background_work() {
        let mut canvas = Canvas::new(100.0, 50.0);
        canvas.set_background(Some(Color::WHITE));
        canvas.text("a & b < c > d \" e ' f", [1.0, 2.0], 10.7, Anchor::MiddleBaseline, Color::BLACK);
        canvas.rich_text_rotated(r"$\sigma_t$", [10.0, 25.0], -90.0, 10.0, Anchor::MiddleBaseline, Color::BLACK);
        let svg = canvas.finish();
        assert!(svg.contains("<rect x=\"0\" y=\"0\" width=\"100\" height=\"50\" stroke=\"none\" fill=\"#ffffff\" />"));
        assert!(svg.contains("a &amp; b &lt; c &gt; d &quot; e &apos; f"));
        assert!(svg.contains("rotate(-90 10 25)"));
        let mut clear = Canvas::new(100.0, 50.0);
        clear.set_background(None);
        assert!(!clear.finish().contains("fill=\"#ffffff\""));
    }

    #[test]
    fn clip_and_groups_and_invalid_inputs_behave_deterministically() {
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

        let mut c2 = Canvas::new(100.0, 50.0);
        c2.line([f64::NAN, 0.0], [1.0, 1.0], &Stroke::hairline());
        c2.circle([5.0, 5.0], 2.0, &Stroke::none(), Some(Color::BLACK.fill()));
        assert_eq!(
            c2.finish(),
            svg_with(&["<circle cx=\"5\" cy=\"5\" r=\"2\" stroke=\"none\" fill=\"#000000\" />"])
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
        assert_eq!(fmt_number(-0.0), "0");
        assert_eq!(fmt_number(-0.0001), "0");
    }

    #[test]
    fn filled_cross_marker_emits_polygon_heavier_than_cross_lines() {
        let mut c_cross = Canvas::new(40.0, 40.0);
        let style_cross = MarkerStyle::filled(Marker::Cross, Color::BLACK);
        c_cross.marker([20.0, 20.0], &style_cross);
        let s_cross = c_cross.finish();
        assert_eq!(s_cross.matches("<line ").count(), 2);

        let mut c_filled = Canvas::new(40.0, 40.0);
        let style_filled = MarkerStyle::filled(Marker::FilledCross, Color::BLACK);
        c_filled.marker([20.0, 20.0], &style_filled);
        let s_filled = c_filled.finish();
        assert_eq!(s_filled.matches("<polygon ").count(), 1);
        assert!(s_filled.contains("fill=\"#000000\""));

        // Compare polygon ink area (shoelace formula) against Cross line-stroke ink area.
        let pts_str = s_filled.split("points=\"").nth(1).unwrap().split('"').next().unwrap();
        let pts: Vec<[f64; 2]> = pts_str
            .split_whitespace()
            .map(|p| {
                let mut it = p.split(',');
                [it.next().unwrap().parse::<f64>().unwrap(), it.next().unwrap().parse::<f64>().unwrap()]
            })
            .collect();
        let mut area2 = 0.0;
        for i in 0..pts.len() {
            let j = (i + 1) % pts.len();
            area2 += pts[i][0] * pts[j][1] - pts[j][0] * pts[i][1];
        }
        let filled_area = 0.5 * area2.abs();
        let arm_len = style_cross.size_px * std::f64::consts::SQRT_2;
        let cross_ink_upper = 2.0 * arm_len * style_cross.stroke.width;
        assert!(
            filled_area > cross_ink_upper,
            "FilledCross area {filled_area:.2} must exceed Cross stroke ink {cross_ink_upper:.2}"
        );
    }
}
