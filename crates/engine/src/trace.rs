//! Trace a new piece from parts of pieces that exist (v2 ticket 30): a facing, a yoke, a pocket
//! bag.
//!
//! The person chooses edges and inner lines ([`TracePart`]). Two shapes come from them:
//!
//! - **The parts as they are** (`width` 0): each part, or its parallel at `offset` mm, is cut off
//!   where it crosses or meets the others; where the outline stays open, a straight line closes it.
//!   On a piece on the fold, an outline that reaches the fold ends on it.
//! - **A band** (`width` above 0): the chosen parts follow each other (a neckline), and the piece
//!   is what lies within `width` mm of them: their parallel, closed along the outline of the source
//!   at both ends.
//!
//! Before that, a dart or a pleat on a chosen edge is closed, as a pattern maker does for a facing:
//! the part beyond it turns about the dart's point (moved along its middle line to the far side of
//! the new piece). Pieces that are sewn together are first laid together along that seam.
//!
//! The new piece does not follow later changes of its sources; it keeps their names.

use serde::{Deserialize, Serialize};

use crate::error::CommandError;
use crate::geometry::{Path, Point, Segment, add, cross, dot, scale, sub};
use crate::id::{IdSource, InternalLineId, PieceId, PointId};
use crate::piece::{
    Mirror, Motion, Piece, VERTEX_SNAP, crossing, distance_to_polyline, fit, last_crossing, places,
    polygon_crosses_itself,
};
use crate::project::Project;
use crate::seam::EdgeSpan;

/// One chosen edge or inner line of a piece.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TracePart {
    pub piece: PieceId,
    /// An outline segment by its start point; the edge goes on over its darts and pleats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge: Option<PointId>,
    /// Or an inner line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<InternalLineId>,
    /// Trace the parallel line this far into the piece, mm (negative: out of it). Not used for a
    /// band.
    #[serde(default)]
    pub offset: f64,
}

/// The most parts of one trace.
const MAX_PARTS: usize = 24;
/// Two ends or lines this near meet, mm.
const TOUCH: f64 = 0.8;
/// An inner line that stops this short of an edge still meets it, mm.
const SHORT: f64 = 8.0;
/// Sewn edges that differ more than this cannot lay two pieces together, mm.
const LAY_TOLERANCE: f64 = 6.0;
/// The smallest area of a traced piece, mm².
const SMALL: f64 = 400.0;
/// How far inside its source a traced piece is placed on the body, mm.
const BEHIND: f64 = 4.0;
/// The space between the source and the new piece, mm.
const APART: f64 = 40.0;

/// Where a piece of the outline comes from: a part of a segment of a source piece.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tag {
    /// The place in the list of chosen parts, or `None`: not chosen.
    part: Option<usize>,
    /// The index of the laid piece.
    piece: usize,
    /// The segment's start point, and the parameters at the two ends of the arc.
    src: PointId,
    t0: f64,
    t1: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Arc {
    from: Point,
    seg: Segment,
    tag: Option<Tag>,
}

type Chain = Vec<Arc>;

impl Arc {
    fn line(from: Point, to: Point) -> Arc {
        Arc {
            from,
            seg: Segment::Line { to },
            tag: None,
        }
    }

    fn to(&self) -> Point {
        self.seg.end()
    }

    fn at(&self, t: f64) -> Point {
        self.seg.point_at(self.from, t)
    }

    fn length(&self) -> f64 {
        self.seg.length(self.from)
    }

    fn direction(&self, t: f64) -> Point {
        (self.seg.direction_at(self.from, t)).unwrap_or(Point::new(1.0, 0.0))
    }

    fn map(&self, f: &dyn Fn(Point) -> Point) -> Arc {
        let seg = match self.seg {
            Segment::Line { to } => Segment::Line { to: f(to) },
            Segment::Cubic { ctrl1, ctrl2, to } => Segment::Cubic {
                ctrl1: f(ctrl1),
                ctrl2: f(ctrl2),
                to: f(to),
            },
        };
        Arc {
            from: f(self.from),
            seg,
            tag: self.tag,
        }
    }

    fn split(&self, t: f64) -> (Arc, Arc) {
        let (first, second) = self.seg.split(self.from, t);
        let tags = self.tag.map(|tag| {
            let middle = tag.t0 + (tag.t1 - tag.t0) * t;
            (Tag { t1: middle, ..tag }, Tag { t0: middle, ..tag })
        });
        (
            Arc {
                from: self.from,
                seg: first,
                tag: tags.map(|t| t.0),
            },
            Arc {
                from: first.end(),
                seg: second,
                tag: tags.map(|t| t.1),
            },
        )
    }

    fn reversed(&self) -> Arc {
        let seg = match self.seg {
            Segment::Line { .. } => Segment::Line { to: self.from },
            Segment::Cubic { ctrl1, ctrl2, .. } => Segment::Cubic {
                ctrl1: ctrl2,
                ctrl2: ctrl1,
                to: self.from,
            },
        };
        Arc {
            from: self.to(),
            seg,
            tag: self.tag.map(|t| Tag {
                t0: t.t1,
                t1: t.t0,
                ..t
            }),
        }
    }
}

fn unit(a: Point) -> Point {
    scale(a, 1.0 / a.x.hypot(a.y).max(1e-12))
}

/// Starts each arc where the one before it ends.
fn join_up(chain: &mut [Arc]) {
    for i in 1..chain.len() {
        chain[i].from = chain[i - 1].to();
    }
}

fn refuse(key: &'static str) -> CommandError {
    CommandError::Trace(key)
}

fn reverse(chain: &[Arc]) -> Chain {
    chain.iter().rev().map(Arc::reversed).collect()
}

fn length(chain: &[Arc]) -> f64 {
    chain.iter().map(Arc::length).sum()
}

/// Points about every mm, with the length along the chain.
fn samples(chain: &[Arc]) -> Vec<(f64, Point)> {
    let mut out = Vec::new();
    let mut before = 0.0;
    for arc in chain {
        let long = arc.length();
        let n = (long.ceil() as usize).clamp(4, 2000);
        for i in usize::from(!out.is_empty())..=n {
            let s = long * i as f64 / n as f64;
            out.push((before + s, arc.at(arc.seg.t_at_length(arc.from, s))));
        }
        before += long;
    }
    out
}

/// Makes a chain longer by `more` mm at both ends, straight on.
fn extend(chain: &mut Chain, more: f64) {
    let (Some(first), Some(last)) = (chain.first().copied(), chain.last().copied()) else {
        return;
    };
    let before = sub(first.from, scale(first.direction(0.0), more));
    chain.insert(0, Arc::line(before, first.from));
    let after = add(last.to(), scale(last.direction(1.0), more));
    chain.push(Arc::line(last.to(), after));
}

/// Where a closed dart leaves a small corner, makes the two arcs run into each other: a pattern
/// maker trues the line so.
fn true_line(chain: &mut Chain, at: Point) {
    let n = chain.len();
    let Some(i) = (0..n).find(|&i| chain[i].to().distance(at) < 0.3) else {
        return;
    };
    let j = (i + 1) % n;
    if i == j || chain[j].from.distance(at) >= 0.3 {
        return;
    }
    let (into, out) = (chain[i].direction(1.0), chain[j].direction(0.0));
    if dot(into, out) < 0.9 {
        return;
    }
    let along = unit(add(into, out));
    for (k, end) in [(i, true), (j, false)] {
        let arc = chain[k];
        let third = arc.from.distance(arc.to()) / 3.0;
        let (mut ctrl1, mut ctrl2) = match arc.seg {
            Segment::Line { to } => (arc.from.lerp(to, 1.0 / 3.0), arc.from.lerp(to, 2.0 / 3.0)),
            Segment::Cubic { ctrl1, ctrl2, .. } => (ctrl1, ctrl2),
        };
        if end {
            ctrl2 = sub(arc.to(), scale(along, third));
        } else {
            ctrl1 = add(arc.from, scale(along, third));
        }
        chain[k].seg = Segment::Cubic {
            ctrl1,
            ctrl2,
            to: arc.to(),
        };
    }
}

