//! Points along the outline and the internal lines: each segment is cut into equal arc-length
//! steps of about the edge length. The ends of a segment are kept exactly (corners stay sharp),
//! and every point is on the curve (`Segment::point_at` of `Segment::t_at_length`).

use toile_engine::geometry::{Path, Point, Segment};

/// A curve is cut into enough steps that it stays within `edge length / CHORD_DIVISOR` of its
/// chords (0.5 mm at 20 mm): a tight curve gets shorter edges than a straight line.
const CHORD_DIVISOR: f64 = 40.0;

/// The most mesh edges along one segment.
pub const MAX_SEGMENT_EDGES: u32 = 100_000;

/// The number of mesh edges along a segment for the edge length `h`: its arc length / `h`
/// rounded (at least 1), and more on a tight curve (see [`CHORD_DIVISOR`]).
pub fn auto_edge_count(from: Point, segment: &Segment, h: f64) -> u32 {
    let length = segment.length(from);
    let by_length = (length / h).round();
    let by_curve = match *segment {
        Segment::Line { .. } => 1.0,
        Segment::Cubic { ctrl1, ctrl2, to } => {
            // The chord error of a uniform step in t is at most max|B''| dt² / 8, and
            // max|B''| <= 6 max(|d1|, |d2|) (the second differences of the control points).
            let d1 = (from.x - 2.0 * ctrl1.x + ctrl2.x).hypot(from.y - 2.0 * ctrl1.y + ctrl2.y);
            let d2 = (ctrl1.x - 2.0 * ctrl2.x + to.x).hypot(ctrl1.y - 2.0 * ctrl2.y + to.y);
            (0.75 * d1.max(d2) / (h / CHORD_DIVISOR)).sqrt().ceil()
        }
    };
    let count = by_length.max(by_curve).max(1.0);
    if count.is_finite() {
        (count as u32).min(MAX_SEGMENT_EDGES)
    } else {
        MAX_SEGMENT_EDGES
    }
}

/// `count + 1` points along the segment at equal arc-length steps: `from`, the points between,
/// and the end of the segment. The two ends are exact.
pub fn sample_segment(from: Point, segment: &Segment, count: u32) -> Vec<Point> {
    let count = count.max(1);
    let mut points = Vec::with_capacity(count as usize + 1);
    points.push(from);
    let total = segment.length(from);
    for i in 1..count {
        let length = total * f64::from(i) / f64::from(count);
        let t = segment.t_at_length(from, length);
        points.push(segment.point_at(from, t));
    }
    points.push(segment.end());
    points
}

/// The points of an open path (an internal line) at about `h` apart: each segment with its count
/// of `edges`, else [`auto_edge_count`], the ends of each segment kept.
pub fn sample_path(path: &Path, h: f64, edges: &[Option<u32>]) -> Vec<Point> {
    let mut points = vec![path.start];
    for (i, (from, segment)) in path.segments_from().enumerate() {
        let count = match edges.get(i).copied().flatten() {
            Some(count) => count.clamp(1, MAX_SEGMENT_EDGES),
            None => auto_edge_count(from, &segment, h),
        };
        let samples = sample_segment(from, &segment, count);
        points.extend_from_slice(&samples[1..]);
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn a_line_gets_its_length_over_the_edge_length_rounded() {
        let line = Segment::Line { to: p(100.0, 0.0) };
        assert_eq!(auto_edge_count(p(0.0, 0.0), &line, 20.0), 5);
        assert_eq!(auto_edge_count(p(0.0, 0.0), &line, 30.0), 3);
        assert_eq!(auto_edge_count(p(0.0, 0.0), &line, 300.0), 1);
        let points = sample_segment(p(0.0, 0.0), &line, 4);
        assert_eq!(
            points,
            [
                p(0.0, 0.0),
                p(25.0, 0.0),
                p(50.0, 0.0),
                p(75.0, 0.0),
                p(100.0, 0.0)
            ]
        );
    }

    #[test]
    fn a_curve_is_cut_at_equal_arc_lengths_and_its_points_are_on_it() {
        let from = p(0.0, 0.0);
        let curve = Segment::Cubic {
            ctrl1: p(30.0, -80.0),
            ctrl2: p(120.0, 90.0),
            to: p(150.0, 0.0),
        };
        let count = auto_edge_count(from, &curve, 20.0);
        let total = curve.length(from);
        assert!(count >= (total / 20.0).round() as u32, "{count}");
        let points = sample_segment(from, &curve, count);
        assert_eq!(points.len(), count as usize + 1);
        assert_eq!((points[0], *points.last().unwrap()), (from, curve.end()));
        // Equal steps along the curve.
        let step = total / f64::from(count);
        for (i, point) in points.iter().enumerate().skip(1) {
            let t = curve.nearest(from, *point, 1e-4).0;
            let along = curve.split(from, t.max(1e-12)).0.length(from);
            assert!((along - step * i as f64).abs() < 1e-3, "{i}: {along}");
            // (nearest flattens the curve to the tolerance, in a limited number of steps)
            assert!(curve.nearest(from, *point, 1e-3).1 < 2e-3, "on the curve");
        }
    }

    #[test]
    fn a_tight_curve_gets_more_points_than_its_length_needs() {
        // A small half circle of radius 10 mm: 31 mm long, so one edge by length at 40 mm. The
        // chords must stay within 40 / CHORD_DIVISOR = 1 mm of the curve: 4 or more edges.
        let from = p(0.0, 0.0);
        let k = 4.0 / 3.0 * 10.0;
        let curve = Segment::Cubic {
            ctrl1: p(0.0, -k),
            ctrl2: p(20.0, -k),
            to: p(20.0, 0.0),
        };
        let count = auto_edge_count(from, &curve, 40.0);
        assert!(count >= 4, "{count}");
        let points = sample_segment(from, &curve, count);
        for pair in points.windows(2) {
            let middle = pair[0].lerp(pair[1], 0.5);
            assert!(curve.nearest(from, middle, 1e-3).1 <= 1.0, "{middle:?}");
        }
        // A curve with the handles on the chord is a line: no extra points.
        let straight = Segment::Cubic {
            ctrl1: p(10.0, 0.0),
            ctrl2: p(20.0, 0.0),
            to: p(30.0, 0.0),
        };
        assert_eq!(auto_edge_count(from, &straight, 10.0), 3);
    }

    #[test]
    fn a_path_keeps_its_corners() {
        let path = Path {
            start: p(0.0, 0.0),
            segments: vec![
                Segment::Line { to: p(40.0, 0.0) },
                Segment::Line { to: p(40.0, 30.0) },
            ],
            closed: false,
        };
        let points = sample_path(&path, 10.0, &[]);
        assert_eq!(points.len(), 8);
        assert!(points.contains(&p(40.0, 0.0)));
        assert_eq!(points.last(), Some(&p(40.0, 30.0)));
    }
}
