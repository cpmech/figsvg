//! Histogram binning and rendering styles (side-by-side bars, stacked bars, step, and step-filled).

use crate::style::{Color, Stroke, CURVE_PX, HAIRLINE_PX};

/// Binning strategy for a [`Histogram`].
#[derive(Clone, Debug, Default, PartialEq)]
pub enum BinSpec {
    /// Automatic bin count using Freedman-Diaconis (with Sturges fallback), clamped to `5..=32`.
    #[default]
    Auto,
    /// Fixed number of equal-width bins (`>= 1`).
    Count(usize),
    /// Explicit strictly increasing bin edges (`edges.len() >= 2`).
    Edges(Vec<f64>),
}

/// Visual drawing style of a [`Histogram`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HistStyle {
    /// Traditional vertical bars; multiple series sit side by side within each bin.
    #[default]
    Bar,
    /// Vertical bars stacked on top of each other across series.
    BarStacked,
    /// Unfilled stepped outline (ideal for comparing overlapping distributions).
    Step,
    /// Filled stepped polygon with outline.
    StepFilled,
}

/// A single-series or multi-series histogram.
#[derive(Clone, Debug, PartialEq)]
pub struct Histogram {
    pub(crate) series: Vec<Vec<f64>>,
    pub(crate) labels: Vec<String>,
    pub(crate) colors: Vec<Color>,
    pub(crate) bins: BinSpec,
    pub(crate) range: Option<(f64, f64)>,
    pub(crate) style: HistStyle,
    pub(crate) density: bool,
    pub(crate) alpha: f64,
    pub(crate) line_width: Option<f64>,
    pub(crate) edge_color: Option<Color>,
}

impl Histogram {
    /// Creates a single-series histogram from raw sample `values`.
    pub fn new(values: &[f64]) -> Self {
        Self {
            series: vec![values.to_vec()],
            labels: vec![String::new()],
            colors: Vec::new(),
            bins: BinSpec::Auto,
            range: None,
            style: HistStyle::Bar,
            density: false,
            alpha: 0.82,
            line_width: None,
            edge_color: None,
        }
    }

    /// Creates a multi-series histogram sharing common bin edges.
    pub fn multi(series: &[&[f64]], labels: &[&str]) -> Self {
        let data: Vec<Vec<f64>> = series.iter().map(|s| s.to_vec()).collect();
        let lbls: Vec<String> = (0..data.len()).map(|i| labels.get(i).copied().unwrap_or("").to_string()).collect();
        Self {
            series: data,
            labels: lbls,
            colors: Vec::new(),
            bins: BinSpec::Auto,
            range: None,
            style: HistStyle::Bar,
            density: false,
            alpha: 0.82,
            line_width: None,
            edge_color: None,
        }
    }

    /// Sets the legend label of the first series (convenience for single-series histograms).
    pub fn label(&mut self, label: &str) -> &mut Self {
        if let Some(first) = self.labels.first_mut() {
            *first = label.to_string();
        }
        self
    }

    /// Sets legend labels for all series.
    pub fn labels(&mut self, labels: &[&str]) -> &mut Self {
        self.labels = (0..self.series.len()).map(|i| labels.get(i).copied().unwrap_or("").to_string()).collect();
        self
    }

    /// Sets a uniform color for a single-series histogram.
    pub fn color(&mut self, color: Color) -> &mut Self {
        self.colors = vec![color];
        self
    }

    /// Sets one color per series.
    pub fn colors(&mut self, colors: &[Color]) -> &mut Self {
        self.colors = colors.to_vec();
        self
    }

    /// Sets the number of equal-width bins (clamped to `1..=10_000`).
    pub fn bins(&mut self, count: usize) -> &mut Self {
        self.bins = BinSpec::Count(count.clamp(1, 10_000));
        self
    }

    /// Sets explicit bin edges.
    pub fn bin_edges(&mut self, edges: &[f64]) -> &mut Self {
        self.bins = BinSpec::Edges(edges.to_vec());
        self
    }

