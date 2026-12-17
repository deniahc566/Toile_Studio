//! The cutting line of a piece (ticket 07): its outline offset outward by the seam allowance of
//! each segment, as one closed polyline in mm. Pure geometry; `piece/allowance.rs` keeps the
//! widths and `allowance.rs` the commands.
//!
//! The cutting line is the outer boundary of the union of:
//! - the piece (its outline, flattened);
//! - a band along each segment with a width: the quadrilaterals between the segment and its
//!   offset, one per sample step, whose sides are normals. A line's offset is exact (one
//!   quadrilateral); a cubic Bézier's offset is the true offset curve `B(t) + w·n(t)`, sampled
//!   (every sample is exactly `w` from the curve) with adaptive subdivision until each chord of
//!   the curve and of its offset is within `tolerance` and turns by at most [`MAX_TURN`]. (Not
//!   the offset of the flattened outline: its error would grow with the width. Not kurbo's cubic
//!   fit of the offset: one more dependency, and the result is flattened anyway.) Where a curve
//!   turns tighter than the width, the normals cross and the offset curve has a cusp; the
//!   quadrilaterals still cover exactly what the normals sweep, so the union has no loop.
//! - a corner piece at each outer corner: from the corner out to the end of one offset, on along
//!   its tangent to the miter point (where the two tangent lines meet), back along the other
//!   tangent to the start of the next offset, and back to the corner. With two different widths
//!   this is the usual pattern corner: the two allowance lines meet. A miter point farther than
//!   [`MITER_LIMIT`] × the larger width from the corner (along the bisector) is cut by a bevel
//!   at that distance, square to the bisector (a sharp corner). At a nearly straight corner
//!   where the width changes, the miter is far away: the corner piece is the triangle of the
//!   corner and the two offset ends (a bevel), or nothing at a smooth point (a straight step).
//!
//! At an inner corner the two bands overlap and need nothing: the union trims them. The outer
//! boundary also removes the loops of a curve that turns tighter than the width, and bridges a
//! notch narrower than two widths (`offset/boundary.rs`). A width of 0 adds no band, so the
//! cutting line is on the outline there and the neighbours' allowance lines meet the outline's
//! line.
//!
//! The outline may go clockwise or counterclockwise: the sign of its area gives "outward", and
//! the cutting line goes the same way as the outline.

mod boundary;

use std::fmt;

use crate::geometry::{Path, Point, Segment, distance_to_segment};
use crate::message::Message;

/// A miter is at most this many times the larger of the two widths from its outline corner.
/// Corners down to about 29° get the full miter.
pub const MITER_LIMIT: f64 = 4.0;
/// The largest turn of one chord of a sampled offset curve, in radians (10°).
const MAX_TURN: f64 = 10.0 * std::f64::consts::PI / 180.0;
/// Each cubic is first cut into this many equal steps of t, so an S curve is never missed.
const FIRST_STEPS: usize = 8;
/// The deepest subdivision of one first step (2¹⁰ chords).
const MAX_DEPTH: u32 = 10;
/// Two points closer than this are the same point, mm.
const EPS: f64 = 1e-7;

/// Why a piece has no cutting line. [`AllowanceError::message`] is for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllowanceError {
    /// The outline crosses or touches itself, so "outside" is not defined.
    OutlineCrosses,
    /// The calculation did not give a closed outline (it should not occur).
    Failed,
}

/// The keys of the allowance errors ([`AllowanceError::message`]).
pub(crate) const ALLOWANCE_KEYS: &[&str] = &["allowance.outlineCrosses", "allowance.failed"];

impl AllowanceError {
    /// The message for the user (ticket 39: the app has the text of the key).
    pub fn message(&self) -> Message {
        Message::new(match self {
            Self::OutlineCrosses => "allowance.outlineCrosses",
            Self::Failed => "allowance.failed",
        })
    }
}

/// For logs: the key ([`AllowanceError::message`]).
impl fmt::Display for AllowanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for AllowanceError {}

/// One segment of a closed outline (from its start point), and the width of its allowance in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OffsetSegment {
    pub from: Point,
    pub segment: Segment,
    pub width: f64,
}

