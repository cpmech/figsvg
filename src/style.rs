//! The frozen style table, publication color palette, strokes, fills, and plot markers.
//!
//! All dimensions are page pixels; at native size one pixel is 0.75 pt. Ink is black,
//! the page is transparent by default, and fills are either absent or a solid/translucent
//! color from the palette.

/// A static error message returned across the crate.
pub type StrError = &'static str;

/// Width of hairlines: hatching, leader lines, grids, and dashes.
pub const HAIRLINE_PX: f64 = 0.53;

/// Width of medium lines: arrows, dimension lines, axes spines, and visible edges.
pub const MEDIUM_PX: f64 = 0.93;

/// Width of heavy lines: model boundaries and panel frames.
pub const HEAVY_PX: f64 = 1.33;

/// Width of primary analytical curves (1.4 pt printed).
pub const CURVE_PX: f64 = 1.87;

/// Size of label text.
pub const LABEL_PX: f64 = 10.7;

/// Size of tick and legend text in plots.
pub const TICK_PX: f64 = 9.0;

/// Size of panel letters (`(a)`, `(b)`, ...).
pub const PANEL_LETTER_PX: f64 = 12.0;

/// Length of an arrowhead along its axis.
pub const ARROW_LENGTH_PX: f64 = 7.0;

/// Half-width of an arrowhead across its axis.
pub const ARROW_HALF_WIDTH_PX: f64 = 2.25;

/// Spacing between hatch lines.
pub const HATCH_SPACING_PX: f64 = 3.0;

/// Angle of hatch lines, in degrees.
pub const HATCH_ANGLE_DEG: f64 = 45.0;

/// Radius of a roller-support circle.
pub const ROLLER_RADIUS_PX: f64 = 2.6;

/// The dash pattern of a symmetry line: 4 px on, 3 px off.
pub const SYMMETRY_DASH: (f64, f64) = (4.0, 3.0);

/// Margin left around a model.
pub const MARGIN_PX: f64 = 6.0;

/// Offset of a dimension line from the geometry it measures.
pub const DIM_OFFSET_PX: f64 = 12.0;

/// Length by which an extension line runs past its dimension line.
pub const DIM_EXTENSION_PX: f64 = 3.0;

/// Accent color for outer or normal surfaces and upper branches.
pub const TERRACOTTA: Color = Color::new(0xc9, 0x55, 0x3d);

/// Accent color for inner or subloading surfaces and reference branches.
pub const STEEL_BLUE: Color = Color::new(0x2f, 0x6f, 0x9f);

/// Accent color for highlights and secondary markers.
pub const PLUM: Color = Color::new(0x6a, 0x4c, 0x93);

/// Muted forest green for multi-series curves and shaded regions.
pub const FOREST: Color = Color::new(0x2e, 0x7d, 0x5b);

/// Warm ochre for multi-series curves and secondary highlights.
pub const OCHRE: Color = Color::new(0xc4, 0x8a, 0x28);

/// Cool dark slate for reference curves and secondary axes.
pub const SLATE: Color = Color::new(0x4a, 0x60, 0x70);

/// Deep crimson for emphasis curves and critical envelopes.
pub const CRIMSON: Color = Color::new(0x9e, 0x2a, 0x4c);

/// Neutral gray for dashed envelopes and secondary branches.
pub const GRAY_MID: Color = Color::new(0x8c, 0x8c, 0x8c);

/// Light gray for grid lines and cross-panel alignment guides.
pub const GRAY_LIGHT: Color = Color::new(0xb5, 0xb5, 0xb5);

/// Soft terracotta tint for shaded callouts and highlighted regions.
pub const TERRACOTTA_TINT: Color = Color::new(0xf9, 0xec, 0xe9);

/// Soft steel-blue tint for shaded regions and secondary highlights.
pub const STEEL_BLUE_TINT: Color = Color::new(0xe8, 0xf0, 0xf6);

/// Soft plum tint for highlighted steps and extended algorithm blocks.
pub const PLUM_TINT: Color = Color::new(0xef, 0xeb, 0xf3);

