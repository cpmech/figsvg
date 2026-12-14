//! Pure-Rust orthographic 3D parametric surface plotting, 3D curves, and coordinate triad glyphs.
//!
//! Renders structured `(x[i][j], y[i][j], z[i][j])` surface meshes and 3D polylines directly onto
//! a [`Canvas`] using an orthographic right-handed camera, back-to-front painter sorting, and
//! two-sided Lambertian shading with a subtle specular highlight. All rendering is deterministic
//! and dependency-free.

use std::cmp::Ordering;
use std::path::Path;

use crate::annotate::arrow_polyline;
use crate::canvas::{Anchor, Canvas};
use crate::geom::{Pt, Rect};
use crate::math::estimate_rich_width;
use crate::plot::colormap::Colormap;
use crate::plot::ticks::{generate_ticks, Scale, TickSpec};
use crate::style::{Color, Fill, LineStyle, Stroke, LABEL_PX, STEEL_BLUE, TICK_PX};

/// Default ambient lighting fraction in `[0, 1]`.
const DEFAULT_AMBIENT: f64 = 0.44;
/// Default diffuse lighting weight.
const DEFAULT_DIFFUSE: f64 = 0.62;
/// Default specular highlight weight.
const DEFAULT_SPECULAR: f64 = 0.12;
/// Slight dimming applied to back-facing (interior) facets so hollow shells retain depth cues.
const BACKFACE_DIM: f64 = 0.88;
/// Default camera-space key light direction `(right, up, view)` before normalization.
const DEFAULT_LIGHT_CAM: [f64; 3] = [-0.35, 0.55, 0.76];
/// Auto seam-fill stroke width in pixels to prevent SVG anti-aliasing hairlines between facets.
const SEAM_STROKE_PX: f64 = 0.35;

/// Orthographic 3D viewing camera defined by elevation and azimuth angles (in degrees).
///
/// Uses the standard right-handed `(x, y, z)` convention with `+z` pointing up:
/// - `azimuth_deg = 0` places the viewer on the `+x` axis; `azimuth_deg = 90` on `+y`.
/// - `elevation_deg = 0` views horizontally in the `xy`-plane; `elevation_deg = 90` looks down from `+z`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera3D {
    /// Elevation angle above the `xy`-plane in degrees.
    pub elevation_deg: f64,
    /// Azimuth angle counterclockwise from `+x` in the `xy`-plane in degrees.
    pub azimuth_deg: f64,
    /// Zoom multiplier applied on top of the tight auto-fit scale (`1.0` fits the bounding box).
    pub zoom: f64,
}

impl Default for Camera3D {
    fn default() -> Self {
        Self {
            elevation_deg: 30.0,
            azimuth_deg: 45.0,
            zoom: 1.0,
        }
    }
}

impl Camera3D {
    /// Creates an orthographic camera at `(elevation_deg, azimuth_deg)` with `zoom = 1.0`.
    pub fn new(elevation_deg: f64, azimuth_deg: f64) -> Self {
        Self {
            elevation_deg: if elevation_deg.is_finite() { elevation_deg } else { 30.0 },
            azimuth_deg: if azimuth_deg.is_finite() { azimuth_deg } else { 45.0 },
            zoom: 1.0,
        }
    }

    /// Sets the zoom multiplier (positive finite values only; default `1.0`).
    pub fn with_zoom(mut self, zoom: f64) -> Self {
        if zoom.is_finite() && zoom > 0.0 {
            self.zoom = zoom;
        }
        self
    }

    /// Returns the right-handed orthonormal camera basis `(right, up, view)`.
    ///
    /// - `right` points to the right of the rendered image (`+x` in SVG).
    /// - `up` points upward in the rendered image (`-y` in SVG).
    /// - `view` points from the scene center toward the viewer (larger depth = closer).
    pub fn basis(&self) -> ([f64; 3], [f64; 3], [f64; 3]) {
        let e = self.elevation_deg.to_radians();
        let a = self.azimuth_deg.to_radians();
        let (se, ce) = e.sin_cos();
        let (sa, ca) = a.sin_cos();
        let right = [-sa, ca, 0.0];
        let up = [-se * ca, -se * sa, ce];
        let view = [ce * ca, ce * sa, se];
        (right, up, view)
    }

    /// Projects a 3D point relative to `center` into `(screen_x, screen_y_down, depth)`.
    pub fn project(&self, p: [f64; 3], center: [f64; 3]) -> (f64, f64, f64) {
        let (right, up, view) = self.basis();
        let d = v3_sub(p, center);
        (v3_dot(d, right), -v3_dot(d, up), v3_dot(d, view))
    }
}

/// Facet outline policy for [`Surface3D`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum FacetEdgeMode {
    /// Automatically stroke each filled facet with a narrow stroke of its own shaded color to avoid SVG anti-aliasing seams.
    AutoSeam,
    /// Explicitly stroke facet edges with a fixed color and width.
    Explicit { color: Color, width: f64 },
    /// Emit no stroke on facet polygons (smallest SVG output).
    None,
}

/// A structured parametric 3D surface defined on an `nu × nv` grid of `(x, y, z)` coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface3D {
    nu: usize,
    nv: usize,
    x: Vec<f64>,
    y: Vec<f64>,
    z: Vec<f64>,
    color: Color,
    colormap: Option<Colormap>,
    z_range: Option<(f64, f64)>,
    alpha: f64,
    edge_mode: FacetEdgeMode,
    wireframe: bool,
    ambient: f64,
    diffuse: f64,
    specular: f64,
    shading_custom: bool,
    label: String,
}

impl Surface3D {
    /// Creates a 3D surface from 2D row-major grids `x[i][j]`, `y[i][j]`, `z[i][j]`.
    ///
    /// Ragged or mismatched grids are truncated to the common rectangular extent `nu × nv` without panicking.
    pub fn new(x: &[Vec<f64>], y: &[Vec<f64>], z: &[Vec<f64>]) -> Self {
        let nu = x.len().min(y.len()).min(z.len());
        let nv = if nu == 0 {
            0
        } else {
            (0..nu).map(|i| x[i].len().min(y[i].len()).min(z[i].len())).min().unwrap_or(0)
        };
        let mut xf = Vec::with_capacity(nu * nv);
        let mut yf = Vec::with_capacity(nu * nv);
        let mut zf = Vec::with_capacity(nu * nv);
        for i in 0..nu {
            xf.extend_from_slice(&x[i][..nv]);
            yf.extend_from_slice(&y[i][..nv]);
            zf.extend_from_slice(&z[i][..nv]);
        }
        Self::from_flat(nu, nv, &xf, &yf, &zf)
    }

    /// Creates a 3D surface from flat row-major slices (`index = i * nv + j`) of length `nu * nv`.
    pub fn from_flat(nu: usize, nv: usize, x: &[f64], y: &[f64], z: &[f64]) -> Self {
        let total = nu.saturating_mul(nv);
        let valid = nu >= 2 && nv >= 2 && x.len() >= total && y.len() >= total && z.len() >= total;
        let (nu_use, nv_use, n_use) = if valid { (nu, nv, total) } else { (0, 0, 0) };
        Self {
            nu: nu_use,
            nv: nv_use,
            x: x[..n_use].to_vec(),
            y: y[..n_use].to_vec(),
            z: z[..n_use].to_vec(),
            color: STEEL_BLUE,
            colormap: None,
            z_range: None,
            alpha: 1.0,
            edge_mode: FacetEdgeMode::AutoSeam,
            wireframe: false,
            ambient: DEFAULT_AMBIENT,
            diffuse: DEFAULT_DIFFUSE,
            specular: DEFAULT_SPECULAR,
            shading_custom: false,
            label: String::new(),
        }
    }

    /// Sets the base surface color before Lambertian shading.
    pub fn color(&mut self, color: Color) -> &mut Self {
        self.color = color;
        self
    }

    /// Sets the base surface color from a `#rrggbb` hex string or color name; invalid strings are ignored.
    pub fn color_str(&mut self, spec: &str) -> &mut Self {
        if let Ok(c) = Color::parse(spec) {
            self.color = c;
        }
        self
    }

    /// Colors each facet by its mean `z` height using `colormap` instead of a uniform base color.
    pub fn colormap(&mut self, colormap: Colormap) -> &mut Self {
        self.colormap = Some(colormap);
        self
    }

