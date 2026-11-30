//! Small geometry helpers shared by the drawing and annotation code.
//!
//! Points are page coordinates in pixels: `[x, y]`, with `y` growing downward as in SVG.

/// A point in page coordinates, in pixels.
pub type Pt = [f64; 2];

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
    let length = norm(p);
    if length == 0.0 {
        [1.0, 0.0]
    } else {
        scale(p, 1.0 / length)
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
}
