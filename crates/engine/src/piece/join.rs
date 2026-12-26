//! Joining two pieces along two edges into one (v2 ticket 28), and taking out the points that a
//! cut put in, where the two segments beside one are one segment again.

use std::collections::BTreeSet;

use super::cut::{path_samples, polygon_crosses_itself, rename};
use super::darts::Dart;
use super::lines::make_segment;
use super::motion::Motion;
use super::{Curve, OutlineSegment, Piece};
use crate::error::CommandError;
use crate::geometry::{Point, Segment, distance_to_segment};
use crate::id::PointId;
use crate::seam::{EdgeSpan, SpanGeometry};

/// Two edges join when, after the best turn and shift, no place of one is farther than this from
/// the same place of the other, mm. A pencil line and a pair of scissors are about this exact; a
/// larger gap would have to be taken out of the shape, which the student must do by hand.
pub const JOIN_TOLERANCE: f64 = 1.0;
/// Two segments are one again when the joined segment is this near to both, mm.
const SAME: f64 = 0.02;

/// The result of a join.
pub(crate) struct Joined {
    pub(crate) piece: Piece,
    /// How the second piece moved.
    pub(crate) motion: Motion,
    /// The point of the second piece at each end of the seam, and the point of the first that it
    /// is now.
    pub(crate) junctions: [(PointId, PointId); 2],
    /// The outline segments of the two edges that are gone (by start point).
    pub(crate) removed: BTreeSet<PointId>,
}

/// `count + 1` points at equal steps along an edge of length `total`, from its end if `back`.
pub(crate) fn places(
    count: usize,
    total: f64,
    back: bool,
    at: impl Fn(f64) -> Point,
) -> Vec<Point> {
    (0..=count)
        .map(|i| {
            let f = i as f64 / count as f64;
            at(total * if back { 1.0 - f } else { f })
        })
        .collect()
}

/// The turn and shift that bring `b` onto `a` best (the least squares of the distances of the
/// points at the same places), and the largest distance that stays, mm.
pub(crate) fn fit(a: &[Point], b: &[Point]) -> (Motion, f64) {
    let middle = |p: &[Point]| {
        let sum = p
            .iter()
            .fold(Point::default(), |s, p| Point::new(s.x + p.x, s.y + p.y));
        Point::new(sum.x / p.len() as f64, sum.y / p.len() as f64)
    };
    let (ca, cb) = (middle(a), middle(b));
    let (mut dot, mut cross) = (0.0, 0.0);
    for (a, b) in a.iter().zip(b) {
        let (ax, ay) = (a.x - ca.x, a.y - ca.y);
        let (bx, by) = (b.x - cb.x, b.y - cb.y);
        dot += bx * ax + by * ay;
        cross += bx * ay - by * ax;
    }
    let mut degrees = cross.atan2(dot).to_degrees();
    // A turn of nothing (a cut and join) stays nothing.
    if degrees.abs() < 1e-9 {
        degrees = 0.0;
    }
    let motion = Motion::turn(degrees, cb, ca);
    let left = a
        .iter()
        .zip(b)
        .map(|(a, b)| a.distance(motion.point(*b)))
        .fold(0.0, f64::max);
    (motion, left)
}