    /// Sets an explicit `(zmin, zmax)` normalization range for [`Surface3D::colormap`].
    pub fn z_range(&mut self, zmin: f64, zmax: f64) -> &mut Self {
        if zmin.is_finite() && zmax.is_finite() {
            let (lo, hi) = if zmin <= zmax { (zmin, zmax) } else { (zmax, zmin) };
            self.z_range = Some((lo, hi));
        }
        self
    }

    /// Sets the surface fill opacity in `[0, 1]` (default `1.0`).
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        if alpha.is_finite() {
            self.alpha = alpha.clamp(0.0, 1.0);
        }
        self
    }

    /// Sets an explicit facet outline color (retaining any prior explicit width, or `0.25 px` by default).
    pub fn edge_color(&mut self, color: Color) -> &mut Self {
        let width = match self.edge_mode {
            FacetEdgeMode::Explicit { width, .. } => width,
            FacetEdgeMode::AutoSeam | FacetEdgeMode::None => 0.25,
        };
        self.edge_mode = FacetEdgeMode::Explicit { color, width };
        self
    }

    /// Sets the facet outline width in pixels (`0.0` disables facet strokes completely).
    pub fn edge_width(&mut self, width_px: f64) -> &mut Self {
        if !width_px.is_finite() || width_px < 0.0 {
            return self;
        }
        if width_px == 0.0 {
            self.edge_mode = FacetEdgeMode::None;
        } else {
            let color = match self.edge_mode {
                FacetEdgeMode::Explicit { color, .. } => color,
                FacetEdgeMode::AutoSeam | FacetEdgeMode::None => shade_rgb(self.color, 0.72, 0.0),
            };
            self.edge_mode = FacetEdgeMode::Explicit { color, width: width_px };
        }
        self
    }

    /// Disables all facet strokes (`stroke="none"`), minimizing SVG size.
    pub fn no_edges(&mut self) -> &mut Self {
        self.edge_mode = FacetEdgeMode::None;
        self
    }

    /// Renders only the facet outlines without filled interiors when `true`.
    ///
    /// On a colormapped surface, each wire is colored by its facet's colormap value.
    pub fn wireframe(&mut self, flag: bool) -> &mut Self {
        self.wireframe = flag;
        if flag && !matches!(self.edge_mode, FacetEdgeMode::Explicit { .. }) {
            self.edge_mode = FacetEdgeMode::Explicit {
                color: self.color,
                width: 0.45,
            };
        }
        self
    }

    /// Configures Lambertian shading weights `(ambient, diffuse, specular)`.
    pub fn shading(&mut self, ambient: f64, diffuse: f64, specular: f64) -> &mut Self {
        if ambient.is_finite() && ambient >= 0.0 {
            self.ambient = ambient.clamp(0.0, 1.0);
            self.shading_custom = true;
        }
        if diffuse.is_finite() && diffuse >= 0.0 {
            self.diffuse = diffuse.clamp(0.0, 2.0);
            self.shading_custom = true;
        }
        if specular.is_finite() && specular >= 0.0 {
            self.specular = specular.clamp(0.0, 1.0);
            self.shading_custom = true;
        }
        self
    }

    /// Sets an optional descriptive label for this surface.
    pub fn label(&mut self, label: &str) -> &mut Self {
        self.label = label.to_string();
        self
    }

    fn point(&self, i: usize, j: usize) -> Option<[f64; 3]> {
        let idx = i * self.nv + j;
        let x = *self.x.get(idx)?;
        let y = *self.y.get(idx)?;
        let z = *self.z.get(idx)?;
        if x.is_finite() && y.is_finite() && z.is_finite() {
            Some([x, y, z])
        } else {
            None
        }
    }

    fn resolved_z_range(&self) -> (f64, f64) {
        if let Some(range) = self.z_range {
            return range;
        }
        let mut zmin = f64::INFINITY;
        let mut zmax = f64::NEG_INFINITY;
        for &zv in &self.z {
            if zv.is_finite() {
                zmin = zmin.min(zv);
                zmax = zmax.max(zv);
            }
        }
        if zmin.is_finite() && zmax.is_finite() {
            (zmin, zmax)
        } else {
            (0.0, 1.0)
        }
    }
}

/// A 3D polyline rendered and depth-sorted alongside [`Surface3D`] facets.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve3D {
    x: Vec<f64>,
    y: Vec<f64>,
    z: Vec<f64>,
    stroke: Stroke,
}

impl Curve3D {
    /// Creates a 3D curve from equal-length `(x, y, z)` coordinate slices (truncated to the shortest).
    pub fn new(x: &[f64], y: &[f64], z: &[f64]) -> Self {
        let n = x.len().min(y.len()).min(z.len());
        Self {
            x: x[..n].to_vec(),
            y: y[..n].to_vec(),
            z: z[..n].to_vec(),
            stroke: Stroke::curve(Color::BLACK),
        }
    }

    /// Sets the curve stroke color.
    pub fn color(&mut self, color: Color) -> &mut Self {
        self.stroke = self.stroke.with_color(color);
        self
    }

    /// Sets the curve stroke width in pixels.
    pub fn width(&mut self, width_px: f64) -> &mut Self {
        if width_px.is_finite() && width_px >= 0.0 {
            self.stroke = self.stroke.with_width(width_px);
        }
        self
    }

    /// Sets the dash style of the curve.
    pub fn style(&mut self, style: LineStyle) -> &mut Self {
        self.stroke = self.stroke.with_style(style);
        self
    }

    /// Sets the curve opacity in `[0, 1]`.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        self.stroke = self.stroke.with_opacity(alpha);
        self
    }

    /// Sets the full stroke directly.
    pub fn stroke(&mut self, stroke: Stroke) -> &mut Self {
        self.stroke = stroke;
        self
    }
}

/// A 3D coordinate triad glyph drawn at an arbitrary 3D origin with arrowed axes and `$...$` math labels.
#[derive(Clone, Debug, PartialEq)]
pub struct Triad3D {
    origin: [f64; 3],
    length: f64,
    labels: [String; 3],
    colors: [Color; 3],
    line_width: f64,
    label_font_size: f64,
    label_color: Option<Color>,
    label_box: bool,
    label_box_alpha: f64,
    label_offset: f64,
}

impl Triad3D {
    /// Creates a 3D triad anchored at `origin` with axis length `length` in data units.
    pub fn new(origin: [f64; 3], length: f64) -> Self {
        Self {
            origin,
            length: if length.is_finite() && length > 0.0 { length } else { 1.0 },
            labels: ["$x$".to_string(), "$y$".to_string(), "$z$".to_string()],
            colors: [Color::BLACK, Color::BLACK, Color::BLACK],
            line_width: 1.1,
            label_font_size: LABEL_PX,
            label_color: None,
            label_box: true,
            label_box_alpha: 0.85,
            label_offset: 0.22,
        }
    }

    /// Sets the labels placed beyond the `+x`, `+y`, and `+z` axis tips (supports inline `$...$` math).
    pub fn labels(&mut self, lx: &str, ly: &str, lz: &str) -> &mut Self {
        self.labels = [lx.to_string(), ly.to_string(), lz.to_string()];
        self
    }

    /// Sets distinct colors for the `x`, `y`, and `z` axes.
    pub fn colors(&mut self, cx: Color, cy: Color, cz: Color) -> &mut Self {
        self.colors = [cx, cy, cz];
        self
    }

    /// Sets a single uniform color for all three axes.
    pub fn color(&mut self, color: Color) -> &mut Self {
        self.colors = [color, color, color];
        self
    }

    /// Sets the shaft stroke width in pixels (default `1.1`).
    pub fn line_width(&mut self, width_px: f64) -> &mut Self {
        if width_px.is_finite() && width_px > 0.0 {
            self.line_width = width_px;
        }
        self
    }

    /// Sets the axis label font size in pixels (default `LABEL_PX`).
    pub fn label_font_size(&mut self, size_px: f64) -> &mut Self {
        if size_px.is_finite() && size_px > 0.0 {
            self.label_font_size = size_px;
        }
        self
    }

    /// Overrides the label ink color for all three axes (when unset, each label inherits its axis color).
    pub fn label_color(&mut self, color: Color) -> &mut Self {
        self.label_color = Some(color);
        self
    }