/// The cutting line of a closed outline: a closed polyline in mm (the last point is not the first
/// again), in the direction of the outline. `tolerance` is the largest distance between the
/// polyline and the true offset of a curve, mm. If every width is 0, the flattened outline.
pub fn cutting_line(
    outline: &[OffsetSegment],
    tolerance: f64,
) -> Result<Vec<Point>, AllowanceError> {
    let tolerance = tolerance.max(1e-4);
    let Some(first) = outline.first() else {
        return Err(AllowanceError::Failed);
    };
    let path = Path::closed(first.from, outline.iter().map(|s| s.segment).collect());
    let area = path.signed_area();
    let side = if area < 0.0 { -1.0 } else { 1.0 };
    // Each segment sampled once: its points on the outline and their offsets.
    let offsets: Vec<Polyline> = outline
        .iter()
        .map(|s| Polyline::offset(s.from, s.segment, s.width, side, tolerance))
        .collect();
    let flat_outline = dedup(
        offsets
            .iter()
            .flat_map(|p| p.base.iter().copied())
            .collect(),
    );
    if outline.iter().all(|s| s.width == 0.0) {
        return Ok(flat_outline);
    }
    let n = outline.len();
    if flat_outline.len() < 3
        || !boundary::is_simple(&flat_outline)
        || (0..n).any(|c| crosses_at_corner(&offsets[c], &offsets[(c + 1) % n]))
    {
        return Err(AllowanceError::OutlineCrosses);
    }
    if !(area.is_finite() && area != 0.0) {
        return Err(AllowanceError::Failed);
    }

    // The piece is inside the bands' inner sides and the outline where it has no allowance (the
    // outline itself would only add the same edges again).
    let mut rings = Vec::new();
    let mut open: Vec<Vec<Point>> = Vec::new();
    let first_band = (0..n).find(|&i| outline[i].width > 0.0).expect("a width");
    let mut run: Vec<Point> = Vec::new();
    for i in (first_band..n).chain(0..first_band) {
        let offset = &offsets[i];
        if outline[i].width > 0.0 {
            band(offset, &mut rings);
            if run.len() >= 2 {
                open.push(std::mem::take(&mut run));
            }
            run.clear();
        } else {
            if run.last() == offset.base.first() {
                run.pop();
            }
            run.extend_from_slice(&offset.base);
        }
    }
    if run.len() >= 2 {
        open.push(run);
    }
    for c in 0..n {
        let next = (c + 1) % n;
        let corner = outline[next].from;
        let widths = (outline[c].width, outline[next].width);
        if let Some(piece) = corner_piece(corner, &offsets[c], &offsets[next], widths, side) {
            rings.push(dedup(piece));
        }
    }
    rings.retain(|ring| ring.len() >= 3);
    let mut result = boundary::outer_boundary(&rings, &open).ok_or(AllowanceError::Failed)?;
    result = remove_collinear(result);
    if result.len() < 3 {
        return Err(AllowanceError::Failed);
    }
    // The outer boundary is positive (clockwise on the screen); follow the outline's direction.
    if side < 0.0 {
        result.reverse();
    }
    Ok(result)
}

/// The offset of one segment: a polyline from the offset of its start to the offset of its end,
/// and the unit tangents of the segment at its two ends.
#[derive(Debug, Clone)]
struct Polyline {
    /// The offset points.
    points: Vec<Point>,
    /// The points of the segment that they are the offsets of (the segment, flattened).
    base: Vec<Point>,
    start_dir: Point,
    end_dir: Point,
}

impl Polyline {
    /// `width` mm to the outside of the outline (`side`: the sign of its area).
    fn offset(from: Point, segment: Segment, width: f64, side: f64, tolerance: f64) -> Polyline {
        let chord = unit(sub(segment.end(), from)).unwrap_or(Point::new(1.0, 0.0));
        let dir = |t: f64| segment.direction_at(from, t).unwrap_or(chord);
        let at = |t: f64| {
            let base = segment.point_at(from, t);
            Sample {
                t,
                base,
                offset: add(base, scale(outward(dir(t), side), width)),
            }
        };
        let (start_dir, end_dir) = (dir(0.0), dir(1.0));
        let mut samples = vec![at(0.0)];
        match segment {
            Segment::Line { .. } => samples.push(at(1.0)),
            Segment::Cubic { .. } => {
                for step in 0..FIRST_STEPS {
                    let t1 = (step + 1) as f64 / FIRST_STEPS as f64;
                    let a = *samples.last().expect("the start point");
                    refine(&at, &dir, a, at(t1), tolerance, 0, &mut samples);
                }
            }
        }
        Polyline {
            points: samples.iter().map(|s| s.offset).collect(),
            base: samples.iter().map(|s| s.base).collect(),
            start_dir,
            end_dir,
        }
    }
}