impl Piece {
    /// One piece from this one and `other`, sewn along `mine` and `theirs` (which run against
    /// each other). `theirs` moves to this piece.
    pub(crate) fn join(
        &self,
        mine: &EdgeSpan,
        other: &Piece,
        theirs: &EdgeSpan,
    ) -> Result<Joined, CommandError> {
        if self.fold.is_some() != other.fold.is_some() {
            return Err(CommandError::JoinFold);
        }
        let a = self
            .span(mine.from, mine.to)
            .ok_or(CommandError::SpanNotValid)?;
        let b = other
            .span(theirs.from, theirs.to)
            .ok_or(CommandError::SpanNotValid)?;
        let in_run = |piece: &Piece, segments: &[(PointId, Point, Segment)]| {
            let runs = piece.run_segments();
            let taken = piece.taken_in();
            segments
                .iter()
                .any(|s| runs.contains(&s.0) || taken.contains(s.0))
        };
        if in_run(self, &a.segments) || in_run(other, &b.segments) {
            return Err(CommandError::JoinDart);
        }
        // The places of the two edges that are sewn to each other: the same fraction of the
        // length, the second edge from its end.
        let count = ((a.length.max(b.length) / 2.0).ceil() as usize).clamp(8, 1000);
        let along = |edge: &SpanGeometry, back: bool| {
            places(count, edge.length, back, |s| edge.at_length(s).0)
        };
        let (on_a, on_b) = (along(&a, false), along(&b, true));
        let (motion, gap) = fit(&on_a, &on_b);
        let differ = gap.max((a.length - b.length).abs());
        if differ > JOIN_TOLERANCE {
            return Err(CommandError::JoinDoesNotFit(differ));
        }
        let mut moved = other.clone();
        moved.move_by(motion);

        let mut joined = self.clone();
        let na = self.outline.len();
        let nb = moved.outline.len();
        let index = |piece: &Piece, p: PointId| piece.segment_index(p).expect("an outline point");
        // This outline from the end of its edge round to the start of it, then the other one the
        // same way.
        let arc = |piece: &Piece, from: usize, to: usize, n: usize| -> Vec<OutlineSegment> {
            (0..(to + n - from) % n)
                .map(|k| piece.outline[(from + k) % n])
                .collect()
        };
        let mine_kept = arc(self, index(self, mine.to), index(self, mine.from), na);
        let mut theirs_kept = arc(
            &moved,
            index(&moved, theirs.to),
            index(&moved, theirs.from),
            nb,
        );
        if mine_kept.is_empty() || theirs_kept.is_empty() {
            return Err(CommandError::JoinOverlap);
        }
        let junctions = [(theirs.to, mine.from), (theirs.from, mine.to)];
        theirs_kept[0].start = mine.from;
        let removed: BTreeSet<PointId> =
            a.segments.iter().chain(&b.segments).map(|s| s.0).collect();
        // Allowances: a segment of the other piece keeps its width.
        let widths: Vec<(PointId, f64, Option<f64>)> = arc(
            &moved,
            index(&moved, theirs.to),
            index(&moved, theirs.from),
            nb,
        )
        .iter()
        .zip(&theirs_kept)
        .map(|(old, new)| {
            let width = moved.segment_allowance(old.start);
            (new.start, width, moved.allowance().elastic(old.start))
        })
        .collect();
        joined.outline = mine_kept.clone();
        joined.outline.extend(theirs_kept.iter().copied());

        // The points: of the outlines, the inner lines, the darts and the pleats.
        let mut points = self.points.clone();
        for (&id, &at) in &moved.points {
            points.insert(id, at);
        }
        let mut used: BTreeSet<PointId> = joined.outline.iter().map(|s| s.start).collect();
        used.extend(
            self.internal_lines
                .iter()
                .chain(&moved.internal_lines)
                .flat_map(|l| l.points().iter().copied()),
        );
        points.retain(|id, _| used.contains(id));
        // The two ends of the seam are where this piece has them.
        for p in [mine.from, mine.to] {
            points.insert(p, self.points[&p]);
        }
        joined.points = points;

        let kept_mine: BTreeSet<PointId> = mine_kept.iter().map(|s| s.start).collect();
        joined.allowance.retain(|s| kept_mine.contains(&s));
        for (start, width, elastic) in widths {
            joined.set_segment_elastic(start, elastic);
            if width != self.allowance.width() {
                joined.set_segment_allowance(start, Some(width));
            }
        }
        joined.notches.retain(|n| kept_mine.contains(&n.segment()));
        for notch in &moved.notches {
            let segment = if notch.segment() == theirs.to {
                mine.from
            } else {
                notch.segment()
            };
            if !removed.contains(&notch.segment()) {
                let mut notch = *notch;
                notch.put(segment, notch.fraction());
                joined.notches.push(notch);
            }
        }
        // Interfacing: the strips off the seam, of both; the stronger weight of the two.
        let off_the_seam = |piece: &Piece, s: &crate::interfacing::Strip| {
            piece.span_indices(s.from, s.to).is_some_and(|indices| {
                indices
                    .into_iter()
                    .all(|i| !removed.contains(&piece.outline[i].start))
            })
        };
        joined.interfaced_edges.retain(|s| off_the_seam(self, s));
        let renamed_to = |p: PointId| rename(&junctions, p);
        joined.interfaced_edges.extend(
            moved
                .interfaced_edges
                .iter()
                .filter(|s| off_the_seam(&moved, s))
                .map(|s| crate::interfacing::Strip {
                    from: renamed_to(s.from),
                    to: renamed_to(s.to),
                    ..*s
                }),
        );
        if other.interfacing > self.interfacing {
            joined.interfacing = other.interfacing;
            joined.interfacing_not_draped = other.interfacing_not_draped;
        }
        // A dart or a pleat that starts or ends at the seam has a point that is now the other's.
        let renamed = |p: PointId| rename(&junctions, p);
        joined.darts.extend(
            moved
                .darts
                .iter()
                .map(|d| Dart::new(d.id(), d.points().map(renamed))),
        );
        joined.pleats.extend(moved.pleats.iter().map(|p| {
            let points = p.points().iter().map(|&p| renamed(p)).collect();
            p.image(p.id(), points, p.reverse())
        }));
        joined
            .internal_lines
            .extend(moved.internal_lines.iter().cloned());

        joined.join_steps(&moved, &junctions, &theirs_kept, theirs.to, mine.from);

        // The two must lie side by side, not on each other.
        let outline = path_samples(&joined.path());
        let area = |p: &Piece| p.path().signed_area().abs();
        let sum = area(self) + area(other);
        if (area(&joined) - sum).abs() > JOIN_TOLERANCE * (a.length + 10.0)
            || polygon_crosses_itself(&outline[..outline.len() - 1])
        {
            return Err(CommandError::JoinOverlap);
        }

        // Two halves on a fold: the two folds are one straight fold.
        if let (Some(fold), Some(other_fold)) = (self.fold, moved.fold) {
            let second = if other_fold == theirs.to {
                mine.from
            } else {
                other_fold
            };
            let (from, to) = moved.fold_line().expect("a folded piece");
            let mirror = self.mirror().ok_or(CommandError::JoinFold)?;
            if mirror.side(from).abs() > JOIN_TOLERANCE
                || mirror.side(to).abs() > JOIN_TOLERANCE
                || !kept_mine.contains(&fold)
            {
                return Err(CommandError::JoinFold);
            }
            joined.fold = Some(fold);
            // The two parts of the fold meet at an end of the seam.
            let meet = [mine.from, mine.to].into_iter().find(|&j| {
                let before = joined.segment_before(j);
                (before == Some(fold) && j == second) || (before == Some(second) && j == fold)
            });
            let Some(meet) = meet else {
                return Err(CommandError::JoinFold);
            };
            let first = joined.segment_before(meet).expect("a segment before");
            let second = if first == fold { second } else { fold };
            joined.fold = Some(first);
            if !joined.unsplit(meet, Some(second)) {
                return Err(CommandError::JoinFold);
            }
        }
        joined.check()?;
        joined
            .check_loaded_runs()
            .map_err(|_| CommandError::JoinDart)?;
        Ok(Joined {
            piece: joined,
            motion,
            junctions,
            removed,
        })
    }