    /// Enables or disables the rounded translucent white pill background behind axis labels (default `true`).
    pub fn label_box(&mut self, enabled: bool) -> &mut Self {
        self.label_box = enabled;
        self
    }

    /// Sets the opacity of the label pill background in `[0, 1]` (default `0.85`).
    pub fn label_box_alpha(&mut self, alpha: f64) -> &mut Self {
        if alpha.is_finite() {
            self.label_box_alpha = alpha.clamp(0.0, 1.0);
        }
        self
    }

    /// Sets the distance beyond each arrowhead tip where its label sits, as a fraction of axis length (default `0.22`).
    pub fn label_offset(&mut self, frac: f64) -> &mut Self {
        if frac.is_finite() && frac >= 0.0 {
            self.label_offset = frac;
        }
        self
    }
}

/// Explicit 3D axis bounds `(xmin, xmax, ymin, ymax, zmin, zmax)`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds3D {
    xmin: f64,
    xmax: f64,
    ymin: f64,
    ymax: f64,
    zmin: f64,
    zmax: f64,
}

impl Bounds3D {
    fn center(self) -> [f64; 3] {
        [
            0.5 * (self.xmin + self.xmax),
            0.5 * (self.ymin + self.ymax),
            0.5 * (self.zmin + self.zmax),
        ]
    }

    fn corners(self) -> [[f64; 3]; 8] {
        [
            [self.xmin, self.ymin, self.zmin],
            [self.xmax, self.ymin, self.zmin],
            [self.xmin, self.ymax, self.zmin],
            [self.xmax, self.ymax, self.zmin],
            [self.xmin, self.ymin, self.zmax],
            [self.xmax, self.ymin, self.zmax],
            [self.xmin, self.ymax, self.zmax],
            [self.xmax, self.ymax, self.zmax],
        ]
    }
}

/// An orthographic 3D viewport panel for parametric surfaces, 3D curves, and coordinate triads.
///
/// Can be rendered standalone via [`Axes3D::render_to`] or placed inside a multi-panel
/// [`Figure`](crate::Figure) via [`Figure::axes_3d`](crate::Figure::axes_3d).
#[derive(Clone, Debug)]
pub struct Axes3D {
    surfaces: Vec<Surface3D>,
    curves: Vec<Curve3D>,
    triad: Option<Triad3D>,
    camera: Camera3D,
    light_cam: [f64; 3],
    bounds: Option<Bounds3D>,
    box_aspect: Option<[f64; 3]>,
    show_box: bool,
    axis_labels: [String; 3],
    tick_font_size: f64,
    background: Option<Color>,
    title: String,
    title_font_size: f64,
    padding_px: f64,
}

impl Default for Axes3D {
    fn default() -> Self {
        Self::new()
    }
}

impl Axes3D {
    /// Creates an empty 3D viewport panel with publication defaults.
    pub fn new() -> Self {
        Self {
            surfaces: Vec::new(),
            curves: Vec::new(),
            triad: None,
            camera: Camera3D::default(),
            light_cam: v3_normalize(DEFAULT_LIGHT_CAM),
            bounds: None,
            box_aspect: None,
            show_box: false,
            axis_labels: ["$x$".to_string(), "$y$".to_string(), "$z$".to_string()],
            tick_font_size: TICK_PX,
            background: Some(Color::WHITE),
            title: String::new(),
            title_font_size: LABEL_PX + 0.8,
            padding_px: 8.0,
        }
    }

    /// Adds a structured parametric surface from `(x[i][j], y[i][j], z[i][j])` and returns a mutable handle.
    pub fn surface(&mut self, x: &[Vec<f64>], y: &[Vec<f64>], z: &[Vec<f64>]) -> &mut Surface3D {
        self.surfaces.push(Surface3D::new(x, y, z));
        let last = self.surfaces.len() - 1;
        &mut self.surfaces[last]
    }

    /// Adds a structured parametric surface from flat row-major slices (`nu × nv`) and returns a mutable handle.
    pub fn surface_flat(&mut self, nu: usize, nv: usize, x: &[f64], y: &[f64], z: &[f64]) -> &mut Surface3D {
        self.surfaces.push(Surface3D::from_flat(nu, nv, x, y, z));
        let last = self.surfaces.len() - 1;
        &mut self.surfaces[last]
    }

    /// Adds a pre-built [`Surface3D`].
    pub fn add_surface(&mut self, surface: Surface3D) -> &mut Self {
        self.surfaces.push(surface);
        self
    }

    /// Adds a 3D polyline from `(x, y, z)` and returns a mutable handle.
    pub fn curve(&mut self, x: &[f64], y: &[f64], z: &[f64]) -> &mut Curve3D {
        self.curves.push(Curve3D::new(x, y, z));
        let last = self.curves.len() - 1;
        &mut self.curves[last]
    }

    /// Adds a pre-built [`Curve3D`].
    pub fn add_curve(&mut self, curve: Curve3D) -> &mut Self {
        self.curves.push(curve);
        self
    }

    /// Adds or replaces the 3D coordinate triad glyph at `origin` with axis length `length`.
    pub fn triad(&mut self, origin: [f64; 3], length: f64) -> &mut Triad3D {
        self.triad = Some(Triad3D::new(origin, length));
        self.triad.get_or_insert_with(|| Triad3D::new(origin, length))
    }

    /// Sets the camera viewing angles `(elevation_deg, azimuth_deg)`.
    pub fn camera(&mut self, elevation_deg: f64, azimuth_deg: f64) -> &mut Self {
        if elevation_deg.is_finite() {
            self.camera.elevation_deg = elevation_deg;
        }
        if azimuth_deg.is_finite() {
            self.camera.azimuth_deg = azimuth_deg;
        }
        self
    }

    /// Sets the zoom multiplier relative to the tight auto-fit scale (default `1.0`).
    pub fn zoom(&mut self, zoom: f64) -> &mut Self {
        if zoom.is_finite() && zoom > 0.0 {
            self.camera.zoom = zoom;
        }
        self
    }

    /// Sets an explicit 3D bounding box for centering and framing.
    pub fn range_3d(&mut self, xmin: f64, xmax: f64, ymin: f64, ymax: f64, zmin: f64, zmax: f64) -> &mut Self {
        if [xmin, xmax, ymin, ymax, zmin, zmax].iter().all(|v| v.is_finite()) {
            let (x0, x1) = if xmin <= xmax { (xmin, xmax) } else { (xmax, xmin) };
            let (y0, y1) = if ymin <= ymax { (ymin, ymax) } else { (ymax, ymin) };
            let (z0, z1) = if zmin <= zmax { (zmin, zmax) } else { (zmax, zmin) };
            self.bounds = Some(Bounds3D {
                xmin: x0,
                xmax: x1,
                ymin: y0,
                ymax: y1,
                zmin: z0,
                zmax: z1,
            });
        }
        self
    }

    /// Sets the camera-space key light direction `(right, up, view)` (normalized automatically).
    pub fn light_dir(&mut self, right: f64, up: f64, view: f64) -> &mut Self {
        if right.is_finite() && up.is_finite() && view.is_finite() {
            let n = v3_norm([right, up, view]);
            if n > 1e-12 {
                self.light_cam = [right / n, up / n, view / n];
            }
        }
        self
    }

    /// Sets the panel title drawn centered above the 3D scene (supports inline `$...$` math).
    pub fn title(&mut self, title: &str) -> &mut Self {
        self.title = title.to_string();
        self
    }

    /// Sets the panel title font size in pixels.
    pub fn title_font_size(&mut self, size_px: f64) -> &mut Self {
        if size_px.is_finite() && size_px > 0.0 {
            self.title_font_size = size_px;
        }
        self
    }

    /// Sets inner panel padding in pixels around the projected 3D scene (default `8.0`).
    pub fn padding(&mut self, pad_px: f64) -> &mut Self {
        if pad_px.is_finite() && pad_px >= 0.0 {
            self.padding_px = pad_px;
        }
        self
    }

    /// Sets the relative display box proportions `[ax, ay, az]` for normalizing anisotropic `(x, y, z)` ranges.
    ///
    /// When set, each coordinate range `[min, max]` is linearly scaled into `[-a/2, a/2]` prior to
    /// projection while preserving original data values for ticks and colormaps.
    pub fn box_aspect(&mut self, aspect: [f64; 3]) -> &mut Self {
        if aspect.iter().all(|v| v.is_finite() && *v > 0.0) {
            self.box_aspect = Some(aspect);
        }
        self
    }