/// Adds the band of one offset to `rings`: the quadrilaterals between the segment and its
/// offset, one per step, from the segment out along a normal to the offset and back. A run of
/// convex quadrilaterals that follow each other is one ring (they do not overlap there: the same
/// union with fewer edges). Where the curve turns tighter than the width, the normals cross, a
/// step is two triangles, and it is a ring of its own; the union keeps what they cover.
fn band(offset: &Polyline, rings: &mut Vec<Vec<Point>>) {
    let (base, points) = (&offset.base, &offset.points);
    let quad = |i: usize| [base[i - 1], base[i], points[i], points[i - 1]];
    let mut run_start: Option<usize> = None;
    let mut run_turn = 0.0;
    let close = |from: usize, to: usize, rings: &mut Vec<Vec<Point>>| {
        let ring = points[from..=to]
            .iter()
            .chain(base[from..=to].iter().rev())
            .copied()
            .collect();
        rings.push(dedup(ring));
    };
    for i in 1..base.len() {
        let turn = convex_turn(&quad(i));
        match run_start {
            Some(_) if turn != 0.0 && turn == run_turn => continue,
            Some(start) => {
                close(start, i - 1, rings);
                run_start = None;
            }
            None => {}
        }
        if turn != 0.0 {
            run_start = Some(i - 1);
            run_turn = turn;
        } else {
            rings.push(dedup(quad(i).to_vec()));
        }
    }
    if let Some(start) = run_start {
        close(start, base.len() - 1, rings);
    }
}

/// The sign of the turns of a convex quadrilateral (all four the same way), or 0 if it is not
/// convex.
fn convex_turn(quad: &[Point; 4]) -> f64 {
    let mut sign = 0.0;
    for k in 0..4 {
        let (a, b, c) = (quad[k], quad[(k + 1) % 4], quad[(k + 2) % 4]);
        let turn = cross(sub(b, a), sub(c, b));
        if turn.abs() <= EPS * EPS {
            return 0.0;
        }
        if sign == 0.0 {
            sign = turn.signum();
        } else if turn.signum() != sign {
            return 0.0;
        }
    }
    sign
}

/// A point of a segment at `t` and its offset.
#[derive(Debug, Clone, Copy)]
struct Sample {
    t: f64,
    base: Point,
    offset: Point,
}

/// Adds the samples after `a` up to `b` (included): `b` alone if the chords `a`–`b` of the
/// segment and of its offset are within `tolerance` of the curves at the middle and quarters,
/// and the curve turns little.
fn refine(
    at: &dyn Fn(f64) -> Sample,
    dir: &dyn Fn(f64) -> Point,
    a: Sample,
    b: Sample,
    tolerance: f64,
    depth: u32,
    out: &mut Vec<Sample>,
) {
    let middle = at(0.5 * (a.t + b.t));
    // The middle and the quarters: the farthest point of a short piece is near one of them.
    let flat = [
        middle,
        at(0.5 * (a.t + middle.t)),
        at(0.5 * (middle.t + b.t)),
    ]
    .iter()
    .all(|q| {
        distance_to_segment(q.offset, a.offset, b.offset) <= tolerance
            && distance_to_segment(q.base, a.base, b.base) <= tolerance
    });
    let straight = dot(dir(a.t), dir(b.t)) >= MAX_TURN.cos();
    if depth >= MAX_DEPTH || (flat && straight) {
        out.push(b);
    } else {
        refine(at, dir, a, middle, tolerance, depth + 1, out);
        refine(at, dir, middle, b, tolerance, depth + 1, out);
    }
}

/// True if the outline crosses itself just after a sharp corner, too near for the polyline to
/// show it: the segments turn one way at the corner (their tangents) and the other way a little
/// later (their first chords). Only at a corner of more than 90°, where the two segments go back
/// along each other.
fn crosses_at_corner(tail: &Polyline, head: &Polyline) -> bool {
    let (t_in, t_out) = (tail.end_dir, head.start_dir);
    if dot(t_in, t_out) >= 0.0 {
        return false;
    }
    let [.., before, corner] = tail.base[..] else {
        return false;
    };
    let [_, after, ..] = head.base[..] else {
        return false;
    };
    let (Some(chord_in), Some(chord_out)) = (unit(sub(corner, before)), unit(sub(after, corner)))
    else {
        return false;
    };
    let (turn, chord_turn) = (cross(t_in, t_out), cross(chord_in, chord_out));
    turn * chord_turn < 0.0
}

