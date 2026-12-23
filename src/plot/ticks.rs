//! Axis scales, nice tick generation, and publication-grade tick label formatting.

use std::f64::consts::PI;

/// Axis coordinate scaling.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scale {
    /// Linear coordinate mapping.
    #[default]
    Linear,
    /// Base-10 logarithmic coordinate mapping (positive values only).
    Log10,
    /// Symmetrical logarithmic coordinate mapping: linear inside `[-linthresh, linthresh]`,
    /// base-10 logarithmic outside, with the linear interval stretched by `linscale`.
    Symlog {
        /// Half-width of the central linear region (must be finite and positive).
        linthresh: f64,
        /// Visual width of the linear region measured in decades (must be finite and positive).
        linscale: f64,
    },
}

impl Scale {
    /// Returns whether this scale has valid finite parameters.
    pub(crate) fn is_valid(self) -> bool {
        match self {
            Self::Linear | Self::Log10 => true,
            Self::Symlog { linthresh, linscale } => linthresh.is_finite() && linthresh > 0.0 && linscale.is_finite() && linscale > 0.0,
        }
    }
}

/// Maps a finite data value `v` into the underlying monotonic coordinate of `scale`.
pub(crate) fn scale_forward(v: f64, scale: Scale) -> Option<f64> {
    if !v.is_finite() {
        return None;
    }
    match scale {
        Scale::Linear => Some(v),
        Scale::Log10 => (v > 0.0).then(|| v.log10()),
        Scale::Symlog { linthresh, linscale } => symlog_forward(v, linthresh, linscale),
    }
}

/// A collapsed data interval `[from, to]` along an axis, rendered with a `"Z"` break indicator
/// on the spine so values outside the hidden interval use the remaining axis span without compression.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisBreak {
    /// Lower data coordinate of the collapsed interval (`from < to`).
    pub from: f64,
    /// Upper data coordinate of the collapsed interval (`from < to`).
    pub to: f64,
    /// Optional explicit visual pixel span reserved for the break band (`None` uses the axis default).
    pub gap_px: Option<f64>,
}

impl AxisBreak {
    /// Creates an axis break collapsing the interval between `from` and `to`.
    ///
    /// If `from > to` the endpoints are swapped. Returns `None` when either endpoint is non-finite
    /// or when `from == to`.
    pub fn new(from: f64, to: f64) -> Option<Self> {
        if !from.is_finite() || !to.is_finite() || from == to {
            return None;
        }
        let (lo, hi) = if from < to { (from, to) } else { (to, from) };
        Some(Self {
            from: lo,
            to: hi,
            gap_px: None,
        })
    }

    /// Sets an explicit visual pixel width or height for the collapsed break band.
    ///
    /// Non-finite or non-positive values leave `gap_px` unchanged.
    pub fn with_gap_px(mut self, gap_px: f64) -> Self {
        if gap_px.is_finite() && gap_px > 0.0 {
            self.gap_px = Some(gap_px);
        }
        self
    }

    /// Resolves the fraction of `axis_px` occupied by the break band, clamped to `[0.02, 0.35]`.
    pub(crate) fn resolved_gap_frac(self, axis_px: f64, default_gap_px: f64) -> f64 {
        if !axis_px.is_finite() || axis_px <= 1.0 {
            return 0.10;
        }
        let raw_px = self.gap_px.unwrap_or(default_gap_px);
        let px = if raw_px.is_finite() && raw_px > 0.0 { raw_px } else { default_gap_px };
        let clamped_px = px.clamp(6.0, (axis_px * 0.35).max(6.0));
        (clamped_px / axis_px).clamp(0.02, 0.35)
    }

    /// Clamps this break to `[min, max]` and returns `Some` only when it overlaps `(min, max)`
    /// while leaving a positive uncollapsed active span under `scale`.
    pub(crate) fn resolve_on(self, min: f64, max: f64, scale: Scale) -> Option<Self> {
        if !min.is_finite() || !max.is_finite() || min >= max {
            return None;
        }
        let b0 = self.from.max(min);
        let b1 = self.to.min(max);
        if b0 >= b1 {
            return None;
        }
        let u_min = scale_forward(min, scale)?;
        let u_max = scale_forward(max, scale)?;
        let u0 = scale_forward(b0, scale)?;
        let u1 = scale_forward(b1, scale)?;
        let u_span = u_max - u_min;
        let d_active = (u0 - u_min).max(0.0) + (u_max - u1).max(0.0);
        if !u_span.is_finite() || u_span <= 0.0 || !d_active.is_finite() || d_active <= u_span * 1e-9 || u1 <= u0 {
            return None;
        }
        Some(Self {
            from: b0,
            to: b1,
            gap_px: self.gap_px,
        })
    }
}

/// Forward symmetrical-log transform matching base-10 `SymmetricalLogTransform`.
pub(crate) fn symlog_forward(v: f64, linthresh: f64, linscale: f64) -> Option<f64> {
    if !v.is_finite() || !linthresh.is_finite() || linthresh <= 0.0 || !linscale.is_finite() || linscale <= 0.0 {
        return None;
    }
    let adj = linscale / (1.0 - 0.1);
    let av = v.abs();
    let out = if av <= linthresh {
        v * adj
    } else {
        v.signum() * linthresh * (adj + (av / linthresh).log10())
    };
    out.is_finite().then_some(out)
}

/// Inverse of [`symlog_forward`].
pub(crate) fn symlog_inverse(t: f64, linthresh: f64, linscale: f64) -> Option<f64> {
    if !t.is_finite() || !linthresh.is_finite() || linthresh <= 0.0 || !linscale.is_finite() || linscale <= 0.0 {
        return None;
    }
    let adj = linscale / (1.0 - 0.1);
    let at = t.abs();
    let out = if at <= linthresh * adj {
        t / adj
    } else {
        t.signum() * linthresh * 10.0_f64.powf(at / linthresh - adj)
    };
    out.is_finite().then_some(out)
}

/// How ticks and tick labels are generated along an axis.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum TickSpec {
    /// Automatic nice ticks sized to the axis length.
    #[default]
    Auto,
    /// Automatic nice ticks targeting roughly `n` major ticks (`0` hides ticks).
    Count(usize),
    /// Fixed spacing between major ticks, with optional minor spacing and fixed decimals.
    Step {
        /// Spacing between consecutive major ticks (must be positive).
        major: f64,
        /// Optional spacing between minor ticks.
        minor: Option<f64>,
        /// Optional fixed decimal places for major tick labels.
        decimals: Option<usize>,
    },
    /// Multiples of `pi / 2`, formatted with inline LaTeX fractions (`$\pi/2$`, `$\pi$`, ...).
    MultipleOfPi {
        /// Optional number of minor subdivisions per `pi / 2` interval (for example `3` gives `pi / 6`).
        minor_subdivisions: Option<usize>,
    },
    /// Explicit tick positions and labels.
    Custom(Vec<(f64, String)>),
    /// Suppress all ticks and tick labels.
    None,
}

/// One labeled major tick mark along an axis.
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    /// Position in data coordinates.
    pub value: f64,
    /// Formatted label (may contain inline `$...$` math).
    pub label: String,
}

/// Generated major and minor ticks along one axis.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TickSet {
    /// Labeled major ticks inside the axis range.
    pub major: Vec<Tick>,
    /// Unlabeled minor tick positions inside the axis range.
    pub minor: Vec<f64>,
}

/// Generates major and minor ticks for `[min, max]` under `scale` and `spec`.
///
/// `axis_px` is the pixel length of the axis, used by [`TickSpec::Auto`] to avoid crowding.
pub fn generate_ticks(min: f64, max: f64, scale: Scale, spec: &TickSpec, axis_px: f64, vertical: bool) -> TickSet {
    if !min.is_finite() || !max.is_finite() || min >= max {
        return TickSet::default();
    }
    match spec {
        TickSpec::None => TickSet::default(),
        TickSpec::Custom(entries) => {
            let major = entries
                .iter()
                .filter(|(v, _)| v.is_finite() && *v >= min - 1e-12 && *v <= max + 1e-12)
                .map(|(v, l)| Tick { value: *v, label: l.clone() })
                .collect();
            TickSet { major, minor: Vec::new() }
        }
        TickSpec::MultipleOfPi { minor_subdivisions } => pi_ticks(min, max, *minor_subdivisions),
        TickSpec::Step { major, minor, decimals } => {
            if !major.is_finite() || *major <= 0.0 {
                return TickSet::default();
            }
            linear_step_ticks(min, max, *major, *minor, *decimals)
        }
        TickSpec::Count(0) => TickSet::default(),
        TickSpec::Count(n) => match scale {
            Scale::Linear => linear_auto_ticks(min, max, (*n).clamp(2, 16)),
            Scale::Log10 => log_ticks(min, max, (*n).clamp(2, 16)),
            Scale::Symlog { linthresh, linscale } => symlog_ticks(min, max, linthresh, linscale, (*n).clamp(2, 16)),
        },
        TickSpec::Auto => {
            let spacing_px = if vertical { 34.0 } else { 54.0 };
            let target = ((axis_px / spacing_px).round() as usize).clamp(3, if vertical { 7 } else { 8 });
            match scale {
                Scale::Linear => linear_auto_ticks(min, max, target),
                Scale::Log10 => log_ticks(min, max, target),
                Scale::Symlog { linthresh, linscale } => symlog_ticks(min, max, linthresh, linscale, target),
            }
        }
    }
}