    /// Enables or disables the 3D bounding box with back-wall grid lines, `x`/`y` axis labels, and `z` ticks.
    pub fn show_box(&mut self, flag: bool) -> &mut Self {
        self.show_box = flag;
        self
    }

    /// Sets the `(x, y, z)` axis labels drawn when [`Axes3D::show_box`] is enabled.
    pub fn labels(&mut self, x: &str, y: &str, z: &str) -> &mut Self {
        self.axis_labels = [x.to_string(), y.to_string(), z.to_string()];
        self
    }

    /// Sets the tick label font size in pixels when [`Axes3D::show_box`] is enabled.
    pub fn tick_font_size(&mut self, size_px: f64) -> &mut Self {
        if size_px.is_finite() && size_px > 0.0 {
            self.tick_font_size = size_px;
        }
        self
    }

    /// Sets an optional opaque page background color when rendered standalone (`Some(Color::WHITE)` by default).
    pub fn background(&mut self, color: Option<Color>) -> &mut Self {
        self.background = color;
        self
    }

    /// Renders this standalone `Axes3D` to an SVG document string of `(width_px, height_px)`.
    pub fn finish(&self, width_px: f64, height_px: f64) -> String {
        let mut canvas = Canvas::new(width_px, height_px);
        canvas.set_background(self.background);
        self.render_to(&mut canvas, Rect::new(0.0, 0.0, width_px, height_px));
        canvas.finish()
    }

    /// Saves this standalone `Axes3D` directly to `path` at `(width_px, height_px)`.
    pub fn save(&self, path: &Path, width_px: f64, height_px: f64) -> std::io::Result<()> {
        let mut canvas = Canvas::new(width_px, height_px);
        canvas.set_background(self.background);
        self.render_to(&mut canvas, Rect::new(0.0, 0.0, width_px, height_px));
        canvas.save(path)
    }

    /// Renders this 3D panel into `rect` on `canvas`.
    pub fn render_to(&self, canvas: &mut Canvas, rect: Rect) {
        let title_band = if self.title.is_empty() { 0.0 } else { self.title_font_size * 1.5 };
        if !self.title.is_empty() {
            canvas.rich_text(
                &self.title,
                [rect.x + 0.5 * rect.width, rect.y + self.title_font_size * 0.95],
                self.title_font_size,
                Anchor::MiddleBaseline,
                Color::BLACK,
            );
        }

        let Some(bounds) = self.resolved_bounds() else {
            return;
        };

        let (left_pad, right_pad, bottom_pad) = if self.show_box {
            let z_ticks = generate_ticks(bounds.zmin, bounds.zmax, Scale::Linear, &TickSpec::Count(4), 90.0, true);
            let max_w = z_ticks
                .major
                .iter()
                .map(|t| estimate_rich_width(&t.label, self.tick_font_size))
                .fold(0.0_f64, f64::max);
            let label_room = if self.axis_labels[2].is_empty() {
                0.0
            } else {
                self.tick_font_size + 6.0
            };
            (
                self.padding_px + max_w + 10.0 + label_room,
                self.padding_px + 6.0,
                self.padding_px + self.tick_font_size * 2.0,
            )
        } else {
            (self.padding_px, self.padding_px, self.padding_px)
        };

        let inner = Rect::new(
            rect.x + left_pad,
            rect.y + title_band + self.padding_px,
            (rect.width - left_pad - right_pad).max(1.0),
            (rect.height - title_band - self.padding_px - bottom_pad).max(1.0),
        );

        let center = if self.box_aspect.is_some() { [0.0, 0.0, 0.0] } else { bounds.center() };
        let (right, up, view) = self.camera.basis();

        // Key light direction transformed from camera space into world space.
        let light_world = v3_normalize([
            self.light_cam[0] * right[0] + self.light_cam[1] * up[0] + self.light_cam[2] * view[0],
            self.light_cam[0] * right[1] + self.light_cam[1] * up[1] + self.light_cam[2] * view[1],
            self.light_cam[0] * right[2] + self.light_cam[1] * up[2] + self.light_cam[2] * view[2],
        ]);
        // Blinn-Phong half-vector between key light and orthographic viewer.
        let half_world = v3_normalize(v3_add(light_world, view));

        // Compute projected 2D extent to establish isotropic display-to-pixel scale.
        let (proj_cx, proj_cy, span_x, span_y) = self.projected_extent(bounds, center);
        let scale_base = (inner.width / span_x).min(inner.height / span_y);
        let scale = scale_base * self.camera.zoom;
        let cx_px = inner.x + 0.5 * inner.width;
        let cy_px = inner.y + 0.5 * inner.height;

        let map_p = |p: [f64; 3]| -> [f64; 3] { map_point(p, bounds, self.box_aspect) };
        let to_px = |p: [f64; 3]| -> (Pt, f64) {
            let (sx, sy, depth) = self.camera.project(map_p(p), center);
            ([cx_px + (sx - proj_cx) * scale, cy_px + (sy - proj_cy) * scale], depth)
        };

        if self.show_box {
            self.render_box(canvas, bounds, view, &to_px);
        }

        // Collect all renderable primitives (surface facets + 3D curve segments) for depth sorting.
        let mut drawables: Vec<Drawable3D> = Vec::new();
        for surf in &self.surfaces {
            if surf.nu < 2 || surf.nv < 2 {
                continue;
            }
            let (z_lo, z_hi) = if surf.colormap.is_some() { surf.resolved_z_range() } else { (0.0, 1.0) };
            let z_span = z_hi - z_lo;
            for i in 0..(surf.nu - 1) {
                for j in 0..(surf.nv - 1) {
                    let (Some(p00), Some(p10), Some(p11), Some(p01)) =
                        (surf.point(i, j), surf.point(i + 1, j), surf.point(i + 1, j + 1), surf.point(i, j + 1))
                    else {
                        continue;
                    };
                    let mp00 = map_p(p00);
                    let mp10 = map_p(p10);
                    let mp11 = map_p(p11);
                    let mp01 = map_p(p01);
                    // Diagonal cross product works cleanly even when one edge collapses at a pole.
                    let cross = v3_cross(v3_sub(mp11, mp00), v3_sub(mp01, mp10));
                    let area2 = v3_norm(cross);
                    if area2 < 1e-18 {
                        continue;
                    }
                    let mut normal = [cross[0] / area2, cross[1] / area2, cross[2] / area2];
                    let facing = v3_dot(normal, view);
                    let mut back_factor = 1.0;
                    if facing < 0.0 {
                        normal = [-normal[0], -normal[1], -normal[2]];
                        back_factor = BACKFACE_DIM;
                    }

                    let ndotl = v3_dot(normal, light_world).max(0.0);
                    let ndoth = v3_dot(normal, half_world).max(0.0);
                    let (base_color, ambient, diffuse, specular) = if let Some(cmap) = &surf.colormap {
                        let z_mid = 0.25 * (p00[2] + p10[2] + p11[2] + p01[2]);
                        let t = if z_span > 1e-15 { (z_mid - z_lo) / z_span } else { 0.5 };
                        let c = cmap.sample(t);
                        if surf.shading_custom {
                            (c, surf.ambient, surf.diffuse, surf.specular)
                        } else {
                            (c, 0.78, 0.26, 0.0)
                        }
                    } else {
                        (surf.color, surf.ambient, surf.diffuse, surf.specular)
                    };
                    let intensity = (ambient + diffuse * ndotl) * back_factor;
                    let spec = specular * ndoth.powi(24) * back_factor;
                    let shaded = shade_rgb(base_color, intensity, spec);

                    let (q0, d0) = to_px(p00);
                    let (q1, d1) = to_px(p10);
                    let (q2, d2) = to_px(p11);
                    let (q3, d3) = to_px(p01);

                    // Deduplicate collapsed pole vertices into a crisp triangle.
                    let mut pts = Vec::with_capacity(4);
                    for pt in [q0, q1, q2, q3] {
                        let duplicate = pts
                            .last()
                            .is_some_and(|prev: &Pt| (prev[0] - pt[0]).abs() + (prev[1] - pt[1]).abs() < 1e-6);
                        if !duplicate {
                            pts.push(pt);
                        }
                    }
                    if pts.len() >= 2 {
                        let first = pts[0];
                        let last = pts[pts.len() - 1];
                        if (first[0] - last[0]).abs() + (first[1] - last[1]).abs() < 1e-6 {
                            pts.pop();
                        }
                    }
                    if pts.len() < 3 {
                        continue;
                    }

                    let depth = 0.25 * (d0 + d1 + d2 + d3);
                    let fill = if surf.wireframe { None } else { Some(shaded.fill_alpha(surf.alpha)) };
                    // A colormapped wireframe takes its edge color from the facet so the gradient stays visible.
                    let wire_color = if surf.wireframe && surf.colormap.is_some() {
                        Some(base_color)
                    } else {
                        None
                    };
                    let stroke = match surf.edge_mode {
                        FacetEdgeMode::AutoSeam if surf.wireframe => Stroke::hairline().with_color(wire_color.unwrap_or(surf.color)),
                        FacetEdgeMode::AutoSeam => Stroke::hairline().with_color(shaded).with_width(SEAM_STROKE_PX).with_opacity(surf.alpha),
                        FacetEdgeMode::Explicit { color, width } => Stroke::hairline().with_color(wire_color.unwrap_or(color)).with_width(width),
                        FacetEdgeMode::None => Stroke::none(),
                    };
                    drawables.push(Drawable3D {
                        depth,
                        order: drawables.len(),
                        kind: DrawableKind::Facet { pts, stroke, fill },
                    });
                }
            }
        }

        for curve in &self.curves {
            for k in 1..curve.x.len() {
                let a = [curve.x[k - 1], curve.y[k - 1], curve.z[k - 1]];
                let b = [curve.x[k], curve.y[k], curve.z[k]];
                if !a.iter().all(|v| v.is_finite()) || !b.iter().all(|v| v.is_finite()) {
                    continue;
                }
                let (pa, da) = to_px(a);
                let (pb, db) = to_px(b);
                drawables.push(Drawable3D {
                    depth: 0.5 * (da + db),
                    order: drawables.len(),
                    kind: DrawableKind::Segment {
                        a: pa,
                        b: pb,
                        stroke: curve.stroke,
                    },
                });
            }
        }

        // Deterministic painter's sort: back-to-front by ascending depth, tie-broken by insertion order.
        drawables.sort_by(|a, b| a.depth.partial_cmp(&b.depth).unwrap_or(Ordering::Equal).then(a.order.cmp(&b.order)));

        for item in &drawables {
            match &item.kind {
                DrawableKind::Facet { pts, stroke, fill } => canvas.polygon(pts, stroke, *fill),
                DrawableKind::Segment { a, b, stroke } => canvas.line(*a, *b, stroke),
            }
        }

        if let Some(triad) = &self.triad {
            render_triad(canvas, triad, &to_px);
        }
    }

