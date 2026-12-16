//! Plane geometry of the pattern. Units are millimetres. The pattern plane has x to the right
//! and y down, as on the screen and in SVG.

/// A point (or a vector) in the pattern plane, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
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
fn cubic_steps(p0: Point, p1: Point, p2: Point, p3: Point, tolerance: f64) -> usize {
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

    fn distance_to_segment(point: Point, a: Point, b: Point) -> f64 {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length2 = dx * dx + dy * dy;
        let t = (((point.x - a.x) * dx + (point.y - a.y) * dy) / length2).clamp(0.0, 1.0);
        point.distance(a.lerp(b, t))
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
}