/// Generates major and minor ticks for `[min, max]` when `axis_break` collapses `[from, to]`
/// into `gap_frac` of `axis_px`, omitting ticks inside `(from, to)` and sizing automatic steps to
/// the active uncollapsed span.
pub fn generate_ticks_with_break(
    min: f64,
    max: f64,
    scale: Scale,
    spec: &TickSpec,
    axis_px: f64,
    vertical: bool,
    axis_break: Option<AxisBreak>,
    gap_frac: f64,
) -> TickSet {
    let Some(brk) = axis_break.and_then(|b| b.resolve_on(min, max, scale)) else {
        return generate_ticks(min, max, scale, spec, axis_px, vertical);
    };
    let b0 = brk.from;
    let b1 = brk.to;
    let g = if gap_frac.is_finite() { gap_frac.clamp(0.02, 0.45) } else { 0.10 };
    let active_px = (axis_px * (1.0 - g)).max(24.0);

    match spec {
        TickSpec::None | TickSpec::Count(0) => TickSet::default(),
        TickSpec::Custom(entries) => {
            let tol = (b1 - b0).abs() * 1e-9;
            let major = entries
                .iter()
                .filter(|(v, _)| v.is_finite() && *v >= min - 1e-12 && *v <= max + 1e-12 && (*v <= b0 + tol || *v >= b1 - tol))
                .map(|(v, l)| Tick { value: *v, label: l.clone() })
                .collect();
            TickSet { major, minor: Vec::new() }
        }
        TickSpec::Step { major, minor, decimals } if scale == Scale::Linear => {
            if !major.is_finite() || *major <= 0.0 {
                return TickSet::default();
            }
            linear_broken_step_ticks(min, max, b0, b1, *major, *minor, *decimals)
        }
        TickSpec::Count(n) if scale == Scale::Linear => {
            let eps = (max - min).abs() * 1e-9;
            let anchored = usize::from((b0 - min).abs() <= eps) + usize::from((max - b1).abs() <= eps);
            let target = (*n).clamp(2, 16).saturating_sub(anchored).max(2);
            linear_broken_auto_ticks(min, max, b0, b1, target)
        }
        TickSpec::Auto if scale == Scale::Linear => {
            let spacing_px = if vertical { 34.0 } else { 54.0 };
            let target = ((active_px / spacing_px).round() as usize).clamp(3, if vertical { 7 } else { 8 });
            linear_broken_auto_ticks(min, max, b0, b1, target)
        }
        _ => filter_ticks_outside_break(generate_ticks(min, max, scale, spec, active_px, vertical), min, max, b0, b1),
    }
}

/// Filters a generated [`TickSet`] to exclude `(b0, b1)` while preserving anchored endpoints when
/// `b0 == min` or `b1 == max`.
fn filter_ticks_outside_break(set: TickSet, min: f64, max: f64, b0: f64, b1: f64) -> TickSet {
    let tol = (b1 - b0).abs() * 1e-9;
    let mut major: Vec<Tick> = set.major.into_iter().filter(|t| t.value <= b0 + tol || t.value >= b1 - tol).collect();
    let minor: Vec<f64> = set.minor.into_iter().filter(|&v| v <= b0 + tol || v >= b1 - tol).collect();
    let span_eps = (max - min).abs() * 1e-9;
    if (b0 - min).abs() <= span_eps && !major.iter().any(|t| (t.value - min).abs() <= span_eps.max(1e-12)) {
        major.insert(
            0,
            Tick {
                value: min,
                label: single_value_label(min),
            },
        );
    }
    if (max - b1).abs() <= span_eps && !major.iter().any(|t| (t.value - max).abs() <= span_eps.max(1e-12)) {
        major.push(Tick {
            value: max,
            label: single_value_label(max),
        });
    }
    TickSet { major, minor }
}

/// Selects a 1–2–2.5–5 nice step over the uncollapsed linear span `(b0 - min) + (max - b1)`.
fn linear_broken_auto_ticks(min: f64, max: f64, b0: f64, b1: f64, target: usize) -> TickSet {
    let d1 = (b0 - min).max(0.0);
    let d2 = (max - b1).max(0.0);
    let span = d1 + d2;
    let denom = (target.saturating_sub(1).max(1)) as f64;
    let raw = if span.is_finite() {
        span / denom
    } else {
        (d1 * 0.5 + d2 * 0.5) / (denom * 0.5)
    };
    let exp = raw.log10().floor();
    let mag = 10.0_f64.powf(exp);
    if !mag.is_finite() || mag <= 0.0 {
        return TickSet::default();
    }
    let mut step = mag;
    let mut minor_divs = 5;
    let mut best = usize::MAX;
    for (frac, divs) in [(0.5, 5), (1.0, 5), (2.0, 4), (2.5, 5), (5.0, 5), (10.0, 5)] {
        let candidate = frac * mag;
        if !candidate.is_finite() || candidate <= 0.0 {
            continue;
        }
        let c1 = if d1 > candidate * 1e-9 {
            aligned_tick_count(min, b0, candidate)
        } else {
            Some(0)
        };
        let c2 = if d2 > candidate * 1e-9 {
            aligned_tick_count(b1, max, candidate)
        } else {
            Some(0)
        };
        if let (Some(n1), Some(n2)) = (c1, c2) {
            let count = n1.saturating_add(n2);
            if count == 0 {
                continue;
            }
            let distance = count.abs_diff(target);
            if distance < best || (distance == best && candidate > step) {
                step = candidate;
                minor_divs = divs;
                best = distance;
            }
        }
    }
    let minor_step = step / minor_divs as f64;
    linear_broken_step_ticks(min, max, b0, b1, step, Some(minor_step), None)
}

/// Generates major and minor ticks at multiples of `step` across `[min, b0]` and `[b1, max]`,
/// including anchored single-point boundaries when `b0 == min` or `b1 == max`.
fn linear_broken_step_ticks(min: f64, max: f64, b0: f64, b1: f64, step: f64, minor_step: Option<f64>, decimals: Option<usize>) -> TickSet {
    let eps = step * 1e-9;
    let active_count = (((b0 - min).max(0.0) + (max - b1).max(0.0)) / step).abs();
    if !active_count.is_finite() || active_count > 500.0 {
        return TickSet::default();
    }

    let mut values: Vec<f64> = Vec::new();
    let push_unique = |vals: &mut Vec<f64>, raw: f64| {
        if !raw.is_finite() {
            return;
        }
        let v = if raw.abs() < eps { 0.0 } else { raw };
        if vals.last().is_none_or(|&prev| (v - prev).abs() > eps) {
            vals.push(v);
        }
    };

    if b0 - min <= eps {
        push_unique(&mut values, min);
    } else {
        let start_idx = ((min - eps) / step).ceil() as i64;
        let end_idx = ((b0 + eps) / step).floor() as i64;
        for idx in start_idx..=end_idx {
            let v = idx as f64 * step;
            if v >= min - eps && v <= b0 + eps {
                push_unique(&mut values, v);
            }
        }
    }

    if max - b1 <= eps {
        push_unique(&mut values, max);
    } else {
        let start_idx = ((b1 - eps) / step).ceil() as i64;
        let end_idx = ((max + eps) / step).floor() as i64;
        for idx in start_idx..=end_idx {
            let v = idx as f64 * step;
            if v >= b1 - eps && v <= max + eps {
                push_unique(&mut values, v);
            }
        }
    }

    let major = if let Some(d) = decimals {
        values
            .iter()
            .map(|&v| Tick {
                value: v,
                label: format_fixed(v, d),
            })
            .collect()
    } else {
        let scientific = should_use_scientific(&values) || step < 1e-6;
        let mut labels = format_value_labels(&values, scientific);
        for (v, lbl) in values.iter().zip(&mut labels) {
            let unaligned = ((v / step) - (v / step).round()).abs() > 1e-6;
            if unaligned && !parse_label_value(lbl).is_some_and(|parsed| (parsed - v).abs() <= v.abs().max(1.0) * 1e-9) {
                *lbl = single_value_label(*v);
            }
        }
        values.iter().zip(labels).map(|(&v, label)| Tick { value: v, label }).collect()
    };

    let mut minor = Vec::new();
    if let Some(ms) = minor_step {
        let minor_span = (((b0 - min).max(0.0) + (max - b1).max(0.0)) / ms).abs();
        if ms.is_finite() && ms > 0.0 && minor_span <= 400.0 {
            let m_eps = ms * 1e-9;
            for (seg_lo, seg_hi) in [(min, b0), (b1, max)] {
                if seg_hi - seg_lo <= m_eps {
                    continue;
                }
                let m_start = ((seg_lo - m_eps) / ms).ceil() as i64;
                let m_end = ((seg_hi + m_eps) / ms).floor() as i64;
                for idx in m_start..=m_end {
                    let v = idx as f64 * ms;
                    if v >= seg_lo - m_eps && v <= seg_hi + m_eps {
                        let is_major = values.iter().any(|&mv| (mv - v).abs() < ms * 1e-4);
                        if !is_major {
                            minor.push(v);
                        }
                    }
                }
            }
        }
    }

    TickSet { major, minor }
}

