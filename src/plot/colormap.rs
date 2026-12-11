//! Built-in scientific colormaps (sequential, diverging, topographic, and monochrome).
//!
//! Each colormap is a compact sRGB control-point ramp sampled via piecewise linear interpolation,
//! requiring zero external dependencies and producing deterministic `#rrggbb` colors.

use crate::style::{Color, StrError, GRAY_TINT, STEEL_BLUE, TERRACOTTA};

/// A built-in or custom scientific colormap.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Colormap {
    /// Perceptually uniform blue-teal-yellow sequential ramp (colorblind-safe, grayscale-monotonic).
    #[default]
    Viridis,
    /// Colorblind-optimized navy-slate-gold sequential ramp.
    Cividis,
    /// High-contrast dark-plum-orange-cream sequential ramp.
    Inferno,
    /// Classic diverging blue-white-red ramp (`RdBu` / `bwr`).
    RdBu,
    /// Muted publication diverging steel-blue to white to terracotta ramp.
    CoolWarm,
    /// Elevation/topographic green-ochre-brown-snow ramp.
    Terrain,
    /// Clean light-to-dark monochrome ramp for black-and-white print.
    Greys,
    /// Sequential pale-to-deep blue ramp (`Blues`), ideal for non-negative error fields.
    Blues,
    /// ColorBrewer sequential yellow-orange-red ramp (`YlOrRd`).
    YlOrRd,
    /// User-defined color stops evenly spaced across `[0, 1]`.
    Custom(Vec<Color>),
}

impl Colormap {
    /// Parses a colormap name case-insensitively (`"viridis"`, `"cividis"`, `"inferno"`,
    /// `"rdbu"`, `"bwr"`, `"coolwarm"`, `"terrain"`, `"greys"`, `"gray"`, `"blues"`, `"ylorrd"`).
    ///
    /// # Errors
    ///
    /// Returns a static message if the colormap name is unknown.
    pub fn parse(name: &str) -> Result<Self, StrError> {
        match name.trim().to_ascii_lowercase().as_str() {
            "viridis" => Ok(Self::Viridis),
            "cividis" => Ok(Self::Cividis),
            "inferno" => Ok(Self::Inferno),
            "rdbu" | "bwr" | "seismic" => Ok(Self::RdBu),
            "coolwarm" | "diverging" => Ok(Self::CoolWarm),
            "terrain" => Ok(Self::Terrain),
            "greys" | "grays" | "gray" | "grey" => Ok(Self::Greys),
            "blues" | "blue" => Ok(Self::Blues),
            "ylorrd" => Ok(Self::YlOrRd),
            _ => Err("unknown colormap name"),
        }
    }

    /// Samples this colormap at `t` in `[0, 1]` (clamped; non-finite defaults to `0.5`).
    pub fn sample(&self, t: f64) -> Color {
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.5 };
        let stops: &[Color] = match self {
            Self::Viridis => &VIRIDIS_STOPS,
            Self::Cividis => &CIVIDIS_STOPS,
            Self::Inferno => &INFERNO_STOPS,
            Self::RdBu => &RDBU_STOPS,
            Self::CoolWarm => &COOLWARM_STOPS,
            Self::Terrain => &TERRAIN_STOPS,
            Self::Greys => &GREYS_STOPS,
            Self::Blues => &BLUES_STOPS,
            Self::YlOrRd => &YLORRD_STOPS,
            Self::Custom(list) => {
                if list.is_empty() {
                    return Color::BLACK;
                }
                if list.len() == 1 {
                    return list[0];
                }
                return sample_stops(list, t);
            }
        };
        sample_stops(stops, t)
    }
}

fn sample_stops(stops: &[Color], t: f64) -> Color {
    let last = stops.len() - 1;
    let scaled = t * last as f64;
    let idx = (scaled.floor() as usize).min(last.saturating_sub(1));
    let frac = scaled - idx as f64;
    stops[idx].lerp(stops[idx + 1], frac)
}

const VIRIDIS_STOPS: [Color; 9] = [
    Color::new(0x44, 0x01, 0x54),
    Color::new(0x48, 0x27, 0x77),
    Color::new(0x3e, 0x49, 0x89),
    Color::new(0x31, 0x68, 0x8e),
    Color::new(0x26, 0x82, 0x8e),
    Color::new(0x1f, 0x9e, 0x89),
    Color::new(0x6d, 0xcc, 0x57),
    Color::new(0xb5, 0xde, 0x2b),
    Color::new(0xfd, 0xe7, 0x25),
];

const CIVIDIS_STOPS: [Color; 7] = [
    Color::new(0x00, 0x20, 0x4d),
    Color::new(0x24, 0x3e, 0x6c),
    Color::new(0x4e, 0x5a, 0x6f),
    Color::new(0x7c, 0x7b, 0x78),
    Color::new(0xa9, 0x9e, 0x73),
    Color::new(0xd4, 0xc1, 0x64),
    Color::new(0xfd, 0xe7, 0x38),
];