/// Soft forest tint for shaded regions.
pub const FOREST_TINT: Color = Color::new(0xe9, 0xf3, 0xee);

/// Soft neutral gray tint for shaded regions.
pub const GRAY_TINT: Color = Color::new(0xf3, 0xf3, 0xf3);

/// Default publication-safe color cycle used for multi-series plots.
pub const PALETTE: [Color; 7] = [STEEL_BLUE, TERRACOTTA, FOREST, PLUM, OCHRE, SLATE, CRIMSON];

/// An opaque color in 8-bit sRGB channels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    /// Red channel.
    pub r: u8,
    /// Green channel.
    pub g: u8,
    /// Blue channel.
    pub b: u8,
}

impl Color {
    /// Opaque black, the default ink color.
    pub const BLACK: Color = Color { r: 0, g: 0, b: 0 };

    /// Opaque white, used for solid cut-outs and masked regions.
    pub const WHITE: Color = Color { r: 255, g: 255, b: 255 };

    /// Creates a color from 8-bit sRGB channels.
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Parses a `#rrggbb` or `#rgb` hexadecimal string, or a common named color.
    ///
    /// Recognized names include the crate palette (`steel_blue`, `terracotta`, `forest`,
    /// `plum`, `ochre`, `slate`, `crimson`, `gray_mid`, `gray_light`) and basic CSS names
    /// (`black`, `white`, `red`, `green`, `blue`, `gray`/`grey`, `orange`, `purple`, `cyan`,
    /// `magenta`, `yellow`, `navy`, `teal`, `brown`).
    ///
    /// # Errors
    ///
    /// Returns a static message if the string is not a recognized color name or valid hex code.
    pub fn parse(spec: &str) -> Result<Self, StrError> {
        let s = spec.trim();
        if let Some(hex) = s.strip_prefix('#') {
            return parse_hex(hex);
        }
        match s.to_ascii_lowercase().as_str() {
            "black" | "k" => Ok(Self::BLACK),
            "white" | "w" => Ok(Self::WHITE),
            "steel_blue" | "steelblue" => Ok(STEEL_BLUE),
            "terracotta" => Ok(TERRACOTTA),
            "forest" => Ok(FOREST),
            "plum" => Ok(PLUM),
            "ochre" => Ok(OCHRE),
            "slate" => Ok(SLATE),
            "crimson" => Ok(CRIMSON),
            "gray_mid" => Ok(GRAY_MID),
            "gray_light" => Ok(GRAY_LIGHT),
            "red" | "r" => Ok(Self::new(0xc9, 0x30, 0x2c)),
            "blue" | "b" => Ok(Self::new(0x1f, 0x5a, 0x99)),
            "green" | "g" => Ok(Self::new(0x28, 0x7d, 0x45)),
            "gray" | "grey" => Ok(GRAY_MID),
            "orange" => Ok(Self::new(0xd9, 0x77, 0x24)),
            "purple" => Ok(PLUM),
            "cyan" | "c" => Ok(Self::new(0x1f, 0x8a, 0x9c)),
            "magenta" | "m" => Ok(Self::new(0xa6, 0x3a, 0x7e)),
            "yellow" | "y" => Ok(Self::new(0xd4, 0xa7, 0x24)),
            "navy" => Ok(Self::new(0x1b, 0x36, 0x5d)),
            "teal" => Ok(Self::new(0x1f, 0x7a, 0x7a)),
            "brown" => Ok(Self::new(0x8c, 0x56, 0x3c)),
            _ => Err("invalid color specification"),
        }
    }