/// Computes a clean 1-2-2.5-5 nice step for a linear range `[min, max]`.
///
/// The step is the nice step whose aligned ticks land closest to `target`, so a range whose bounds
/// miss the step grid keeps its label density instead of dropping to two labels.
fn linear_auto_ticks(min: f64, max: f64, target: usize) -> TickSet {
    let denom = (target.saturating_sub(1).max(1)) as f64;
    let span = max - min;
    let raw = if span.is_finite() {
        span / denom
    } else {
        (max * 0.5 - min * 0.5) / (denom * 0.5)
    };
    let exp = raw.log10().floor();
    let mag = 10.0_f64.powf(exp);
    if !mag.is_finite() || mag <= 0.0 {
        return TickSet::default();
    }
    let mut step = mag;
    let mut minor_divs = 5;
    let mut best = usize::MAX;
    for (frac, divs) in [(1.0, 5), (2.0, 4), (2.5, 5), (5.0, 5), (10.0, 5)] {
        let candidate = frac * mag;
        if let Some(count) = aligned_tick_count(min, max, candidate) {
            let distance = count.abs_diff(target);
            if distance < best || (distance == best && candidate > step) {
                step = candidate;
                minor_divs = divs;
                best = distance;
            }
        }
    }
    let minor_step = step / minor_divs as f64;
    linear_step_ticks(min, max, step, Some(minor_step), None)
}

/// Number of multiples of `step` inside `[min, max]`, with the tolerance [`linear_step_ticks`] uses.
///
/// Returns `None` when `step` is not finite and positive, or when the scaled endpoints overflow.
fn aligned_tick_count(min: f64, max: f64, step: f64) -> Option<usize> {
    if !step.is_finite() || step <= 0.0 {
        return None;
    }
    let start = (min / step - 1e-9).ceil();
    let end = (max / step + 1e-9).floor();
    let count = end - start + 1.0;
    if !count.is_finite() {
        return None;
    }
    if count <= 0.0 {
        Some(0)
    } else {
        Some(count.min(usize::MAX as f64) as usize)
    }
}

/// Generates ticks at integer multiples of `step` inside `[min, max]`.
fn linear_step_ticks(min: f64, max: f64, step: f64, minor_step: Option<f64>, decimals: Option<usize>) -> TickSet {
    let eps = step * 1e-9;
    let span_count = ((max / step) - (min / step)).abs();
    if !span_count.is_finite() || span_count > 500.0 {
        return TickSet::default();
    }
    let start_idx = ((min - eps) / step).ceil() as i64;
    let end_idx = ((max + eps) / step).floor() as i64;
    let mut values = Vec::new();
    for idx in start_idx..=end_idx {
        let mut v = idx as f64 * step;
        if !v.is_finite() {
            continue;
        }
        if v.abs() < eps {
            v = 0.0;
        }
        if v >= min - eps && v <= max + eps {
            values.push(v);
        }
    }

    let major = if let Some(d) = decimals {
        values
            .iter()
            .map(|&v| Tick {
                value: v,
                label: format_fixed(v, d),
            })
            .collect()
    } else {
        let scientific = should_use_scientific(&values) || step < 1e-6;
        let mut labels = format_value_labels(&values, scientific);
        for (v, lbl) in values.iter().zip(&mut labels) {
            let unaligned = ((v / step) - (v / step).round()).abs() > 1e-6;
            if unaligned && !parse_label_value(lbl).is_some_and(|parsed| (parsed - v).abs() <= v.abs().max(1.0) * 1e-9) {
                *lbl = single_value_label(*v);
            }
        }
        values.iter().zip(labels).map(|(&v, label)| Tick { value: v, label }).collect()
    };

    let mut minor = Vec::new();
    if let Some(ms) = minor_step {
        if ms.is_finite() && ms > 0.0 && ((max / ms) - (min / ms)).abs() <= 400.0 {
            let m_eps = ms * 1e-9;
            let m_start = ((min - m_eps) / ms).ceil() as i64;
            let m_end = ((max + m_eps) / ms).floor() as i64;
            for idx in m_start..=m_end {
                let v = idx as f64 * ms;
                if v >= min - m_eps && v <= max + m_eps {
                    let is_major = values.iter().any(|&mv| (mv - v).abs() < ms * 1e-4);
                    if !is_major {
                        minor.push(v);
                    }
                }
            }
        }
    }

    TickSet { major, minor }
}

/// Generates base-10 logarithmic decade ticks and `2..=9` minor ticks inside `[min, max]`.
fn log_ticks(min: f64, max: f64, target: usize) -> TickSet {
    if min <= 0.0 || max <= 0.0 {
        return TickSet::default();
    }
    let e_min = min.log10().floor() as i32;
    let e_max = max.log10().ceil() as i32;
    let decades = (e_max - e_min).max(1);
    let stride = if decades as usize <= target {
        1
    } else {
        ((decades as f64) / (target as f64)).ceil().max(1.0) as i32
    };
    let use_powers = e_min <= -2 || e_max >= 3;

    let mut major = Vec::new();
    let mut minor = Vec::new();
    let mut e = e_min;
    while e <= e_max {
        let base = 10.0_f64.powi(e);
        if base.is_finite() && e.rem_euclid(stride) == 0 && base >= min * (1.0 - 1e-9) && base <= max * (1.0 + 1e-9) {
            let label = if use_powers {
                if e == 0 {
                    "$10^0$".to_string()
                } else {
                    format!("$10^{{{e}}}$")
                }
            } else {
                format_clean(base, (-e).max(0) as usize)
            };
            major.push(Tick { value: base, label });
        }
        if stride == 1 && base.is_finite() {
            for k in 2..=9 {
                let mv = k as f64 * base;
                if mv.is_finite() && mv > min * (1.0 + 1e-9) && mv < max * (1.0 - 1e-9) {
                    minor.push(mv);
                }
            }
        }
        e += 1;
    }

    // When a log axis spans fewer than two full decades, promote 2× and 5× sub-decades to labeled major ticks.
    if major.len() < 3 && stride == 1 {
        let mut expanded = Vec::new();
        let mut sub_minor = Vec::new();
        let mut exp = e_min;
        while exp <= e_max {
            let base = 10.0_f64.powi(exp);
            if !base.is_finite() {
                exp += 1;
                continue;
            }
            for k in 1..=9 {
                let v = k as f64 * base;
                if !v.is_finite() || v < min * (1.0 - 1e-9) || v > max * (1.0 + 1e-9) {
                    continue;
                }
                if k == 1 || k == 2 || k == 5 {
                    let label = if exp >= -3 && exp <= 3 {
                        format_clean(v, (-exp).max(0) as usize)
                    } else if k == 1 {
                        format!("$10^{{{exp}}}$")
                    } else {
                        format!("${k} \\times 10^{{{exp}}}$")
                    };
                    expanded.push(Tick { value: v, label });
                } else {
                    sub_minor.push(v);
                }
            }
            exp += 1;
        }
        if expanded.len() >= 2 {
            return TickSet {
                major: expanded,
                minor: sub_minor,
            };
        }
    }

    TickSet { major, minor }
}