const INFERNO_STOPS: [Color; 9] = [
    Color::new(0x00, 0x00, 0x04),
    Color::new(0x1b, 0x0c, 0x41),
    Color::new(0x4a, 0x0c, 0x6b),
    Color::new(0x78, 0x1c, 0x6d),
    Color::new(0xa5, 0x2c, 0x60),
    Color::new(0xcf, 0x44, 0x46),
    Color::new(0xed, 0x69, 0x25),
    Color::new(0xfb, 0x9b, 0x06),
    Color::new(0xfc, 0xff, 0xa4),
];

const RDBU_STOPS: [Color; 9] = [
    Color::new(0x21, 0x66, 0xac),
    Color::new(0x43, 0x93, 0xc3),
    Color::new(0x92, 0xc5, 0xde),
    Color::new(0xd1, 0xe5, 0xf0),
    Color::new(0xf7, 0xf7, 0xf7),
    Color::new(0xfd, 0xdb, 0xc7),
    Color::new(0xf4, 0xa5, 0x82),
    Color::new(0xd6, 0x60, 0x4d),
    Color::new(0xb2, 0x18, 0x2b),
];

const COOLWARM_STOPS: [Color; 5] = [
    Color::new(0x1e, 0x4e, 0x79),
    STEEL_BLUE,
    GRAY_TINT,
    TERRACOTTA,
    Color::new(0x8e, 0x2b, 0x1c),
];

const TERRAIN_STOPS: [Color; 7] = [
    Color::new(0x33, 0x5c, 0x99),
    Color::new(0x3a, 0x9b, 0x8f),
    Color::new(0x74, 0xba, 0x6e),
    Color::new(0xd6, 0xd4, 0x83),
    Color::new(0xba, 0x8c, 0x5c),
    Color::new(0x9c, 0x77, 0x66),
    Color::new(0xf5, 0xf5, 0xf5),
];

const GREYS_STOPS: [Color; 5] = [
    Color::new(0xf7, 0xf7, 0xf7),
    Color::new(0xcc, 0xcc, 0xcc),
    Color::new(0x96, 0x96, 0x96),
    Color::new(0x52, 0x52, 0x52),
    Color::new(0x18, 0x18, 0x18),
];

const BLUES_STOPS: [Color; 7] = [
    Color::new(0xf7, 0xfb, 0xff),
    Color::new(0xde, 0xeb, 0xf7),
    Color::new(0xc6, 0xdb, 0xef),
    Color::new(0x9e, 0xca, 0xe1),
    Color::new(0x6b, 0xae, 0xd6),
    Color::new(0x31, 0x82, 0xbd),
    Color::new(0x08, 0x45, 0x94),
];

const YLORRD_STOPS: [Color; 9] = [
    Color::new(0xff, 0xff, 0xcc),
    Color::new(0xff, 0xed, 0xa0),
    Color::new(0xfe, 0xd9, 0x76),
    Color::new(0xfe, 0xb2, 0x4c),
    Color::new(0xfd, 0x8d, 0x3c),
    Color::new(0xfc, 0x4e, 0x2a),
    Color::new(0xe3, 0x1a, 0x1c),
    Color::new(0xbd, 0x00, 0x26),
    Color::new(0x80, 0x00, 0x26),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colormap_endpoints_and_parsing_work() {
        assert_eq!(Colormap::parse("viridis"), Ok(Colormap::Viridis));
        assert_eq!(Colormap::parse("RdBu"), Ok(Colormap::RdBu));
        assert_eq!(Colormap::parse("coolwarm"), Ok(Colormap::CoolWarm));
        assert_eq!(Colormap::parse("greys"), Ok(Colormap::Greys));
        assert_eq!(Colormap::parse("YlOrRd"), Ok(Colormap::YlOrRd));
        assert_eq!(Colormap::parse("ylorrd"), Ok(Colormap::YlOrRd));
        assert!(Colormap::parse("nonexistent").is_err());

        assert_eq!(Colormap::Viridis.sample(0.0), VIRIDIS_STOPS[0]);
        assert_eq!(Colormap::Viridis.sample(1.0), VIRIDIS_STOPS[8]);
        assert_eq!(Colormap::CoolWarm.sample(0.5), GRAY_TINT);
        assert_eq!(Colormap::YlOrRd.sample(0.0), YLORRD_STOPS[0]);
        assert_eq!(Colormap::YlOrRd.sample(1.0), YLORRD_STOPS[8]);
        assert_eq!(Colormap::YlOrRd.sample(0.5), YLORRD_STOPS[4]);
        assert_eq!(Colormap::YlOrRd.sample(0.25), YLORRD_STOPS[2]);

        let custom = Colormap::Custom(vec![Color::BLACK, Color::WHITE]);
        assert_eq!(custom.sample(0.0), Color::BLACK);
        assert_eq!(custom.sample(1.0), Color::WHITE);
    }
}