    /// Restricts binning to `[min, max]`.
    pub fn range(&mut self, min: f64, max: f64) -> &mut Self {
        if min.is_finite() && max.is_finite() && min < max {
            self.range = Some((min, max));
        }
        self
    }

    /// Sets the histogram drawing style (`Bar`, `BarStacked`, `Step`, `StepFilled`).
    pub fn style(&mut self, style: HistStyle) -> &mut Self {
        self.style = style;
        self
    }

    /// Switches between stacked (`BarStacked`) and side-by-side (`Bar`) bars.
    pub fn stacked(&mut self, flag: bool) -> &mut Self {
        self.style = if flag { HistStyle::BarStacked } else { HistStyle::Bar };
        self
    }

    /// Normalizes bin heights to a probability density (total area = 1 per series) when `true`.
    pub fn density(&mut self, flag: bool) -> &mut Self {
        self.density = flag;
        self
    }

    /// Sets fill opacity in `[0, 1]`.
    pub fn alpha(&mut self, alpha: f64) -> &mut Self {
        if alpha.is_finite() {
            self.alpha = alpha.clamp(0.0, 1.0);
        }
        self
    }

    /// Sets the outline stroke width (particularly useful for [`HistStyle::Step`]).
    pub fn line_width(&mut self, width_px: f64) -> &mut Self {
        if width_px.is_finite() && width_px >= 0.0 {
            self.line_width = Some(width_px);
        }
        self
    }

    /// Sets an explicit outline color (by default dark/series color depending on style).
    pub fn edge_color(&mut self, color: Color) -> &mut Self {
        self.edge_color = Some(color);
        self
    }

    /// Resolves stroke for series `idx` with base `color`.
    pub(crate) fn resolved_stroke(&self, color: Color) -> Stroke {
        match self.style {
            HistStyle::Step => Stroke::curve(self.edge_color.unwrap_or(color)).with_width(self.line_width.unwrap_or(CURVE_PX)),
            HistStyle::StepFilled => Stroke::medium()
                .with_color(self.edge_color.unwrap_or(color))
                .with_width(self.line_width.unwrap_or(1.1)),
            HistStyle::Bar | HistStyle::BarStacked => Stroke::hairline()
                .with_color(self.edge_color.unwrap_or(Color::WHITE))
                .with_width(self.line_width.unwrap_or(HAIRLINE_PX)),
        }
    }

    /// Computes shared bin edges and per-series bin heights (counts or densities).
    pub(crate) fn compute(&self) -> ComputedHistogram {
        let mut all_finite: Vec<f64> = self.series.iter().flat_map(|s| s.iter().copied()).filter(|v| v.is_finite()).collect();
        if all_finite.is_empty() {
            return ComputedHistogram {
                edges: Vec::new(),
                heights: Vec::new(),
            };
        }
        all_finite.sort_by(|a, b| a.total_cmp(b));

        let edges = match &self.bins {
            BinSpec::Edges(raw) => {
                let mut e: Vec<f64> = raw.iter().copied().filter(|v| v.is_finite()).collect();
                e.sort_by(|a, b| a.total_cmp(b));
                e.dedup();
                e
            }
            BinSpec::Count(n) => {
                let (lo, hi) = self.resolved_range(&all_finite);
                equal_edges(lo, hi, (*n).max(1))
            }
            BinSpec::Auto => {
                let (lo, hi) = self.resolved_range(&all_finite);
                let count = auto_bin_count(&all_finite, lo, hi);
                equal_edges(lo, hi, count)
            }
        };

        if edges.len() < 2 {
            return ComputedHistogram {
                edges: Vec::new(),
                heights: Vec::new(),
            };
        }

        let n_bins = edges.len() - 1;
        let lo = edges[0];
        let hi = edges[n_bins];
        let mut heights = Vec::with_capacity(self.series.len());

        for s in &self.series {
            let mut counts = vec![0.0_f64; n_bins];
            let mut total = 0.0_f64;
            for &v in s {
                if !v.is_finite() || v < lo || v > hi {
                    continue;
                }
                let bin = if v == hi {
                    n_bins - 1
                } else {
                    match edges.binary_search_by(|e| e.total_cmp(&v)) {
                        Ok(idx) => idx.min(n_bins - 1),
                        Err(idx) => idx.saturating_sub(1).min(n_bins - 1),
                    }
                };
                counts[bin] += 1.0;
                total += 1.0;
            }
            if self.density && total > 0.0 {
                for b in 0..n_bins {
                    let w = edges[b + 1] - edges[b];
                    if w > 0.0 {
                        counts[b] /= total * w;
                    }
                }
            }
            heights.push(counts);
        }

        ComputedHistogram { edges, heights }
    }