    /// Returns the color as a lowercase `#rrggbb` hexadecimal string.
    pub fn to_hex(self) -> String {
        let Color { r, g, b } = self;
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// Blends linearly between `self` (`t = 0`) and `other` (`t = 1`).
    ///
    /// Values of `t` outside `[0, 1]` are clamped; non-finite values default to `0`.
    pub fn lerp(self, other: Color, t: f64) -> Self {
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
        let mix = |a: u8, b: u8| -> u8 { (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round() as u8 };
        Self {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
        }
    }

    /// Mixes `self` over white with coverage `weight` (`0` is white, `1` is `self`).
    pub fn tint(self, weight: f64) -> Self {
        Self::WHITE.lerp(self, weight)
    }

    /// Wraps this color as an opaque [`Fill`].
    pub const fn fill(self) -> Fill {
        Fill::solid(self)
    }

    /// Wraps this color as a [`Fill`] with the given opacity in `[0, 1]`.
    pub fn fill_alpha(self, opacity: f64) -> Fill {
        Fill::new(self, opacity)
    }
}

/// Parses a 3-digit or 6-digit hexadecimal RGB string without its leading `#`.
fn parse_hex(hex: &str) -> Result<Color, StrError> {
    let bytes = hex.as_bytes();
    match bytes.len() {
        3 => {
            let r = hex_nibble(bytes[0])?;
            let g = hex_nibble(bytes[1])?;
            let b = hex_nibble(bytes[2])?;
            Ok(Color::new(r * 17, g * 17, b * 17))
        }
        6 => {
            let r = hex_byte(bytes[0], bytes[1])?;
            let g = hex_byte(bytes[2], bytes[3])?;
            let b = hex_byte(bytes[4], bytes[5])?;
            Ok(Color::new(r, g, b))
        }
        _ => Err("hex color must have 3 or 6 hex digits"),
    }
}

fn hex_nibble(b: u8) -> Result<u8, StrError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err("invalid hex digit in color"),
    }
}

fn hex_byte(hi: u8, lo: u8) -> Result<u8, StrError> {
    Ok((hex_nibble(hi)? << 4) | hex_nibble(lo)?)
}

/// A solid or translucent SVG fill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    /// Fill color.
    pub color: Color,
    /// Fill opacity in `[0, 1]`. Values of `1.0` omit `fill-opacity`.
    pub opacity: f64,
}

impl Fill {
    /// Creates an opaque fill of `color`.
    pub const fn solid(color: Color) -> Self {
        Self { color, opacity: 1.0 }
    }

    /// Creates a fill of `color` with `opacity` clamped to `[0, 1]`.
    ///
    /// A non-finite opacity defaults to `1.0`.
    pub fn new(color: Color, opacity: f64) -> Self {
        let opacity = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 1.0 };
        Self { color, opacity }
    }
}

impl From<Color> for Fill {
    fn from(color: Color) -> Self {
        Self::solid(color)
    }
}

/// The dash pattern of a stroked line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineStyle {
    /// Unbroken solid line (`-`).
    Solid,
    /// Standard dashed line (`--`), using [`SYMMETRY_DASH`] (`4 3`).
    Dashed,
    /// Dotted line (`:`), short strokes with even gaps.
    Dotted,
    /// Alternating dash-dot line (`-.`).
    DashDot,
    /// Two-element custom dash pattern `(on, off)` in page pixels.
    Pair(f64, f64),
    /// Four-element custom dash pattern `(on1, off1, on2, off2)` in page pixels.
    Quad(f64, f64, f64, f64),
}

impl LineStyle {
    /// Parses Matplotlib-style shorthands (`"-"`, `"--"`, `":"`, `"-."`) and names.
    ///
    /// # Errors
    ///
    /// Returns a static message if the line style string is unknown.
    pub fn parse(spec: &str) -> Result<Self, StrError> {
        match spec.trim().to_ascii_lowercase().as_str() {
            "-" | "solid" => Ok(Self::Solid),
            "--" | "dashed" => Ok(Self::Dashed),
            ":" | "dotted" => Ok(Self::Dotted),
            "-." | "dashdot" | "dash-dot" => Ok(Self::DashDot),
            _ => Err("unknown line style"),
        }
    }

    /// Returns whether all lengths in this dash pattern are finite and non-negative.
    pub(crate) fn is_valid(self) -> bool {
        match self {
            Self::Solid | Self::Dashed | Self::Dotted | Self::DashDot => true,
            Self::Pair(a, b) => a.is_finite() && b.is_finite() && a >= 0.0 && b >= 0.0,
            Self::Quad(a, b, c, d) => {
                a.is_finite() && b.is_finite() && c.is_finite() && d.is_finite() && a >= 0.0 && b >= 0.0 && c >= 0.0 && d >= 0.0
            }
        }
    }
}