/// The length along the chain of its point nearest to `p`, and how far that is.
fn nearest(line: &[(f64, Point)], p: Point) -> (f64, f64) {
    line.windows(2)
        .map(|w| {
            let d = sub(w[1].1, w[0].1);
            let t = (dot(sub(p, w[0].1), d) / dot(d, d).max(1e-12)).clamp(0.0, 1.0);
            let s = w[0].0 + (w[1].0 - w[0].0) * t;
            (s, p.distance(add(w[0].1, scale(d, t))))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((0.0, f64::INFINITY))
}

/// The places (length along each) where two sampled lines cross.
fn crossings(a: &[(f64, Point)], b: &[(f64, Point)]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for p in a.windows(2) {
        let (lo_x, hi_x) = (p[0].1.x.min(p[1].1.x), p[0].1.x.max(p[1].1.x));
        let (lo_y, hi_y) = (p[0].1.y.min(p[1].1.y), p[0].1.y.max(p[1].1.y));
        for q in b.windows(2) {
            if q[0].1.x.min(q[1].1.x) > hi_x
                || q[0].1.x.max(q[1].1.x) < lo_x
                || q[0].1.y.min(q[1].1.y) > hi_y
                || q[0].1.y.max(q[1].1.y) < lo_y
            {
                continue;
            }
            if let Some((t, u)) = crossing(p[0].1, p[1].1, q[0].1, q[1].1) {
                out.push((
                    p[0].0 + (p[1].0 - p[0].0) * t,
                    q[0].0 + (q[1].0 - q[0].0) * u,
                ));
            }
        }
    }
    out
}

/// The part of a chain between the lengths `a` and `b` (`a < b`).
fn slice(chain: &[Arc], a: f64, b: f64) -> Chain {
    let mut out = Vec::new();
    let mut before = 0.0;
    for arc in chain {
        let long = arc.length();
        let (lo, hi) = ((a - before).max(0.0), (b - before).min(long));
        before += long;
        if hi - lo <= 0.05 {
            continue;
        }
        let mut part = *arc;
        let mut end = hi;
        if lo > 0.05 {
            let t = part.seg.t_at_length(part.from, lo);
            part = part.split(t).1;
            end -= lo;
        }
        if end < part.length() - 0.05 {
            let t = part.seg.t_at_length(part.from, end);
            part = part.split(t).0;
        }
        out.push(part);
    }
    out
}

/// The parallel of a chain, `distance` mm to the side of its travel where `side` (1 or -1) times
/// the normal (-y, x) of the direction points. Refused where the line turns more tightly than the
/// distance.
fn offset(chain: &[Arc], distance: f64, side: f64) -> Result<Chain, CommandError> {
    let normal = |arc: &Arc, t: f64| {
        let d = arc.direction(t);
        scale(Point::new(-d.y, d.x), side)
    };
    let moved = |arc: &Arc, t: f64| add(arc.at(t), scale(normal(arc, t), distance));
    let count = chain.len();
    let sampled: Vec<Vec<(f64, Point)>> = chain
        .iter()
        .map(|arc| {
            let n = ((arc.length() / 2.0).ceil() as usize).clamp(8, 600);
            (0..=n)
                .map(|i| {
                    let t = i as f64 / n as f64;
                    (t, moved(arc, t))
                })
                .collect()
        })
        .collect();
    let closed = count > 1 && chain[count - 1].to().distance(chain[0].from) < TOUCH;
    // The range of each arc that stays, and the corner after it (a convex corner is filled).
    let mut range = vec![(0.0, 1.0); count];
    let mut corner: Vec<Vec<Point>> = vec![Vec::new(); count];
    for i in 0..count {
        let j = (i + 1) % count;
        if j == 0 && !closed {
            break;
        }
        let (into, out) = (chain[i].direction(1.0), chain[j].direction(0.0));
        let turn = cross(into, out).atan2(dot(into, out));
        if turn.abs() < 0.02 {
            continue;
        }
        if turn * side * distance > 0.0 {
            // The two parallels overlap: each is cut where they cross.
            let (a, b) = (&sampled[i], &sampled[j]);
            let found = last_crossing(a, b).map(|(t, u, _)| (t, u));
            let (t, u) = found.ok_or_else(|| refuse("error.traceTight"))?;
            range[i].1 = t;
            range[j].0 = u;
        } else {
            let (p, q) = (moved(&chain[i], 1.0), moved(&chain[j], 0.0));
            let d = cross(into, out);
            if turn.abs() > 2.6 || d.abs() < 1e-9 {
                return Err(refuse("error.traceTight"));
            }
            let miter = add(p, scale(into, cross(sub(q, p), out) / d));
            corner[i] = vec![p, miter, q];
        }
    }
    let mut result = Chain::new();
    for (i, arc) in chain.iter().enumerate() {
        let (a, b): (f64, f64) = range[i];
        if b - a < 1e-6 {
            return Err(refuse("error.traceTight"));
        }
        match arc.seg {
            Segment::Line { .. } => result.push(Arc::line(moved(arc, a), moved(arc, b))),
            Segment::Cubic { .. } => fit_range(arc, &moved, a, b, 0, &mut result),
        }
        result.extend(corner[i].windows(2).map(|w| Arc::line(w[0], w[1])));
    }
    join_up(&mut result);
    if let (true, Some(end)) = (closed, result.last().map(Arc::to)) {
        result[0].from = end;
    }
    // A point of the parallel that is nearer to the line than the distance is on a loop.
    let base: Vec<Point> = samples(chain).into_iter().map(|s| s.1).collect();
    let near =
        (samples(&result).iter()).any(|s| distance_to_polyline(s.1, &base) < distance.abs() - 0.5);
    if near {
        return Err(refuse("error.traceTight"));
    }
    Ok(result)
}

/// Cubic curves for the parallel of `arc` from `a` to `b`, with its directions at the ends, within
/// 0.25 mm.
fn fit_range(
    arc: &Arc,
    moved: &dyn Fn(&Arc, f64) -> Point,
    a: f64,
    b: f64,
    depth: u32,
    out: &mut Chain,
) {
    let points: Vec<Point> = (0..=16)
        .map(|i| moved(arc, a + (b - a) * f64::from(i) / 16.0))
        .collect();
    let (start, end) = (points[0], points[16]);
    let (first, last) = (arc.direction(a), arc.direction(b));
    let mut along = vec![0.0];
    for w in points.windows(2) {
        along.push(along[along.len() - 1] + w[0].distance(w[1]));
    }
    let total = along[16].max(1e-9);
    // The lengths of the two handles by least squares.
    let (mut aa, mut ab, mut bb, mut ax, mut bx) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (p, s) in points.iter().zip(&along) {
        let u = s / total;
        let v = 1.0 - u;
        let (b1, b2) = (3.0 * v * v * u, 3.0 * v * u * u);
        let fixed = add(scale(start, v * v * v + b1), scale(end, u * u * u + b2));
        let (h1, h2) = (scale(first, b1), scale(last, -b2));
        let rest = sub(*p, fixed);
        aa += dot(h1, h1);
        ab += dot(h1, h2);
        bb += dot(h2, h2);
        ax += dot(h1, rest);
        bx += dot(h2, rest);
    }
    let det = aa * bb - ab * ab;
    let third = start.distance(end) / 3.0;
    let (mut one, mut two) = (third, third);
    if det.abs() > 1e-9 {
        let (x, y) = ((ax * bb - bx * ab) / det, (aa * bx - ab * ax) / det);
        if x > 0.0 && y > 0.0 {
            (one, two) = (x, y);
        }
    }
    let seg = Segment::Cubic {
        ctrl1: add(start, scale(first, one)),
        ctrl2: sub(end, scale(last, two)),
        to: end,
    };
    let off = (points.iter())
        .map(|&p| seg.nearest(start, p, 0.05).1)
        .fold(0.0, f64::max);
    if off > 0.25 && depth < 5 {
        let middle = 0.5 * (a + b);
        fit_range(arc, moved, a, middle, depth + 1, out);
        fit_range(arc, moved, middle, b, depth + 1, out);
    } else {
        out.push(Arc {
            from: start,
            seg,
            tag: None,
        });
    }
}

/// The geometry of one source piece, its darts and pleats of the chosen edges closed and laid
/// beside the first one.
struct Sheet {
    piece: PieceId,
    outline: Chain,
    lines: Vec<(InternalLineId, Chain)>,
    /// The mirrored half of a piece on the fold is the one that is laid.
    mirrored: bool,
}

/// The segments of the edge that `start` is on: it goes on over darts and pleats.
fn edge_of(piece: &Piece, start: PointId) -> Result<Vec<PointId>, CommandError> {
    let n = piece.outline().len();
    let at = (piece.segment_index(start)).ok_or(CommandError::SegmentNotFound(start))?;
    let runs = piece.run_segments();
    let id = |k: usize| piece.outline()[k % n].start;
    let (mut first, mut last) = (at + n, at + n);
    while last - first + 1 < n && (runs.contains(&id(first - 1)) || runs.contains(&id(first))) {
        first -= 1;
    }
    while last - first + 1 < n && (runs.contains(&id(last + 1)) || runs.contains(&id(last))) {
        last += 1;
    }
    Ok((first..=last).map(id).collect())
}

impl Sheet {
    fn new(piece: &Piece, index: usize) -> Sheet {
        let arc = |start: PointId, from: Point, seg: Segment| Arc {
            from,
            seg,
            tag: Some(Tag {
                part: None,
                piece: index,
                src: start,
                t0: 0.0,
                t1: 1.0,
            }),
        };
        let lines = piece
            .internal_lines()
            .iter()
            .map(|line| {
                let path = piece.line_path(line);
                let chain = (path.segments_from().take(path.segments.len()))
                    .zip(line.points())
                    .map(|((from, seg), &start)| arc(start, from, seg))
                    .collect();
                (line.id(), chain)
            })
            .collect();
        Sheet {
            piece: piece.id(),
            outline: piece.segments().map(|(s, f, g)| arc(s, f, g)).collect(),
            lines,
            mirrored: false,
        }
    }

    /// The outline arcs of these segments, in this order.
    fn edge(&self, segments: &[PointId]) -> Chain {
        segments
            .iter()
            .flat_map(|&s| {
                (self.outline.iter())
                    .filter(move |a| a.tag.is_some_and(|t| t.src == s))
                    .copied()
            })
            .collect()
    }

    fn map(&mut self, f: &dyn Fn(Point) -> Point) {
        let lines = self.lines.iter_mut().map(|l| &mut l.1);
        for chain in std::iter::once(&mut self.outline).chain(lines) {
            chain.iter_mut().for_each(|a| *a = a.map(f));
        }
    }

    /// Closes the dart or pleat with the points `run`: what lies on the far side of its middle
    /// line turns about the pivot (a pleat: shifts). `reach` gives how deep the new piece is
    /// along the middle line of a dart from its mouth.
    fn close(
        &mut self,
        piece: &Piece,
        run: &[PointId],
        dart: bool,
        reach: &dyn Fn(&Sheet, Point, Point) -> f64,
    ) {
        let first = run[0];
        let last = run[run.len() - 1];
        // Where the run's points are now.
        let end = |p: PointId| {
            (self.outline.iter())
                .find(|a| a.tag.is_some_and(|t| t.src == p && t.t0 == 0.0))
                .map(|a| a.from)
                .or_else(|| piece.point(p))
        };
        let (Some(a), Some(b)) = (end(first), end(last)) else {
            return;
        };
        let middle = a.lerp(b, 0.5);
        let apex = dart.then(|| end(run[1])).flatten();
        // The half with the fold stays where it is, or else the half with the grain: the other
        // one turns, so the grain of the new piece stays right.
        let keep = (piece.fold())
            .and_then(|fold| {
                let arc = self
                    .outline
                    .iter()
                    .find(|a| a.tag.is_some_and(|t| t.src == fold))?;
                Some(arc.at(0.5))
            })
            .unwrap_or_else(|| {
                (piece.grainline().placement()).map_or_else(|| piece.center(), |g| g.center)
            });
        let across = match apex {
            Some(apex) => sub(apex, middle),
            None => Point::new(a.y - b.y, b.x - a.x),
        };
        let (a, b) = if cross(across, sub(keep, middle)) * cross(across, sub(b, middle)) > 0.0 {
            (b, a)
        } else {
            (a, b)
        };
        let inside: Vec<PointId> = run[..run.len() - 1].to_vec();
        self.outline
            .retain(|arc| arc.tag.is_none_or(|t| !inside.contains(&t.src)));
        let (axis, pivot, motion) = match apex {
            Some(apex) => {
                let axis = unit(sub(apex, middle));
                let depth = apex.distance(middle).max(reach(self, middle, axis));
                let pivot = add(middle, scale(axis, depth));
                let (from, to) = (sub(b, pivot), sub(a, pivot));
                let degrees = cross(from, to).atan2(dot(from, to)).to_degrees();
                (axis, pivot, Motion::turn(degrees, pivot, pivot))
            }
            None => {
                let along = unit(sub(b, a));
                let axis = Point::new(-along.y, along.x);
                (axis, middle, Motion::shift(sub(a, b)))
            }
        };
        let side = cross(axis, sub(b, middle)).signum();
        let beyond = |p: Point| cross(axis, sub(p, pivot)) * side;
        let lines = self.lines.iter_mut().map(|l| &mut l.1);
        for chain in std::iter::once(&mut self.outline).chain(lines) {
            let mut out = Chain::new();
            for arc in chain.drain(..) {
                let mut parts = vec![arc];
                // Cut where it crosses the middle line.
                let at = |i: i32| f64::from(i) / 32.0;
                for i in 0..32 {
                    let (mut lo, mut hi) = (at(i), at(i + 1));
                    // A crossing at a sample itself (beyond: 0 there) counts too.
                    let turned = |t: f64| beyond(arc.at(t)) > 0.0;
                    if turned(lo) != turned(hi) {
                        for _ in 0..30 {
                            let mid = 0.5 * (lo + hi);
                            if turned(lo) != turned(mid) {
                                hi = mid;
                            } else {
                                lo = mid;
                            }
                        }
                        if lo > 1e-4 && lo < 1.0 - 1e-4 {
                            let (one, two) = arc.split(lo);
                            parts = vec![one, two];
                        }
                        break;
                    }
                }
                out.extend(parts.into_iter().map(|p| {
                    if beyond(p.at(0.5)) > 1e-6 {
                        p.map(&|q| motion.point(q))
                    } else {
                        p
                    }
                }));
            }
            *chain = out;
        }
        for i in 0..self.outline.len() {
            let next = (i + 1) % self.outline.len();
            let end = self.outline[i].to();
            if self.outline[next].from.distance(end) < 0.1 {
                self.outline[next].from = end;
            }
        }
        if dart {
            true_line(&mut self.outline, a);
            self.lines
                .iter_mut()
                .for_each(|l| true_line(&mut l.1, pivot));
        }
    }
}

/// A traced outline, before it is a piece.
pub(crate) struct Shape {
    loop_: Chain,
    /// The fold segments of the outline (indices into it).
    fold: Option<usize>,
    sources: Vec<PieceId>,
    mirrored: Vec<bool>,
}

fn path_of(chain: &[Arc], closed: bool) -> Path {
    Path {
        start: chain.first().map_or(Point::default(), |a| a.from),
        segments: chain.iter().map(|a| a.seg).collect(),
        closed,
    }
}

impl Shape {
    /// The outline as the canvas draws it: both halves of a piece on the fold.
    pub(crate) fn outline(&self) -> Vec<Path> {
        let own = path_of(&self.loop_, true);
        let image = self.fold.and_then(|i| {
            let fold = self.loop_[i];
            Mirror::through(fold.from, fold.to()).map(|m| m.path(&own))
        });
        std::iter::once(own).chain(image).collect()
    }
}

impl Project {
    /// The chosen edges and lines where they are on their pieces, as short straight lines (two
    /// points each), for the canvas.
    pub(crate) fn trace_lines(&self, parts: &[TracePart]) -> Vec<Point> {
        let mut out = Vec::new();
        for part in parts {
            let Some(piece) = self.piece(part.piece) else {
                continue;
            };
            let sheet = Sheet::new(piece, 0);
            let chain = match (part.edge, part.line) {
                (Some(edge), _) => edge_of(piece, edge)
                    .map(|e| sheet.edge(&e))
                    .unwrap_or_default(),
                (None, Some(line)) => (sheet.lines.into_iter())
                    .find(|l| l.0 == line)
                    .map_or_else(Vec::new, |l| l.1),
                (None, None) => Vec::new(),
            };
            let line = samples(&chain);
            out.extend(line.windows(2).flat_map(|w| [w[0].1, w[1].1]));
        }
        out
    }

    /// The pieces of the parts, each closed and laid beside the first.
    fn sheets(
        &self,
        parts: &[TracePart],
        width: f64,
        open: &[PointId],
    ) -> Result<Vec<Sheet>, CommandError> {
        let mut sheets: Vec<Sheet> = Vec::new();
        for part in parts {
            if sheets.iter().any(|s| s.piece == part.piece) {
                continue;
            }
            let piece = &self.pieces[self.index_of(part.piece)?];
            let mut sheet = Sheet::new(piece, sheets.len());
            // The darts and pleats of the chosen edges.
            let mut edges = Vec::new();
            for p in parts.iter().filter(|p| p.piece == part.piece) {
                if let Some(edge) = p.edge {
                    edges.extend(edge_of(piece, edge)?);
                }
            }
            let runs: Vec<_> = (piece.runs())
                .filter(|(_, run)| edges.contains(&run[0]) && !open.contains(&run[0]))
                .collect();
            for (of, run) in runs {
                // A dart is closed as far as the new piece goes: the band's width, or the first
                // chosen inner line that its middle line meets.
                let chosen: Vec<InternalLineId> = (parts.iter())
                    .filter(|p| p.piece == part.piece)
                    .filter_map(|p| p.line)
                    .collect();
                let reach = |sheet: &Sheet, from: Point, axis: Point| {
                    let ray = [(0.0, from), (2000.0, add(from, scale(axis, 2000.0)))];
                    (sheet.lines.iter())
                        .filter(|l| chosen.contains(&l.0))
                        .flat_map(|l| crossings(&ray, &samples(&l.1)))
                        .map(|c| c.0)
                        .fold(width, f64::max)
                };
                let dart = matches!(of, crate::piece::Run::Dart(_));
                sheet.close(piece, &run, dart, &reach);
            }
            if !sheets.is_empty() {
                self.lay(&mut sheet, &sheets, parts)?;
            }
            sheets.push(sheet);
        }
        Ok(sheets)
    }

    /// Lays `sheet` beside one that is laid already, along a seam between the two.
    fn lay(
        &self,
        sheet: &mut Sheet,
        laid: &[Sheet],
        parts: &[TracePart],
    ) -> Result<(), CommandError> {
        let piece = &self.pieces[self.index_of(sheet.piece)?];
        let chosen = |id: PieceId| {
            (parts.iter())
                .filter(move |p| p.piece == id)
                .filter_map(|p| p.edge)
        };
        // The seams to a laid piece; the one that ends at a chosen edge first.
        let mut best: Option<(u32, EdgeSpan, EdgeSpan, bool, usize)> = None;
        for seam in &self.seams {
            for seam in [seam.clone(), seam.mirror()] {
                for (mine, theirs) in [(seam.a, seam.b), (seam.b, seam.a)] {
                    if mine.piece != sheet.piece {
                        continue;
                    }
                    let Some(other) = laid
                        .iter()
                        .position(|s| s.piece == theirs.piece && s.mirrored == theirs.mirrored)
                    else {
                        continue;
                    };
                    if mine.mirrored && piece.mirror().is_none() {
                        continue;
                    }
                    // A piece sewn onto a line is not laid beside the other (v2 ticket 26).
                    let inner = |s: &EdgeSpan| self.on_line(s);
                    if inner(&mine) || inner(&theirs) {
                        continue;
                    }
                    let touches = |span: &EdgeSpan| {
                        chosen(span.piece)
                            .filter(|&edge| {
                                self.piece(span.piece).is_some_and(|p| {
                                    p.segment_end(edge) == Some(span.from)
                                        || p.segment_end(edge) == Some(span.to)
                                        || edge == span.from
                                        || edge == span.to
                                })
                            })
                            .count()
                    };
                    let score = (touches(&mine) + touches(&theirs)) as u32;
                    if best.is_none_or(|b| score > b.0) {
                        best = Some((score, mine, theirs, seam.reversed, other));
                    }
                }
            }
        }
        let (_, mine, theirs, reversed, other) =
            best.ok_or_else(|| refuse("error.traceNotSewn"))?;
        let side = |s: &Sheet, span: &EdgeSpan| -> Result<Vec<(f64, Point)>, CommandError> {
            let p = &self.pieces[self.index_of(span.piece)?];
            let segments =
                (p.span_segments(span.from, span.to)).ok_or(CommandError::SpanNotValid)?;
            Ok(samples(&s.edge(&segments)))
        };
        if let Some(mirror) = mine.mirrored.then(|| piece.image_mirror()).flatten() {
            sheet.mirrored = true;
            sheet.map(&|p| mirror.point(p));
        }
        let (a, b) = (side(&laid[other], &theirs)?, side(sheet, &mine)?);
        if a.len() < 2 || b.len() < 2 {
            return Err(refuse("error.traceNotSewn"));
        }
        let along = |line: &[(f64, Point)], back: bool| {
            places(64, line[line.len() - 1].0, back, |s| {
                let k = line.partition_point(|p| p.0 < s).clamp(1, line.len() - 1);
                let (p, q) = (line[k - 1], line[k]);
                p.1.lerp(q.1, ((s - p.0) / (q.0 - p.0).max(1e-9)).clamp(0.0, 1.0))
            })
        };
        let (on_a, on_b) = (along(&a, false), along(&b, !reversed));
        let (motion, gap) = fit(&on_a, &on_b);
        let differ = gap.max((a[a.len() - 1].0 - b[b.len() - 1].0).abs());
        if differ > LAY_TOLERANCE {
            return Err(CommandError::TraceDoesNotLie(differ));
        }
        sheet.map(&|p| motion.point(p));
        // The two must lie on the two sides of the seam.
        let (from, to) = (on_a[0], on_a[64]);
        let middle = |s: &Sheet| path_of(&s.outline, true).bounds().center();
        let which = |p: Point| cross(sub(to, from), sub(p, from));
        if which(middle(sheet)) * which(middle(&laid[other])) > 0.0 {
            return Err(refuse("error.traceOverlaps"));
        }
        Ok(())
    }

    /// The outline that the parts give.
    pub(crate) fn trace_shape(
        &self,
        parts: &[TracePart],
        width: f64,
    ) -> Result<Shape, CommandError> {
        if parts.is_empty() || parts.len() > MAX_PARTS {
            return Err(refuse("error.traceChoose"));
        }
        if !(width.is_finite() && (0.0..=1000.0).contains(&width))
            || parts
                .iter()
                .any(|p| !p.offset.is_finite() || p.offset.abs() > 500.0)
        {
            return Err(refuse("error.traceNumbers"));
        }
        // Each edge once, under one name: a dart cuts an edge into segments that are all it.
        let mut once: Vec<TracePart> = Vec::new();
        for &part in parts {
            let part = self.canonical(part)?;
            if !(once.iter())
                .any(|o| (o.piece, o.edge, o.line) == (part.piece, part.edge, part.line))
            {
                once.push(part);
            }
        }
        let parts = once.as_slice();
        // A dart or pleat of a chosen edge that the new piece does not reach stays open in the
        // second go: closing it would only turn the piece away from its grain.
        let named = |error: CommandError| self.short_line(parts).unwrap_or(error);
        let (mut sheets, mut loop_) = self.outline_of(parts, width, &[]).map_err(named)?;
        let unreached = self.unreached(&sheets, &loop_)?;
        if !unreached.is_empty() {
            (sheets, loop_) = self.outline_of(parts, width, &unreached)?;
        }
        let mut shape = Shape {
            loop_,
            fold: None,
            sources: sheets.iter().map(|s| s.piece).collect(),
            mirrored: sheets.iter().map(|s| s.mirrored).collect(),
        };
        self.settle_shape(&mut shape, &sheets[0]).map_err(named)?;
        Ok(shape)
    }

    /// The likely reason of a failed trace: a chosen inner line that does not reach the edge.
    fn short_line(&self, parts: &[TracePart]) -> Option<CommandError> {
        parts.iter().find_map(|part| {
            let piece = self.piece(part.piece)?;
            let id = part.line.filter(|_| part.offset == 0.0)?;
            let at = piece.internal_lines().iter().position(|l| l.id() == id)?;
            let path = piece.line_path(&piece.internal_lines()[at]);
            let outline = piece.path();
            [path.start, path.segments.last()?.end()]
                .into_iter()
                .map(|end| outline.distance_to(end, 0.1))
                .filter(|gap| (SHORT + TOUCH..100.0).contains(gap))
                .min_by(f64::total_cmp)
                .map(|gap| CommandError::TraceLineShort { line: at + 1, gap })
        })
    }

    /// The part with its edge named by the edge's first segment.
    pub(crate) fn canonical(&self, mut part: TracePart) -> Result<TracePart, CommandError> {
        if let Some(edge) = part.edge {
            let piece = &self.pieces[self.index_of(part.piece)?];
            part.edge = edge_of(piece, edge)?.first().copied();
        }
        Ok(part)
    }

    /// The first segments of the darts and pleats on the chosen edges that have the new piece on
    /// one side only.
    fn unreached(&self, sheets: &[Sheet], loop_: &Chain) -> Result<Vec<PointId>, CommandError> {
        let mut out = Vec::new();
        for (index, sheet) in sheets.iter().enumerate() {
            let piece = &self.pieces[self.index_of(sheet.piece)?];
            let outline = piece.outline();
            let has = |src: PointId| {
                (loop_.iter()).any(|a| a.tag.is_some_and(|t| t.piece == index && t.src == src))
            };
            for (_, run) in piece.runs() {
                let at = piece.segment_index(run[0]).unwrap_or(0);
                let before = outline[(at + outline.len() - 1) % outline.len()].start;
                if !(has(before) && has(run[run.len() - 1])) {
                    out.push(run[0]);
                }
            }
        }
        Ok(out)
    }

    /// The loop of the new piece, with the sheets that it is traced on. The darts and pleats
    /// that start at `open` are not closed.
    fn outline_of(
        &self,
        parts: &[TracePart],
        width: f64,
        open: &[PointId],
    ) -> Result<(Vec<Sheet>, Chain), CommandError> {
        let sheets = self.sheets(parts, width, open)?;
        let mut chosen: Vec<(Chain, TracePart)> = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let k = (sheets.iter().position(|s| s.piece == part.piece))
                .ok_or(CommandError::PieceNotFound(part.piece))?;
            let piece = &self.pieces[self.index_of(part.piece)?];
            let mut chain = match (part.edge, part.line) {
                (Some(edge), _) => sheets[k].edge(&edge_of(piece, edge)?),
                (None, Some(line)) => (sheets[k].lines.iter())
                    .find(|l| l.0 == line)
                    .map(|l| l.1.clone())
                    .ok_or(CommandError::InternalLineNotFound(line))?,
                (None, None) => return Err(refuse("error.traceChoose")),
            };
            for arc in &mut chain {
                if let Some(tag) = &mut arc.tag {
                    // Only an outline edge can be sewn to.
                    tag.part = part.edge.map(|_| i);
                }
            }
            if chain.is_empty() {
                return Err(refuse("error.traceChoose"));
            }
            chosen.push((chain, *part));
        }
        let loop_ = if width > 0.0 {
            band(&sheets, &chosen, width)?
        } else {
            let fold = self.fold_arc(&sheets[0]);
            // A piece that does not reach the fold (a pocket at the side) crosses the waist
            // that runs on to it: then close it without the fold.
            closed(&sheets, &chosen, fold)
                .or_else(|e| closed(&sheets, &chosen, None).map_err(|_| e))?
        };
        Ok((sheets, loop_))
    }

    fn fold_arc(&self, sheet: &Sheet) -> Option<Arc> {
        let fold = self.piece(sheet.piece)?.fold()?;
        let chain = sheet.edge(&[fold]);
        chain.first().map(|a| Arc {
            seg: Segment::Line {
                to: chain[chain.len() - 1].to(),
            },
            ..*a
        })
    }

    /// Turns the outline clockwise, finds the fold in it, and checks that it is a shape.
    fn settle_shape(&self, shape: &mut Shape, first: &Sheet) -> Result<(), CommandError> {
        let loop_ = &mut shape.loop_;
        // No segments of almost no length.
        let mut i = 0;
        while loop_.len() > 2 && i < loop_.len() {
            if loop_[i].length() < 0.3 {
                let gone = loop_.remove(i);
                let next = i % loop_.len();
                loop_[next].from = gone.from;
            } else {
                i += 1;
            }
        }
        for i in 0..loop_.len() {
            let next = (i + 1) % loop_.len();
            let end = loop_[i].to();
            loop_[next].from = end;
        }
        if path_of(loop_, true).signed_area() < 0.0 {
            *loop_ = reverse(loop_);
        }
        // An outline has three points or more: a curve and a line are cut in two.
        while loop_.len() == 2 {
            let i = usize::from(loop_[1].length() > loop_[0].length());
            let (one, two) = loop_[i].split(0.5);
            loop_.splice(i..=i, [one, two]);
        }
        if loop_.len() < 3 {
            return Err(refuse("error.traceEmpty"));
        }
        let mut polygon: Vec<Point> = Vec::new();
        for (_, p) in samples(loop_) {
            if polygon.last().is_none_or(|q: &Point| q.distance(p) > 0.2) {
                polygon.push(p);
            }
        }
        if polygon
            .first()
            .zip(polygon.last())
            .is_some_and(|(a, b)| a.distance(*b) <= 0.2)
        {
            polygon.pop();
        }
        if polygon.len() < 3 || path_of(loop_, true).signed_area() < SMALL {
            return Err(refuse("error.traceEmpty"));
        }
        if polygon_crosses_itself(&polygon) {
            return Err(refuse("error.traceCrosses"));
        }
        let Some(fold) = self.fold_arc(first) else {
            return Ok(());
        };
        let Some(mirror) = Mirror::through(fold.from, fold.to()) else {
            return Ok(());
        };
        let on = |p: Point| mirror.side(p).abs() < 1.0;
        let along = |a: &Arc| on(a.from) && on(a.at(0.5)) && on(a.to());
        // The piece lies on one side of the fold.
        let sides = polygon.iter().map(|&p| mirror.side(p));
        let (low, high) = sides.fold((0.0_f64, 0.0_f64), |m, s| (m.0.min(s), m.1.max(s)));
        if low < -1.0 && high > 1.0 {
            return Err(refuse("error.traceAcrossFold"));
        }
        let n = loop_.len();
        let Some(start) = (0..n).find(|&i| along(&loop_[i]) && !along(&loop_[(i + n - 1) % n]))
        else {
            return Ok(());
        };
        loop_.rotate_left(start);
        // One straight segment on the fold.
        let foot = |p: Point| p.lerp(mirror.point(p), 0.5);
        let mut count = 1;
        while count < n && along(&loop_[count]) {
            count += 1;
        }
        if loop_[count..].iter().any(along) {
            return Err(refuse("error.traceAcrossFold"));
        }
        let (from, to) = (foot(loop_[0].from), foot(loop_[count - 1].to()));
        let joined = Arc {
            seg: Segment::Line { to },
            from,
            tag: loop_[0].tag,
        };
        loop_.splice(0..count, [joined]);
        let last = loop_.len() - 1;
        for (i, at) in [(1, to), (last, from)] {
            let arc = &mut loop_[i];
            let (old_from, old_to) = (arc.from, arc.to());
            let near = |p: Point| if p.distance(at) < 1.5 { at } else { p };
            *arc = arc.map(&|p| {
                if p == old_from || p == old_to {
                    near(p)
                } else {
                    p
                }
            });
        }
        shape.fold = Some(0);
        Ok(())
    }

    pub(crate) fn trace_piece(
        &mut self,
        parts: &[TracePart],
        width: f64,
        sew: bool,
        name: &str,
        ids: &mut IdSource,
    ) -> Result<(), CommandError> {
        let shape = self.trace_shape(parts, width)?;
        self.add_traced(&shape, sew, name, ids)
    }

    /// Adds the piece of a traced shape to the project.
    pub(crate) fn add_traced(
        &mut self,
        shape: &Shape,
        sew: bool,
        name: &str,
        ids: &mut IdSource,
    ) -> Result<(), CommandError> {
        let name = crate::piece::clean_name(name)?;
        let name = if self.pieces.iter().any(|p| p.name() == name) {
            self.next_copy_name(&name)
        } else {
            name
        };
        let source = std::sync::Arc::clone(&self.pieces[self.index_of(shape.sources[0])?]);
        let id = ids.piece();
        let outline: Vec<(Point, Segment)> = shape.loop_.iter().map(|a| (a.from, a.seg)).collect();
        let mut piece = Piece::from_outline(id, name, &outline, ids);
        let starts: Vec<PointId> = piece.outline().iter().map(|s| s.start).collect();
        if let Some(fold) = shape.fold {
            piece.set_fold(starts[fold])?;
        }
        piece.set_grain_angle(source.grainline().angle())?;
        piece.set_fabric(source.fabric());
        piece.set_allowance_of(&source);
        piece.set_mesh_edge_length(source.mesh_edge_length());
        piece.set_layer(source.layer());
        let mut names = Vec::new();
        for &p in &shape.sources {
            names.push(self.pieces[self.index_of(p)?].name().to_owned());
        }
        piece.set_traced_from(names);
        self.trace_notches(shape, &mut piece, ids)?;
        // In the sizes of its sources (v2 ticket 33), before it is drawn aside.
        self.trace_steps(shape, &mut piece)?;
        let right = source.full_path().bounds().max.x + APART;
        let shift = sub(
            Point::new(right, source.full_path().bounds().min.y),
            piece.full_path().bounds().min,
        );
        piece.move_by(Motion::shift(shift));
        self.pieces.push(std::sync::Arc::new(piece));
        let more = self.free_offset(id, Point::new(1.0, 0.0));
        let at = self.pieces.len() - 1;
        std::sync::Arc::make_mut(&mut self.pieces[at]).move_by(Motion::shift(more));
        // A design that follows its template makes its pieces again and drops a new one: only a
        // sewn trace, which takes the design off its template, joins such a design.
        for design in self.designs_of(shape.sources[0]) {
            if design.is_live() && !sew {
                continue;
            }
            design.pieces.push(crate::design::DesignPiece {
                piece: id,
                key: None,
            });
        }
        if sew {
            self.sew_to_sources(shape, id, &starts, ids)?;
            self.place_behind(shape, id, &source)?;
        }
        Ok(())
    }

    /// Puts the new piece on the body just inside its source, if it lies well there: from one
    /// piece and sewn to it along two edges or more (a yoke, a pocket bag), or along one edge
    /// with no dart or pleat in it (a neck facing: the contacts between the two keep it inside,
    /// v2 ticket 26). Measured: a facing whose edge closes a dart shows through the garment, and
    /// one from two pieces comes to rest with a seam 96 mm open.
    fn place_behind(
        &mut self,
        shape: &Shape,
        id: PieceId,
        source: &Piece,
    ) -> Result<(), CommandError> {
        // The sides of the seams on the source.
        let theirs: Vec<EdgeSpan> = self
            .seams
            .iter()
            .filter(|s| (s.a.piece == id) != (s.b.piece == id))
            .map(|s| if s.a.piece == id { s.b } else { s.a })
            .collect();
        let plain = |span: &EdgeSpan| {
            let source = self.index_of(span.piece).ok().map(|i| &self.pieces[i]);
            source
                .and_then(|p| p.sewn_edge(span))
                .is_some_and(|edge| edge.runs.len() == 1)
        };
        let lies_well = theirs.len() >= 2 || theirs.iter().any(plain);
        if shape.sources.len() != 1 || !lies_well {
            return Ok(());
        }
        let Some(mut place) = source.placement().cloned() else {
            return Ok(());
        };
        place.offset = (place.offset - BEHIND).max(crate::placement::MIN_OFFSET_MM);
        // Where it lies on the source: it is drawn aside on the pattern.
        let traced = path_of(&shape.loop_, true).bounds().center();
        let index = self.index_of(id)?;
        let piece = std::sync::Arc::make_mut(&mut self.pieces[index]);
        piece.set_placement(Some(place));
        let now = piece.center();
        let drawn = piece.path().bounds().center();
        let was = add(traced, sub(now, drawn));
        crate::reshape::keep_place(piece, source.center(), was);
        Ok(())
    }

    /// The notches of the source edges that the new outline lies on.
    fn trace_notches(
        &self,
        shape: &Shape,
        piece: &mut Piece,
        ids: &mut IdSource,
    ) -> Result<(), CommandError> {
        let starts: Vec<PointId> = piece.outline().iter().map(|s| s.start).collect();
        for (arc, &start) in shape.loop_.iter().zip(&starts) {
            let Some(tag) = arc.tag.filter(|t| t.part.is_some()) else {
                continue;
            };
            let source = &self.pieces[self.index_of(shape.sources[tag.piece])?];
            let (lo, hi) = (tag.t0.min(tag.t1), tag.t0.max(tag.t1));
            for notch in source.notches() {
                if notch.segment() != tag.src {
                    continue;
                }
                let Some((from, segment)) = source.segment(tag.src) else {
                    continue;
                };
                let t = segment.t_at_length(from, notch.fraction() * segment.length(from));
                if t > lo && t < hi {
                    // The same share of the arc.
                    let sub_t = (t - tag.t0) / (tag.t1 - tag.t0);
                    let before = arc.split(sub_t).0.length();
                    piece.add_notch(ids.notch(), start, before / arc.length())?;
                }
            }
        }
        Ok(())
    }

    /// The steps of the sizes of the new outline: each point's from the piece that the outline
    /// there was traced from, turned (and turned over) as that piece was laid.
    fn trace_steps(&self, shape: &Shape, piece: &mut Piece) -> Result<(), CommandError> {
        let mut sources = Vec::new();
        for &source in &shape.sources {
            sources.push(std::sync::Arc::clone(&self.pieces[self.index_of(source)?]));
        }
        let n = sources.iter().map(|s| s.size_count()).max().unwrap_or(0);
        if n == 0 {
            return Ok(());
        }
        let starts: Vec<PointId> = piece.outline().iter().map(|s| s.start).collect();
        let count = shape.loop_.len();
        for (i, &start) in starts.iter().enumerate() {
            // The arc from the point, else the arc to it.
            let here = &shape.loop_[i];
            let before = &shape.loop_[(i + count - 1) % count];
            let at = here.from;
            let found = [here, before].into_iter().find_map(|arc| {
                let tag = arc.tag?;
                let source = &sources[tag.piece];
                let (from, segment) = source.segment(tag.src).or_else(|| {
                    source.internal_lines().iter().find_map(|line| {
                        let k = line.points().iter().position(|&p| p == tag.src)?;
                        source.line_path(line).segments_from().nth(k)
                    })
                })?;
                let ends = [tag.t0, tag.t1].map(|t| segment.point_at(from, t));
                Some((tag.piece, ends, [arc.from, arc.to()]))
            });
            let mut steps = found.map_or_else(Vec::new, |(k, from, to)| {
                sources[k].steps_through(from, to, shape.mirrored[k], at)
            });
            steps.resize(n, Point::default());
            piece.set_step(start, steps);
        }
        Ok(())
    }

    /// Seams from the new piece to the source edges that it lies on, and a seam between the two
    /// halves of a second piece on the fold.
    fn sew_to_sources(
        &mut self,
        shape: &Shape,
        id: PieceId,
        starts: &[PointId],
        ids: &mut IdSource,
    ) -> Result<(), CommandError> {
        let n = shape.loop_.len();
        let folded = shape.fold.is_some();
        let mut pairs: Vec<(EdgeSpan, EdgeSpan)> = Vec::new();
        let part_of = |i: usize| {
            (Some(i) != shape.fold)
                .then(|| shape.loop_[i % n].tag.and_then(|t| Some((t.part?, t))))
                .flatten()
                .map(|p| p.0)
        };
        let mut done: Vec<usize> = Vec::new();
        for i in 0..n {
            let Some(part) = part_of(i) else {
                continue;
            };
            if done.contains(&part) {
                continue;
            }
            done.push(part);
            // The run of arcs of this part.
            let mut first = i;
            while first + n > i + 1 && part_of((first + n - 1) % n) == Some(part) {
                first = (first + n - 1) % n;
            }
            let mut count = 1;
            while count < n && part_of((first + count) % n) == Some(part) {
                count += 1;
            }
            let (a, b) = (shape.loop_[first], shape.loop_[(first + count - 1) % n]);
            let (Some(head), Some(tail)) = (a.tag, b.tag) else {
                continue;
            };
            let forward = head.t1 > head.t0;
            let (from, to) = if forward {
                ((head.src, head.t0), (tail.src, tail.t1))
            } else {
                ((tail.src, tail.t1), (head.src, head.t0))
            };
            let source = shape.sources[head.piece];
            let ends = self.points_at(source, from, to, ids)?;
            let Some((from, to)) = ends else {
                continue;
            };
            let mine = EdgeSpan::new(id, starts[first], starts[(first + count) % n]);
            let mut theirs = EdgeSpan::new(source, from, to);
            theirs.mirrored = shape.mirrored[head.piece];
            pairs.push((mine, theirs));
        }
        if folded {
            for (i, arc) in shape.loop_.iter().enumerate() {
                let Some(tag) = arc.tag.filter(|t| t.piece > 0) else {
                    continue;
                };
                let fold = self.piece(shape.sources[tag.piece]).and_then(Piece::fold);
                if fold == Some(tag.src) {
                    let mine = EdgeSpan::new(id, starts[i], starts[(i + 1) % n]);
                    pairs.push((mine, mine.mirror()));
                }
            }
        }
        if pairs.is_empty() {
            return Err(refuse("error.traceNothingToSew"));
        }
        for (mine, theirs) in pairs {
            let before = self.seams.len();
            self.add_seam(mine, theirs, ids)?;
            // `add_seam` sets the direction for two pieces that face each other, as cloth is
            // sewn. A traced piece lies on its source the same way up: the other direction.
            if mine.piece != theirs.piece {
                for seam in &mut self.seams[before..] {
                    seam.reversed = !seam.reversed;
                }
            }
            let new: Vec<_> = self.seams[before..].iter().map(|s| s.id).collect();
            for design in self.designs_of(id) {
                design.seams.extend(&new);
            }
        }
        Ok(())
    }

    /// The outline points of `piece` at two places (a segment and a parameter on it), made where
    /// there is none near. `None`: the two are one point.
    fn points_at(
        &mut self,
        piece: PieceId,
        from: (PointId, f64),
        to: (PointId, f64),
        ids: &mut IdSource,
    ) -> Result<Option<(PointId, PointId)>, CommandError> {
        let index = self.index_of(piece)?;
        let mut shape = (*self.pieces[index]).clone();
        let mut at = [from, to];
        // Of two places on one segment, the farther one is made first.
        let order = if from.0 == to.0 && from.1 > to.1 {
            [0, 1]
        } else {
            [1, 0]
        };
        let mut out = [from.0, to.0];
        for (k, &i) in order.iter().enumerate() {
            let (segment_id, t) = at[i];
            let (start, segment) =
                (shape.segment(segment_id)).ok_or(CommandError::SegmentNotFound(segment_id))?;
            let along = segment
                .split(start, t.clamp(1e-9, 1.0 - 1e-9))
                .0
                .length(start);
            out[i] = if along <= VERTEX_SNAP {
                segment_id
            } else if along >= segment.length(start) - VERTEX_SNAP {
                (shape.segment_end(segment_id)).ok_or(CommandError::SegmentNotFound(segment_id))?
            } else {
                let new = ids.point();
                let place = (shape.locate_segment(segment_id))
                    .ok_or(CommandError::SegmentNotFound(segment_id))?;
                shape.insert_point(place, t, new)?;
                // The other place on the first part of this segment.
                let other = order[1 - k];
                if k == 0 && at[other].0 == segment_id {
                    at[other].1 = (at[other].1 / t).min(1.0);
                }
                new
            };
        }
        // A point in a dart leg or a pleat fold makes a file that does not open again.
        shape
            .check_loaded_runs()
            .map_err(|_| CommandError::SeamOnDart)?;
        self.pieces[index] = std::sync::Arc::new(shape);
        Ok((out[0] != out[1]).then_some((out[0], out[1])))
    }
}

/// The outline of the parts as they are: cut where they cross or meet, closed with lines.
fn closed(
    sheets: &[Sheet],
    chosen: &[(Chain, TracePart)],
    fold: Option<Arc>,
) -> Result<Chain, CommandError> {
    struct Curve {
        chain: Chain,
        /// The lengths where the part itself starts and ends (an offset line is made longer at
        /// both ends, so that it can meet the others).
        own: (f64, f64),
        line: Vec<(f64, Point)>,
        contacts: Vec<f64>,
        fold: bool,
    }
    let curve = |chain: Chain, own: (f64, f64), fold: bool| Curve {
        line: samples(&chain),
        chain,
        own,
        contacts: Vec::new(),
        fold,
    };
    let mut curves: Vec<Curve> = Vec::new();
    for (chain, part) in chosen {
        // A line drawn by hand may stop a little short of the edge: it is made longer, and the
        // new part counts only if it meets something.
        if part.offset == 0.0 && part.line.is_some() {
            let mut chain = chain.clone();
            let own = length(&chain);
            extend(&mut chain, SHORT);
            curves.push(curve(chain, (SHORT, SHORT + own), false));
            continue;
        }
        if part.offset == 0.0 {
            let long = length(chain);
            curves.push(curve(chain.clone(), (0.0, long), false));
            continue;
        }
        let sheet = sheets.iter().find(|s| s.piece == part.piece);
        let side = sheet.map_or(1.0, |s| inward(s, chain));
        let mut moved = offset(chain, part.offset, side)?;
        let own = length(&moved);
        let more = 2.0 * part.offset.abs() + 20.0;
        extend(&mut moved, more);
        curves.push(curve(moved, (more, more + own), false));
    }
    if let Some(arc) = fold
        && !chosen.iter().any(|c| {
            c.0.iter()
                .any(|a| a.tag.map(|t| (t.piece, t.src)) == arc.tag.map(|t| (t.piece, t.src)))
        })
    {
        let long = arc.length();
        curves.push(curve(vec![arc], (0.0, long), true));
    }
    // Where each meets each other one.
    let mut pairs: Vec<[(usize, f64); 2]> = Vec::new();
    for i in 0..curves.len() {
        for j in i + 1..curves.len() {
            let mut found = crossings(&curves[i].line, &curves[j].line);
            for (from, to, flip) in [(i, j, false), (j, i, true)] {
                let line = &curves[from].line;
                for s in [curves[from].own.0, curves[from].own.1] {
                    let k = line.partition_point(|p| p.0 < s - 1e-6).min(line.len() - 1);
                    let (there, away) = nearest(&curves[to].line, line[k].1);
                    if away <= TOUCH {
                        found.push(if flip { (there, s) } else { (s, there) });
                    }
                }
            }
            pairs.extend(found.into_iter().map(|(a, b)| [(i, a), (j, b)]));
        }
    }
    // A part that is made longer stops at the first line that it meets there.
    let reach: Vec<(f64, f64)> = (curves.iter().enumerate())
        .map(|(i, c)| {
            (pairs.iter().flatten().filter(|m| m.0 == i)).fold(
                (f64::NEG_INFINITY, f64::INFINITY),
                |(lo, hi), &(_, s)| {
                    (
                        if s < c.own.0 - 1e-6 { lo.max(s) } else { lo },
                        if s > c.own.1 + 1e-6 { hi.min(s) } else { hi },
                    )
                },
            )
        })
        .collect();
    let past = |&(i, s): &(usize, f64)| {
        (s < curves[i].own.0 - 1e-6 && s < reach[i].0 - 0.5)
            || (s > curves[i].own.1 + 1e-6 && s > reach[i].1 + 0.5)
    };
    pairs.retain(|pair| !pair.iter().any(past));
    for (i, s) in pairs.into_iter().flatten() {
        curves[i].contacts.push(s);
    }
    let mut kept: Vec<Chain> = Vec::new();
    let mut lone_fold = None;
    for c in &mut curves {
        // The first and the last place where it meets another one; near ones count once.
        let ends = (c.contacts.iter()).fold((f64::INFINITY, f64::NEG_INFINITY), |m, &s| {
            (m.0.min(s), m.1.max(s))
        });
        let contacts: &[f64] = &match c.contacts.len() {
            0 => vec![],
            _ if ends.1 - ends.0 < 1.5 => vec![ends.0],
            _ => vec![ends.0, ends.1],
        };
        // A third place in the middle makes two shapes.
        if (c.contacts.iter()).any(|&s| s > ends.0 + 2.0 && s < ends.1 - 2.0) {
            return Err(refuse("error.traceTwoShapes"));
        }
        let range = match contacts.len() {
            0 if c.fold => continue,
            0 => c.own,
            1 if c.fold => {
                let k = (c.line.partition_point(|p| p.0 < contacts[0])).min(c.line.len() - 1);
                lone_fold = Some((c.chain[0], c.line[k].1));
                continue;
            }
            // One place only: the longer side of it stays, the tail goes.
            1 if contacts[0] - c.own.0 > c.own.1 - contacts[0] => {
                (c.own.0.min(contacts[0]), contacts[0])
            }
            1 => (contacts[0], c.own.1.max(contacts[0])),
            _ => ends,
        };
        let part = slice(&c.chain, range.0, range.1);
        if !part.is_empty() {
            kept.push(part);
        }
    }
    if kept.is_empty() {
        return Err(refuse("error.traceEmpty"));
    }
    let end = |kept: &[Chain], (i, last): (usize, bool)| {
        if last {
            kept[i][kept[i].len() - 1].to()
        } else {
            kept[i][0].from
        }
    };
    // Which end each end meets.
    let link = |kept: &[Chain]| {
        let ends: Vec<(usize, bool)> = (0..kept.len())
            .flat_map(|i| [(i, false), (i, true)])
            .collect();
        let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
        for a in 0..ends.len() {
            for b in a + 1..ends.len() {
                // The two ends of one curve meet only if it is the whole outline.
                if ends[a].0 != ends[b].0 || kept.len() == 1 {
                    let gap = end(kept, ends[a]).distance(end(kept, ends[b]));
                    pairs.push((gap, a, b));
                }
            }
        }
        // The nearest two that are both free, then the next.
        let mut other: Vec<Option<usize>> = vec![None; ends.len()];
        while let Some(&(_, a, b)) = (pairs.iter())
            .filter(|p| other[p.1].is_none() && other[p.2].is_none())
            .min_by(|a, b| a.0.total_cmp(&b.0))
        {
            other[a] = Some(b);
            other[b] = Some(a);
        }
        other
    };
    // One part ends on the fold: the other open end goes square to the fold, then along it.
    if let Some((fold, on)) = lone_fold {
        let ends: Vec<Point> = (0..kept.len())
            .flat_map(|i| [(i, false), (i, true)])
            .map(|e| end(&kept, e))
            .collect();
        let open = (ends.iter().enumerate())
            .filter(|(i, p)| {
                p.distance(on) > TOUCH
                    && (ends.iter().enumerate()).all(|(j, q)| *i == j || p.distance(*q) > TOUCH)
            })
            .map(|(_, p)| *p)
            .max_by(|a, b| a.distance(on).total_cmp(&b.distance(on)));
        if let (Some(free), Some(mirror)) = (open, Mirror::through(fold.from, fold.to())) {
            let foot = free.lerp(mirror.point(free), 0.5);
            if foot.distance(free) > TOUCH {
                kept.push(vec![Arc::line(free, foot)]);
            }
            kept.push(vec![Arc {
                from: foot,
                seg: Segment::Line { to: on },
                tag: fold.tag,
            }]);
        }
    }
    let other = link(&kept);
    let mut out = Chain::new();
    let mut used = vec![false; kept.len()];
    let mut at = 0;
    while !used[at / 2] {
        used[at / 2] = true;
        let forward = at % 2 == 0;
        let part = if forward {
            kept[at / 2].clone()
        } else {
            reverse(&kept[at / 2])
        };
        out.extend(part);
        let leave = at ^ 1;
        let Some(next) = other[leave] else {
            return Err(refuse("error.traceTwoShapes"));
        };
        let here = out[out.len() - 1].to();
        let there = end(&kept, (next / 2, next % 2 == 1));
        if here.distance(there) > TOUCH {
            out.push(Arc::line(here, there));
        }
        at = next;
    }
    if used.iter().any(|u| !u) {
        return Err(refuse("error.traceTwoShapes"));
    }
    Ok(out)
}

/// 1 or -1: the side of `chain` that is inside its piece, for [`offset`].
fn inward(sheet: &Sheet, chain: &[Arc]) -> f64 {
    let outline = path_of(&sheet.outline, true);
    let line = samples(chain);
    let mut votes = 0;
    for k in 1..8 {
        let s = line[line.len() - 1].0 * f64::from(k) / 8.0;
        let i = line.partition_point(|p| p.0 < s).clamp(1, line.len() - 1);
        let d = unit(sub(line[i].1, line[i - 1].1));
        let normal = Point::new(-d.y, d.x);
        let p = line[i].1;
        let one = outline.contains(add(p, scale(normal, 2.0)), 0.1);
        let two = outline.contains(sub(p, scale(normal, 2.0)), 0.1);
        if one != two {
            votes += if one { 1 } else { -1 };
        } else {
            // An inner line: toward the middle of the piece.
            let toward = dot(sub(outline.bounds().center(), p), normal);
            votes += if toward >= 0.0 { 1 } else { -1 };
        }
    }
    if votes >= 0 { 1.0 } else { -1.0 }
}

/// What lies within `width` mm of the chosen parts, which follow each other.
fn band(
    sheets: &[Sheet],
    chosen: &[(Chain, TracePart)],
    width: f64,
) -> Result<Chain, CommandError> {
    let mut rest: Vec<Chain> = chosen.iter().map(|c| c.0.clone()).collect();
    let mut chain = rest.remove(0);
    while !rest.is_empty() {
        let (start, end) = (chain[0].from, chain[chain.len() - 1].to());
        let found = (rest.iter().enumerate())
            .flat_map(|(i, c)| {
                let (a, b) = (c[0].from, c[c.len() - 1].to());
                [
                    (end.distance(a), i, false, false),
                    (end.distance(b), i, false, true),
                    (start.distance(b), i, true, false),
                    (start.distance(a), i, true, true),
                ]
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|f| f.0 <= LAY_TOLERANCE)
            .ok_or_else(|| refuse("error.traceNotFollowing"))?;
        let (_, i, before, turn) = found;
        let mut next = rest.remove(i);
        if turn {
            next = reverse(&next);
        }
        if before {
            next.append(&mut chain);
            chain = next;
        } else {
            chain.append(&mut next);
        }
    }
    join_up(&mut chain);
    let (start, end) = (chain[0].from, chain[chain.len() - 1].to());
    if start.distance(end) <= LAY_TOLERANCE {
        return Err(refuse("error.traceRing"));
    }
    let piece_of = |arc: &Arc| arc.tag.map_or(0, |t| t.piece);
    let sheet = &sheets[piece_of(&chain[0])];
    let side = inward(sheet, &chain);
    let mut inner = offset(&chain, width, side)?;
    extend(&mut inner, width + 20.0);
    let inner_line = samples(&inner);

    // The way from an end of the chosen line along the outline of its piece to the parallel:
    // the way, and the length along the parallel where they meet.
    let used: Vec<(usize, PointId)> = (chain.iter())
        .filter_map(|a| a.tag.map(|t| (t.piece, t.src)))
        .collect();
    let cap = |from: Point, piece: usize| -> Result<(Chain, f64), CommandError> {
        let outline = &sheets[piece].outline;
        let n = outline.len();
        let free = |a: &Arc| a.tag.is_none_or(|t| !used.contains(&(t.piece, t.src)));
        let start = (0..n).find_map(|i| {
            if !free(&outline[i]) {
                None
            } else if outline[i].from.distance(from) < TOUCH {
                Some((i, false))
            } else if outline[i].to().distance(from) < TOUCH {
                Some((i, true))
            } else {
                None
            }
        });
        let Some((i, back)) = start else {
            // Not on an outline (an inner line): square to the line.
            let (s, _) = nearest(&inner_line, from);
            let k = (inner_line.partition_point(|p| p.0 < s)).min(inner_line.len() - 1);
            return Ok((vec![Arc::line(from, inner_line[k].1)], s));
        };
        let mut way = Chain::new();
        for k in 0..n {
            let arc = if back {
                outline[(i + n - k) % n].reversed()
            } else {
                outline[(i + k) % n]
            };
            if !free(&arc) {
                break;
            }
            let line = samples(&[arc]);
            let met =
                (crossings(&line, &inner_line).into_iter()).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((at, along)) = met {
                way.extend(slice(&[arc], 0.0, at));
                return Ok((way, along));
            }
            way.push(arc);
        }
        Err(refuse("error.traceTooWide"))
    };
    let (head, from) = cap(start, piece_of(&chain[0]))?;
    let (tail, to) = cap(end, piece_of(&chain[chain.len() - 1]))?;
    if to - from < 1.0 {
        return Err(refuse("error.traceTooWide"));
    }
    let across = slice(&inner, from, to);
    let inside = |p: Point| {
        sheets.iter().any(|s| {
            let outline = path_of(&s.outline, true);
            outline.contains(p, 0.1) || outline.distance_to(p, 0.1) < 3.0
        })
    };
    if !samples(&across).iter().step_by(4).all(|s| inside(s.1)) {
        return Err(refuse("error.traceTooWide"));
    }
    let mut out = chain;
    out.extend(tail);
    out.extend(reverse(&across));
    out.extend(reverse(&head));
    // The ways and the parallel meet within a fraction of a millimetre.
    for i in 0..out.len() {
        let next = (i + 1) % out.len();
        let gap = out[i].to().distance(out[next].from);
        if gap > 3.0 {
            return Err(refuse("error.traceTooWide"));
        }
        let end = out[i].to();
        out[next].from = end;
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
