//! Plane geometry of the pattern. Units are millimetres. The pattern plane has x to the right
//! and y down, as on the screen and in SVG.

use serde::{Deserialize, Serialize};

/// A point (or a vector) in the pattern plane, in millimetres. Wire format: `{ "x": 1, "y": 2 }`.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// The point at `t` on the line from `self` (t = 0) to `other` (t = 1).
    pub fn lerp(self, other: Point, t: f64) -> Point {
        Point::new(
            self.x + (other.x - self.x) * t,
            self.y + (other.y - self.y) * t,
        )
    }

    pub fn distance(self, other: Point) -> f64 {
        (other.x - self.x).hypot(other.y - self.y)
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    /// The nearest point on a square grid with lines every `step` mm through the origin.
    pub fn snap_to_grid(self, step: f64) -> Point {
        if !(step.is_finite() && step > 0.0) {
            return self;
        }
        // + 0.0 makes -0.0 positive zero.
        let snap = |v: f64| (v / step).round() * step + 0.0;
        Point::new(snap(self.x), snap(self.y))
    }

    fn plus(self, other: Point) -> Point {
        Point::new(self.x + other.x, self.y + other.y)
    }

    fn minus(self, other: Point) -> Point {
        Point::new(self.x - other.x, self.y - other.y)
    }

    fn scaled(self, factor: f64) -> Point {
        Point::new(self.x * factor, self.y * factor)
    }

    /// The z component of the cross product of two vectors.
    fn cross(self, other: Point) -> f64 {
        self.x * other.y - self.y * other.x
    }
}

/// The distance from `point` to the line segment from `a` to `b`.
pub fn distance_to_segment(point: Point, a: Point, b: Point) -> f64 {
    let d = b.minus(a);
    let length2 = d.x * d.x + d.y * d.y;
    if length2 == 0.0 {
        return point.distance(a);
    }
    let v = point.minus(a);
    let t = (v.x * d.x + v.y * d.y) / length2;
    point.distance(a.lerp(b, t.clamp(0.0, 1.0)))
}

/// An axis-aligned rectangle, in millimetres. `min` is the top-left corner (y is down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub min: Point,
    pub max: Point,
}

impl Rect {
    /// The smallest rectangle that contains `point`: a rectangle of zero size.
    pub fn at(point: Point) -> Self {
        Self {
            min: point,
            max: point,
        }
    }

    /// Makes the rectangle larger, if necessary, so that it contains `point`.
    pub fn include(&mut self, point: Point) {
        self.min.x = self.min.x.min(point.x);
        self.min.y = self.min.y.min(point.y);
        self.max.x = self.max.x.max(point.x);
        self.max.y = self.max.y.max(point.y);
    }

    /// The smallest rectangle that contains both rectangles.
    pub fn union(self, other: Rect) -> Rect {
        let mut result = self;
        result.include(other.min);
        result.include(other.max);
        result
    }

    pub fn width(&self) -> f64 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f64 {
        self.max.y - self.min.y
    }

    pub fn center(&self) -> Point {
        self.min.lerp(self.max, 0.5)
    }
}

/// One segment of a [`Path`]. It starts where the segment before it ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    /// A straight line to `to`.
    Line { to: Point },
    /// A cubic Bézier curve to `to`, with two control points.
    Cubic {
        ctrl1: Point,
        ctrl2: Point,
        to: Point,
    },
}

impl Segment {
    pub fn end(&self) -> Point {
        match *self {
            Segment::Line { to } | Segment::Cubic { to, .. } => to,
        }
    }
}

/// A path of lines and cubic Bézier curves: a piece outline (closed) or an internal line (open).
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub start: Point,
    pub segments: Vec<Segment>,
    /// If true, a straight line closes the path from the end of the last segment to `start`
    /// (no line if they are the same point).
    pub closed: bool,
}

/// The most segments that [`Path::flatten`] makes from one curve.
const MAX_CURVE_STEPS: usize = 1024;

impl Path {
    /// A closed path through `start` and the segments.
    pub fn closed(start: Point, segments: Vec<Segment>) -> Self {
        Self {
            start,
            segments,
            closed: true,
        }
    }

    /// The exact bounding box (curves included, control points not).
    pub fn bounds(&self) -> Rect {
        let mut rect = Rect::at(self.start);
        let mut from = self.start;
        for segment in &self.segments {
            match *segment {
                Segment::Line { to } => rect.include(to),
                Segment::Cubic { ctrl1, ctrl2, to } => {
                    rect.include(to);
                    for t in cubic_extrema(from, ctrl1, ctrl2, to) {
                        rect.include(cubic_point(from, ctrl1, ctrl2, to, t));
                    }
                }
            }
            from = segment.end();
        }
        rect
    }

