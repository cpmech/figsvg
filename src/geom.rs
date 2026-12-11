//! Small geometry and grid helpers shared by the drawing, annotation, and plotting code.
//!
//! Points are page coordinates in pixels: `[x, y]`, with `y` growing downward as in SVG.

/// A point in page coordinates, in pixels.
pub type Pt = [f64; 2];

/// An axis-aligned rectangle in page coordinates, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Left edge `x` coordinate.
    pub x: f64,
    /// Top edge `y` coordinate.
    pub y: f64,
    /// Width (non-negative when normalized).
    pub width: f64,
    /// Height (non-negative when normalized).
    pub height: f64,
}

impl Rect {
    /// Creates a rectangle with its top-left corner at `(x, y)` and size `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    /// Returns the left edge coordinate.
    pub const fn left(self) -> f64 {
        self.x
    }

    /// Returns the right edge coordinate.
    pub fn right(self) -> f64 {
        self.x + self.width
    }

    /// Returns the top edge coordinate.
    pub const fn top(self) -> f64 {
        self.y
    }

    /// Returns the bottom edge coordinate.
    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    /// Returns the center point of the rectangle.
    pub fn center(self) -> Pt {
        [self.x + self.width * 0.5, self.y + self.height * 0.5]
    }

    /// Returns a rectangle inset by `(left, top, right, bottom)`.
    ///
    /// Width and height are clamped to at least zero.
    pub fn inset(self, left: f64, top: f64, right: f64, bottom: f64) -> Self {
        let width = (self.width - left - right).max(0.0);
        let height = (self.height - top - bottom).max(0.0);
        Self {
            x: self.x + left,
            y: self.y + top,
            width,
            height,
        }
    }

    /// Returns `true` when `p` lies inside or on the boundary of this rectangle.
    pub fn contains(self, p: Pt) -> bool {
        p[0] >= self.x && p[0] <= self.right() && p[1] >= self.y && p[1] <= self.bottom()
    }
}

/// Returns the component-wise sum `a + b`.
pub fn add(a: Pt, b: Pt) -> Pt {
    [a[0] + b[0], a[1] + b[1]]
}

/// Returns the component-wise difference `a - b`.
pub fn sub(a: Pt, b: Pt) -> Pt {
    [a[0] - b[0], a[1] - b[1]]
}

/// Returns `p` multiplied by the scalar `factor`.
pub fn scale(p: Pt, factor: f64) -> Pt {
    [p[0] * factor, p[1] * factor]
}

/// Returns the dot product of `a` and `b`.
pub fn dot(a: Pt, b: Pt) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Returns the Euclidean length of `p`.
pub fn norm(p: Pt) -> f64 {
    p[0].hypot(p[1])
}

/// Returns `p` scaled to unit length.
///
/// A zero vector has no direction, so this function returns the fallback direction
/// `[1.0, 0.0]` rather than dividing by zero. The result is finite and never `NaN`
/// for a finite input.
pub fn normalize(p: Pt) -> Pt {
    if !p[0].is_finite() || !p[1].is_finite() {
        return [1.0, 0.0];
    }
    let max_c = p[0].abs().max(p[1].abs());
    if max_c == 0.0 {
        [1.0, 0.0]
    } else {
        let s = [p[0] / max_c, p[1] / max_c];
        let length = norm(s);
        [s[0] / length, s[1] / length]
    }
}

/// Returns `p` rotated by +90 degrees: `[x, y]` becomes `[-y, x]`.
///
/// In SVG page coordinates, where `y` grows downward, this turns a vector toward
/// the positive `y` axis.
pub fn perpendicular(p: Pt) -> Pt {
    [-p[1], p[0]]
}

/// Returns the midpoint between `a` and `b`.
pub fn midpoint(a: Pt, b: Pt) -> Pt {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
}

/// Returns the Euclidean distance between `a` and `b`.
pub fn distance(a: Pt, b: Pt) -> f64 {
    norm(sub(a, b))
}