    fn resolved_range(&self, sorted: &[f64]) -> (f64, f64) {
        if let Some((lo, hi)) = self.range {
            return (lo, hi);
        }
        let lo = sorted[0];
        let hi = sorted[sorted.len() - 1];
        if (hi - lo).abs() < 1e-12 {
            (lo - 0.5, hi + 0.5)
        } else {
            (lo, hi)
        }
    }
}

pub(crate) struct ComputedHistogram {
    pub(crate) edges: Vec<f64>,
    pub(crate) heights: Vec<Vec<f64>>,
}

fn equal_edges(lo: f64, hi: f64, n_bins: usize) -> Vec<f64> {
    let step = (hi - lo) / n_bins as f64;
    let mut edges = Vec::with_capacity(n_bins + 1);
    for i in 0..n_bins {
        edges.push(lo + i as f64 * step);
    }
    edges.push(hi);
    edges
}

/// Freedman-Diaconis rule with Sturges fallback, clamped to a readable publication count (`5..=30`).
fn auto_bin_count(sorted: &[f64], lo: f64, hi: f64) -> usize {
    let n = sorted.len();
    if n <= 2 {
        return 1;
    }
    let sturges = ((n as f64).log2().ceil() as usize + 1).clamp(4, 24);
    let q1 = sorted[n / 4];
    let q3 = sorted[(3 * n) / 4];
    let iqr = q3 - q1;
    if iqr > 1e-12 {
        let fd_width = 2.0 * iqr / (n as f64).cbrt();
        if fd_width > 1e-12 {
            let count = ((hi - lo) / fd_width).ceil() as usize;
            return count.clamp(5, 30);
        }
    }
    sturges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn histogram_binning_and_density_normalization_are_exact() {
        let data = [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0];
        let mut h = Histogram::new(&data);
        h.bins(4).range(0.0, 4.0);
        let c = h.compute();
        assert_eq!(c.edges, vec![0.0, 1.0, 2.0, 3.0, 4.0]);
        assert_eq!(c.heights[0], vec![2.0, 2.0, 2.0, 3.0]);

        h.density(true);
        let d = h.compute();
        let area: f64 = d.heights[0].iter().sum::<f64>();
        assert!((area - 1.0).abs() < 1e-12);

        // Exercise guards, empty/duplicate edges, out-of-range filtering, zero-total density, and auto_bin_count branches.
        let mut bad = Histogram::new(&[1.0, 2.0]);
        bad.bin_edges(&[1.0]).range(5.0, 2.0).alpha(f64::NAN).line_width(-1.0);
        assert!(bad.compute().edges.is_empty());

        let mut filtered = Histogram::new(&[-5.0, f64::NAN, 1.0, 2.0, 10.0]);
        filtered.range(0.0, 4.0).bins(4);
        assert_eq!(filtered.compute().heights[0].iter().sum::<f64>(), 2.0);

        let mut zero_dens = Histogram::new(&[10.0, 20.0]);
        zero_dens.range(0.0, 5.0).density(true);
        assert_eq!(zero_dens.compute().heights[0].iter().sum::<f64>(), 0.0);

        // Auto bin count: n <= 2 returns 1 bin; constant data hits Sturges fallback.
        assert_eq!(Histogram::new(&[1.0, 2.0]).compute().edges.len(), 2);
        assert!(Histogram::new(&[5.0, 5.0, 5.0, 5.0, 5.0]).compute().edges.len() >= 2);
    }
}