/// The corner piece at the outline corner `corner` between the offset `tail` (it ends there) and
/// the offset `head` (it starts there), or `None` at an inner corner (the bands overlap) and where
/// the two offsets meet.
fn corner_piece(
    corner: Point,
    tail: &Polyline,
    head: &Polyline,
    (w_in, w_out): (f64, f64),
    side: f64,
) -> Option<Vec<Point>> {
    let a = *tail.points.last()?;
    let b = *head.points.first()?;
    if a.distance(b) <= EPS {
        return None;
    }
    let (t_in, t_out) = (tail.end_dir, head.start_dir);
    let limit = MITER_LIMIT * w_in.max(w_out);
    let turn = cross(t_in, t_out);
    let bevel = vec![corner, a, b];
    if turn.abs() < 1e-9 {
        if dot(t_in, t_out) > 0.0 {
            // A smooth corner where the width changes: the bands' ends make a straight step.
            return None;
        }
        // The outline turns back (a needle point): a square end at the limit.
        return Some(clip(corner, a, b, t_in, t_out, side, limit).unwrap_or(bevel));
    }
    if turn * side < 0.0 {
        return None; // an inner corner
    }
    // The miter point m = a + s·t_in = b + u·t_out; it is cut where it is farther than the limit
    // along the bisector (the line of the cut), so the cut is always before the miter point.
    let s = cross(sub(b, a), t_out) / turn;
    let miter = add(a, scale(t_in, s));
    if bisector(t_in, t_out, side).is_none_or(|bis| dot(sub(miter, corner), bis) <= limit + EPS) {
        return Some(vec![corner, a, miter, b]);
    }
    if dot(t_in, t_out) < 0.0 {
        return Some(clip(corner, a, b, t_in, t_out, side, limit).unwrap_or(bevel));
    }
    Some(bevel)
}

/// A miter cut square to the bisector at the distance `limit` from the corner: the corner piece
/// goes on along each offset's tangent to that cut. `None` if the two tangents do not reach it.
fn clip(
    corner: Point,
    a: Point,
    b: Point,
    t_in: Point,
    t_out: Point,
    side: f64,
    limit: f64,
) -> Option<Vec<Point>> {
    let bisector = bisector(t_in, t_out, side)?;
    let along_in = dot(t_in, bisector);
    let along_out = dot(t_out, bisector);
    if along_in <= 1e-9 || along_out >= -1e-9 {
        return None;
    }
    let s = (limit - dot(sub(a, corner), bisector)) / along_in;
    let u = (limit - dot(sub(b, corner), bisector)) / along_out;
    if s < -EPS || u > EPS {
        return None;
    }
    Some(vec![
        corner,
        a,
        add(a, scale(t_in, s)),
        add(b, scale(t_out, u)),
        b,
    ])
}

/// The direction of the bisector of an outer corner, out of the piece.
fn bisector(t_in: Point, t_out: Point, side: f64) -> Option<Point> {
    unit(add(outward(t_in, side), outward(t_out, side))).or_else(|| unit(sub(t_in, t_out)))
}

/// Without points that are the same as the one before (and the last as the first).
fn dedup(points: Vec<Point>) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(points.len());
    for point in points {
        if out.last().is_none_or(|last| last.distance(point) > EPS) {
            out.push(point);
        }
    }
    while out.len() > 1 && out[0].distance(out[out.len() - 1]) <= EPS {
        out.pop();
    }
    out
}

/// Without the points that are on the straight line between their two neighbours.
fn remove_collinear(mut points: Vec<Point>) -> Vec<Point> {
    let mut i = 0;
    while points.len() > 3 && i < points.len() {
        let n = points.len();
        let (a, b, c) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
        if distance_to_segment(b, a, c) <= EPS {
            points.remove(i);
            i = i.saturating_sub(1);
        } else {
            i += 1;
        }
    }
    points
}

/// The unit normal to the outside of an outline whose area has the sign `side`, for the
/// direction of travel `d` (y is down: a positive area goes clockwise on the screen, and its
/// inside is on the left of the direction of travel in these coordinates).
fn outward(d: Point, side: f64) -> Point {
    Point::new(d.y * side, -d.x * side)
}

fn add(a: Point, b: Point) -> Point {
    Point::new(a.x + b.x, a.y + b.y)
}

fn sub(a: Point, b: Point) -> Point {
    Point::new(a.x - b.x, a.y - b.y)
}