    /// Calls `emit` with the points of a polyline that follows the path: the start, then the
    /// end of each line, then points on each curve. No point of the polyline is farther than
    /// `tolerance` (mm) from the curve. For a closed path, the polyline goes back to the start
    /// implicitly: the last point is not the start again.
    pub fn flatten(&self, tolerance: f64, mut emit: impl FnMut(Point)) {
        let tolerance = tolerance.max(1e-6);
        emit(self.start);
        let mut from = self.start;
        let count = self.segments.len();
        for (index, segment) in self.segments.iter().enumerate() {
            let is_closing_end = self.closed && index + 1 == count && segment.end() == self.start;
            match *segment {
                Segment::Line { to } => {
                    if !is_closing_end {
                        emit(to);
                    }
                }
                Segment::Cubic { ctrl1, ctrl2, to } => {
                    let steps = cubic_steps(from, ctrl1, ctrl2, to, tolerance);
                    for step in 1..=steps {
                        if step == steps && is_closing_end {
                            break;
                        }
                        let t = step as f64 / steps as f64;
                        emit(cubic_point(from, ctrl1, ctrl2, to, t));
                    }
                }
            }
            from = segment.end();
        }
    }

    /// Each segment with the point where it starts. For a closed path, the straight closing line
    /// from the end of the last segment to `start` comes last (if they are not the same point).
    pub fn segments_from(&self) -> impl Iterator<Item = (Point, Segment)> + '_ {
        let mut from = self.start;
        let end = self.segments.last().map_or(self.start, Segment::end);
        let closing =
            (self.closed && end != self.start).then_some((end, Segment::Line { to: self.start }));
        self.segments
            .iter()
            .map(move |segment| {
                let item = (from, *segment);
                from = segment.end();
                item
            })
            .chain(closing)
    }

    /// The signed area that the path encloses with the straight line back to its start, in mm².
    /// Positive if the path goes clockwise on the screen (y is down). Exact for curves too.
    pub fn signed_area(&self) -> f64 {
        let mut twice = 0.0;
        for (from, segment) in self.segments_from() {
            twice += match segment {
                Segment::Line { to } => from.cross(to),
                Segment::Cubic { ctrl1, ctrl2, to } => 2.0 * cubic_area(from, ctrl1, ctrl2, to),
            };
        }
        // An open path closes with a straight line for the area.
        if !self.closed {
            let end = self.segments.last().map_or(self.start, Segment::end);
            twice += end.cross(self.start);
        }
        0.5 * twice
    }

    /// The length of the path (the closing line of a closed path included), in mm.
    pub fn length(&self) -> f64 {
        self.segments_from()
            .map(|(from, segment)| match segment {
                Segment::Line { to } => from.distance(to),
                Segment::Cubic { ctrl1, ctrl2, to } => cubic_length(from, ctrl1, ctrl2, to),
            })
            .sum()
    }

    /// True if `point` is inside the closed path (even-odd rule), with curves flattened to
    /// `tolerance` mm.
    pub fn contains(&self, point: Point, tolerance: f64) -> bool {
        let polygon = self.polyline(tolerance);
        let mut inside = false;
        let n = polygon.len();
        for i in 0..n {
            let (a, b) = (polygon[i], polygon[(i + 1) % n]);
            if (a.y > point.y) != (b.y > point.y) {
                let x = a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x);
                if point.x < x {
                    inside = !inside;
                }
            }
        }
        inside
    }

    /// The distance from `point` to the nearest point of the path (the closing line of a closed
    /// path included), with curves flattened to `tolerance` mm.
    pub fn distance_to(&self, point: Point, tolerance: f64) -> f64 {
        let polyline = self.polyline(tolerance);
        let n = polyline.len();
        let count = if self.closed { n } else { n.saturating_sub(1) };
        if n == 1 {
            return point.distance(polyline[0]);
        }
        (0..count)
            .map(|i| distance_to_segment(point, polyline[i], polyline[(i + 1) % n]))
            .fold(f64::INFINITY, f64::min)
    }

    pub(crate) fn polyline(&self, tolerance: f64) -> Vec<Point> {
        let mut points = Vec::new();
        self.flatten(tolerance, |point| points.push(point));
        points
    }
}