    fn resolved_bounds(&self) -> Option<Bounds3D> {
        if let Some(b) = self.bounds {
            return Some(b);
        }
        let mut xmin = f64::INFINITY;
        let mut xmax = f64::NEG_INFINITY;
        let mut ymin = f64::INFINITY;
        let mut ymax = f64::NEG_INFINITY;
        let mut zmin = f64::INFINITY;
        let mut zmax = f64::NEG_INFINITY;
        let mut any = false;

        let mut include = |p: [f64; 3]| {
            if p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
                xmin = xmin.min(p[0]);
                xmax = xmax.max(p[0]);
                ymin = ymin.min(p[1]);
                ymax = ymax.max(p[1]);
                zmin = zmin.min(p[2]);
                zmax = zmax.max(p[2]);
                any = true;
            }
        };

        for surf in &self.surfaces {
            for k in 0..surf.x.len() {
                include([surf.x[k], surf.y[k], surf.z[k]]);
            }
        }
        for curve in &self.curves {
            for k in 0..curve.x.len() {
                include([curve.x[k], curve.y[k], curve.z[k]]);
            }
        }
        if let Some(triad) = &self.triad {
            let o = triad.origin;
            let l = triad.length * (1.0 + triad.label_offset);
            include(o);
            include([o[0] + l, o[1], o[2]]);
            include([o[0], o[1] + l, o[2]]);
            include([o[0], o[1], o[2] + l]);
        }
        if !any {
            return None;
        }
        Some(Bounds3D {
            xmin,
            xmax,
            ymin,
            ymax,
            zmin,
            zmax,
        })
    }

    fn projected_extent(&self, bounds: Bounds3D, center: [f64; 3]) -> (f64, f64, f64, f64) {
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;

        let mut acc = |p: [f64; 3]| {
            if p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
                let mp = map_point(p, bounds, self.box_aspect);
                let (sx, sy, _) = self.camera.project(mp, center);
                min_x = min_x.min(sx);
                max_x = max_x.max(sx);
                min_y = min_y.min(sy);
                max_y = max_y.max(sy);
            }
        };

        if self.bounds.is_some() || self.show_box {
            for corner in bounds.corners() {
                acc(corner);
            }
        } else {
            for surf in &self.surfaces {
                for k in 0..surf.x.len() {
                    acc([surf.x[k], surf.y[k], surf.z[k]]);
                }
            }
            for curve in &self.curves {
                for k in 0..curve.x.len() {
                    acc([curve.x[k], curve.y[k], curve.z[k]]);
                }
            }
            if let Some(triad) = &self.triad {
                let o = triad.origin;
                let l = triad.length * (1.0 + triad.label_offset);
                acc(o);
                acc([o[0] + l, o[1], o[2]]);
                acc([o[0], o[1] + l, o[2]]);
                acc([o[0], o[1], o[2] + l]);
            }
        }

        if !min_x.is_finite() || !max_x.is_finite() {
            return (0.0, 0.0, 1.0, 1.0);
        }
        let span_x = (max_x - min_x).max(1e-9);
        let span_y = (max_y - min_y).max(1e-9);
        (0.5 * (min_x + max_x), 0.5 * (min_y + max_y), span_x, span_y)
    }

    fn render_box<F>(&self, canvas: &mut Canvas, bounds: Bounds3D, view: [f64; 3], to_px: &F)
    where
        F: Fn([f64; 3]) -> (Pt, f64),
    {
        let (xb, xf) = if view[0] >= 0.0 {
            (bounds.xmin, bounds.xmax)
        } else {
            (bounds.xmax, bounds.xmin)
        };
        let (yb, yf) = if view[1] >= 0.0 {
            (bounds.ymin, bounds.ymax)
        } else {
            (bounds.ymax, bounds.ymin)
        };
        let zb = if view[2] >= 0.0 { bounds.zmin } else { bounds.zmax };

        let pane_fill = Some(Fill::solid(Color::new(0xf7, 0xf7, 0xf7)));
        let pane_edge = Stroke::hairline().with_color(Color::new(0xc8, 0xc8, 0xc8)).with_width(0.55);
        let grid_stroke = Stroke::hairline().with_color(Color::new(0xdc, 0xdc, 0xdc)).with_width(0.5);
        let axis_stroke = Stroke::hairline().with_color(Color::new(0x44, 0x44, 0x44)).with_width(0.75);

        let quad = |pts: [[f64; 3]; 4]| -> [Pt; 4] { [to_px(pts[0]).0, to_px(pts[1]).0, to_px(pts[2]).0, to_px(pts[3]).0] };

        // Three back-facing panes (floor/ceiling, back-X, back-Y).
        canvas.polygon(
            &quad([
                [bounds.xmin, bounds.ymin, zb],
                [bounds.xmax, bounds.ymin, zb],
                [bounds.xmax, bounds.ymax, zb],
                [bounds.xmin, bounds.ymax, zb],
            ]),
            &pane_edge,
            pane_fill,
        );
        canvas.polygon(
            &quad([
                [xb, bounds.ymin, bounds.zmin],
                [xb, bounds.ymax, bounds.zmin],
                [xb, bounds.ymax, bounds.zmax],
                [xb, bounds.ymin, bounds.zmax],
            ]),
            &pane_edge,
            pane_fill,
        );
        canvas.polygon(
            &quad([
                [bounds.xmin, yb, bounds.zmin],
                [bounds.xmax, yb, bounds.zmin],
                [bounds.xmax, yb, bounds.zmax],
                [bounds.xmin, yb, bounds.zmax],
            ]),
            &pane_edge,
            pane_fill,
        );

        // Grid lines on the three back panes at nice tick intervals.
        let xt = generate_ticks(bounds.xmin, bounds.xmax, Scale::Linear, &TickSpec::Count(4), 100.0, false);
        let yt = generate_ticks(bounds.ymin, bounds.ymax, Scale::Linear, &TickSpec::Count(4), 100.0, false);
        let zt = generate_ticks(bounds.zmin, bounds.zmax, Scale::Linear, &TickSpec::Count(4), 90.0, true);

        for t in &xt.major {
            canvas.line(to_px([t.value, bounds.ymin, zb]).0, to_px([t.value, bounds.ymax, zb]).0, &grid_stroke);
            canvas.line(to_px([t.value, yb, bounds.zmin]).0, to_px([t.value, yb, bounds.zmax]).0, &grid_stroke);
        }
        for t in &yt.major {
            canvas.line(to_px([bounds.xmin, t.value, zb]).0, to_px([bounds.xmax, t.value, zb]).0, &grid_stroke);
            canvas.line(to_px([xb, t.value, bounds.zmin]).0, to_px([xb, t.value, bounds.zmax]).0, &grid_stroke);
        }
        for t in &zt.major {
            canvas.line(to_px([xb, bounds.ymin, t.value]).0, to_px([xb, bounds.ymax, t.value]).0, &grid_stroke);
            canvas.line(to_px([bounds.xmin, yb, t.value]).0, to_px([bounds.xmax, yb, t.value]).0, &grid_stroke);
        }

        // Front-bottom X and Y axis edges + outward-offset labels.
        let x0 = to_px([bounds.xmin, yf, zb]).0;
        let x1 = to_px([bounds.xmax, yf, zb]).0;
        let y0 = to_px([xf, bounds.ymin, zb]).0;
        let y1 = to_px([xf, bounds.ymax, zb]).0;
        canvas.line(x0, x1, &axis_stroke);
        canvas.line(y0, y1, &axis_stroke);

        let floor_center = to_px([0.5 * (bounds.xmin + bounds.xmax), 0.5 * (bounds.ymin + bounds.ymax), zb]).0;
        let place_axis_label = |canvas: &mut Canvas, a: Pt, b: Pt, label: &str| {
            if label.is_empty() {
                return;
            }
            let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
            let dx = mid[0] - floor_center[0];
            let dy = mid[1] - floor_center[1];
            let norm = (dx * dx + dy * dy).sqrt();
            let offset = self.tick_font_size * 1.45;
            let pos = if norm > 1e-6 {
                [mid[0] + dx / norm * offset, mid[1] + dy / norm * offset + 0.28 * self.tick_font_size]
            } else {
                [mid[0], mid[1] + offset]
            };
            canvas.rich_text(label, pos, self.tick_font_size + 0.5, Anchor::MiddleBaseline, Color::BLACK);
        };
        place_axis_label(canvas, x0, x1, &self.axis_labels[0]);
        place_axis_label(canvas, y0, y1, &self.axis_labels[1]);

        // Leftmost vertical box edge carries the Z axis spine and tick labels.
        let z_edge_a_bot = to_px([xb, yf, bounds.zmin]).0;
        let z_edge_b_bot = to_px([xf, yb, bounds.zmin]).0;
        let (zx, zy) = if z_edge_a_bot[0] <= z_edge_b_bot[0] { (xb, yf) } else { (xf, yb) };
        canvas.line(to_px([zx, zy, bounds.zmin]).0, to_px([zx, zy, bounds.zmax]).0, &axis_stroke);
        for t in &zt.major {
            let p = to_px([zx, zy, t.value]).0;
            canvas.line([p[0] - 3.0, p[1]], p, &axis_stroke);
            canvas.rich_text(
                &t.label,
                [p[0] - 5.0, p[1] + 0.32 * self.tick_font_size],
                self.tick_font_size,
                Anchor::EndBaseline,
                Color::BLACK,
            );
        }

        // Rotated Z axis label, left of the tick-label column and centered on the spine.
        let z_label = &self.axis_labels[2];
        if !z_label.is_empty() {
            let spine_bot = to_px([zx, zy, bounds.zmin]).0;
            let spine_top = to_px([zx, zy, bounds.zmax]).0;
            let widest_tick = zt
                .major
                .iter()
                .map(|t| estimate_rich_width(&t.label, self.tick_font_size))
                .fold(0.0_f64, f64::max);
            canvas.rich_text_rotated(
                z_label,
                [spine_bot[0] - 5.0 - widest_tick - 4.0, 0.5 * (spine_bot[1] + spine_top[1])],
                -90.0,
                self.tick_font_size + 0.5,
                Anchor::MiddleBaseline,
                Color::BLACK,
            );
        }
    }
}