/// Generates ticks at `0`, `±linthresh`, and `±10^k` with `10^k > linthresh` inside `[min, max]`,
/// falling back to log or linear ticks on narrow ranges and striding decades on wide ranges.
fn symlog_ticks(min: f64, max: f64, linthresh: f64, linscale: f64, target: usize) -> TickSet {
    if !linthresh.is_finite() || linthresh <= 0.0 || !linscale.is_finite() || linscale <= 0.0 {
        return TickSet::default();
    }
    let eps = linthresh * 1e-9;
    let in_range = |v: f64| -> bool {
        let tol = v.abs().max(linthresh) * 1e-9;
        v.is_finite() && v >= min - tol && v <= max + tol
    };

    let mut neg_decades: Vec<(i32, f64)> = Vec::new();
    if min < -linthresh {
        let e_lo = linthresh.log10().floor() as i32;
        let e_hi = (-min).log10().ceil() as i32;
        for e in (e_lo..=e_hi).rev() {
            let mag = 10.0_f64.powi(e);
            if mag.is_finite() && mag > linthresh * (1.0 + 1e-9) && in_range(-mag) {
                neg_decades.push((e, -mag));
            }
        }
    }
    let mut core = Vec::new();
    if -linthresh >= min - eps && -linthresh <= max + eps {
        core.push(-linthresh);
    }
    if 0.0 >= min - eps && 0.0 <= max + eps {
        core.push(0.0);
    }
    if linthresh >= min - eps && linthresh <= max + eps {
        core.push(linthresh);
    }
    let mut pos_decades: Vec<(i32, f64)> = Vec::new();
    if max > linthresh {
        let e_lo = linthresh.log10().floor() as i32;
        let e_hi = max.log10().ceil() as i32;
        for e in e_lo..=e_hi {
            let mag = 10.0_f64.powi(e);
            if mag.is_finite() && mag > linthresh * (1.0 + 1e-9) && in_range(mag) {
                pos_decades.push((e, mag));
            }
        }
    }

    let total = neg_decades.len() + core.len() + pos_decades.len();
    if total < 2 {
        if min >= linthresh * (1.0 - 1e-9) {
            let ts = log_ticks(min, max, target);
            if ts.major.len() >= 2 {
                return ts;
            }
            return linear_auto_ticks_at_least_two(min, max, target);
        }
        if max <= -linthresh * (1.0 - 1e-9) {
            let pos = log_ticks(-max, -min, target);
            if pos.major.len() >= 2 {
                let major = pos
                    .major
                    .into_iter()
                    .rev()
                    .map(|t| Tick {
                        value: -t.value,
                        label: format!("−{}", t.label),
                    })
                    .collect();
                let minor = pos.minor.into_iter().rev().map(|v| -v).collect();
                return TickSet { major, minor };
            }
            return linear_auto_ticks_at_least_two(min, max, target);
        }
        return linear_auto_ticks_at_least_two(min, max, target);
    }

    let thinned = if total > target + 1 && (!neg_decades.is_empty() || !pos_decades.is_empty()) {
        let kept_core: Vec<f64> = if core.contains(&0.0) { vec![0.0] } else { core.clone() };
        let n_decades = neg_decades.len() + pos_decades.len();
        let decade_budget = target.saturating_sub(kept_core.len()).max(2);
        let stride = if n_decades <= decade_budget {
            1
        } else {
            ((n_decades as f64) / (decade_budget as f64)).ceil().max(2.0) as i32
        };
        let anchor = if neg_decades.iter().any(|&(e, _)| e == 0) || pos_decades.iter().any(|&(e, _)| e == 0) {
            0
        } else {
            pos_decades.first().or(neg_decades.last()).map_or(0, |&(e, _)| e)
        };
        let mut thinned = Vec::new();
        for &(e, v) in &neg_decades {
            if (e - anchor).rem_euclid(stride) == 0 {
                thinned.push(v);
            }
        }
        thinned.extend_from_slice(&kept_core);
        for &(e, v) in &pos_decades {
            if (e - anchor).rem_euclid(stride) == 0 {
                thinned.push(v);
            }
        }
        if thinned.len() >= 2 {
            Some(thinned)
        } else {
            None
        }
    } else {
        None
    };

    let values = thinned.unwrap_or_else(|| {
        let mut all = Vec::with_capacity(total);
        all.extend(neg_decades.into_iter().map(|(_, v)| v));
        all.extend(core);
        all.extend(pos_decades.into_iter().map(|(_, v)| v));
        all
    });

    let scientific = should_use_scientific(&values);
    let labels = format_value_labels(&values, scientific);
    let major = values.into_iter().zip(labels).map(|(value, label)| Tick { value, label }).collect();
    TickSet { major, minor: Vec::new() }
}

/// Calls [`linear_auto_ticks`] and widens the target if needed so valid ranges yield at least two ticks.
fn linear_auto_ticks_at_least_two(min: f64, max: f64, target: usize) -> TickSet {
    let ts = linear_auto_ticks(min, max, target);
    if ts.major.len() >= 2 {
        ts
    } else {
        linear_auto_ticks(min, max, target.max(4))
    }
}

/// Generates ticks at multiples of `pi / 2`, formatted with LaTeX fractions.
fn pi_ticks(min: f64, max: f64, minor_subdivisions: Option<usize>) -> TickSet {
    let step = PI * 0.5;
    let eps = step * 1e-9;
    if ((max - min) / step) > 200.0 {
        return linear_auto_ticks(min, max, 6);
    }
    let start = ((min - eps) / step).ceil() as i64;
    let end = ((max + eps) / step).floor() as i64;
    let mut major = Vec::new();
    for k in start..=end {
        let v = k as f64 * step;
        if v >= min - eps && v <= max + eps {
            major.push(Tick {
                value: v,
                label: format_half_pi(k),
            });
        }
    }
    let mut minor = Vec::new();
    if let Some(sub) = minor_subdivisions.filter(|&n| n >= 2 && n <= 24) {
        let ms = step / sub as f64;
        let m_eps = ms * 1e-9;
        let m_start = ((min - m_eps) / ms).ceil() as i64;
        let m_end = ((max + m_eps) / ms).floor() as i64;
        for idx in m_start..=m_end {
            if idx % (sub as i64) == 0 {
                continue;
            }
            let v = idx as f64 * ms;
            if v >= min - m_eps && v <= max + m_eps {
                minor.push(v);
            }
        }
    }
    TickSet { major, minor }
}

/// Formats `k * pi / 2` as clean inline math.
fn format_half_pi(k: i64) -> String {
    if k == 0 {
        return "0".to_string();
    }
    let sign = if k < 0 { "−" } else { "" };
    let abs_k = k.unsigned_abs();
    if abs_k % 2 == 0 {
        let n = abs_k / 2;
        if n == 1 {
            format!("{sign}$\\pi$")
        } else {
            format!("{sign}${n}\\pi$")
        }
    } else if abs_k == 1 {
        format!("{sign}$\\frac{{\\pi}}{{2}}$")
    } else {
        format!("{sign}$\\frac{{{abs_k}\\pi}}{{2}}$")
    }
}

/// Returns whether a list of tick values benefits from scientific notation.
fn should_use_scientific(values: &[f64]) -> bool {
    let max_abs = values.iter().map(|v| v.abs()).fold(0.0_f64, f64::max);
    if max_abs == 0.0 {
        return false;
    }
    max_abs >= 1e5 || max_abs < 1e-3
}

/// Returns the decimal precision needed to display multiples of `step` cleanly.
fn step_decimals(step: f64) -> usize {
    if step >= 1.0 {
        // Check if step has a fractional part (for example 2.5).
        let frac = (step - step.round()).abs();
        if frac < 1e-9 {
            return 0;
        }
    }
    let d = (-step.log10().floor()).max(0.0) as usize;
    let candidate = (d + 1).min(6);
    // Avoid an extra trailing digit when `d` already represents `step` accurately.
    let scale = 10.0_f64.powi(d as i32);
    if (step * scale - (step * scale).round()).abs() < 1e-6 {
        d.min(6)
    } else {
        candidate
    }
}

/// Formats a set of numeric values so that every label is distinct and faithful to its value.
///
/// The precision is derived from the smallest positive difference between adjacent sorted values,
/// so a large offset does not collapse all labels to the same rounded text. When `scientific` is
/// true, inline math scientific notation is preferred; the fixed fallback runs first otherwise.
pub(crate) fn format_value_labels(values: &[f64], scientific: bool) -> Vec<String> {
    if values.is_empty() {
        return Vec::new();
    }
    let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let Some(step) = smallest_positive_step(&sorted) else {
        return single_value_labels(values);
    };

    if !scientific {
        let mut decimals = step_decimals(step);
        loop {
            let labels = fixed_value_labels(values, decimals);
            if labels_are_distinct(&labels) && labels_are_faithful(values, &labels, step) {
                return labels;
            }
            if decimals >= 6 {
                break;
            }
            decimals += 1;
        }
    }

    if let Some(labels) = scientific_labels_between(values, step, 0, 9) {
        return labels;
    }
    let fixed_start = if scientific { step_decimals(step) } else { 7 };
    if let Some(labels) = fixed_labels_between(values, step, fixed_start, 17) {
        return labels;
    }

    // Values beyond the distinct resolution of `f64` cannot be separated; keep finite output.
    fixed_value_labels(values, 17)
}