/// Returns the linear interpolation between `a` and `b` at parameter `t`.
///
/// `t = 0` gives `a`, `t = 1` gives `b`; values outside that range extrapolate.
pub fn lerp(a: Pt, b: Pt, t: f64) -> Pt {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Returns `count` evenly spaced numbers over the closed interval `[start, stop]`.
///
/// - `count == 0` returns an empty vector.
/// - `count == 1` returns `vec![start]`.
/// - `count >= 2` includes both endpoints exactly.
pub fn linspace(start: f64, stop: f64, count: usize) -> Vec<f64> {
    if count == 0 {
        return Vec::new();
    }
    if count == 1 {
        return vec![start];
    }
    let mut out = Vec::with_capacity(count);
    let step = (stop - start) / (count - 1) as f64;
    for i in 0..count - 1 {
        out.push(start + i as f64 * step);
    }
    out.push(stop);
    out
}

/// Generates a 2D rectilinear grid `(xs, ys)` and evaluates `f(x, y)` into a row-major vector `zs`.
///
/// `zs[iy * nx + ix]` holds `f(xs[ix], ys[iy])`.
pub fn sample_grid<F>(xmin: f64, xmax: f64, ymin: f64, ymax: f64, nx: usize, ny: usize, mut f: F) -> (Vec<f64>, Vec<f64>, Vec<f64>)
where
    F: FnMut(f64, f64) -> f64,
{
    let xs = linspace(xmin, xmax, nx);
    let ys = linspace(ymin, ymax, ny);
    let mut zs = Vec::with_capacity(nx.saturating_mul(ny));
    for &y in &ys {
        for &x in &xs {
            zs.push(f(x, y));
        }
    }
    (xs, ys, zs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_zero_vector_is_finite_and_uses_the_fallback() {
        let unit = normalize([0.0, 0.0]);
        assert!(unit[0].is_finite());
        assert!(unit[1].is_finite());
        assert!(!unit[0].is_nan());
        assert!(!unit[1].is_nan());
        assert_eq!(unit, [1.0, 0.0]);
    }

    #[test]
    fn normalize_scales_to_unit_length() {
        let unit = normalize([3.0, 4.0]);
        assert!((unit[0] - 0.6).abs() < 1e-12);
        assert!((unit[1] - 0.8).abs() < 1e-12);
        assert!((norm(unit) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn perpendicular_rotates_a_unit_vector() {
        assert_eq!(perpendicular([1.0, 0.0]), [0.0, 1.0]);
        assert_eq!(perpendicular([0.0, 1.0]), [-1.0, 0.0]);
    }

    #[test]
    fn basic_operations_agree() {
        assert_eq!(add([1.0, 2.0], [3.0, 4.0]), [4.0, 6.0]);
        assert_eq!(sub([1.0, 2.0], [3.0, 4.0]), [-2.0, -2.0]);
        assert_eq!(scale([1.0, -2.0], 2.5), [2.5, -5.0]);
        assert_eq!(dot([1.0, 2.0], [3.0, 4.0]), 11.0);
        assert_eq!(midpoint([0.0, 0.0], [4.0, 2.0]), [2.0, 1.0]);
        assert_eq!(distance([0.0, 0.0], [3.0, 4.0]), 5.0);
        assert_eq!(lerp([0.0, 0.0], [10.0, 20.0], 0.25), [2.5, 5.0]);
    }

    #[test]
    fn rect_helpers_and_insets_work() {
        let r = Rect::new(10.0, 20.0, 100.0, 50.0);
        assert_eq!(r.left(), 10.0);
        assert_eq!(r.right(), 110.0);
        assert_eq!(r.top(), 20.0);
        assert_eq!(r.bottom(), 70.0);
        assert_eq!(r.center(), [60.0, 45.0]);
        assert!(r.contains([10.0, 20.0]));
        assert!(r.contains([60.0, 45.0]));
        assert!(!r.contains([9.9, 20.0]));
        let inner = r.inset(10.0, 5.0, 15.0, 10.0);
        assert_eq!(inner, Rect::new(20.0, 25.0, 75.0, 35.0));
        let collapsed = r.inset(80.0, 40.0, 80.0, 40.0);
        assert_eq!(collapsed.width, 0.0);
        assert_eq!(collapsed.height, 0.0);
    }

    #[test]
    fn linspace_and_sample_grid_work() {
        assert!(linspace(0.0, 1.0, 0).is_empty());
        assert_eq!(linspace(2.0, 5.0, 1), vec![2.0]);
        assert_eq!(linspace(0.0, 1.0, 5), vec![0.0, 0.25, 0.5, 0.75, 1.0]);
        let (xs, ys, zs) = sample_grid(-1.0, 1.0, 0.0, 2.0, 3, 2, |x, y| x + y);
        assert_eq!(xs, vec![-1.0, 0.0, 1.0]);
        assert_eq!(ys, vec![0.0, 2.0]);
        assert_eq!(zs, vec![-1.0, 0.0, 1.0, 1.0, 2.0, 3.0]);
    }
}