fn map_point(p: [f64; 3], bounds: Bounds3D, box_aspect: Option<[f64; 3]>) -> [f64; 3] {
    let Some(aspect) = box_aspect else {
        return p;
    };
    let map_axis = |v: f64, lo: f64, hi: f64, span: f64| -> f64 {
        let d = hi - lo;
        if d > 1e-15 {
            ((v - lo) / d - 0.5) * span
        } else {
            0.0
        }
    };
    [
        map_axis(p[0], bounds.xmin, bounds.xmax, aspect[0]),
        map_axis(p[1], bounds.ymin, bounds.ymax, aspect[1]),
        map_axis(p[2], bounds.zmin, bounds.zmax, aspect[2]),
    ]
}

struct Drawable3D {
    depth: f64,
    order: usize,
    kind: DrawableKind,
}

enum DrawableKind {
    Facet { pts: Vec<Pt>, stroke: Stroke, fill: Option<Fill> },
    Segment { a: Pt, b: Pt, stroke: Stroke },
}

fn render_triad<F>(canvas: &mut Canvas, triad: &Triad3D, to_px: &F)
where
    F: Fn([f64; 3]) -> (Pt, f64),
{
    let o = triad.origin;
    if !o.iter().all(|v| v.is_finite()) {
        return;
    }
    let dirs = [[triad.length, 0.0, 0.0], [0.0, triad.length, 0.0], [0.0, 0.0, triad.length]];
    let (po, _) = to_px(o);

    // Draw the three arrows sorted back-to-front so closer axes cross in front of farther ones.
    let mut axes_info: Vec<(usize, Pt, Pt, f64)> = Vec::with_capacity(3);
    for (idx, d) in dirs.iter().enumerate() {
        let tip_3d = v3_add(o, *d);
        let (pt_tip, depth_tip) = to_px(tip_3d);
        let label_3d = [
            o[0] + d[0] * (1.0 + triad.label_offset),
            o[1] + d[1] * (1.0 + triad.label_offset),
            o[2] + d[2] * (1.0 + triad.label_offset),
        ];
        let (pt_lbl, _) = to_px(label_3d);
        axes_info.push((idx, pt_tip, pt_lbl, depth_tip));
    }
    axes_info.sort_by(|a, b| a.3.partial_cmp(&b.3).unwrap_or(Ordering::Equal).then(a.0.cmp(&b.0)));

    for &(idx, pt_tip, _, _) in &axes_info {
        let stroke = Stroke::medium().with_color(triad.colors[idx]).with_width(triad.line_width);
        arrow_polyline(canvas, &[po, pt_tip], &stroke);
    }

    for &(idx, _, pt_lbl, _) in &axes_info {
        let text = &triad.labels[idx];
        if text.is_empty() {
            continue;
        }
        let fs = triad.label_font_size;
        if triad.label_box {
            let w = estimate_rich_width(text, fs) + 6.0;
            let h = fs * 1.50;
            let bx = pt_lbl[0] - 0.5 * w;
            let by = pt_lbl[1] - 0.56 * h;
            canvas.rounded_rect(bx, by, w, h, 2.5, &Stroke::none(), Some(Color::WHITE.fill_alpha(triad.label_box_alpha)));
        }
        let color = triad.label_color.unwrap_or(triad.colors[idx]);
        canvas.rich_text(text, [pt_lbl[0], pt_lbl[1] + 0.28 * fs], fs, Anchor::MiddleBaseline, color);
    }
}