/// The visual properties of a stroked line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// Line width in page pixels.
    pub width: f64,
    /// Line color.
    pub color: Color,
    /// Dash pattern.
    pub style: LineStyle,
    /// Stroke opacity in `[0, 1]`. Values of `1.0` omit `stroke-opacity`.
    pub opacity: f64,
}

impl Stroke {
    /// Returns an invisible stroke (`width = 0.0`) for borderless filled shapes.
    pub const fn none() -> Self {
        Self {
            width: 0.0,
            color: Color::BLACK,
            style: LineStyle::Solid,
            opacity: 1.0,
        }
    }

    /// Returns a black hairline with no dash.
    pub const fn hairline() -> Self {
        Self {
            width: HAIRLINE_PX,
            color: Color::BLACK,
            style: LineStyle::Solid,
            opacity: 1.0,
        }
    }

    /// Returns a black medium line with no dash.
    pub const fn medium() -> Self {
        Self {
            width: MEDIUM_PX,
            color: Color::BLACK,
            style: LineStyle::Solid,
            opacity: 1.0,
        }
    }

    /// Returns a black heavy line with no dash.
    pub const fn heavy() -> Self {
        Self {
            width: HEAVY_PX,
            color: Color::BLACK,
            style: LineStyle::Solid,
            opacity: 1.0,
        }
    }

    /// Returns a primary curve stroke in `color` at [`CURVE_PX`] width.
    pub const fn curve(color: Color) -> Self {
        Self {
            width: CURVE_PX,
            color,
            style: LineStyle::Solid,
            opacity: 1.0,
        }
    }

    /// Returns a black hairline carrying the symmetry-line dash pattern.
    pub const fn dashed() -> Self {
        Self {
            width: HAIRLINE_PX,
            color: Color::BLACK,
            style: LineStyle::Dashed,
            opacity: 1.0,
        }
    }

    /// Returns this stroke with a custom two-length dash pattern `(on, off)`.
    pub const fn with_dash(self, on: f64, off: f64) -> Self {
        Self {
            style: LineStyle::Pair(on, off),
            ..self
        }
    }

    /// Returns this stroke with the given [`LineStyle`].
    pub const fn with_style(self, style: LineStyle) -> Self {
        Self { style, ..self }
    }

    /// Returns this stroke with the given color.
    pub const fn with_color(self, color: Color) -> Self {
        Self { color, ..self }
    }

    /// Returns this stroke with the given width.
    pub const fn with_width(self, width: f64) -> Self {
        Self { width, ..self }
    }

    /// Returns this stroke with the given opacity clamped to `[0, 1]`.
    pub fn with_opacity(self, opacity: f64) -> Self {
        let opacity = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 1.0 };
        Self { opacity, ..self }
    }
}

/// Point marker shape for curves, scatter plots, and diagrams.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    /// No marker.
    None,
    /// Circle (`o`).
    Circle,
    /// Axis-aligned square (`s`).
    Square,
    /// Upward-pointing triangle (`^`).
    TriangleUp,
    /// Downward-pointing triangle (`v`).
    TriangleDown,
    /// Diamond (`D`).
    Diamond,
    /// Diagonal cross (`x`).
    Cross,
    /// Thick filled diagonal cross (`X`).
    FilledCross,
    /// Axis-aligned plus (`+`).
    Plus,
    /// Five-pointed star (`*`).
    Star,
}

impl Marker {
    /// Parses Matplotlib-style marker codes (`"o"`, `"s"`, `"^"`, `"v"`, `"D"`, `"x"`, `"X"`, `"+"`, `"*"`, `"none"`).
    ///
    /// # Errors
    ///
    /// Returns a static message if the marker code is unknown.
    pub fn parse(spec: &str) -> Result<Self, StrError> {
        match spec.trim() {
            "" | "none" | "None" => Ok(Self::None),
            "o" | "circle" => Ok(Self::Circle),
            "s" | "square" => Ok(Self::Square),
            "^" | "triangle_up" => Ok(Self::TriangleUp),
            "v" | "triangle_down" => Ok(Self::TriangleDown),
            "D" | "d" | "diamond" => Ok(Self::Diamond),
            "x" | "cross" => Ok(Self::Cross),
            "X" | "filled_cross" => Ok(Self::FilledCross),
            "+" | "plus" => Ok(Self::Plus),
            "*" | "star" => Ok(Self::Star),
            _ => Err("unknown marker shape"),
        }
    }
}

