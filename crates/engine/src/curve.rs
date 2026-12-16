//! Measures and cuts one segment of a path: the point and the direction at a parameter `t`, the
//! arc length, the nearest point, the parameter at a length, and the exact split of a cubic Bézier
//! curve (de Casteljau). A [`Segment`] does not know where it starts, so each function takes the
//! start point `from`.

use crate::geometry::{
    Point, Segment, cubic_derivative, cubic_length, cubic_point, cubic_steps, distance_to_segment,
};

/// The bisection steps of [`Segment::t_at_length`]: 2⁻⁴⁰ of the parameter range.
const LENGTH_STEPS: u32 = 40;

impl Segment {
    /// The point at `t` (0 at `from`, 1 at the end).
    pub fn point_at(&self, from: Point, t: f64) -> Point {
        match *self {
            Segment::Line { to } => from.lerp(to, t),
            Segment::Cubic { ctrl1, ctrl2, to } => cubic_point(from, ctrl1, ctrl2, to, t),
        }
    }

    /// The derivative at `t`: the direction of travel, in mm per unit of `t`. Zero where a cubic
    /// has a cusp or a handle of zero length at an end.
    pub fn derivative_at(&self, from: Point, t: f64) -> Point {
        match *self {
            Segment::Line { to } => Point::new(to.x - from.x, to.y - from.y),
            Segment::Cubic { ctrl1, ctrl2, to } => cubic_derivative(from, ctrl1, ctrl2, to, t),
        }
    }

    /// The unit direction of travel at `t`. Where the derivative is zero, the direction of the
    /// chord; `None` if the chord has no length either.
    pub fn direction_at(&self, from: Point, t: f64) -> Option<Point> {
        let unit = |v: Point| {
            let length = v.x.hypot(v.y);
            (length > 1e-12).then(|| Point::new(v.x / length, v.y / length))
        };
        unit(self.derivative_at(from, t)).or_else(|| {
            // At a zero-length handle the curve still leaves towards the next control point.
            let near = self.point_at(from, (t + 1e-6).min(1.0));
            let before = self.point_at(from, (t - 1e-6).max(0.0));
            unit(Point::new(near.x - before.x, near.y - before.y))
                .or_else(|| unit(Point::new(self.end().x - from.x, self.end().y - from.y)))
        })
    }

    /// The arc length, in mm. Exact for a line; for a cubic, adaptive Gauss-Legendre quadrature
    /// to 1e-9 (relative).
    pub fn length(&self, from: Point) -> f64 {
        match *self {
            Segment::Line { to } => from.distance(to),
            Segment::Cubic { ctrl1, ctrl2, to } => cubic_length(from, ctrl1, ctrl2, to),
        }
    }

    /// Cuts the segment at `t` (0 < t < 1) into two segments of the same kind that follow the
    /// same path: the first from `from` to the point at `t`, the second from there to the end.
    /// A cubic is cut with de Casteljau's construction, so the shape does not change.
    pub fn split(&self, from: Point, t: f64) -> (Segment, Segment) {
        match *self {
            Segment::Line { to } => (
                Segment::Line {
                    to: from.lerp(to, t),
                },
                *self,
            ),
            Segment::Cubic { ctrl1, ctrl2, to } => {
                let p01 = from.lerp(ctrl1, t);
                let p12 = ctrl1.lerp(ctrl2, t);
                let p23 = ctrl2.lerp(to, t);
                let p012 = p01.lerp(p12, t);
                let p123 = p12.lerp(p23, t);
                let middle = p012.lerp(p123, t);
                (
                    Segment::Cubic {
                        ctrl1: p01,
                        ctrl2: p012,
                        to: middle,
                    },
                    Segment::Cubic {
                        ctrl1: p123,
                        ctrl2: p23,
                        to,
                    },
                )
            }
        }
    }