/// Applies Lambertian intensity and a white specular highlight to an RGB base color.
fn shade_rgb(base: Color, intensity: f64, specular: f64) -> Color {
    let k = intensity.clamp(0.0, 1.35);
    let s = specular.clamp(0.0, 1.0);
    let blend = |ch: u8| -> u8 {
        let lit = (ch as f64 / 255.0) * k;
        let out = (lit + s * (1.0 - lit.min(1.0))).clamp(0.0, 1.0);
        (out * 255.0).round() as u8
    };
    Color::new(blend(base.r), blend(base.g), blend(base.b))
}

fn v3_add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn v3_sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn v3_dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn v3_cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn v3_norm(a: [f64; 3]) -> f64 {
    v3_dot(a, a).sqrt()
}

fn v3_normalize(a: [f64; 3]) -> [f64; 3] {
    let n = v3_norm(a);
    if n > 1e-12 {
        [a[0] / n, a[1] / n, a[2] / n]
    } else {
        [0.0, 0.0, 1.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plot::Figure;
    use crate::style::{PLUM, TERRACOTTA};

    fn sphere_grid(nu: usize, nv: usize, radius: f64) -> (Vec<Vec<f64>>, Vec<Vec<f64>>, Vec<Vec<f64>>) {
        let mut x = vec![vec![0.0; nv]; nu];
        let mut y = vec![vec![0.0; nv]; nu];
        let mut z = vec![vec![0.0; nv]; nu];
        for i in 0..nu {
            let phi = std::f64::consts::PI * (i as f64) / ((nu - 1) as f64);
            for j in 0..nv {
                let theta = 2.0 * std::f64::consts::PI * (j as f64) / ((nv - 1) as f64);
                x[i][j] = radius * phi.sin() * theta.cos();
                y[i][j] = radius * phi.sin() * theta.sin();
                z[i][j] = radius * phi.cos();
            }
        }
        (x, y, z)
    }

    #[test]
    fn camera_basis_is_right_handed_and_orthonormal() {
        for (elev, azim) in [(30.0, 45.0), (48.0, 45.0), (18.0, -58.0), (0.0, 0.0), (90.0, 20.0)] {
            let cam = Camera3D::new(elev, azim).with_zoom(1.2);
            let (r, u, v) = cam.basis();
            assert!((v3_norm(r) - 1.0).abs() < 1e-12);
            assert!((v3_norm(u) - 1.0).abs() < 1e-12);
            assert!((v3_norm(v) - 1.0).abs() < 1e-12);
            assert!(v3_dot(r, u).abs() < 1e-12);
            assert!(v3_dot(r, v).abs() < 1e-12);
            assert!(v3_dot(u, v).abs() < 1e-12);
            let rxu = v3_cross(r, u);
            for k in 0..3 {
                assert!((rxu[k] - v[k]).abs() < 1e-12);
            }
        }
        let cam_nan = Camera3D::new(f64::NAN, f64::INFINITY).with_zoom(-1.0);
        assert_eq!(cam_nan.elevation_deg, 30.0);
        assert_eq!(cam_nan.azimuth_deg, 45.0);
        assert_eq!(cam_nan.zoom, 1.0);
        assert_eq!(v3_normalize([0.0, 0.0, 0.0]), [0.0, 0.0, 1.0]);
    }

    #[test]
    fn surface3d_renders_sphere_with_triad_and_curves() {
        let (x, y, z) = sphere_grid(12, 18, 1.0);
        let mut fig = Figure::new(400.0, 220.0);
        fig.grid(1, 2).gaps(10.0, 10.0).panel_letters(true);
        {
            let ax = fig.axes_3d(0, 0);
            ax.surface(&x, &y, &z)
                .color(TERRACOTTA)
                .alpha(0.95)
                .edge_color(Color::new(0xa8, 0x44, 0x2f))
                .edge_width(0.15)
                .shading(0.32, 0.68, 0.12)
                .label("sphere");
            ax.curve(&[0.0, 1.4], &[0.0, 1.4], &[0.0, 1.4])
                .color(Color::BLACK)
                .width(1.2)
                .style(LineStyle::Dashed)
                .alpha(0.8);
            ax.triad([0.0, 0.0, 0.0], 0.4)
                .labels(r"$\hat{\sigma}_1$", r"$\hat{\sigma}_2$", r"$\hat{\sigma}_3$")
                .color(Color::BLACK)
                .line_width(1.1)
                .label_font_size(9.5)
                .label_color(Color::BLACK)
                .label_box(true)
                .label_box_alpha(0.85)
                .label_offset(0.2);
            ax.camera(48.0, 45.0)
                .zoom(1.1)
                .range_3d(-1.1, 1.1, -1.1, 1.1, -1.1, 1.1)
                .light_dir(-0.3, 0.6, 0.7)
                .title("Shaded sphere")
                .title_font_size(10.0)
                .padding(6.0);
        }
        {
            let ax = fig.axes_3d(0, 1);
            let mut surf = Surface3D::new(&x, &y, &z);
            surf.color_str("#2f6f9f").wireframe(true);
            ax.add_surface(surf);
            let mut c = Curve3D::new(&[-1.0, 1.0], &[0.0, 0.0], &[0.0, 0.0]);
            c.stroke(Stroke::curve(PLUM));
            ax.add_curve(c);
            ax.triad([0.0, 0.0, 0.0], 0.5)
                .colors(TERRACOTTA, STEEL_BLUE, PLUM)
                .labels("x", "y", "")
                .label_box(false);
        }
        let svg1 = fig.finish();
        let svg2 = fig.finish();
        assert_eq!(svg1, svg2);
        assert!(svg1.contains("<polygon"));
        assert!(svg1.contains("<line"));
        assert!(svg1.contains("Shaded sphere"));
        assert!(svg1.contains("(a)"));
        assert!(svg1.contains("(b)"));
    }

    #[test]
    fn surface3d_handles_no_edges_empty_ragged_and_nonfinite_inputs() {
        let ax = Axes3D::default();
        let mut canvas = Canvas::new(200.0, 200.0);
        ax.render_to(&mut canvas, Rect::new(0.0, 0.0, 200.0, 200.0));
        assert!(!canvas.finish().contains("<polygon"));

        // Flat constructor + no_edges + explicit edge_width(0.0) + ragged grid + non-finite values.
        let mut s_empty = Surface3D::new(&[], &[], &[]);
        s_empty.color_str("not-a-color").edge_width(-1.0).edge_width(0.2);
        assert_eq!(s_empty.nu, 0);

        let mut ax2 = Axes3D::new();
        ax2.surface_flat(2, 2, &[0.0, 1.0, 0.0, 1.0], &[0.0, 0.0, 1.0, 1.0], &[0.0, 0.0, 0.0, 0.2])
            .no_edges();
        // Second surface with a NaN vertex and a degenerate collapsed quad.
        ax2.surface_flat(
            2,
            3,
            &[0.0, 0.0, f64::NAN, 0.0, 0.0, 1.0],
            &[0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            &[0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
        )
        .edge_width(0.0);
        ax2.curve(&[0.0, f64::NAN, 1.0], &[0.0, 0.0, 1.0], &[0.0, 0.0, 1.0]);
        ax2.range_3d(1.0, 0.0, 1.0, 0.0, 1.0, 0.0); // reversed bounds auto-swap
        ax2.triad([f64::NAN, 0.0, 0.0], -1.0); // non-finite triad safely skipped
        let mut c2 = Canvas::new(200.0, 200.0);
        ax2.render_to(&mut c2, Rect::new(0.0, 0.0, 200.0, 200.0));
        let svg = c2.finish();
        assert!(svg.contains("<polygon"));
        assert!(svg.contains("stroke=\"none\""));
    }

    #[test]
    fn figure_mixes_2d_and_3d_panels_cleanly() {
        let mut fig = Figure::new(420.0, 200.0);
        fig.grid(2, 2).share_x(true).share_y(true).align_labels(true);
        fig.axes(0, 0).plot(&[0.0, 1.0], &[0.0, 1.0]).label("2D");
        fig.axes(1, 0).plot(&[0.0, 2.0], &[0.0, 2.0]);
        let (x, y, z) = sphere_grid(8, 12, 0.5);
        // Test AutoSeam shading, edge_width before edge_color, and invalid setter guards.
        {
            let ax3d = fig.axes_3d(0, 1);
            ax3d.surface(&x, &y, &z)
                .color(STEEL_BLUE)
                .alpha(f64::NAN)
                .shading(f64::NAN, -1.0, f64::INFINITY);
            ax3d.camera(f64::NAN, f64::NAN)
                .zoom(-1.0)
                .light_dir(0.0, 0.0, 0.0)
                .title_font_size(-1.0)
                .padding(-1.0);
            ax3d.triad([0.0, 0.0, 0.0], 0.3)
                .line_width(-1.0)
                .label_font_size(-1.0)
                .label_box_alpha(f64::NAN)
                .label_offset(-1.0);
        }
        // Accessing the same 3D slot again reuses it; span helper works too.
        fig.axes_3d(0, 1).camera(35.0, 40.0);
        let mut fig2 = Figure::new(400.0, 200.0);
        fig2.grid(1, 3);
        fig2.axes_3d_span(0..1, 0..2).surface(&x, &y, &z).edge_width(0.2).edge_color(Color::BLACK);
        fig2.axes_3d_span(0..1, 0..2).zoom(1.1);
        fig2.axes(0, 2).plot(&[0.0, 1.0], &[1.0, 0.0]);
        assert!(fig.finish().contains("<polygon"));
        assert!(fig2.finish().contains("<polygon"));

        // Degenerate surface (empty after construction, and collapsed triangle edge) + curve with width(-1).
        let mut ax_deg = Axes3D::new();
        ax_deg.surface(&[], &[], &[]);
        ax_deg
            .surface_flat(2, 2, &[0.0, 0.0, 0.0, 1.0], &[0.0, 0.0, 1.0, 1.0], &[0.0, 0.0, 0.0, 0.0])
            .wireframe(false);
        ax_deg.curve(&[0.0, 1.0], &[0.0, 1.0], &[0.0, 0.0]).width(-1.0);
        let mut canvas = Canvas::new(160.0, 160.0);
        ax_deg.render_to(&mut canvas, Rect::new(0.0, 0.0, 160.0, 160.0));
        assert!(canvas.finish().contains("<polygon"));
    }

    #[test]
    fn surface3d_colormap_box_and_aspect_work() {
        let n = 8;
        let mut x = vec![vec![0.0; n]; n];
        let mut y = vec![vec![0.0; n]; n];
        let mut z = vec![vec![0.0; n]; n];
        for i in 0..n {
            let xi = i as f64 / (n - 1) as f64;
            for j in 0..n {
                let yj = j as f64 / (n - 1) as f64;
                x[i][j] = xi;
                y[i][j] = yj;
                z[i][j] = 10.0 * (-(xi - 0.5).powi(2) - (yj - 0.5).powi(2)).exp();
            }
        }
        let mut ax = Axes3D::new();
        ax.surface(&x, &y, &z)
            .colormap(Colormap::Terrain)
            .z_range(0.0, 10.0)
            .edge_color(Color::BLACK)
            .edge_width(0.3);
        ax.box_aspect([1.0, 1.0, 0.75])
            .show_box(true)
            .labels("$x$", "$y$", "$z$")
            .tick_font_size(8.0)
            .camera(30.0, 210.0)
            .title("Terrain surface");
        let svg = ax.finish(320.0, 280.0);
        assert!(svg.contains("<rect x=\"0\" y=\"0\" width=\"320\" height=\"280\" stroke=\"none\" fill=\"#ffffff\""));
        assert!(svg.contains("<polygon"));
        assert!(svg.contains("Terrain surface"));

        ax.background(None);
        let svg_transparent = ax.finish(320.0, 280.0);
        assert!(!svg_transparent.contains("fill=\"#ffffff\""));

        // Exercise opposite camera octants, auto z_range, custom shading with colormap, flat z, empty labels, and save().
        let mut ax2 = Axes3D::new();
        let flat_z = vec![vec![2.0; n]; n];
        ax2.surface(&x, &y, &flat_z).colormap(Colormap::Viridis).shading(0.4, 0.5, 0.1);
        ax2.box_aspect([1.0, 1.0, 0.8]).show_box(true).labels("", "", "").camera(-25.0, 40.0);
        let path = std::env::temp_dir().join(format!("figsvg-axes3d-save-{}.svg", std::process::id()));
        ax2.save(&path, 240.0, 200.0).expect("save Axes3D");
        let saved = std::fs::read_to_string(&path).expect("read Axes3D svg");
        let _ = std::fs::remove_file(&path);
        assert!(saved.contains("<polygon"));

        // Reversed z_range auto-swaps, and empty surface z_range falls back cleanly.
        let mut s_rev = Surface3D::new(&x, &y, &z);
        s_rev.z_range(10.0, 0.0);
        assert_eq!(s_rev.resolved_z_range(), (0.0, 10.0));
        let s_empty = Surface3D::new(&[], &[], &[]);
        assert_eq!(s_empty.resolved_z_range(), (0.0, 1.0));
    }

    #[test]
    fn surface3d_box_draws_rotated_z_label() {
        let n = 6;
        let mut x = vec![vec![0.0; n]; n];
        let mut y = vec![vec![0.0; n]; n];
        let mut z = vec![vec![0.0; n]; n];
        for i in 0..n {
            let xi = i as f64 / (n - 1) as f64;
            for j in 0..n {
                let yj = j as f64 / (n - 1) as f64;
                x[i][j] = xi;
                y[i][j] = yj;
                z[i][j] = xi * xi + yj * yj;
            }
        }

        let mut ax = Axes3D::new();
        ax.surface(&x, &y, &z);
        ax.show_box(true).labels("x", "y", "Zed");
        let svg = ax.finish(320.0, 280.0);
        assert!(svg.contains("Zed"));
        assert!(svg.contains("rotate(-90"));

        ax.labels("x", "y", "");
        let svg_empty = ax.finish(320.0, 280.0);
        assert!(!svg_empty.contains("rotate(-90"));
    }

    fn polygon_tags(svg: &str) -> Vec<&str> {
        let mut tags = Vec::new();
        let mut rest = svg;
        while let Some(start) = rest.find("<polygon") {
            let tag = &rest[start..];
            let end = tag.find("/>").map_or(tag.len(), |k| k + 2);
            tags.push(&tag[..end]);
            rest = &tag[end..];
        }
        tags
    }

    fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
        let key = format!(" {name}=\"");
        let start = tag.find(&key)? + key.len();
        let end = tag[start..].find('"')? + start;
        Some(&tag[start..end])
    }

    #[test]
    fn surface3d_wireframe_follows_colormap_and_keeps_uniform_strokes() {
        let n = 8;
        let mut x = vec![vec![0.0; n]; n];
        let mut y = vec![vec![0.0; n]; n];
        let mut z = vec![vec![0.0; n]; n];
        for i in 0..n {
            let xi = i as f64 / (n - 1) as f64;
            for j in 0..n {
                let yj = j as f64 / (n - 1) as f64;
                x[i][j] = xi;
                y[i][j] = yj;
                z[i][j] = 10.0 * (-(xi - 0.5).powi(2) - (yj - 0.5).powi(2)).exp();
            }
        }

        let mut ax = Axes3D::new();
        ax.surface(&x, &y, &z).colormap(Colormap::Terrain).z_range(0.0, 10.0).wireframe(true);
        let svg = ax.finish(320.0, 280.0);
        let tags = polygon_tags(&svg);
        assert!(!tags.is_empty());
        let mut colors: Vec<&str> = tags.iter().filter_map(|tag| attr(tag, "stroke")).collect();
        colors.sort_unstable();
        colors.dedup();
        assert!(
            colors.len() >= 2,
            "colormapped wireframe must use at least two stroke colors, got {colors:?}"
        );
        assert!(
            !colors.contains(&"#2f6f9f"),
            "colormapped wireframe must not use the uniform surface color: {colors:?}"
        );

        let mut ax_uniform = Axes3D::new();
        ax_uniform.surface(&x, &y, &z).color(Color::BLACK).wireframe(true).edge_width(0.3);
        let svg_uniform = ax_uniform.finish(320.0, 280.0);
        let tags_uniform = polygon_tags(&svg_uniform);
        assert!(!tags_uniform.is_empty());
        for tag in tags_uniform {
            assert_eq!(attr(tag, "stroke"), Some("#000000"));
            assert_eq!(attr(tag, "stroke-width"), Some("0.3"));
        }
    }
}