    /// The one segment that the two segments beside the outline point `v` are parts of, if they
    /// are parts of one.
    fn one_segment(&self, v: PointId) -> Option<(PointId, Curve)> {
        let i = self.segment_index(v)?;
        let u = self.segment_before(v)?;
        let (from, first) = self.segment(u)?;
        let (middle, second) = self.segment(self.outline[i].start)?;
        let to = second.end();
        Some((u, merge(from, first, middle, second, to)?))
    }

    /// Takes out the outline point `v` where the two segments beside it are parts of one segment:
    /// their shape stays, and so do the notches. A point of a dart or a pleat stays. `other_fold`:
    /// the second part of the fold segment, when the two halves of a fold join at `v`. False if
    /// the point stays.
    pub(crate) fn unsplit(&mut self, v: PointId, other_fold: Option<PointId>) -> bool {
        if self.outline.len() <= 3 || self.runs().any(|(_, run)| run.contains(&v)) {
            return false;
        }
        let Some((u, curve)) = self.one_segment(v) else {
            return false;
        };
        // A fold segment and an edge do not become one.
        let halves = |a: PointId, b: PointId| self.fold == Some(a) && other_fold == Some(b);
        if other_fold.is_none() && (self.fold == Some(u) || self.fold == Some(v))
            || other_fold.is_some() && !halves(u, v) && !halves(v, u)
        {
            return false;
        }
        if self.segment_allowance(u) != self.segment_allowance(v)
            || self.allowance().elastic(u) != self.allowance().elastic(v)
            || self.strips_on(u) != self.strips_on(v)
        {
            return false;
        }
        let length = |piece: &Piece, s: PointId| {
            let (from, segment) = piece.segment(s).expect("an outline segment");
            segment.length(from)
        };
        let (first, second) = (length(self, u), length(self, v));
        for notch in &mut self.notches {
            let at = if notch.segment() == u {
                notch.fraction() * first
            } else if notch.segment() == v {
                first + notch.fraction() * second
            } else {
                continue;
            };
            notch.put(u, (at / (first + second)).clamp(0.0, 1.0));
        }
        self.unsplit_strips(v);
        let i = self.segment_index(v).expect("an outline point");
        self.outline.remove(i);
        self.points.remove(&v);
        let i = self.segment_index(u).expect("an outline point");
        self.outline[i].curve = curve;
        if self.fold == Some(v) {
            self.fold = Some(u);
        }
        self.prune_allowance();
        true
    }

