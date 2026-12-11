//! Vertical and horizontal bar charts, grouped/stacked bars, error bars, and value labels.

use crate::style::{Color, Stroke, MEDIUM_PX};

/// Placement of numeric value labels drawn on bars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarLabelPos {
    /// No value labels.
    #[default]
    None,
    /// Placed just beyond the bar tip (outer edge).
    Edge,
    /// Centered inside each bar.
    Center,
}

/// A bar chart series (vertical or horizontal, numeric or categorical).
#[derive(Clone, Debug, PartialEq)]
pub struct BarPlot {
    pub(crate) positions: Vec<f64>,
    pub(crate) values: Vec<f64>,
    pub(crate) categories: Vec<String>,
    pub(crate) bottom: Vec<f64>,
    pub(crate) errors: Vec<f64>,
    pub(crate) bar_width: f64,
    pub(crate) horizontal: bool,
    pub(crate) color: Option<Color>,
    pub(crate) colors: Vec<Color>,
    pub(crate) alpha: f64,
    pub(crate) edge: Stroke,
    pub(crate) value_labels: BarLabelPos,
    pub(crate) label_decimals: Option<usize>,
    pub(crate) label: String,
}

impl BarPlot {
    /// Creates a vertical bar series at numeric `positions` with heights `values`.
    pub fn new(positions: &[f64], values: &[f64]) -> Self {
        let n = positions.len().min(values.len());
        Self {
            positions: positions[..n].to_vec(),
            values: values[..n].to_vec(),
            categories: Vec::new(),
            bottom: Vec::new(),
            errors: Vec::new(),
            bar_width: 0.72,
            horizontal: false,
            color: None,
            colors: Vec::new(),
            alpha: 0.90,
            edge: Stroke::hairline().with_color(Color::BLACK),
            value_labels: BarLabelPos::None,
            label_decimals: None,
            label: String::new(),
        }
    }

    /// Creates a categorical bar series at `0, 1, 2, ...` with category tick labels.
    pub fn from_categories(categories: &[&str], values: &[f64]) -> Self {
        let n = categories.len().min(values.len());
        let positions: Vec<f64> = (0..n).map(|i| i as f64).collect();
        let mut bar = Self::new(&positions, &values[..n]);
        bar.categories = categories[..n].iter().map(|s| (*s).to_string()).collect();
        bar
    }

    /// Sets the legend label for this bar series.
    pub fn label(&mut self, label: &str) -> &mut Self {
        self.label = label.to_string();
        self
    }

    /// Sets a uniform fill color for all bars in this series.
    pub fn color(&mut self, color: Color) -> &mut Self {
        self.color = Some(color);
        self.colors.clear();
        self
    }

    /// Sets per-bar fill colors (cycled if fewer colors than bars).
    pub fn colors(&mut self, colors: &[Color]) -> &mut Self {
        self.colors = colors.to_vec();
        self
    }

    /// Sets the fill opacity in `[0, 1]` (default `0.90`).
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        if alpha.is_finite() {
            self.alpha = alpha.clamp(0.0, 1.0);
        }
        self
    }

    /// Sets the bar outline stroke (use [`Stroke::none`] for borderless bars).
    pub fn edge(&mut self, stroke: Stroke) -> &mut Self {
        self.edge = stroke;
        self
    }

    /// Sets the bar width (or height when horizontal) in data coordinates (default `0.72`).
    pub fn bar_width(&mut self, width: f64) -> &mut Self {
        if width.is_finite() && width > 0.0 {
            self.bar_width = width;
        }
        self
    }

    /// Draws horizontal bars when `true` (values along x, categories/positions along y).
    pub fn horizontal(&mut self, flag: bool) -> &mut Self {
        self.horizontal = flag;
        self
    }

    /// Sets baseline offsets for stacked bar charts (one per bar).
    pub fn bottom(&mut self, offsets: &[f64]) -> &mut Self {
        self.bottom = offsets.to_vec();
        self
    }

    /// Sets symmetric error-bar half-lengths (one per bar).
    pub fn errors(&mut self, errors: &[f64]) -> &mut Self {
        self.errors = errors.to_vec();
        self
    }

    /// Enables value labels at [`BarLabelPos::Edge`] or [`BarLabelPos::Center`].
    pub fn value_labels(&mut self, pos: BarLabelPos) -> &mut Self {
        self.value_labels = pos;
        self
    }

    /// Sets fixed decimal places for bar value labels.
    pub fn label_decimals(&mut self, decimals: usize) -> &mut Self {
        self.label_decimals = Some(decimals.min(6));
        self
    }

    /// Resolves the fill color of bar `index`.
    pub(crate) fn bar_color(&self, index: usize, fallback: Color) -> Color {
        if !self.colors.is_empty() {
            self.colors[index % self.colors.len()]
        } else {
            self.color.unwrap_or(fallback)
        }
    }

    /// Resolves the baseline offset of bar `index` (`0.0` when not stacked).
    pub(crate) fn base_at(&self, index: usize) -> f64 {
        self.bottom.get(index).copied().filter(|v| v.is_finite()).unwrap_or(0.0)
    }

    /// Resolves the error half-length of bar `index`, if present and positive.
    pub(crate) fn error_at(&self, index: usize) -> Option<f64> {
        self.errors.get(index).copied().filter(|&e| e.is_finite() && e > 0.0)
    }

    /// Formats a bar value label cleanly.
    pub(crate) fn format_value(&self, v: f64) -> String {
        let clean = if v.abs() < 1e-12 { 0.0 } else { v };
        if let Some(d) = self.label_decimals {
            if clean < 0.0 {
                format!("−{:.d$}", clean.abs())
            } else {
                format!("{clean:.d$}")
            }
        } else if clean.abs() < 1e15 && (clean - clean.round()).abs() < 1e-9 {
            let n = clean.round() as i64;
            if n < 0 {
                format!("−{}", n.unsigned_abs())
            } else {
                format!("{n}")
            }
        } else if clean.abs() >= 1e15 {
            let sign = if clean < 0.0 { "−" } else { "" };
            format!("{sign}{:.2e}", clean.abs())
        } else {
            let mut s = format!("{:.2}", clean.abs());
            while s.ends_with('0') {
                s.pop();
            }
            if s.ends_with('.') {
                s.pop();
            }
            if clean < 0.0 {
                format!("−{s}")
            } else {
                s
            }
        }
    }

    /// Error-bar stroke.
    pub(crate) fn error_stroke() -> Stroke {
        Stroke::medium().with_width(MEDIUM_PX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::STEEL_BLUE;

    #[test]
    fn bar_plot_formatting_and_helpers_work() {
        let mut bar = BarPlot::new(&[0.0, 1.0, 2.0], &[10.0, 20.5, -3.25]);
        bar.color(STEEL_BLUE)
            .bottom(&[1.0, 2.0])
            .errors(&[0.5, 0.0, 1.5])
            .value_labels(BarLabelPos::Edge);
        assert_eq!(bar.base_at(0), 1.0);
        assert_eq!(bar.base_at(2), 0.0);
        assert_eq!(bar.error_at(0), Some(0.5));
        assert_eq!(bar.error_at(1), None);
        assert_eq!(bar.error_at(2), Some(1.5));
        assert_eq!(bar.format_value(10.0), "10");
        assert_eq!(bar.format_value(20.5), "20.5");
        assert_eq!(bar.format_value(-3.25), "−3.25");
        bar.label_decimals(1);
        assert_eq!(bar.format_value(10.0), "10.0");
    }
}