/// The signed area between a cubic curve and the origin: the integral of (x dy - y dx) / 2.
/// The integrand is a polynomial of degree 5, so three Gauss-Legendre nodes give the exact value.
fn cubic_area(p0: Point, p1: Point, p2: Point, p3: Point) -> f64 {
    const NODES: [(f64, f64); 3] = [
        (0.112_701_665_379_258_3, 5.0 / 18.0),
        (0.5, 8.0 / 18.0),
        (0.887_298_334_620_741_7, 5.0 / 18.0),
    ];
    NODES
        .iter()
        .map(|&(t, weight)| {
            let point = cubic_point(p0, p1, p2, p3, t);
            let velocity = cubic_derivative(p0, p1, p2, p3, t);
            weight * 0.5 * point.cross(velocity)
        })
        .sum()
}

/// The derivative of a cubic Bézier curve at `t`.
pub(crate) fn cubic_derivative(p0: Point, p1: Point, p2: Point, p3: Point, t: f64) -> Point {
    let u = 1.0 - t;
    p1.minus(p0)
        .scaled(3.0 * u * u)
        .plus(p2.minus(p1).scaled(6.0 * u * t))
        .plus(p3.minus(p2).scaled(3.0 * t * t))
}

/// The arc length of a cubic Bézier curve: 5-node Gauss-Legendre quadrature, with the interval
/// cut in two until the two halves agree to 1e-9 mm (relative).
pub(crate) fn cubic_length(p0: Point, p1: Point, p2: Point, p3: Point) -> f64 {
    const NODES: [(f64, f64); 5] = [
        (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
        (-0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
        (0.0, 0.568_888_888_888_888_9),
        (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
        (0.906_179_845_938_664, 0.236_926_885_056_189_1),
    ];
    let speed = |t: f64| {
        let d = cubic_derivative(p0, p1, p2, p3, t);
        d.x.hypot(d.y)
    };
    let quadrature = |a: f64, b: f64| {
        let (half, middle) = (0.5 * (b - a), 0.5 * (a + b));
        half * NODES
            .iter()
            .map(|&(x, w)| w * speed(middle + half * x))
            .sum::<f64>()
    };
    fn refine(q: &dyn Fn(f64, f64) -> f64, a: f64, b: f64, whole: f64, depth: u32) -> f64 {
        let middle = 0.5 * (a + b);
        let (left, right) = (q(a, middle), q(middle, b));
        if depth == 0 || (left + right - whole).abs() <= 1e-9 * (1.0 + whole) {
            left + right
        } else {
            refine(q, a, middle, left, depth - 1) + refine(q, middle, b, right, depth - 1)
        }
    }
    refine(&quadrature, 0.0, 1.0, quadrature(0.0, 1.0), 20)
}

/// The point at `t` on a cubic Bézier curve.
pub fn cubic_point(p0: Point, p1: Point, p2: Point, p3: Point, t: f64) -> Point {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    Point::new(
        a * p0.x + b * p1.x + c * p2.x + d * p3.x,
        a * p0.y + b * p1.y + c * p2.y + d * p3.y,
    )
}

/// The number of equal steps in t that keep a polyline within `tolerance` of a cubic curve.
/// The chord error of a step h is at most max|B''| h² / 8, and max|B''| <= 6 max(|d1|, |d2|),
/// with d1 and d2 the second differences of the control points.
pub(crate) fn cubic_steps(p0: Point, p1: Point, p2: Point, p3: Point, tolerance: f64) -> usize {
    let d1 = (p0.x - 2.0 * p1.x + p2.x).hypot(p0.y - 2.0 * p1.y + p2.y);
    let d2 = (p1.x - 2.0 * p2.x + p3.x).hypot(p1.y - 2.0 * p2.y + p3.y);
    let steps = (0.75 * d1.max(d2) / tolerance).sqrt().ceil();
    if steps.is_finite() {
        (steps as usize).clamp(1, MAX_CURVE_STEPS)
    } else {
        MAX_CURVE_STEPS
    }
}

/// The values of t in (0, 1) where x or y of a cubic curve has a minimum or a maximum.
fn cubic_extrema(p0: Point, p1: Point, p2: Point, p3: Point) -> impl Iterator<Item = f64> {
    let x = derivative_roots(p0.x, p1.x, p2.x, p3.x);
    let y = derivative_roots(p0.y, p1.y, p2.y, p3.y);
    x.into_iter()
        .chain(y)
        .flatten()
        .filter(|t| *t > 0.0 && *t < 1.0)
}

/// The roots of the derivative of a 1D cubic Bézier: a t² + b t + c = 0.
fn derivative_roots(p0: f64, p1: f64, p2: f64, p3: f64) -> [Option<f64>; 2] {
    let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
    let b = 2.0 * (p0 - 2.0 * p1 + p2);
    let c = p1 - p0;
    if a.abs() < 1e-12 {
        return [(b.abs() >= 1e-12).then(|| -c / b), None];
    }
    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        return [None, None];
    }
    let root = discriminant.sqrt();
    [Some((-b + root) / (2.0 * a)), Some((-b - root) / (2.0 * a))]
}

/// Plane arithmetic of points used as vectors.
pub(crate) fn add(a: Point, b: Point) -> Point {
    Point::new(a.x + b.x, a.y + b.y)
}

pub(crate) fn sub(a: Point, b: Point) -> Point {
    Point::new(a.x - b.x, a.y - b.y)
}

pub(crate) fn scale(a: Point, k: f64) -> Point {
    Point::new(a.x * k, a.y * k)
}

pub(crate) fn dot(a: Point, b: Point) -> f64 {
    a.x * b.x + a.y * b.y
}

pub(crate) fn cross(a: Point, b: Point) -> f64 {
    a.x * b.y - a.y * b.x
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn square() -> Path {
        Path::closed(
            p(0.0, 0.0),
            vec![
                Segment::Line { to: p(10.0, 0.0) },
                Segment::Line { to: p(10.0, 10.0) },
                Segment::Line { to: p(0.0, 10.0) },
            ],
        )
    }

    fn points(path: &Path, tolerance: f64) -> Vec<Point> {
        let mut out = Vec::new();
        path.flatten(tolerance, |point| out.push(point));
        out
    }

    #[test]
    fn a_polygon_flattens_to_its_corners() {
        assert_eq!(
            points(&square(), 0.1),
            vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)]
        );
    }

    #[test]
    fn a_closing_segment_to_the_start_is_not_repeated() {
        let mut path = square();
        path.segments.push(Segment::Line { to: p(0.0, 0.0) });
        assert_eq!(points(&path, 0.1).len(), 4);
    }

    #[test]
    fn bounds_of_a_polygon() {
        let bounds = square().bounds();
        assert_eq!(
            bounds,
            Rect {
                min: p(0.0, 0.0),
                max: p(10.0, 10.0)
            }
        );
        assert_eq!((bounds.width(), bounds.height()), (10.0, 10.0));
        assert_eq!(bounds.center(), p(5.0, 5.0));
    }

    #[test]
    fn bounds_of_a_curve_use_its_extrema_not_its_control_points() {
        // A symmetric arch: the top of the curve is at t = 0.5, y = -75 (control points at -100).
        let path = Path {
            start: p(0.0, 0.0),
            segments: vec![Segment::Cubic {
                ctrl1: p(0.0, -100.0),
                ctrl2: p(100.0, -100.0),
                to: p(100.0, 0.0),
            }],
            closed: false,
        };
        let bounds = path.bounds();
        assert!((bounds.min.y + 75.0).abs() < 1e-9, "{bounds:?}");
        assert_eq!(
            (bounds.min.x, bounds.max.x, bounds.max.y),
            (0.0, 100.0, 0.0)
        );
    }

    #[test]
    fn a_flattened_curve_stays_within_the_tolerance() {
        let (p0, p1, p2, p3) = (p(0.0, 0.0), p(30.0, -80.0), p(120.0, 90.0), p(150.0, 0.0));
        let path = Path {
            start: p0,
            segments: vec![Segment::Cubic {
                ctrl1: p1,
                ctrl2: p2,
                to: p3,
            }],
            closed: false,
        };
        for tolerance in [1.0, 0.1, 0.01] {
            let polyline = points(&path, tolerance);
            assert_eq!(polyline.first(), Some(&p0));
            assert_eq!(polyline.last(), Some(&p3));
            // Check dense samples of the curve against the polyline.
            for i in 0..=1000 {
                let point = cubic_point(p0, p1, p2, p3, i as f64 / 1000.0);
                let distance = polyline
                    .windows(2)
                    .map(|w| distance_to_segment(point, w[0], w[1]))
                    .fold(f64::INFINITY, f64::min);
                assert!(distance <= tolerance, "{distance} > {tolerance}");
            }
            // And the polyline is not much finer than necessary.
            let coarser = points(&path, tolerance * 4.0).len();
            assert!(coarser < polyline.len());
        }
    }

    #[test]
    fn a_degenerate_curve_gives_one_step() {
        let q = p(5.0, 5.0);
        assert_eq!(cubic_steps(q, q, q, q, 0.1), 1);
        assert_eq!(
            cubic_steps(q, q, q, p(100.0, 5.0), f64::MIN_POSITIVE),
            MAX_CURVE_STEPS
        );
    }

    /// A cubic Bézier quarter of a circle of radius r around the origin, from (r, 0) to (0, r).
    fn quarter_circle(r: f64) -> Segment {
        let k = 4.0 / 3.0 * (std::f64::consts::SQRT_2 - 1.0) * r;
        Segment::Cubic {
            ctrl1: p(r, k),
            ctrl2: p(k, r),
            to: p(0.0, r),
        }
    }

    /// The length and the shoelace area of a fine polyline of the path.
    fn polyline_measures(path: &Path) -> (f64, f64) {
        let mut polyline = points(path, 1e-5);
        polyline.push(polyline[0]);
        let length = polyline.windows(2).map(|w| w[0].distance(w[1])).sum();
        let area = 0.5 * polyline.windows(2).map(|w| w[0].cross(w[1])).sum::<f64>();
        (length, area)
    }

    #[test]
    fn area_and_length_of_a_polygon() {
        let path = square();
        assert_eq!(
            path.signed_area(),
            100.0,
            "clockwise on the screen: positive"
        );
        assert_eq!(path.length(), 40.0);
        let mut reversed = path.clone();
        reversed.segments = vec![
            Segment::Line { to: p(0.0, 10.0) },
            Segment::Line { to: p(10.0, 10.0) },
            Segment::Line { to: p(10.0, 0.0) },
        ];
        assert_eq!(reversed.signed_area(), -100.0);
        // An explicit closing segment gives the same values.
        let mut explicit = square();
        explicit.segments.push(Segment::Line { to: p(0.0, 0.0) });
        assert_eq!((explicit.signed_area(), explicit.length()), (100.0, 40.0));
    }

    #[test]
    fn area_and_length_of_curves_agree_with_a_fine_polyline() {
        // A quarter disc: two radii and a curve.
        let r = 100.0;
        let quarter = Path::closed(
            p(0.0, 0.0),
            vec![Segment::Line { to: p(r, 0.0) }, quarter_circle(r)],
        );
        let (length, area) = polyline_measures(&quarter);
        // The polyline is inside the curve, so it is a little shorter and smaller.
        assert!(
            (quarter.signed_area() - area).abs() < 1e-2,
            "{} vs {area}",
            quarter.signed_area()
        );
        assert!(
            (quarter.length() - length).abs() < 1e-4,
            "{} vs {length}",
            quarter.length()
        );
        // And both are near the true circle (the cubic is 0.027 % too far out at most).
        let pi = std::f64::consts::PI;
        assert!((quarter.signed_area() / (pi * r * r / 4.0) - 1.0).abs() < 5e-4);
        assert!((quarter.length() - 2.0 * r) / (pi * r / 2.0) - 1.0 < 5e-4);

        // A curve that is a straight line has the length of the line.
        let straight = Path {
            start: p(0.0, 0.0),
            segments: vec![Segment::Cubic {
                ctrl1: p(10.0, 0.0),
                ctrl2: p(20.0, 0.0),
                to: p(30.0, 0.0),
            }],
            closed: false,
        };
        assert!((straight.length() - 30.0).abs() < 1e-9);
        assert!(straight.signed_area().abs() < 1e-12);
    }

    #[test]
    fn contains_and_distance() {
        let path = square();
        assert!(path.contains(p(5.0, 5.0), 0.1));
        assert!(!path.contains(p(15.0, 5.0), 0.1));
        assert!(!path.contains(p(-0.5, 5.0), 0.1));
        assert_eq!(path.distance_to(p(5.0, 5.0), 0.1), 5.0);
        assert_eq!(path.distance_to(p(-3.0, 5.0), 0.1), 3.0);
        assert_eq!(path.distance_to(p(13.0, 14.0), 0.1), 5.0, "to the corner");
        // The closing line counts: (0, 10) -> (0, 0).
        assert_eq!(path.distance_to(p(1.0, 5.0), 0.1), 1.0);
        let mut open = square();
        open.closed = false;
        assert_eq!(open.distance_to(p(1.0, 5.0), 0.1), 5.0);
    }

    #[test]
    fn snap_to_grid_rounds_to_the_nearest_line() {
        assert_eq!(p(14.9, -5.1).snap_to_grid(10.0), p(10.0, -10.0));
        assert_eq!(p(-4.9, 0.4).snap_to_grid(10.0), p(0.0, 0.0));
        assert!(p(-4.9, 0.4).snap_to_grid(10.0).x.is_sign_positive());
        assert_eq!(p(1.26, 3.74).snap_to_grid(1.0), p(1.0, 4.0));
        assert_eq!(p(1.26, 3.74).snap_to_grid(0.0), p(1.26, 3.74));
        assert_eq!(
            distance_to_segment(p(5.0, 5.0), p(1.0, 1.0), p(1.0, 1.0)),
            32f64.sqrt()
        );
    }
}
