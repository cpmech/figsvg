//! The frozen style table for the figures.
//!
//! All dimensions are page pixels; at native size one pixel is 0.75 pt. Ink is black,
//! the page is transparent, and fills are either absent or a solid color from the palette.

/// Width of hairlines: hatching, leader lines, and dashes.
pub const HAIRLINE_PX: f64 = 0.53;

/// Width of medium lines: arrows, dimension lines, and visible edges.
pub const MEDIUM_PX: f64 = 0.93;

/// Width of heavy lines: model boundaries and panel frames.
pub const HEAVY_PX: f64 = 1.33;

/// Width of primary analytical curves (1.4 pt printed).
pub const CURVE_PX: f64 = 1.87;

/// Size of label text.
pub const LABEL_PX: f64 = 10.7;

/// Size of panel letters.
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

/// Neutral gray for dashed envelopes and secondary branches.
pub const GRAY_MID: Color = Color::new(0x8c, 0x8c, 0x8c);

/// Light gray for cross-panel alignment guides.
pub const GRAY_LIGHT: Color = Color::new(0xb5, 0xb5, 0xb5);

/// Soft terracotta tint for shaded callouts and highlighted regions.
pub const TERRACOTTA_TINT: Color = Color::new(0xf9, 0xec, 0xe9);

/// Soft steel-blue tint for shaded regions and secondary highlights.
pub const STEEL_BLUE_TINT: Color = Color::new(0xe8, 0xf0, 0xf6);

/// Soft plum tint for highlighted steps and extended algorithm blocks.
pub const PLUM_TINT: Color = Color::new(0xef, 0xeb, 0xf3);

/// Soft neutral gray tint for shaded regions.
pub const GRAY_TINT: Color = Color::new(0xf3, 0xf3, 0xf3);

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
}

/// The visual properties of a stroked line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// Line width in page pixels.
    pub width: f64,
    /// Line color.
    pub color: Color,
    /// Optional dash pattern as `(on, off)` lengths in page pixels.
    pub dash: Option<(f64, f64)>,
}

impl Stroke {
    /// Returns a black hairline with no dash.
    pub fn hairline() -> Self {
        Self {
            width: HAIRLINE_PX,
            color: Color::BLACK,
            dash: None,
        }
    }

    /// Returns a black medium line with no dash.
    pub fn medium() -> Self {
        Self {
            width: MEDIUM_PX,
            color: Color::BLACK,
            dash: None,
        }
    }

    /// Returns a black heavy line with no dash.
    pub fn heavy() -> Self {
        Self {
            width: HEAVY_PX,
            color: Color::BLACK,
            dash: None,
        }
    }

    /// Returns a black hairline carrying the symmetry-line dash pattern.
    pub fn dashed() -> Self {
        Self {
            width: HAIRLINE_PX,
            color: Color::BLACK,
            dash: Some(SYMMETRY_DASH),
        }
    }

    /// Returns this stroke with the dash pattern `(on, off)`.
    pub fn with_dash(self, on: f64, off: f64) -> Self {
        Self {
            dash: Some((on, off)),
            ..self
        }
    }

    /// Returns this stroke with the given color.
    pub fn with_color(self, color: Color) -> Self {
        Self { color, ..self }
    }

    /// Returns this stroke with the given width.
    pub fn with_width(self, width: f64) -> Self {
        Self { width, ..self }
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
        assert_eq!(GRAY_MID.to_hex(), "#8c8c8c");
        assert_eq!(GRAY_LIGHT.to_hex(), "#b5b5b5");
    }

    #[test]
    fn colors_render_as_hexadecimal() {
        assert_eq!(Color::BLACK.to_hex(), "#000000");
        assert_eq!(Color::WHITE.to_hex(), "#ffffff");
        assert_eq!(Color::new(1, 2, 3).to_hex(), "#010203");
        assert_eq!(Color::new(18, 52, 86).to_hex(), "#123456");
    }

    #[test]
    fn stroke_constructors_follow_the_table() {
        let hairline = Stroke::hairline();
        assert_eq!(hairline.width, HAIRLINE_PX);
        assert_eq!(hairline.color, Color::BLACK);
        assert_eq!(hairline.dash, None);

        let medium = Stroke::medium();
        assert_eq!(medium.width, MEDIUM_PX);
        assert_eq!(medium.dash, None);

        let heavy = Stroke::heavy();
        assert_eq!(heavy.width, HEAVY_PX);
        assert_eq!(heavy.dash, None);

        let dashed = Stroke::dashed();
        assert_eq!(dashed.width, HAIRLINE_PX);
        assert_eq!(dashed.dash, Some(SYMMETRY_DASH));
    }

    #[test]
    fn builders_replace_one_field_at_a_time() {
        let stroke = Stroke::hairline().with_dash(1.0, 2.0).with_color(Color::WHITE).with_width(2.0);
        assert_eq!(stroke.width, 2.0);
        assert_eq!(stroke.color, Color::WHITE);
        assert_eq!(stroke.dash, Some((1.0, 2.0)));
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