    /// The parameter of the point of the segment nearest to `point`, and the distance to it. A
    /// cubic is flattened to `tolerance` mm first, so the distance is correct to `tolerance`.
    pub fn nearest(&self, from: Point, point: Point, tolerance: f64) -> (f64, f64) {
        let project = |a: Point, b: Point| {
            let d = Point::new(b.x - a.x, b.y - a.y);
            let length2 = d.x * d.x + d.y * d.y;
            if length2 == 0.0 {
                return 0.0;
            }
            (((point.x - a.x) * d.x + (point.y - a.y) * d.y) / length2).clamp(0.0, 1.0)
        };
        match *self {
            Segment::Line { to } => {
                let t = project(from, to);
                (t, point.distance(from.lerp(to, t)))
            }
            Segment::Cubic { ctrl1, ctrl2, to } => {
                // The same uniform steps in t as Path::flatten.
                let steps = cubic_steps(from, ctrl1, ctrl2, to, tolerance.max(1e-6));
                let mut best = (0.0, f64::INFINITY);
                let mut a = from;
                for step in 1..=steps {
                    let b = cubic_point(from, ctrl1, ctrl2, to, step as f64 / steps as f64);
                    let distance = distance_to_segment(point, a, b);
                    if distance < best.1 {
                        let t = (step as f64 - 1.0 + project(a, b)) / steps as f64;
                        best = (t, distance);
                    }
                    a = b;
                }
                best
            }
        }
    }