/// Visual styling of a point marker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkerStyle {
    /// Marker shape.
    pub shape: Marker,
    /// Outer diameter or span of the marker, in page pixels.
    pub size_px: f64,
    /// Interior fill (`None` for transparent, `Some(Color::WHITE.fill())` for hollow white).
    pub fill: Option<Fill>,
    /// Outline stroke of the marker.
    pub stroke: Stroke,
}

impl MarkerStyle {
    /// Creates a filled marker of `shape` in `color` at default size (`5.0 px`).
    pub const fn filled(shape: Marker, color: Color) -> Self {
        Self {
            shape,
            size_px: 5.0,
            fill: Some(Fill::solid(color)),
            stroke: Stroke {
                width: MEDIUM_PX,
                color,
                style: LineStyle::Solid,
                opacity: 1.0,
            },
        }
    }

    /// Creates a hollow (white-filled) marker of `shape` with an outline in `color`.
    pub const fn hollow(shape: Marker, color: Color) -> Self {
        Self {
            shape,
            size_px: 5.5,
            fill: Some(Fill::solid(Color::WHITE)),
            stroke: Stroke {
                width: MEDIUM_PX,
                color,
                style: LineStyle::Solid,
                opacity: 1.0,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_the_style_table() {
        assert_eq!(HAIRLINE_PX, 0.53);
        assert_eq!(MEDIUM_PX, 0.93);
        assert_eq!(HEAVY_PX, 1.33);
        assert_eq!(LABEL_PX, 10.7);
        assert_eq!(PANEL_LETTER_PX, 12.0);
        assert_eq!(ARROW_LENGTH_PX, 7.0);
        assert_eq!(ARROW_HALF_WIDTH_PX, 2.25);
        assert_eq!(HATCH_SPACING_PX, 3.0);
        assert_eq!(HATCH_ANGLE_DEG, 45.0);
        assert_eq!(ROLLER_RADIUS_PX, 2.6);
        assert_eq!(SYMMETRY_DASH, (4.0, 3.0));
        assert_eq!(MARGIN_PX, 6.0);
        assert_eq!(DIM_OFFSET_PX, 12.0);
        assert_eq!(DIM_EXTENSION_PX, 3.0);
    }

    #[test]
    fn curve_weight_and_palette_match_the_spec() {
        assert_eq!(CURVE_PX, 1.87);
        assert_eq!(TERRACOTTA.to_hex(), "#c9553d");
        assert_eq!(STEEL_BLUE.to_hex(), "#2f6f9f");
        assert_eq!(PLUM.to_hex(), "#6a4c93");
        assert_eq!(FOREST.to_hex(), "#2e7d5b");
        assert_eq!(OCHRE.to_hex(), "#c48a28");
        assert_eq!(SLATE.to_hex(), "#4a6070");
        assert_eq!(CRIMSON.to_hex(), "#9e2a4c");
        assert_eq!(GRAY_MID.to_hex(), "#8c8c8c");
        assert_eq!(GRAY_LIGHT.to_hex(), "#b5b5b5");
        assert_eq!(PALETTE.len(), 7);
    }

    #[test]
    fn colors_render_and_parse_correctly() {
        assert_eq!(Color::BLACK.to_hex(), "#000000");
        assert_eq!(Color::WHITE.to_hex(), "#ffffff");
        assert_eq!(Color::new(1, 2, 3).to_hex(), "#010203");
        assert_eq!(Color::new(18, 52, 86).to_hex(), "#123456");

        assert_eq!(Color::parse("#2f6f9f"), Ok(STEEL_BLUE));
        assert_eq!(Color::parse("#fff"), Ok(Color::WHITE));
        assert_eq!(Color::parse("#000"), Ok(Color::BLACK));
        assert_eq!(Color::parse("terracotta"), Ok(TERRACOTTA));
        assert_eq!(Color::parse("black"), Ok(Color::BLACK));
        assert!(Color::parse("#12345").is_err());
        assert!(Color::parse("not-a-color").is_err());
    }

    #[test]
    fn stroke_constructors_follow_the_table() {
        let hairline = Stroke::hairline();
        assert_eq!(hairline.width, HAIRLINE_PX);
        assert_eq!(hairline.color, Color::BLACK);
        assert_eq!(hairline.style, LineStyle::Solid);
        assert_eq!(hairline.opacity, 1.0);

        let medium = Stroke::medium();
        assert_eq!(medium.width, MEDIUM_PX);
        assert_eq!(medium.style, LineStyle::Solid);

        let heavy = Stroke::heavy();
        assert_eq!(heavy.width, HEAVY_PX);
        assert_eq!(heavy.style, LineStyle::Solid);

        let dashed = Stroke::dashed();
        assert_eq!(dashed.width, HAIRLINE_PX);
        assert_eq!(dashed.style, LineStyle::Dashed);
    }

    #[test]
    fn builders_replace_one_field_at_a_time() {
        let stroke = Stroke::hairline()
            .with_dash(1.0, 2.0)
            .with_color(Color::WHITE)
            .with_width(2.0)
            .with_opacity(0.5);
        assert_eq!(stroke.width, 2.0);
        assert_eq!(stroke.color, Color::WHITE);
        assert_eq!(stroke.style, LineStyle::Pair(1.0, 2.0));
        assert_eq!(stroke.opacity, 0.5);
    }

    #[test]
    fn line_style_and_marker_parsers_work() {
        assert_eq!(LineStyle::parse("-"), Ok(LineStyle::Solid));
        assert_eq!(LineStyle::parse("--"), Ok(LineStyle::Dashed));
        assert_eq!(LineStyle::parse(":"), Ok(LineStyle::Dotted));
        assert_eq!(LineStyle::parse("-."), Ok(LineStyle::DashDot));
        assert!(LineStyle::parse("wavy").is_err());

        assert_eq!(Marker::parse("o"), Ok(Marker::Circle));
        assert_eq!(Marker::parse("s"), Ok(Marker::Square));
        assert_eq!(Marker::parse("^"), Ok(Marker::TriangleUp));
        assert_eq!(Marker::parse("v"), Ok(Marker::TriangleDown));
        assert_eq!(Marker::parse("D"), Ok(Marker::Diamond));
        assert_eq!(Marker::parse("x"), Ok(Marker::Cross));
        assert_eq!(Marker::parse("X"), Ok(Marker::FilledCross));
        assert_eq!(Marker::parse("filled_cross"), Ok(Marker::FilledCross));
        assert_eq!(Marker::parse("+"), Ok(Marker::Plus));
        assert_eq!(Marker::parse("*"), Ok(Marker::Star));
        assert_eq!(Marker::parse("none"), Ok(Marker::None));
        assert!(Marker::parse("?").is_err());
    }

    #[test]
    fn tint_and_lerp_mix_deterministically() {
        assert_eq!(TERRACOTTA_TINT.to_hex(), "#f9ece9");
        assert_eq!(STEEL_BLUE_TINT.to_hex(), "#e8f0f6");
        assert_eq!(PLUM_TINT.to_hex(), "#efebf3");
        assert_eq!(GRAY_TINT.to_hex(), "#f3f3f3");

        assert_eq!(Color::WHITE.lerp(Color::BLACK, 0.0), Color::WHITE);
        assert_eq!(Color::WHITE.lerp(Color::BLACK, 1.0), Color::BLACK);
        assert_eq!(Color::WHITE.lerp(Color::BLACK, f64::NAN), Color::WHITE);
        assert_eq!(Color::WHITE.lerp(Color::BLACK, 2.0), Color::BLACK);
        assert_eq!(PLUM.tint(0.11), PLUM_TINT);
    }
}
