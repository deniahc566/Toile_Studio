//! Round a corner of the outline with a radius (v2 ticket 30).

use super::cut::last_crossing;
use super::edit::curve_of;
use super::{Piece, SegmentAt};
use crate::error::CommandError;
use crate::geometry::{Point, Segment};
use crate::id::{IdSource, PointId};

impl Piece {
    /// Puts an arc of `radius` mm in place of the corner at the outline point `point`, tangent to
    /// both edges. The point stays, at the middle of the arc, so seams that end there still do.
    pub(crate) fn round_corner(
        &mut self,
        point: PointId,
        radius: f64,
        ids: &mut IdSource,
    ) -> Result<(), CommandError> {
        let not_here = CommandError::Trace("error.roundCorner");
        let too_large = CommandError::Trace("error.roundTooLarge");
        if !(radius.is_finite() && (1.0..=1000.0).contains(&radius)) {
            return Err(too_large);
        }
        let before = self.segment_before(point).ok_or(not_here.clone())?;
        let runs = self.run_segments();
        if [before, point]
            .iter()
            .any(|s| runs.contains(s) || self.fold == Some(*s))
        {
            return Err(not_here);
        }
        let (from_a, a) = self.segment(before).ok_or(not_here.clone())?;
        let (from_b, b) = self.segment(point).ok_or(not_here.clone())?;
        let direction = |from: Point, s: Segment, t: f64| {
            s.direction_at(from, t).unwrap_or(Point::new(1.0, 0.0))
        };
        let (into, out) = (direction(from_a, a, 1.0), direction(from_b, b, 0.0));
        let turn = (into.x * out.y - into.y * out.x).atan2(into.x * out.x + into.y * out.y);
        if !(0.05..3.0).contains(&turn.abs()) {
            return Err(not_here);
        }
        // Where the parallels of the two edges, `radius` into the corner, cross: the center.
        let side = turn.signum();
        let parallel = |from: Point, s: Segment| -> Vec<(f64, Point)> {
            (0..=400)
                .map(|i| {
                    let t = f64::from(i) / 400.0;
                    let (p, d) = (s.point_at(from, t), direction(from, s, t));
                    let q = Point::new(p.x - side * d.y * radius, p.y + side * d.x * radius);
                    (t, q)
                })
                .collect()
        };
        let (one, two) = (parallel(from_a, a), parallel(from_b, b));
        let found = last_crossing(&one, &two);
        let (t_a, t_b, center) = found.ok_or(too_large.clone())?;
        let (first, last) = (a.point_at(from_a, t_a), b.point_at(from_b, t_b));
        let kept = a
            .split(from_a, t_a.clamp(1e-6, 1.0 - 1e-6))
            .0
            .length(from_a);
        let left = b.length(from_b)
            - b.split(from_b, t_b.clamp(1e-6, 1.0 - 1e-6))
                .0
                .length(from_b);
        if kept < 0.5 || left < 0.5 {
            return Err(too_large);
        }
        let v = Point::new(first.x - center.x, first.y - center.y);
        let w = Point::new(last.x - center.x, last.y - center.y);
        let sweep = (v.x * w.y - v.y * w.x).atan2(v.x * w.x + v.y * w.y);
        let (sin, cos) = (sweep / 2.0).sin_cos();
        let out_to = Point::new(cos * v.x - sin * v.y, sin * v.x + cos * v.y);
        let middle = Point::new(center.x + out_to.x, center.y + out_to.y);
        let handle = 4.0 / 3.0 * (sweep.abs() / 8.0).tan() * radius;
        let along = Point::new(-out_to.y * side / radius, out_to.x * side / radius);
        let off = |p: Point, d: Point, s: f64| Point::new(p.x + d.x * s, p.y + d.y * s);

        let (one, two) = (ids.point(), ids.point());
        for (segment, t, id) in [(before, t_a, one), (point, t_b, two)] {
            let index = self.segment_index(segment).ok_or(not_here.clone())?;
            self.insert_point(SegmentAt::Outline(index), t, id)?;
        }
        self.points.insert(point, middle);
        // The corner goes on in each size between the two ends of its arc.
        if let (Some(a), Some(b)) = (self.own_step(one), self.own_step(two)) {
            let between = a.iter().zip(b).map(|(a, b)| a.lerp(*b, 0.5)).collect();
            self.set_step(point, between);
        }
        for segment in [one, point] {
            self.clear_bend(segment);
        }
        let arcs = [
            (
                one,
                first,
                Segment::Cubic {
                    ctrl1: off(first, direction(from_a, a, t_a), handle),
                    ctrl2: off(middle, along, -handle),
                    to: middle,
                },
            ),
            (
                point,
                middle,
                Segment::Cubic {
                    ctrl1: off(middle, along, handle),
                    ctrl2: off(last, direction(from_b, b, t_b), -handle),
                    to: last,
                },
            ),
        ];
        for (start, from, segment) in arcs {
            let index = self.segment_index(start).ok_or(not_here.clone())?;
            self.outline[index].curve = curve_of(from, segment);
        }
        self.check_loaded_runs().map_err(|_| not_here)
    }
}