    /// The parameter where the arc length from the start is `length` mm (clamped to the
    /// segment). Used to put a label or a mark at a fraction of the length.
    pub fn t_at_length(&self, from: Point, length: f64) -> f64 {
        let total = self.length(from);
        if total.is_nan() || total <= 0.0 || length <= 0.0 {
            return 0.0;
        }
        if length >= total {
            return 1.0;
        }
        if let Segment::Line { .. } = self {
            return length / total;
        }
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..LENGTH_STEPS {
            let middle = 0.5 * (low + high);
            if self.split(from, middle).0.length(from) < length {
                low = middle;
            } else {
                high = middle;
            }
        }
        0.5 * (low + high)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn close(a: Point, b: Point, tolerance: f64) -> bool {
        a.distance(b) <= tolerance
    }

    const S_CURVE: Segment = Segment::Cubic {
        ctrl1: Point::new(30.0, -80.0),
        ctrl2: Point::new(120.0, 90.0),
        to: Point::new(150.0, 0.0),
    };

    #[test]
    fn the_length_of_a_parabola_has_a_closed_form() {
        // y = x² from x = 0 to 1, a quadratic Bézier (0,0) (0.5,0) (1,1) raised to a cubic. Its
        // arc length is (2√5 + asinh 2) / 4.
        let exact = (2.0 * 5f64.sqrt() + 2f64.asinh()) / 4.0;
        for scale in [1.0, 100.0, 1000.0] {
            let parabola = Segment::Cubic {
                ctrl1: p(scale / 3.0, 0.0),
                ctrl2: p(2.0 * scale / 3.0, scale / 3.0),
                to: p(scale, scale),
            };
            let length = parabola.length(p(0.0, 0.0));
            assert!(
                (length - exact * scale).abs() <= 1e-9 * scale,
                "{length} vs {}",
                exact * scale
            );
        }
    }

    #[test]
    fn the_length_of_a_quarter_circle_curve() {
        // The usual cubic for a quarter circle of radius r (handles 0.5523 r) is at most 0.027 %
        // away from the circle, so its length is within 0.03 % of πr/2.
        let r = 100.0;
        let k = 4.0 / 3.0 * (std::f64::consts::SQRT_2 - 1.0) * r;
        let quarter = Segment::Cubic {
            ctrl1: p(r, k),
            ctrl2: p(k, r),
            to: p(0.0, r),
        };
        let length = quarter.length(p(r, 0.0));
        let arc = std::f64::consts::FRAC_PI_2 * r;
        assert!((length / arc - 1.0).abs() < 3e-4, "{length} vs {arc}");
        // And it agrees with a polyline of 100 000 pieces (chord error below 1e-8 mm).
        let n = 100_000;
        let polyline: f64 = (0..n)
            .map(|i| {
                let a = quarter.point_at(p(r, 0.0), i as f64 / n as f64);
                let b = quarter.point_at(p(r, 0.0), (i + 1) as f64 / n as f64);
                a.distance(b)
            })
            .sum();
        assert!((length - polyline).abs() < 1e-6, "{length} vs {polyline}");
    }

    #[test]
    fn the_length_is_exact_where_the_curve_turns_back() {
        // A cubic on the x axis that goes forward, back and forward again: its speed is zero twice, so the
        // integrand has kinks. The length is the total distance along x.
        let x = |t: f64| 3.0 * (1.0 - t).powi(2) * t * 2.0 - 3.0 * (1.0 - t) * t * t + t.powi(3);
        // x'(t) = 0 where a t² + b t + c = 0, with the control values p = [0, 2, -1, 1].
        let roots = {
            let (p0, p1, p2, p3): (f64, f64, f64, f64) = (0.0, 2.0, -1.0, 1.0);
            let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
            let b = 2.0 * (p0 - 2.0 * p1 + p2);
            let c = p1 - p0;
            let d = (b * b - 4.0 * a * c).sqrt();
            let mut r = [(-b - d) / (2.0 * a), (-b + d) / (2.0 * a)];
            r.sort_by(f64::total_cmp);
            r
        };
        assert!(roots.iter().all(|t| *t > 0.0 && *t < 1.0));
        let exact = (x(roots[0]) - x(0.0)).abs()
            + (x(roots[1]) - x(roots[0])).abs()
            + (x(1.0) - x(roots[1])).abs();
        let back_and_forth = Segment::Cubic {
            ctrl1: p(2.0, 0.0),
            ctrl2: p(-1.0, 0.0),
            to: p(1.0, 0.0),
        };
        let length = back_and_forth.length(p(0.0, 0.0));
        assert!((length - exact).abs() < 1e-7, "{length} vs {exact}");
    }

    #[test]
    fn split_keeps_the_shape() {
        let from = p(0.0, 0.0);
        for t in [0.1, 0.5, 0.73] {
            let (first, second) = S_CURVE.split(from, t);
            let middle = first.end();
            assert!(close(middle, S_CURVE.point_at(from, t), 1e-12));
            for i in 0..=20 {
                let u = i as f64 / 20.0;
                assert!(close(
                    first.point_at(from, u),
                    S_CURVE.point_at(from, t * u),
                    1e-9
                ));
                assert!(close(
                    second.point_at(middle, u),
                    S_CURVE.point_at(from, t + (1.0 - t) * u),
                    1e-9
                ));
            }
            let total = first.length(from) + second.length(middle);
            assert!((total - S_CURVE.length(from)).abs() < 1e-7);
        }
        let line = Segment::Line { to: p(10.0, 0.0) };
        assert_eq!(
            line.split(from, 0.25),
            (Segment::Line { to: p(2.5, 0.0) }, line)
        );
    }

    #[test]
    fn nearest_finds_the_parameter_and_the_distance() {
        let from = p(0.0, 0.0);
        let line = Segment::Line { to: p(100.0, 0.0) };
        assert_eq!(line.nearest(from, p(25.0, 4.0), 0.1), (0.25, 4.0));
        assert_eq!(line.nearest(from, p(-5.0, 0.0), 0.1), (0.0, 5.0));
        for t in [0.05, 0.4, 0.9] {
            let on = S_CURVE.point_at(from, t);
            let (found, distance) = S_CURVE.nearest(from, on, 0.01);
            assert!(distance <= 0.01, "{distance}");
            assert!(
                close(S_CURVE.point_at(from, found), on, 0.05),
                "t {t} -> {found}"
            );
        }
    }

    #[test]
    fn t_at_length_measures_along_the_curve() {
        let from = p(0.0, 0.0);
        let total = S_CURVE.length(from);
        for fraction in [0.0, 0.25, 0.5, 0.9, 1.0] {
            let t = S_CURVE.t_at_length(from, fraction * total);
            let measured = S_CURVE.split(from, t.clamp(1e-12, 1.0)).0.length(from);
            let measured = if t == 0.0 { 0.0 } else { measured };
            assert!(
                (measured - fraction * total).abs() < 1e-6,
                "{fraction}: {measured}"
            );
        }
        let line = Segment::Line { to: p(0.0, 40.0) };
        assert_eq!(line.t_at_length(from, 10.0), 0.25);
        assert_eq!(line.t_at_length(from, 99.0), 1.0);
    }

    #[test]
    fn direction_at_a_zero_handle_follows_the_curve() {
        let from = p(0.0, 0.0);
        let curve = Segment::Cubic {
            ctrl1: from,
            ctrl2: p(10.0, 10.0),
            to: p(10.0, 0.0),
        };
        let d = curve.direction_at(from, 0.0).unwrap();
        assert!(d.x > 0.0 && d.y > 0.0, "{d:?}");
        assert_eq!(
            Segment::Line { to: p(0.0, 5.0) }.direction_at(from, 0.5),
            Some(p(0.0, 1.0))
        );
        assert_eq!(Segment::Line { to: from }.direction_at(from, 0.5), None);
    }
}