/// Returns the smallest positive difference between adjacent values in a sorted slice.
fn smallest_positive_step(sorted: &[f64]) -> Option<f64> {
    let mut step = f64::INFINITY;
    for pair in sorted.windows(2) {
        let diff = pair[1] - pair[0];
        if diff.is_finite() && diff > 0.0 {
            step = step.min(diff);
        }
    }
    step.is_finite().then_some(step)
}

/// Returns whether every label in the slice is pairwise distinct.
fn labels_are_distinct(labels: &[String]) -> bool {
    for (i, a) in labels.iter().enumerate() {
        for b in &labels[i + 1..] {
            if a == b {
                return false;
            }
        }
    }
    true
}

/// Parses a formatted label back into its numeric value.
fn parse_label_value(label: &str) -> Option<f64> {
    let mut text = label.trim();
    let mut sign = 1.0;
    if let Some(rest) = text.strip_prefix('−') {
        sign = -1.0;
        text = rest;
    }
    if let Some(rest) = text.strip_prefix('$').and_then(|s| s.strip_suffix('$')) {
        text = rest;
    }
    if let Some(exp_text) = text.strip_prefix("10^{").and_then(|s| s.strip_suffix('}')) {
        let exp: i32 = exp_text.parse().ok()?;
        return Some(sign * 10.0_f64.powi(exp));
    }
    if let Some((mantissa, exp_text)) = text.split_once(" \\times 10^{") {
        if let Some(exp_text) = exp_text.strip_suffix('}') {
            let mantissa: f64 = mantissa.parse().ok()?;
            let exp: i32 = exp_text.parse().ok()?;
            return Some(sign * mantissa * 10.0_f64.powi(exp));
        }
    }
    text.parse::<f64>().ok().map(|value| sign * value)
}

/// Returns whether parsing each label recovers its value within half of `step`.
fn labels_are_faithful(values: &[f64], labels: &[String], step: f64) -> bool {
    let tolerance = step.abs() * 0.5 * (1.0 + 1e-9);
    values
        .iter()
        .zip(labels)
        .all(|(&value, label)| !value.is_finite() || parse_label_value(label).is_some_and(|parsed| (parsed - value).abs() <= tolerance))
}