    /// Makes one line of two inner lines that go on from each other at an end, if their two
    /// segments there are parts of one segment. True if it did.
    pub(crate) fn rejoin_lines(&mut self, keep: &[PointId], near: impl Fn(Point) -> bool) -> bool {
        let lines = self.internal_lines.len();
        for i in 0..lines {
            for j in 0..lines {
                let kept = |l: usize| {
                    let points = self.internal_lines[l].points();
                    points.iter().any(|p| keep.contains(p))
                };
                if i == j
                    || kept(i)
                    || kept(j)
                    || self.internal_lines[i].fold_angle() != self.internal_lines[j].fold_angle()
                    || self.internal_lines[i].turned() != self.internal_lines[j].turned()
                    || self.internal_lines[i].elastic() != self.internal_lines[j].elastic()
                {
                    continue;
                }
                for (turn_i, turn_j) in [(false, false), (false, true), (true, false), (true, true)]
                {
                    // Line i ends where line j starts (each perhaps taken backwards).
                    let (mut a, mut b) = (
                        self.internal_lines[i].points().to_vec(),
                        self.internal_lines[j].points().to_vec(),
                    );
                    let (mut ca, mut cb) = (
                        self.internal_lines[i].curves().to_vec(),
                        self.internal_lines[j].curves().to_vec(),
                    );
                    let back = |p: &mut Vec<PointId>, c: &mut Vec<Curve>| {
                        p.reverse();
                        c.reverse();
                        c.iter_mut().for_each(|curve| *curve = curve.reversed());
                    };
                    if turn_i {
                        back(&mut a, &mut ca);
                    }
                    if turn_j {
                        back(&mut b, &mut cb);
                    }
                    let (end, start) = (a[a.len() - 1], b[0]);
                    let meet = self.points[&end];
                    if meet.distance(self.points[&start]) > SAME || !near(meet) {
                        continue;
                    }
                    let from = self.points[&a[a.len() - 2]];
                    let to = self.points[&b[1]];
                    let first = make_segment(from, meet, ca[ca.len() - 1]);
                    let second = make_segment(meet, to, cb[0]);
                    let Some(curve) = merge(from, first, meet, second, to) else {
                        continue;
                    };
                    a.pop();
                    ca.pop();
                    a.extend(b.into_iter().skip(1));
                    ca.push(curve);
                    ca.extend(cb.into_iter().skip(1));
                    self.points.remove(&end);
                    self.points.remove(&start);
                    self.internal_lines[i].set_path(a, ca);
                    self.internal_lines.remove(j);
                    return true;
                }
            }
        }
        false
    }
}

/// The segment from `from` to `to` that `first` and `second` are the two parts of, if there is one.
fn merge(from: Point, first: Segment, middle: Point, second: Segment, to: Point) -> Option<Curve> {
    match (first, second) {
        (Segment::Line { .. }, Segment::Line { .. }) => {
            let between = distance_to_segment(middle, from, to) <= SAME
                && middle.distance(from) < to.distance(from)
                && middle.distance(to) < to.distance(from);
            between.then_some(Curve::Line)
        }
        (
            Segment::Cubic {
                ctrl1: a1,
                ctrl2: a2,
                ..
            },
            Segment::Cubic {
                ctrl1: b1,
                ctrl2: b2,
                ..
            },
        ) => {
            // De Casteljau: the handles at the middle are in the ratio of the parameter.
            let (left, right) = (a2.distance(middle), b1.distance(middle));
            let t = left / (left + right);
            if !(t.is_finite() && t > 1e-4 && t < 1.0 - 1e-4) {
                return None;
            }
            let stretch =
                |p: Point, q: Point, by: f64| Point::new((q.x - p.x) / by, (q.y - p.y) / by);
            let ctrl1 = stretch(from, a1, t);
            let ctrl2 = stretch(to, b2, 1.0 - t);
            let whole = Segment::Cubic {
                ctrl1: Point::new(from.x + ctrl1.x, from.y + ctrl1.y),
                ctrl2: Point::new(to.x + ctrl2.x, to.y + ctrl2.y),
                to,
            };
            let (x, y) = whole.split(from, t);
            let close = |a: Segment, b: Segment| match (a, b) {
                (
                    Segment::Cubic {
                        ctrl1: a1,
                        ctrl2: a2,
                        to: a,
                    },
                    Segment::Cubic {
                        ctrl1: b1,
                        ctrl2: b2,
                        to: b,
                    },
                ) => a1.distance(b1) <= SAME && a2.distance(b2) <= SAME && a.distance(b) <= SAME,
                _ => false,
            };
            (close(x, first) && close(y, second)).then_some(Curve::Cubic { ctrl1, ctrl2 })
        }
        _ => None,
    }
}