fn scale(v: Point, factor: f64) -> Point {
    Point::new(v.x * factor, v.y * factor)
}

fn dot(a: Point, b: Point) -> f64 {
    a.x * b.x + a.y * b.y
}

fn cross(a: Point, b: Point) -> f64 {
    a.x * b.y - a.y * b.x
}

fn len(v: Point) -> f64 {
    v.x.hypot(v.y)
}

fn unit(v: Point) -> Option<Point> {
    let length = len(v);
    (length > 1e-12 && length.is_finite()).then(|| scale(v, 1.0 / length))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// A closed straight outline through `points`, each segment with its width.
    fn polygon(points: &[Point], widths: &[f64]) -> Vec<OffsetSegment> {
        let n = points.len();
        (0..n)
            .map(|i| OffsetSegment {
                from: points[i],
                segment: Segment::Line {
                    to: points[(i + 1) % n],
                },
                width: widths[i % widths.len()],
            })
            .collect()
    }

    /// True if `ring` is `expected` (same points in the same cyclic order), to 1e-9 mm.
    fn assert_ring(ring: &[Point], expected: &[Point]) {
        assert_eq!(ring.len(), expected.len(), "{ring:?}");
        let start = ring
            .iter()
            .position(|q| q.distance(expected[0]) < 1e-9)
            .unwrap_or_else(|| panic!("{:?} is not in {ring:?}", expected[0]));
        for (i, e) in expected.iter().enumerate() {
            let q = ring[(start + i) % ring.len()];
            assert!(
                q.distance(*e) < 1e-9,
                "point {i}: {q:?} is not {e:?} in {ring:?}"
            );
        }
    }

    /// The distance from `point` to the closed polyline `ring`.
    fn distance_to_ring(point: Point, ring: &[Point]) -> f64 {
        (0..ring.len())
            .map(|i| distance_to_segment(point, ring[i], ring[(i + 1) % ring.len()]))
            .fold(f64::INFINITY, f64::min)
    }

    const RECTANGLE: [Point; 4] = [
        Point::new(0.0, 0.0),
        Point::new(100.0, 0.0),
        Point::new(100.0, 50.0),
        Point::new(0.0, 50.0),
    ];

    #[test]
    fn a_rectangle_gets_exact_mitered_corners() {
        let ring = cutting_line(&polygon(&RECTANGLE, &[10.0]), 0.01).unwrap();
        assert_ring(
            &ring,
            &[
                p(-10.0, -10.0),
                p(110.0, -10.0),
                p(110.0, 60.0),
                p(-10.0, 60.0),
            ],
        );
    }

    #[test]
    fn a_counterclockwise_outline_gives_the_same_line_in_its_own_direction() {
        let mut reversed = RECTANGLE.to_vec();
        reversed[1..].reverse();
        let ring = cutting_line(&polygon(&reversed, &[10.0]), 0.01).unwrap();
        assert_ring(
            &ring,
            &[
                p(-10.0, -10.0),
                p(-10.0, 60.0),
                p(110.0, 60.0),
                p(110.0, -10.0),
            ],
        );
    }

    #[test]
    fn two_widths_meet_where_their_lines_cross() {
        // Top 10 mm, right side 25 mm, bottom 5 mm, left 0.
        let ring = cutting_line(&polygon(&RECTANGLE, &[10.0, 25.0, 5.0, 0.0]), 0.01).unwrap();
        assert_ring(
            &ring,
            &[p(0.0, -10.0), p(125.0, -10.0), p(125.0, 55.0), p(0.0, 55.0)],
        );
    }

    #[test]
    fn a_zero_width_puts_the_cutting_line_on_the_outline() {
        // No allowance on the top edge (a fold or a finished edge): the sides' allowance meets the
        // top line.
        let ring = cutting_line(&polygon(&RECTANGLE, &[0.0, 10.0, 10.0, 10.0]), 0.01).unwrap();
        assert_ring(
            &ring,
            &[p(-10.0, 0.0), p(110.0, 0.0), p(110.0, 60.0), p(-10.0, 60.0)],
        );
        // All zero: the outline itself.
        let ring = cutting_line(&polygon(&RECTANGLE, &[0.0]), 0.01).unwrap();
        assert_ring(&ring, &RECTANGLE);
    }

    #[test]
    fn an_inner_corner_is_trimmed_without_a_loop() {
        let l_shape = [
            p(0.0, 0.0),
            p(100.0, 0.0),
            p(100.0, 40.0),
            p(40.0, 40.0),
            p(40.0, 100.0),
            p(0.0, 100.0),
        ];
        let expected = [
            p(-10.0, -10.0),
            p(110.0, -10.0),
            p(110.0, 50.0),
            p(50.0, 50.0),
            p(50.0, 110.0),
            p(-10.0, 110.0),
        ];
        let ring = cutting_line(&polygon(&l_shape, &[10.0]), 0.01).unwrap();
        assert_ring(&ring, &expected);
        assert!(boundary::is_simple(&ring));
        // Counterclockwise: the same points.
        let mut reversed = l_shape.to_vec();
        reversed[1..].reverse();
        let mut ring = cutting_line(&polygon(&reversed, &[10.0]), 0.01).unwrap();
        ring.reverse();
        assert_ring(&ring, &expected);
        // A zero width at the inner corner: the other side's allowance stops on the outline.
        let ring = cutting_line(
            &polygon(&l_shape, &[10.0, 10.0, 0.0, 10.0, 10.0, 10.0]),
            0.01,
        )
        .unwrap();
        assert_ring(
            &ring,
            &[
                p(-10.0, -10.0),
                p(110.0, -10.0),
                p(110.0, 40.0),
                p(50.0, 40.0),
                p(50.0, 110.0),
                p(-10.0, 110.0),
            ],
        );
    }

    /// A quarter disc of radius 100: two lines and the usual cubic quarter circle.
    fn quarter_disc(width: f64) -> Vec<OffsetSegment> {
        let r = 100.0;
        let k = 0.552_284_749_830_793_4 * r;
        vec![
            OffsetSegment {
                from: p(0.0, 0.0),
                segment: Segment::Line { to: p(r, 0.0) },
                width,
            },
            OffsetSegment {
                from: p(r, 0.0),
                segment: Segment::Cubic {
                    ctrl1: p(r, k),
                    ctrl2: p(k, r),
                    to: p(0.0, r),
                },
                width,
            },
            OffsetSegment {
                from: p(0.0, r),
                segment: Segment::Line { to: p(0.0, 0.0) },
                width,
            },
        ]
    }

    #[test]
    fn the_offset_of_a_quarter_circle_is_within_0_05_mm() {
        let outline = quarter_disc(10.0);
        let (from, curve) = (outline[1].from, outline[1].segment);
        let ring = cutting_line(&outline, 0.01).unwrap();
        // The points and the middle of each chord on the arc's offset (outside both lines).
        let mut checked = 0;
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            for q in [a, a.lerp(b, 0.5)] {
                if q.x <= 0.0 || q.y <= 0.0 {
                    continue;
                }
                let (_, distance) = curve.nearest(from, q, 1e-5);
                assert!((distance - 10.0).abs() < 0.05, "{q:?}: {distance}");
                // And from the circle of radius 110 (the cubic is within 0.03 mm of the circle).
                let radius = q.x.hypot(q.y);
                assert!((radius - 110.0).abs() < 0.05, "{q:?}: {radius}");
                checked += 1;
            }
        }
        assert!(checked > 20, "{checked} points on the arc");
        // The straight sides are exact, and their corners with the arc are exact too (tangent).
        assert!(ring.iter().any(|q| q.distance(p(110.0, 0.0)) < 1e-9));
        assert!(ring.iter().any(|q| q.distance(p(0.0, 110.0)) < 1e-9));
        assert!(ring.iter().any(|q| q.distance(p(-10.0, -10.0)) < 1e-9));
    }

    #[test]
    fn a_curve_tighter_than_the_width_has_no_loop() {
        // A square whose top edge dips into the piece with a tight curve (radius ≈ 5 mm at the
        // bottom), offset by 20 mm: the offset of the dip makes a swallowtail.
        let outline = vec![
            OffsetSegment {
                from: p(0.0, 0.0),
                segment: Segment::Cubic {
                    ctrl1: p(45.0, 0.0),
                    ctrl2: p(45.0, 30.0),
                    to: p(50.0, 30.0),
                },
                width: 20.0,
            },
            OffsetSegment {
                from: p(50.0, 30.0),
                segment: Segment::Cubic {
                    ctrl1: p(55.0, 30.0),
                    ctrl2: p(55.0, 0.0),
                    to: p(100.0, 0.0),
                },
                width: 20.0,
            },
            OffsetSegment {
                from: p(100.0, 0.0),
                segment: Segment::Line {
                    to: p(100.0, 100.0),
                },
                width: 20.0,
            },
            OffsetSegment {
                from: p(100.0, 100.0),
                segment: Segment::Line { to: p(0.0, 100.0) },
                width: 20.0,
            },
            OffsetSegment {
                from: p(0.0, 100.0),
                segment: Segment::Line { to: p(0.0, 0.0) },
                width: 20.0,
            },
        ];
        let tolerance = 0.01;
        let ring = cutting_line(&outline, tolerance).unwrap();
        assert!(boundary::is_simple(&ring));
        // No point of the cutting line is nearer to the outline than the width.
        let path = Path::closed(outline[0].from, outline.iter().map(|s| s.segment).collect());
        for q in &ring {
            let distance = path.distance_to(*q, 1e-3);
            assert!(distance > 20.0 - 0.02, "{q:?}: {distance}");
        }
        // And the outline is 20 mm or more from the cutting line everywhere.
        let mut outline_points = Vec::new();
        path.flatten(0.01, |q| outline_points.push(q));
        for q in outline_points {
            assert!(distance_to_ring(q, &ring) > 20.0 - 0.02, "{q:?}");
        }
    }

    #[test]
    fn a_tiny_piece_with_a_large_allowance_gets_a_clipped_outline_around_it() {
        // A 1 mm triangle with 50 mm: the miters of its sharp corners are cut at 4 × 50 mm.
        let triangle = [p(0.0, 0.0), p(1.0, 0.0), p(0.2, 0.3)];
        let ring = cutting_line(&polygon(&triangle, &[50.0]), 0.01).unwrap();
        assert!(boundary::is_simple(&ring));
        for corner in triangle {
            let distance = distance_to_ring(corner, &ring);
            assert!(distance >= 50.0 - 1e-6, "{corner:?}: {distance}");
            for q in &ring {
                assert!(q.distance(corner) <= MITER_LIMIT * 50.0 + 51.0, "{q:?}");
            }
        }
        assert!(boundary::is_simple(&ring));
    }

    #[test]
    fn a_needle_point_is_cut_at_the_miter_limit() {
        // A 5° point at (200, 0).
        let tip = p(200.0, 0.0);
        let half = (2.5f64).to_radians().tan() * 200.0;
        let needle = [p(0.0, -half), tip, p(0.0, half)];
        let ring = cutting_line(&polygon(&needle, &[10.0]), 0.01).unwrap();
        let farthest = ring.iter().map(|q| q.x).fold(f64::NEG_INFINITY, f64::max);
        assert!(
            (farthest - (200.0 + MITER_LIMIT * 10.0)).abs() < 1e-6,
            "the bevel is square to the bisector at 40 mm: {farthest}"
        );
        assert!(distance_to_ring(tip, &ring) >= 10.0 - 1e-9);
    }

    #[test]
    fn an_outline_that_crosses_itself_has_no_cutting_line() {
        let bow = [p(0.0, 0.0), p(100.0, 100.0), p(100.0, 0.0), p(0.0, 100.0)];
        assert_eq!(
            cutting_line(&polygon(&bow, &[10.0]), 0.01),
            Err(AllowanceError::OutlineCrosses)
        );
        // Not even 0 on one side.
        let bow_with_zero = polygon(&bow, &[10.0, 0.0]);
        assert_eq!(
            cutting_line(&bow_with_zero, 0.01),
            Err(AllowanceError::OutlineCrosses)
        );
        assert_eq!(
            AllowanceError::OutlineCrosses.to_string(),
            "allowance.outlineCrosses"
        );
    }

    /// A small deterministic random source (an LCG), so the test is the same each run.
    struct Random(u64);

    impl Random {
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }

        fn range(&mut self, low: f64, high: f64) -> f64 {
            low + (high - low) * self.next()
        }
    }

    /// A star-shaped outline of 3 to 12 points (some segments curves) with widths from `widths`.
    fn random_outline(
        random: &mut Random,
        widths: &mut dyn FnMut(&mut Random) -> f64,
    ) -> Vec<OffsetSegment> {
        let n = 3 + (random.next() * 10.0) as usize;
        let mut angles: Vec<f64> = (0..n)
            .map(|_| random.range(0.0, std::f64::consts::TAU))
            .collect();
        angles.sort_by(f64::total_cmp);
        let points: Vec<Point> = angles
            .iter()
            .map(|a| {
                let r = random.range(20.0, 200.0);
                p(r * a.cos(), r * a.sin())
            })
            .collect();
        (0..n)
            .map(|i| {
                let (from, to) = (points[i], points[(i + 1) % n]);
                let segment = if random.next() < 0.4 {
                    let d = sub(to, from);
                    let normal = Point::new(-d.y, d.x);
                    Segment::Cubic {
                        ctrl1: add(
                            add(from, scale(d, 1.0 / 3.0)),
                            scale(normal, random.range(-0.4, 0.4)),
                        ),
                        ctrl2: add(
                            add(from, scale(d, 2.0 / 3.0)),
                            scale(normal, random.range(-0.4, 0.4)),
                        ),
                        to,
                    }
                } else {
                    Segment::Line { to }
                };
                OffsetSegment {
                    from,
                    segment,
                    width: widths(random),
                }
            })
            .collect()
    }

    fn winding_contains(ring: &[Point], q: Point) -> bool {
        let mut inside = false;
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                inside = !inside;
            }
        }
        inside
    }

    #[test]
    fn random_outlines_give_a_simple_cutting_line_at_the_right_distance() {
        let mut random = Random(7);
        let (mut made, mut crossing) = (0, 0);
        for case in 0..400 {
            let uniform = case % 2 == 0;
            let width = random.range(2.0, 30.0);
            let outline = random_outline(&mut random, &mut |random| {
                if uniform {
                    width
                } else if random.next() < 0.25 {
                    0.0
                } else {
                    random.range(0.0, 40.0)
                }
            });
            let tolerance = 0.02;
            if outline.iter().all(|s| s.width == 0.0) {
                continue; // no allowance: the outline itself, which may cross
            }
            let ring = match cutting_line(&outline, tolerance) {
                Ok(ring) => ring,
                Err(AllowanceError::OutlineCrosses) => {
                    crossing += 1;
                    continue;
                }
                Err(error) => panic!("case {case}: {error}: {outline:?}"),
            };
            made += 1;
            assert!(boundary::is_simple(&ring), "case {case}: {outline:?}");
            let path = Path::closed(outline[0].from, outline.iter().map(|s| s.segment).collect());
            let mut outline_points = Vec::new();
            path.flatten(tolerance, |q| outline_points.push(q));
            // Chords of a curve with no allowance are inside it by up to `tolerance`.
            let perimeter: f64 = (0..outline_points.len())
                .map(|i| outline_points[i].distance(outline_points[(i + 1) % outline_points.len()]))
                .sum();
            let (ring_area, outline_area) = (boundary::area(&ring).abs(), path.signed_area().abs());
            assert!(
                ring_area >= outline_area - tolerance * perimeter,
                "case {case}: area {ring_area} < {outline_area}"
            );
            assert_eq!(
                boundary::area(&ring) > 0.0,
                path.signed_area() > 0.0,
                "case {case}: direction"
            );
            for q in &outline_points {
                if !(winding_contains(&ring, *q) || distance_to_ring(*q, &ring) <= 1.5 * tolerance)
                {
                    panic!(
                        "case {case}: {q:?} outside at {}",
                        distance_to_ring(*q, &ring)
                    );
                }
            }
            if uniform {
                for q in &ring {
                    let distance = path.distance_to(*q, 1e-3);
                    assert!(
                        distance > width - 3.0 * tolerance,
                        "case {case}: {q:?} at {distance} of {width}: {outline:?}"
                    );
                }
                for q in &outline_points {
                    let distance = distance_to_ring(*q, &ring);
                    assert!(
                        distance > width - 3.0 * tolerance,
                        "case {case}: outline {q:?} at {distance} of {width}"
                    );
                }
            }
        }
        assert!(
            made > 200,
            "{made} made, {crossing} outlines cross themselves"
        );
    }

    #[test]
    fn a_width_that_changes_at_a_smooth_point_makes_a_step() {
        // The top edge in two straight parts of 10 and 20 mm.
        let points = [
            p(0.0, 0.0),
            p(50.0, 0.0),
            p(100.0, 0.0),
            p(100.0, 50.0),
            p(0.0, 50.0),
        ];
        let ring = cutting_line(&polygon(&points, &[10.0, 20.0, 10.0, 10.0, 10.0]), 0.01).unwrap();
        assert_ring(
            &ring,
            &[
                p(-10.0, -10.0),
                p(50.0, -10.0),
                p(50.0, -20.0),
                p(110.0, -20.0),
                p(110.0, 60.0),
                p(-10.0, 60.0),
            ],
        );
    }
}