/// Formats `value` with exactly `decimals` places, trimming trailing zeros and using Unicode minus.
fn format_trimmed(value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let negative = value < 0.0;
    let abs_v = value.abs();
    let mut text = format!("{abs_v:.decimals$}");
    if decimals > 0 {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text == "0" {
        text
    } else if negative {
        format!("−{text}")
    } else {
        text
    }
}

/// Formats every value with exactly `decimals` places, trimming trailing zeros.
fn fixed_value_labels(values: &[f64], decimals: usize) -> Vec<String> {
    values.iter().map(|&v| format_trimmed(v, decimals)).collect()
}

/// Finds the smallest decimal count in `start..=end` whose fixed labels are distinct and faithful.
fn fixed_labels_between(values: &[f64], step: f64, start: usize, end: usize) -> Option<Vec<String>> {
    for decimals in start..=end {
        let labels = fixed_value_labels(values, decimals);
        if labels_are_distinct(&labels) && labels_are_faithful(values, &labels, step) {
            return Some(labels);
        }
    }
    None
}

/// Formats `value` in inline math scientific notation with `decimals` mantissa places.
fn format_scientific_at(value: f64, decimals: usize) -> String {
    if value == 0.0 || !value.is_finite() {
        return "0".to_string();
    }
    let sign = if value < 0.0 { "−" } else { "" };
    let abs_v = value.abs();
    let mut exp = abs_v.log10().floor() as i32;
    let mut mantissa = abs_v / 10.0_f64.powi(exp);
    if !mantissa.is_finite() {
        return format_trimmed(value, decimals);
    }
    let rollover = 10.0 - 0.5 * 10.0_f64.powi(-(decimals as i32));
    if mantissa >= rollover {
        mantissa /= 10.0;
        exp += 1;
    }
    let m_text = format_trimmed(mantissa, decimals);
    if m_text == "1" {
        format!("{sign}$10^{{{exp}}}$")
    } else {
        format!("{sign}${m_text} \\times 10^{{{exp}}}$")
    }
}

/// Finds the smallest mantissa decimal count in `start..=end` with distinct, faithful labels.
fn scientific_labels_between(values: &[f64], step: f64, start: usize, end: usize) -> Option<Vec<String>> {
    for decimals in start..=end {
        let labels: Vec<String> = values.iter().map(|&v| format_scientific_at(v, decimals)).collect();
        if labels_are_distinct(&labels) && labels_are_faithful(values, &labels, step) {
            return Some(labels);
        }
    }
    None
}

/// Formats a value that has no distinct neighbor (fewer than two distinct values in the set).
fn single_value_labels(values: &[f64]) -> Vec<String> {
    values.iter().map(|&value| single_value_label(value)).collect()
}

/// Formats one value without a step, choosing enough decimals for its magnitude.
fn single_value_label(value: f64) -> String {
    if !value.is_finite() || value == 0.0 {
        return "0".to_string();
    }
    let abs_v = value.abs();
    if (1e-3..1e5).contains(&abs_v) {
        let decimals = (6.0 - abs_v.log10().floor()).clamp(0.0, 6.0) as usize;
        format_trimmed(value, decimals)
    } else {
        format_scientific_at(value, 6)
    }
}

/// Formats `value` with up to `decimals` places, trimming trailing zeros and using Unicode minus.
fn format_clean(value: f64, decimals: usize) -> String {
    let v = if value.abs() < 1e-12 { 0.0 } else { value };
    let negative = v < 0.0;
    let abs_v = v.abs();
    let mut text = format!("{abs_v:.decimals$}");
    if decimals > 0 {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text == "0" {
        text
    } else if negative {
        format!("−{text}")
    } else {
        text
    }
}

/// Formats `value` with exactly `decimals` places and Unicode minus.
fn format_fixed(value: f64, decimals: usize) -> String {
    let v = if value.abs() < 1e-12 { 0.0 } else { value };
    let negative = v < 0.0;
    let text = format!("{:.decimals$}", v.abs());
    if negative {
        format!("−{text}")
    } else {
        text
    }
}

/// Formats `value` in inline math scientific notation with two mantissa decimals.
///
/// Kept for the rollover regression tests (`9.995` is the two-decimal threshold).
#[cfg(test)]
fn format_scientific(value: f64) -> String {
    format_scientific_at(value, 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parses a plain or inline-math scientific label back into a number.
    fn parse_label(label: &str) -> f64 {
        let mut text = label.trim();
        let mut sign = 1.0;
        if let Some(rest) = text.strip_prefix('−') {
            sign = -1.0;
            text = rest;
        }
        if let Some(rest) = text.strip_prefix('$').and_then(|s| s.strip_suffix('$')) {
            text = rest;
        }
        if let Some(exp_text) = text.strip_prefix("10^{").and_then(|s| s.strip_suffix('}')) {
            let exp: i32 = exp_text.parse().unwrap();
            return sign * 10.0_f64.powi(exp);
        }
        if let Some((mantissa, exp_text)) = text.split_once(" \\times 10^{") {
            let exp_text = exp_text.strip_suffix('}').unwrap();
            let mantissa: f64 = mantissa.parse().unwrap();
            let exp: i32 = exp_text.parse().unwrap();
            return sign * mantissa * 10.0_f64.powi(exp);
        }
        sign * text.parse::<f64>().unwrap()
    }

    /// Asserts that no two labels in the slice are equal.
    fn assert_labels_distinct(labels: &[String]) {
        for (i, a) in labels.iter().enumerate() {
            for b in &labels[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }

    /// Returns the smallest positive difference between adjacent tick values.
    fn smallest_tick_step(ticks: &TickSet) -> f64 {
        ticks
            .major
            .windows(2)
            .map(|w| w[1].value - w[0].value)
            .filter(|d| *d > 0.0)
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn step_aware_labels_distinguish_large_offset_axes() {
        let ticks = generate_ticks(1e5, 1e5 + 60.0, Scale::Linear, &TickSpec::Auto, 300.0, true);
        assert!(ticks.major.len() >= 5);
        let labels: Vec<String> = ticks.major.iter().map(|t| t.label.clone()).collect();
        assert_labels_distinct(&labels);
        for tick in &ticks.major {
            assert!((parse_label(&tick.label) - tick.value).abs() <= 5.0);
        }
    }

    #[test]
    fn step_aware_labels_distinguish_offset_sine_axis() {
        let ticks = generate_ticks(1e6 - 1.0, 1e6 + 1.0, Scale::Linear, &TickSpec::Auto, 300.0, true);
        assert!(ticks.major.len() >= 5);
        let labels: Vec<String> = ticks.major.iter().map(|t| t.label.clone()).collect();
        assert_labels_distinct(&labels);
        let tolerance = smallest_tick_step(&ticks) * 0.5;
        for tick in &ticks.major {
            assert!((parse_label(&tick.label) - tick.value).abs() <= tolerance);
        }
    }

    #[test]
    fn step_aware_labels_distinguish_tiny_values() {
        let values = [0.0, 2e-19, 4e-19, 6e-19, 8e-19, 1e-18];
        let labels = format_value_labels(&values, true);
        assert_labels_distinct(&labels);
        for (label, &value) in labels.iter().zip(&values) {
            assert!((parse_label(label) - value).abs() <= 1e-19);
        }
    }

    #[test]
    fn linear_auto_ticks_pick_nice_steps_and_unicode_minus() {
        let ticks = generate_ticks(-1.0, 1.0, Scale::Linear, &TickSpec::Auto, 260.0, false);
        assert!(ticks.major.len() >= 3 && ticks.major.len() <= 9);
        assert!(ticks.major.iter().any(|t| t.label == "0"));
        assert!(ticks.major.iter().any(|t| t.label.starts_with('−')));
        assert!(!ticks.minor.is_empty());
    }

    #[test]
    fn linear_auto_ticks_keep_target_count_on_unaligned_ranges() {
        let labels = |min: f64, max: f64, spec: &TickSpec, axis_px: f64, vertical: bool| -> Vec<String> {
            generate_ticks(min, max, Scale::Linear, spec, axis_px, vertical)
                .major
                .into_iter()
                .map(|tick| tick.label)
                .collect()
        };

        assert_eq!(labels(6.07, 10.0, &TickSpec::Count(4), 90.0, true), vec!["7", "8", "9", "10"]);
        assert_eq!(labels(-82.0, 82.0, &TickSpec::Count(3), 190.0, false), vec!["−50", "0", "50"]);
        assert_eq!(labels(0.0, 10.0, &TickSpec::Count(4), 300.0, false), vec!["0", "5", "10"]);
        assert!(labels(-1.8, 1.8, &TickSpec::Auto, 300.0, false).len() >= 6);

        // Extreme subnormal and near-f64::MAX ranges must not panic or discard finite steps.
        assert!(labels(0.0, 5e-324, &TickSpec::Auto, 260.0, false).is_empty());
        assert!(labels(-5e-324, 5e-324, &TickSpec::Auto, 260.0, false).is_empty());
        assert_eq!(labels(0.5e308, 1.6e308, &TickSpec::Count(2), 200.0, false), vec!["$10^{308}$"]);
        assert_eq!(aligned_tick_count(0.0, 1.0, 0.0), None);
        assert_eq!(aligned_tick_count(0.0, f64::MAX, 1e-10), None);
        assert_eq!(aligned_tick_count(0.2, 0.8, 1.0), Some(0));
    }

    #[test]
    fn log_ticks_produce_clean_decades_and_minor_ticks() {
        let ticks = generate_ticks(1e-3, 1e2, Scale::Log10, &TickSpec::Auto, 260.0, false);
        assert_eq!(ticks.major.len(), 6);
        assert_eq!(ticks.major[0].label, "$10^{-3}$");
        assert_eq!(ticks.major[3].label, "$10^0$");
        assert_eq!(ticks.major[5].label, "$10^{2}$");
        assert!(!ticks.minor.is_empty());
    }

    #[test]
    fn pi_ticks_format_fractions_and_multiples() {
        let ticks = generate_ticks(
            0.0,
            2.0 * PI,
            Scale::Linear,
            &TickSpec::MultipleOfPi { minor_subdivisions: Some(3) },
            260.0,
            false,
        );
        let labels: Vec<&str> = ticks.major.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, vec!["0", "$\\frac{\\pi}{2}$", "$\\pi$", "$\\frac{3\\pi}{2}$", "$2\\pi$"]);
        assert_eq!(ticks.minor.len(), 8);
    }

    #[test]
    fn format_value_labels_covers_single_extreme_and_fallback_sets() {
        // A single value has no neighbor; each magnitude picks its own representation.
        let tiny = format_value_labels(&[4.2e-4], false);
        assert_eq!(tiny.len(), 1);
        assert!(tiny[0].contains("10^{"));
        assert!((parse_label(&tiny[0]) - 4.2e-4).abs() < 1e-18);

        let mid = format_value_labels(&[0.5], false);
        assert_eq!(mid, vec!["0.5".to_string()]);

        let big = format_value_labels(&[1.0e5], false);
        assert!(big[0].contains("10^{5}"));
        assert_eq!(parse_label(&big[0]), 1.0e5);

        assert_eq!(format_value_labels(&[0.0], false), vec!["0".to_string()]);
        assert_eq!(format_value_labels(&[f64::NAN], false), vec!["0".to_string()]);
        assert_eq!(format_value_labels(&[], false), Vec::<String>::new());
        assert_eq!(format_value_labels(&[1.0, 2.0], false), vec!["1".to_string(), "2".to_string()]);

        // A large offset with a small step keeps every label distinct and faithful.
        let offset = [1.0e5, 1.0e5 + 1.0, 1.0e5 + 2.0];
        let labels = format_value_labels(&offset, true);
        assert_labels_distinct(&labels);
        for (label, value) in labels.iter().zip(offset) {
            assert!((parse_label(label) - value).abs() <= 0.5);
        }

        // Scientific mantissas cannot separate these neighbors, so the fixed fallback is used.
        let a = 1.0e20_f64;
        let b = a + 1.0e6;
        assert_ne!(a, b);
        let fallback = format_value_labels(&[a, b], true);
        assert_eq!(fallback.len(), 2);
        assert_labels_distinct(&fallback);
        assert!((parse_label(&fallback[0]) - a).abs() <= 5.0e5);
        assert!((parse_label(&fallback[1]) - b).abs() <= 5.0e5);
        assert!(scientific_labels_between(&[a, b], b - a, 0, 9).is_none());
        assert!(fixed_labels_between(&[a, b], b - a, 7, 17).is_some());
        assert!(fixed_labels_between(&[f64::NAN], 1.0, 7, 17).is_some());

        // Subnormal values underflow the scientific path and cannot be separated at 17 fixed
        // decimals either, so the final finite fallback runs.
        let unresolvable = [5.0e-324, 1.0e-323];
        assert_eq!(format_value_labels(&unresolvable, true), vec!["0".to_string(), "0".to_string()]);
        assert!(fixed_labels_between(&unresolvable, 5.0e-324, 7, 17).is_none());
        assert_eq!(parse_label("−$10^{2}$"), -100.0);
    }

    #[test]
    fn step_and_count_specs_cover_decimals_minor_ticks_and_log_promotion() {
        // Fixed decimals plus minor ticks: even minor candidates coincide with majors and are skipped.
        let ticks = generate_ticks(
            0.0,
            10.0,
            Scale::Linear,
            &TickSpec::Step {
                major: 2.0,
                minor: Some(1.0),
                decimals: Some(1),
            },
            300.0,
            false,
        );
        let labels: Vec<&str> = ticks.major.iter().map(|tick| tick.label.as_str()).collect();
        assert_eq!(labels, vec!["0.0", "2.0", "4.0", "6.0", "8.0", "10.0"]);
        assert_eq!(ticks.minor, vec![1.0, 3.0, 5.0, 7.0, 9.0]);

        // Count on a log scale with a stride larger than one decade.
        let log = generate_ticks(1.0, 1.0e4, Scale::Log10, &TickSpec::Count(2), 300.0, false);
        let values: Vec<f64> = log.major.iter().map(|tick| tick.value).collect();
        assert_eq!(values, vec![1.0, 100.0, 1.0e4]);
        assert!(log.minor.is_empty());

        // A sub-decade range below 1e-3 promotes 2x and 5x with scientific labels.
        let low = generate_ticks(1.0e-4, 5.0e-4, Scale::Log10, &TickSpec::Auto, 300.0, false);
        assert!(low.major.iter().any(|tick| tick.label == "$10^{-4}$"));
        assert!(low.major.iter().any(|tick| tick.label.contains("2 \\times 10^{-4}")));
        assert!(low.major.iter().any(|tick| tick.label.contains("5 \\times 10^{-4}")));
        assert!(!low.minor.is_empty());
    }

    #[test]
    fn numeric_formatting_helpers_cover_scientific_and_trimming_branches() {
        assert_eq!(format_half_pi(0), "0");
        assert_eq!(format_half_pi(1), "$\\frac{\\pi}{2}$");
        assert_eq!(format_half_pi(2), "$\\pi$");
        assert_eq!(format_half_pi(-2), "−$\\pi$");
        assert_eq!(format_half_pi(3), "$\\frac{3\\pi}{2}$");

        assert_eq!(format_trimmed(f64::NAN, 3), "0");
        assert_eq!(format_trimmed(-1.5, 1), "−1.5");
        assert_eq!(format_clean(1.0, 1), "1");
        assert_eq!(format_clean(-2.5, 1), "−2.5");
        assert_eq!(format_clean(0.0, 0), "0");
        assert_eq!(format_scientific_at(0.0, 2), "0");
        assert_eq!(format_scientific_at(f64::INFINITY, 2), "0");
        // A subnormal value underflows the power of ten and falls back to fixed formatting.
        assert_eq!(format_scientific_at(5.0e-324, 2), "0");

        assert_eq!(parse_label_value("1 \\times 10^{3"), None);
        assert_eq!(parse_label_value("not a number"), None);
        assert_eq!(parse_label_value("$10^{2}$"), Some(100.0));
        // Duplicate values have no positive step, so the single-value path handles them.
        assert_eq!(format_value_labels(&[1.0, 1.0], false), vec!["1".to_string(), "1".to_string()]);
    }

    #[test]
    fn scientific_notation_triggers_for_extreme_ranges() {
        let ticks = generate_ticks(0.0, 2.0e6, Scale::Linear, &TickSpec::Count(5), 260.0, false);
        assert!(ticks.major.iter().any(|t| t.label.contains("10^{6}")));
    }

    #[test]
    fn custom_and_none_specs_are_honored() {
        let none = generate_ticks(0.0, 10.0, Scale::Linear, &TickSpec::None, 200.0, false);
        assert!(none.major.is_empty());
        let custom = generate_ticks(
            0.0,
            3.0,
            Scale::Linear,
            &TickSpec::Custom(vec![(1.0, "A".into()), (2.0, "B".into()), (5.0, "out".into())]),
            200.0,
            false,
        );
        assert_eq!(custom.major.len(), 2);
        assert_eq!(custom.major[0].label, "A");
        assert_eq!(custom.major[1].label, "B");
    }

    #[test]
    fn tick_edge_cases_and_fallbacks_are_covered() {
        // Invalid ranges, invalid step, and zero count.
        assert!(generate_ticks(5.0, 1.0, Scale::Linear, &TickSpec::Auto, 200.0, false).major.is_empty());
        assert!(generate_ticks(f64::NAN, 1.0, Scale::Linear, &TickSpec::Auto, 200.0, false)
            .major
            .is_empty());
        assert!(generate_ticks(
            0.0,
            10.0,
            Scale::Linear,
            &TickSpec::Step {
                major: 0.0,
                minor: None,
                decimals: None
            },
            200.0,
            false
        )
        .major
        .is_empty());
        assert!(generate_ticks(0.0, 10.0, Scale::Linear, &TickSpec::Count(0), 200.0, false)
            .major
            .is_empty());
        assert!(!generate_ticks(1.0, 1e6, Scale::Log10, &TickSpec::Count(4), 200.0, false).major.is_empty());

        // Nice step fractions (2.5 and 10.0), step > 500 fallback, and minor step overflow guard.
        assert!(!generate_ticks(0.0, 12.0, Scale::Linear, &TickSpec::Count(5), 260.0, false)
            .major
            .is_empty());
        assert!(!generate_ticks(0.0, 36.0, Scale::Linear, &TickSpec::Count(5), 260.0, false)
            .major
            .is_empty());
        assert!(generate_ticks(
            0.0,
            1000.0,
            Scale::Linear,
            &TickSpec::Step {
                major: 1.0,
                minor: None,
                decimals: None
            },
            260.0,
            false
        )
        .major
        .is_empty());
        let no_minor = generate_ticks(
            0.0,
            100.0,
            Scale::Linear,
            &TickSpec::Step {
                major: 10.0,
                minor: Some(0.01),
                decimals: None,
            },
            260.0,
            false,
        );
        assert!(no_minor.minor.is_empty());

        // Log edge cases: non-positive bounds, sub-decade promotion with high exponent, narrow sub-decade.
        assert!(generate_ticks(-1.0, 10.0, Scale::Log10, &TickSpec::Auto, 200.0, false).major.is_empty());
        let sub_hi = generate_ticks(1e4, 5e4, Scale::Log10, &TickSpec::Auto, 260.0, false);
        assert!(sub_hi.major.iter().any(|t| t.label.contains("10^{4}")));
        let sub_narrow = generate_ticks(2.5, 4.5, Scale::Log10, &TickSpec::Auto, 260.0, false);
        assert!(sub_narrow.major.is_empty());

        // Pi fallback (> 200 half-pi intervals), zero-only scientific check, small scientific range,
        // fractional step decimals (2.5 and 0.25), and negative scientific labels.
        assert!(!generate_ticks(
            0.0,
            1000.0,
            Scale::Linear,
            &TickSpec::MultipleOfPi { minor_subdivisions: None },
            260.0,
            false
        )
        .major
        .is_empty());
        assert_eq!(
            generate_ticks(
                -1.0,
                1.0,
                Scale::Linear,
                &TickSpec::Step {
                    major: 10.0,
                    minor: None,
                    decimals: None
                },
                200.0,
                false
            )
            .major[0]
                .label,
            "0"
        );
        assert!(!generate_ticks(0.0, 1e-4, Scale::Linear, &TickSpec::Auto, 260.0, false).major.is_empty());
        assert!(!generate_ticks(
            0.0,
            10.0,
            Scale::Linear,
            &TickSpec::Step {
                major: 2.5,
                minor: None,
                decimals: None
            },
            260.0,
            false
        )
        .major
        .is_empty());
        assert!(!generate_ticks(
            0.0,
            1.0,
            Scale::Linear,
            &TickSpec::Step {
                major: 0.25,
                minor: None,
                decimals: None
            },
            260.0,
            false
        )
        .major
        .is_empty());
        let neg_sci = generate_ticks(-2e6, 2e6, Scale::Linear, &TickSpec::Count(5), 260.0, false);
        assert!(neg_sci.major.iter().any(|t| t.label.contains('−')));

        // Scientific mantissa rollover carries into the next power of ten cleanly.
        assert_eq!(format_scientific(9.999e5), "$10^{6}$");
        assert_eq!(format_scientific(-9.999e-5), "−$10^{-4}$");
    }

    #[test]
    fn symlog_transform_roundtrip_monotonicity_and_ticks() {
        let linthresh = 0.2;
        let linscale = 1.15;
        let samples = [-100.0, -10.0, -1.0, -0.3, -0.2, -0.1, 0.0, 0.1, 0.2, 0.5, 1.0, 10.0, 100.0, 1000.0];
        let mut prev = f64::NEG_INFINITY;
        for &v in &samples {
            let t = symlog_forward(v, linthresh, linscale).unwrap();
            assert!(t > prev, "symlog_forward must be strictly increasing at {v}");
            prev = t;
            let back = symlog_inverse(t, linthresh, linscale).unwrap();
            assert!((back - v).abs() <= 1e-12 * v.abs().max(1.0), "roundtrip failed for {v}: got {back}");
        }
        assert!(symlog_forward(1.0, 0.0, 1.0).is_none());
        assert!(symlog_forward(1.0, 0.2, 0.0).is_none());
        assert!(symlog_inverse(1.0, -0.2, 1.0).is_none());
        assert!(symlog_forward(f64::NAN, 0.2, 1.0).is_none());

        let scale = Scale::Symlog { linthresh, linscale };
        assert!(scale.is_valid());
        assert!(!Scale::Symlog { linthresh: 0.0, linscale }.is_valid());
        assert!(!Scale::Symlog { linthresh, linscale: -1.0 }.is_valid());

        let ticks = generate_ticks(-0.3, 1e3, scale, &TickSpec::Auto, 320.0, false);
        let vals: Vec<f64> = ticks.major.iter().map(|t| t.value).collect();
        assert_eq!(vals, vec![-0.2, 0.0, 0.2, 1.0, 10.0, 100.0, 1000.0]);

        let neg_ticks = generate_ticks(-100.0, 10.0, scale, &TickSpec::Count(6), 320.0, false);
        let neg_vals: Vec<f64> = neg_ticks.major.iter().map(|t| t.value).collect();
        assert_eq!(neg_vals, vec![-100.0, -10.0, -1.0, 0.0, 1.0, 10.0]);

        // Narrow ranges anywhere (inside linear zone, purely positive, purely negative, or straddling) yield >= 2 ticks.
        for (lo, hi) in [(0.02, 0.18), (20.0, 50.0), (0.3, 0.5), (-50.0, -20.0), (-0.3, -0.21), (0.1, 0.5)] {
            let narrow = generate_ticks(lo, hi, scale, &TickSpec::Auto, 240.0, false);
            assert!(
                narrow.major.len() >= 2,
                "symlog range [{lo}, {hi}] must produce at least 2 major ticks, got {:?}",
                narrow.major
            );
            for t in &narrow.major {
                assert!(t.value >= lo - 1e-6 && t.value <= hi + 1e-6);
            }
        }
        // Negative log fallback mirrors minus signs on labels.
        let neg_log = generate_ticks(-50.0, -20.0, scale, &TickSpec::Auto, 240.0, false);
        assert!(neg_log.major.iter().all(|t| t.value < 0.0 && t.label.starts_with('−')));

        // Wide ranges honor Count(n) and Auto width bounds without dumping crowded decades.
        let wide_count = generate_ticks(-1e9, 1e9, scale, &TickSpec::Count(3), 240.0, false);
        assert!((2..=5).contains(&wide_count.major.len()), "got {:?}", wide_count.major);
        let wide_auto = generate_ticks(-1e9, 1e9, scale, &TickSpec::Auto, 240.0, false);
        assert!((2..=7).contains(&wide_auto.major.len()), "got {:?}", wide_auto.major);
        let tiny_count = generate_ticks(-1000.0, 1000.0, scale, &TickSpec::Count(2), 240.0, false);
        assert!((2..=4).contains(&tiny_count.major.len()), "got {:?}", tiny_count.major);

        // Positive-only and negative-only wide ranges with linthresh >= 10 (no e == 0 anchor).
        let big_thresh = Scale::Symlog {
            linthresh: 10.0,
            linscale: 1.0,
        };
        let pos_wide = generate_ticks(5.0, 1e9, big_thresh, &TickSpec::Count(3), 240.0, false);
        assert!((2..=6).contains(&pos_wide.major.len()), "got {:?}", pos_wide.major);
        let neg_wide = generate_ticks(-1e9, -5.0, big_thresh, &TickSpec::Count(3), 240.0, false);
        assert!((2..=6).contains(&neg_wide.major.len()), "got {:?}", neg_wide.major);

        // Ultra-narrow positive/negative ranges outside linthresh fall back to linear_auto_ticks.
        let tiny_pos = generate_ticks(1.01, 1.02, scale, &TickSpec::Count(2), 240.0, false);
        assert!(tiny_pos.major.len() >= 2);
        let tiny_neg = generate_ticks(-1.02, -1.01, scale, &TickSpec::Count(2), 240.0, false);
        assert!(tiny_neg.major.len() >= 2);

        // Invalid parameters yield empty ticks.
        assert!(generate_ticks(
            -1.0,
            1.0,
            Scale::Symlog {
                linthresh: 0.0,
                linscale: 1.0
            },
            &TickSpec::Auto,
            200.0,
            false
        )
        .major
        .is_empty());
    }

    #[test]
    fn axis_break_constructors_resolution_and_broken_ticks() {
        assert_eq!(
            AxisBreak::new(20.0, 0.0),
            Some(AxisBreak {
                from: 0.0,
                to: 20.0,
                gap_px: None
            })
        );
        assert_eq!(AxisBreak::new(5.0, 5.0), None);
        assert_eq!(AxisBreak::new(f64::NAN, 10.0), None);
        assert_eq!(AxisBreak::new(0.0, f64::INFINITY), None);

        let brk = AxisBreak::new(0.0, 20.0).unwrap().with_gap_px(24.0).with_gap_px(-3.0);
        assert_eq!(brk.gap_px, Some(24.0));
        assert!((brk.resolved_gap_frac(240.0, 22.0) - 0.10).abs() < 1e-12);
        assert!((brk.resolved_gap_frac(0.5, 22.0) - 0.10).abs() < 1e-12);

        // Invalid or non-overlapping ranges resolve to None.
        assert_eq!(brk.resolve_on(10.0, 0.0, Scale::Linear), None);
        assert_eq!(brk.resolve_on(25.0, 70.0, Scale::Linear), None);
        assert_eq!(brk.resolve_on(0.0, 20.0, Scale::Linear), None);
        assert_eq!(brk.resolve_on(-5.0, 10.0, Scale::Log10), None);

        // Anchored lower break [0, 20] on [0, 70] yields 0, 20, 30, 40, 50, 60, 70 and no minor ticks in (0, 20).
        let t_anchor = generate_ticks_with_break(0.0, 70.0, Scale::Linear, &TickSpec::Auto, 240.0, true, Some(brk), 0.10);
        let labels: Vec<&str> = t_anchor.major.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, vec!["0", "20", "30", "40", "50", "60", "70"]);
        assert!(t_anchor.minor.iter().all(|&v| v >= 20.0));

        // Unaligned anchored endpoint keeps its exact decimal value while upper ticks stay clean integers.
        let unaligned_brk = AxisBreak::new(0.25, 20.0).unwrap();
        let t_unaligned = generate_ticks_with_break(0.25, 50.0, Scale::Linear, &TickSpec::Count(5), 240.0, true, Some(unaligned_brk), 0.10);
        assert_eq!(t_unaligned.major.first().map(|t| t.label.as_str()), Some("0.25"));
        assert!(t_unaligned.major.iter().any(|t| t.label == "20" || t.label == "30"));

        // Anchored upper break [50, 70] on [0, 70] keeps 70 and omits (50, 70).
        let top_brk = AxisBreak::new(50.0, 70.0).unwrap();
        let t_top = generate_ticks_with_break(0.0, 70.0, Scale::Linear, &TickSpec::Auto, 240.0, true, Some(top_brk), 0.10);
        assert_eq!(t_top.major.last().map(|t| t.label.as_str()), Some("70"));
        assert!(t_top.major.iter().all(|t| t.value <= 50.0 || t.value >= 70.0));

        // Interior break [10, 50] on [0, 70] with explicit Step and fixed decimals.
        let mid_brk = AxisBreak::new(10.0, 50.0).unwrap();
        let t_step = generate_ticks_with_break(
            0.0,
            70.0,
            Scale::Linear,
            &TickSpec::Step {
                major: 10.0,
                minor: Some(5.0),
                decimals: Some(1),
            },
            240.0,
            false,
            Some(mid_brk),
            0.10,
        );
        let step_vals: Vec<f64> = t_step.major.iter().map(|t| t.value).collect();
        assert_eq!(step_vals, vec![0.0, 10.0, 50.0, 60.0, 70.0]);
        assert_eq!(t_step.minor, vec![5.0, 55.0, 65.0]);
        assert_eq!(t_step.major[0].label, "0.0");

        // Degenerate Step, None, Count(0), and Custom with a break.
        assert!(
            generate_ticks_with_break(0.0, 70.0, Scale::Linear, &TickSpec::None, 200.0, true, Some(mid_brk), 0.1)
                .major
                .is_empty()
        );
        assert!(
            generate_ticks_with_break(0.0, 70.0, Scale::Linear, &TickSpec::Count(0), 200.0, true, Some(mid_brk), 0.1)
                .major
                .is_empty()
        );
        assert!(generate_ticks_with_break(
            0.0,
            70.0,
            Scale::Linear,
            &TickSpec::Step {
                major: 0.0,
                minor: None,
                decimals: None
            },
            200.0,
            true,
            Some(mid_brk),
            0.1
        )
        .major
        .is_empty());
        assert!(generate_ticks_with_break(
            0.0,
            1000.0,
            Scale::Linear,
            &TickSpec::Step {
                major: 1.0,
                minor: None,
                decimals: None
            },
            200.0,
            true,
            Some(mid_brk),
            0.1
        )
        .major
        .is_empty());
        let t_custom = generate_ticks_with_break(
            0.0,
            70.0,
            Scale::Linear,
            &TickSpec::Custom(vec![(0.0, "zero".into()), (25.0, "hidden".into()), (50.0, "fifty".into())]),
            200.0,
            true,
            Some(mid_brk),
            0.1,
        );
        let custom_lbls: Vec<&str> = t_custom.major.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(custom_lbls, vec!["zero", "fifty"]);

        // Log10 and MultipleOfPi filter out interior break values and retain unaligned anchored endpoints.
        let log_brk = AxisBreak::new(0.2, 10.0).unwrap();
        let t_log = generate_ticks_with_break(0.2, 1000.0, Scale::Log10, &TickSpec::Auto, 240.0, false, Some(log_brk), 0.1);
        assert_eq!(t_log.major.first().map(|t| t.value), Some(0.2));
        assert!(t_log.major.iter().all(|t| t.value <= 0.2 + 1e-9 || t.value >= 10.0 - 1e-9));

        let pi_top_brk = AxisBreak::new(PI, 4.0).unwrap();
        let t_pi = generate_ticks_with_break(
            0.0,
            4.0,
            Scale::Linear,
            &TickSpec::MultipleOfPi { minor_subdivisions: Some(2) },
            240.0,
            false,
            Some(pi_top_brk),
            0.1,
        );
        assert_eq!(t_pi.major.last().map(|t| t.value), Some(4.0));
        assert!(t_pi.minor.iter().all(|&v| v <= PI + 1e-9));
    }
}
