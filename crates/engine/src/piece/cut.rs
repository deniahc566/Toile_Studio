//! Cutting a piece along a line that crosses it from edge to edge (v2 ticket 28). The line is
//! taken exactly: its curves stay curves, and an edge or an inner line that it meets is split at
//! that place (de Casteljau).
//!
//! Two steps, so that the caller can split the seams between them: [`Piece::prepare_cut`] checks
//! the line and puts a point on the outline at each of its ends; [`Piece::split`] makes the two
//! pieces.

use std::collections::{BTreeMap, BTreeSet};

use super::edit::curve_of;
use super::lines::{InternalLine, inside_or_on, make_segment};
use super::{Curve, OutlineSegment, Piece, SegmentAt};
use crate::error::CommandError;
use crate::geometry::{Path, Point, Segment, distance_to_segment};
use crate::id::{IdSource, PieceId, PointId};

/// An end of the cut line this near an outline point is that point, mm.
pub(crate) const VERTEX_SNAP: f64 = 0.5;
/// An end of the cut line farther than this from the outline does not reach the edge, mm.
const ON_EDGE: f64 = super::ON_OUTLINE_TOLERANCE;
/// An inner line this near the cut line lies along it, mm.
const ALONG: f64 = 0.1;

/// Two halves of a line drawn over a fold that are no farther apart than this are one symmetric
/// line, mm.
const SAME_HALVES: f64 = 5.0;
/// A cut that meets the fold within this angle of square is made square, so that the unfolded
/// piece has no corner, degrees.
const SQUARE_SNAP: f64 = 10.0;
/// Within this angle of square the fold shows no corner, degrees.
const NO_CORNER: f64 = 0.5;

/// What a line drawn on a piece on the fold cuts ([`Piece::folded_cut`]).
#[derive(Debug, Clone, PartialEq)]
pub struct FoldedCut {
    /// The line on the piece's own half. The fold gives the other half its image.
    pub points: Vec<Point>,
    /// The line crosses the fold and its two halves are not mirror images: the half with the
    /// first point is cut on both sides.
    pub uneven: bool,
    /// The line meets the fold at a slant: the unfolded piece has a corner there.
    pub corner: bool,
}

impl Piece {
    /// The line `drawn` anywhere on a piece on the fold, as the cut of its own half: a point on
    /// the mirrored half counts as its image, and a line over the fold ends on the fold. A piece
    /// without a fold keeps the line as it is.
    pub fn folded_cut(&self, drawn: &[Point]) -> FoldedCut {
        let mut cut = FoldedCut {
            points: drawn.to_vec(),
            uneven: false,
            corner: false,
        };
        // Positive on the mirrored half.
        let Some(mirror) = self.image_mirror() else {
            return cut;
        };
        let class = |p: Point| {
            let side = mirror.side(p);
            if side.abs() <= VERTEX_SNAP {
                0
            } else if side > 0.0 {
                1
            } else {
                -1
            }
        };
        let foot = |p: Point| p.lerp(mirror.point(p), 0.5);
        let Some(first_side) = drawn.iter().map(|&p| class(p)).find(|&c| c != 0) else {
            return cut;
        };

        // The line up to where it goes over the fold, and the rest.
        let mut first: Vec<Point> = Vec::new();
        let mut rest: Vec<Point> = Vec::new();
        let mut left_fold = false;
        for (i, &point) in drawn.iter().enumerate() {
            let side = class(point);
            if side == -first_side {
                // It crosses between two clicks.
                let from = drawn[i - 1];
                let (a, b) = (mirror.side(from).abs(), mirror.side(point).abs());
                let at = foot(from.lerp(point, a / (a + b)));
                first.push(at);
                rest.push(at);
                rest.extend_from_slice(&drawn[i..]);
                break;
            }
            if side == 0 && left_fold && drawn[i..].iter().any(|&p| class(p) == -first_side) {
                let at = foot(point);
                first.push(at);
                rest.push(at);
                rest.extend_from_slice(&drawn[i + 1..]);
                break;
            }
            left_fold |= side != 0;
            first.push(point);
        }

        let image =
            |line: &[Point]| -> Vec<Point> { line.iter().map(|&p| mirror.point(p)).collect() };
        if !rest.is_empty() {
            let other = image(&rest);
            let apart = |a: &[Point], b: &[Point]| {
                a.iter().any(|&p| distance_to_polyline(p, b) > SAME_HALVES)
            };
            cut.uneven = apart(&first, &other) || apart(&other, &first);
        }
        // The own half of a symmetric line; else the half with the first point.
        cut.points = if first_side < 0 {
            first
        } else if rest.is_empty() || cut.uneven {
            image(&first)
        } else {
            rest.reverse();
            rest
        };

        let n = cut.points.len();
        if n < 2 {
            return cut;
        }
        for (end, next) in [(0, 1), (n - 1, n - 2)] {
            let (at, from) = (cut.points[end], cut.points[next]);
            if class(at) != 0 || class(from) == 0 {
                continue;
            }
            let square = foot(from);
            let along = square.distance(foot(at));
            let slant = along.atan2(mirror.side(from).abs()).to_degrees();
            if slant <= SQUARE_SNAP {
                cut.points[end] = square;
            } else {
                cut.points[end] = foot(at);
                cut.corner |= slant > NO_CORNER;
            }
        }
        // A click right beside the place on the fold is that place.
        if cut.points.len() > 2 && cut.points[n - 1].distance(cut.points[n - 2]) < VERTEX_SNAP {
            cut.points.remove(n - 2);
        }
        cut
    }
}

/// The point that `old` is now, by a few pairs (a map type of its own would cost the app its
/// size).
pub(crate) fn rename(pairs: &[(PointId, PointId)], old: PointId) -> PointId {
    pairs.iter().find(|p| p.0 == old).map_or(old, |p| p.1)
}

/// Points along a segment: parameter and position, about every 0.5 mm.
pub(crate) fn samples(from: Point, segment: Segment) -> Vec<(f64, Point)> {
    let n = ((segment.length(from) / 0.5).ceil() as usize).clamp(8, 4000);
    (0..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            (t, segment.point_at(from, t))
        })
        .collect()
}

/// The points of a path, about every 0.5 mm.
pub(crate) fn path_samples(path: &Path) -> Vec<Point> {
    let mut out = vec![path.start];
    for (from, segment) in path.segments_from().take(path.segments.len()) {
        out.extend(samples(from, segment).into_iter().skip(1).map(|(_, p)| p));
    }
    out
}

/// Where the chord `a → b` meets `c → d`: the fraction of each, or `None`.
pub(crate) fn crossing(a: Point, b: Point, c: Point, d: Point) -> Option<(f64, f64)> {
    let (r, s) = (
        Point::new(b.x - a.x, b.y - a.y),
        Point::new(d.x - c.x, d.y - c.y),
    );
    let denominator = r.x * s.y - r.y * s.x;
    if denominator.abs() < 1e-12 {
        return None;
    }
    let q = Point::new(c.x - a.x, c.y - a.y);
    let t = (q.x * s.y - q.y * s.x) / denominator;
    let u = (q.x * r.y - q.y * r.x) / denominator;
    let inside = |v: f64| (-1e-9..=1.0 + 1e-9).contains(&v);
    (inside(t) && inside(u)).then_some((t.clamp(0.0, 1.0), u.clamp(0.0, 1.0)))
}

/// The crossing of two sampled curves that is last along `a`: the place on each (by the
/// first values of the samples) and the point.
pub(crate) fn last_crossing(a: &[(f64, Point)], b: &[(f64, Point)]) -> Option<(f64, f64, Point)> {
    a.windows(2).rev().find_map(|p| {
        b.windows(2).find_map(|q| {
            crossing(p[0].1, p[1].1, q[0].1, q[1].1).map(|(t, u)| {
                (
                    p[0].0 + (p[1].0 - p[0].0) * t,
                    q[0].0 + (q[1].0 - q[0].0) * u,
                    p[0].1.lerp(p[1].1, t),
                )
            })
        })
    })
}

/// The corners of the box around points: the smallest and the largest.
fn bounds(points: &[Point]) -> [Point; 2] {
    let low = Point::new(f64::INFINITY, f64::INFINITY);
    let high = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    points.iter().fold([low, high], |[a, b], p| {
        [
            Point::new(a.x.min(p.x), a.y.min(p.y)),
            Point::new(b.x.max(p.x), b.y.max(p.y)),
        ]
    })
}

pub(crate) fn distance_to_polyline(p: Point, line: &[Point]) -> f64 {
    line.windows(2)
        .map(|w| distance_to_segment(p, w[0], w[1]))
        .fold(f64::INFINITY, f64::min)
}

/// True if the chords of a closed polygon cross or touch each other.
pub(crate) fn polygon_crosses_itself(polygon: &[Point]) -> bool {
    let n = polygon.len();
    // The boxes of runs of chords, so that far chords are not compared.
    const RUN: usize = 24;
    let boxes: Vec<[f64; 4]> = (0..n.div_ceil(RUN))
        .map(|k| {
            (k * RUN..=((k + 1) * RUN).min(n)).fold(
                [
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                ],
                |b, i| {
                    let p = polygon[i % n];
                    [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)]
                },
            )
        })
        .collect();
    let apart = |a: [f64; 4], b: [f64; 4]| a[2] < b[0] || b[2] < a[0] || a[3] < b[1] || b[3] < a[1];
    for (i, a) in boxes.iter().enumerate() {
        for (j, b) in boxes.iter().enumerate().skip(i) {
            if apart(*a, *b) {
                continue;
            }
            for k in i * RUN..((i + 1) * RUN).min(n) {
                for l in (j * RUN).max(k + 2)..((j + 1) * RUN).min(n) {
                    if k == 0 && l == n - 1 {
                        continue;
                    }
                    if crossing(
                        polygon[k],
                        polygon[(k + 1) % n],
                        polygon[l],
                        polygon[(l + 1) % n],
                    )
                    .is_some()
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// A cut whose ends are outline points of the piece.
pub(crate) struct PreparedCut {
    /// The outline points at the start and the end of the line.
    pub(crate) p: PointId,
    pub(crate) q: PointId,
    /// The line, from `p` to `q`.
    pub(crate) path: Path,
    /// The parts of the fold segment (a point on it splits it).
    fold: BTreeSet<PointId>,
}

/// The two pieces of a cut.
pub(crate) struct Split {
    /// The larger part: it has the ID and the name of the piece.
    pub(crate) kept: Piece,
    pub(crate) new: Piece,
    /// The old outline segments (by start point) that are in the new piece.
    pub(crate) moved: BTreeSet<PointId>,
    /// The ends of the cut line in the new piece: the old point to the new one.
    pub(crate) renamed: Vec<(PointId, PointId)>,
    /// The new edge of each piece, in outline order: `from`, `to`.
    pub(crate) kept_edge: (PointId, PointId),
    pub(crate) new_edge: (PointId, PointId),
    /// The segment of each new edge (by start point) at the middle of the cut line, and the
    /// fraction of its length there.
    pub(crate) kept_middle: (PointId, f64),
    pub(crate) new_middle: (PointId, f64),
}

impl Piece {
    /// Checks the cut line and puts an outline point at each of its ends. Changes the piece only
    /// by those points (its shape stays the same).
    pub(crate) fn prepare_cut(
        &mut self,
        path: &Path,
        ids: &mut IdSource,
    ) -> Result<PreparedCut, CommandError> {
        if path.segments.is_empty() {
            return Err(CommandError::CutNotAcross);
        }
        let mut fold: BTreeSet<PointId> = self.fold.into_iter().collect();
        let end = path.segments.last().expect("a segment").end();
        let p = self.cut_end(path.start, &mut fold, ids)?;
        let q = self.cut_end(end, &mut fold, ids)?;
        if p == q {
            return Err(CommandError::CutNotAcross);
        }
        // The line with its ends exactly on the two points.
        let mut path = path.clone();
        let (from, to) = (self.points[&p], self.points[&q]);
        let move_by = |point: Point, d: Point| Point::new(point.x + d.x, point.y + d.y);
        let d = Point::new(from.x - path.start.x, from.y - path.start.y);
        path.start = from;
        if let Segment::Cubic { ctrl1, .. } = &mut path.segments[0] {
            *ctrl1 = move_by(*ctrl1, d);
        }
        let d = Point::new(to.x - end.x, to.y - end.y);
        match path.segments.last_mut().expect("a segment") {
            Segment::Line { to: e } => *e = to,
            Segment::Cubic { ctrl2, to: e, .. } => {
                *ctrl2 = move_by(*ctrl2, d);
                *e = to;
            }
        }
        self.check_cut_line(&path)?;
        Ok(PreparedCut { p, q, path, fold })
    }

    /// The outline point at an end of the cut line, made if there is none near.
    pub(crate) fn cut_end(
        &mut self,
        at: Point,
        fold: &mut BTreeSet<PointId>,
        ids: &mut IdSource,
    ) -> Result<PointId, CommandError> {
        let vertex = self
            .outline
            .iter()
            .map(|s| (s.start, self.points[&s.start].distance(at)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let runs: Vec<Vec<PointId>> = self
            .darts
            .iter()
            .map(|d| d.points().to_vec())
            .chain(self.pleats.iter().map(|p| p.points().to_vec()))
            .collect();
        if let Some((id, distance)) = vertex
            && distance <= VERTEX_SNAP
        {
            if runs.iter().any(|run| run.contains(&id)) {
                return Err(CommandError::CutDartOrPleat);
            }
            return Ok(id);
        }
        let (index, t, distance) = (0..self.outline.len())
            .map(|i| {
                let (from, segment) = self.segment_geometry(SegmentAt::Outline(i));
                let (t, distance) = segment.nearest(from, at, 1e-4);
                (i, t, distance)
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .expect("an outline");
        if distance > ON_EDGE || !(t > 0.0 && t < 1.0) {
            return Err(CommandError::CutNotAcross);
        }
        let start = self.outline[index].start;
        let end = self.outline[(index + 1) % self.outline.len()].start;
        // A leg of a dart, or between the folds of a pleat.
        if runs
            .iter()
            .any(|run| run.contains(&start) && run.contains(&end))
        {
            return Err(CommandError::CutDartOrPleat);
        }
        let id = ids.point();
        self.insert_point(SegmentAt::Outline(index), t, id)?;
        if fold.contains(&start) {
            fold.insert(id);
        }
        Ok(id)
    }

    /// The line stays inside the piece between its ends, and does not cross itself.
    pub(crate) fn check_cut_line(&self, path: &Path) -> Result<(), CommandError> {
        let line = path_samples(path);
        let outline = path_samples(&self.path());
        let polygon = self.outline_polygon();
        let inside = |p: Point| inside_or_on(&polygon, p);
        let (start, end) = (line[0], line[line.len() - 1]);
        let near_end = |p: Point| p.distance(start) < 0.6 || p.distance(end) < 0.6;
        // The outline in short runs with their boxes: only a run near a chord of the line is
        // compared with it.
        let runs: Vec<([Point; 2], &[Point])> = (0..outline.len() - 1)
            .step_by(24)
            .map(|k| &outline[k..(k + 25).min(outline.len())])
            .map(|run| (bounds(run), run))
            .collect();
        for w in line.windows(2) {
            let middle = w[0].lerp(w[1], 0.5);
            let [low, high] = bounds(w);
            let near = || {
                runs.iter().filter(move |([a, b], _)| {
                    a.x <= high.x + 0.06
                        && b.x >= low.x - 0.06
                        && a.y <= high.y + 0.06
                        && b.y >= low.y - 0.06
                })
            };
            if !near_end(middle)
                && !(inside(middle)
                    && near().all(|(_, run)| distance_to_polyline(middle, run) > 0.05))
            {
                return Err(CommandError::CutLeavesPiece);
            }
            for o in near().flat_map(|(_, run)| run.windows(2)) {
                if let Some((t, _)) = crossing(w[0], w[1], o[0], o[1])
                    && !near_end(w[0].lerp(w[1], t))
                {
                    return Err(CommandError::CutLeavesPiece);
                }
            }
        }
        // A short line that only skims the edge.
        let middle = line[line.len() / 2];
        if line.len() < 3 || !inside(middle) {
            return Err(CommandError::CutLeavesPiece);
        }
        for i in 0..line.len() - 1 {
            for j in i + 2..line.len() - 1 {
                if crossing(line[i], line[i + 1], line[j], line[j + 1]).is_some() {
                    return Err(CommandError::CutCrossesItself);
                }
            }
        }
        // The fold lines of a pleat.
        let crosses_line = |a: Point, b: Point| {
            line.windows(2)
                .any(|w| crossing(w[0], w[1], a, b).is_some())
        };
        if self
            .pleat_images()
            .iter()
            .filter(|p| !p.mirrored)
            .flat_map(|p| &p.lines)
            .any(|l| crosses_line(l.from, l.to))
        {
            return Err(CommandError::CutDartOrPleat);
        }
        Ok(())
    }

    /// The two pieces on the two sides of the line.
    pub(crate) fn split(
        &self,
        cut: &PreparedCut,
        new_id: PieceId,
        ids: &mut IdSource,
    ) -> Result<Split, CommandError> {
        let n = self.outline.len();
        let index = |p: PointId| self.segment_index(p).expect("an outline point");
        let arc = |from: usize, to: usize| -> Vec<OutlineSegment> {
            (0..(to + n - from) % n)
                .map(|k| self.outline[(from + k) % n])
                .collect()
        };
        let (ip, iq) = (index(cut.p), index(cut.q));
        // Side one: the outline from p to q, then the line back. Side two: from q to p, then the
        // line.
        let mut kept = Side::new(arc(ip, iq), (cut.q, cut.p), true);
        let mut other = Side::new(arc(iq, ip), (cut.p, cut.q), false);
        let (mut kept_path, mut other_path) = (kept.path(self, cut), other.path(self, cut));
        let area = |path: &Path| path.signed_area().abs();
        if area(&kept_path) < 1.0 || area(&other_path) < 1.0 {
            return Err(CommandError::CutLeavesPiece);
        }
        // The larger side keeps the piece.
        if area(&kept_path) < area(&other_path) {
            std::mem::swap(&mut kept, &mut other);
            std::mem::swap(&mut kept_path, &mut other_path);
        }
        // The ends of the line are new points in the smaller part.
        other.renamed = vec![(cut.p, ids.point()), (cut.q, ids.point())];
        let folds = |side: &Side| -> Vec<PointId> {
            side.own
                .iter()
                .filter(|s| cut.fold.contains(s))
                .map(|&s| side.id(s))
                .collect()
        };
        let (kept_fold, other_fold) = (folds(&kept), folds(&other));
        if self.fold.is_some() && (kept_fold.len() != 1 || other_fold.len() != 1) {
            return Err(CommandError::CutFold);
        }
        let line = path_samples(&cut.path);
        let other_polygon = path_samples(&other_path);
        let mut kept_lines = Vec::new();
        let mut other_lines = Vec::new();
        for chain in self.split_lines(&line)? {
            let far = chain.farthest_from(&line);
            if !kept_path.contains(far, 0.01) && distance_to_polyline(far, &other_polygon) < 0.2
                || other_path.contains(far, 0.01) && !kept_path.contains(far, 0.01)
            {
                other_lines.push(chain);
            } else {
                kept_lines.push(chain);
            }
        }
        let mut used = BTreeSet::new();
        let (kept_piece, kept_middle) = kept.build(
            self,
            cut,
            self.id,
            kept_fold.first().copied(),
            kept_lines,
            &kept_path,
            &mut used,
            ids,
        );
        let (new_piece, new_middle) = other.build(
            self,
            cut,
            new_id,
            other_fold.first().copied(),
            other_lines,
            &other_path,
            &mut used,
            ids,
        );
        kept_piece.check()?;
        new_piece.check()?;
        Ok(Split {
            kept_edge: (kept.id(kept.edge.0), kept.id(kept.edge.1)),
            new_edge: (other.id(other.edge.0), other.id(other.edge.1)),
            kept: kept_piece,
            new: new_piece,
            moved: other.own,
            renamed: other.renamed,
            kept_middle,
            new_middle,
        })
    }

    /// The inner lines cut where the line crosses them; their parts along it are gone.
    fn split_lines(&self, cut: &[Point]) -> Result<Vec<Chain>, CommandError> {
        let mut chains = Vec::new();
        let on_cut = |p: Point| distance_to_polyline(p, cut) <= ALONG;
        for line in &self.internal_lines {
            let mut chain = Chain::of(line);
            let points = line.points();
            for (i, &curve) in line.curves().iter().enumerate() {
                let (a, b) = (self.points[&points[i]], self.points[&points[i + 1]]);
                let mut segment = make_segment(a, b, curve);
                let steps = samples(a, segment);
                if steps.iter().all(|&(_, p)| on_cut(p)) {
                    if line.fold_angle() != 0.0 {
                        return Err(CommandError::CutFoldLine);
                    }
                    chain.close(&mut chains);
                    continue;
                }
                // The parameters where the line crosses the cut.
                let mut at: Vec<f64> = Vec::new();
                for w in steps.windows(2) {
                    for c in cut.windows(2) {
                        if let Some((s, _)) = crossing(w[0].1, w[1].1, c[0], c[1]) {
                            at.push(w[0].0 + (w[1].0 - w[0].0) * s);
                        }
                    }
                }
                at.sort_by(f64::total_cmp);
                let length = segment.length(a);
                at.retain(|t| t * length > 0.05 && (1.0 - t) * length > 0.05);
                at.dedup_by(|a, b| (*a - *b) * length < 0.5);
                let mut from = a;
                let mut done = 0.0;
                chain.start_at(from, Some(points[i]));
                for t in at {
                    let (first, rest) = segment.split(from, (t - done) / (1.0 - done));
                    chain.push(curve_of(from, first), first.end(), None);
                    chain.close(&mut chains);
                    from = first.end();
                    chain.start_at(from, None);
                    segment = rest;
                    done = t;
                }
                chain.push(curve_of(from, segment), b, Some(points[i + 1]));
                // A point on the cut line: the line can turn back there.
                if i + 2 < points.len() && on_cut(b) {
                    chain.close(&mut chains);
                }
            }
            chain.close(&mut chains);
        }
        Ok(chains)
    }
}

/// A part of an inner line, before the two pieces have their points.
struct Chain {
    /// The line it is a part of.
    line: InternalLine,
    points: Vec<(Point, Option<PointId>)>,
    curves: Vec<Curve>,
}

impl Chain {
    fn of(line: &InternalLine) -> Chain {
        Chain {
            line: line.clone(),
            points: Vec::new(),
            curves: Vec::new(),
        }
    }

    fn start_at(&mut self, at: Point, id: Option<PointId>) {
        if self.points.is_empty() {
            self.points.push((at, id));
        }
    }

    fn push(&mut self, curve: Curve, at: Point, id: Option<PointId>) {
        self.curves.push(curve);
        self.points.push((at, id));
    }

    fn length(&self) -> f64 {
        self.curves
            .iter()
            .zip(self.points.windows(2))
            .map(|(&c, w)| make_segment(w[0].0, w[1].0, c).length(w[0].0))
            .sum()
    }

    /// Keeps the part made so far (not a crumb of it) and starts again.
    fn close(&mut self, out: &mut Vec<Chain>) {
        let next = Chain::of(&self.line);
        let done = std::mem::replace(self, next);
        if !done.curves.is_empty() && done.length() > 0.5 {
            out.push(done);
        }
    }

    /// The point of the chain farthest from the cut line: it says on which side the chain is.
    fn farthest_from(&self, cut: &[Point]) -> Point {
        self.curves
            .iter()
            .zip(self.points.windows(2))
            .flat_map(|(&c, w)| samples(w[0].0, make_segment(w[0].0, w[1].0, c)))
            .map(|(_, p)| (p, distance_to_polyline(p, cut)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(self.points[0].0, |(p, _)| p)
    }
}

impl Piece {
    /// Keeps the widths of allowance, the notches, the darts and the pleats that are on the
    /// outline points that `own` takes: for a part of a piece.
    pub(crate) fn keep_only(&mut self, own: &dyn Fn(PointId) -> bool) {
        self.allowance.retain(own);
        self.notches.retain(|n| own(n.segment()));
        self.darts.retain(|d| d.points().iter().all(|&p| own(p)));
        self.pleats.retain(|p| p.points().iter().all(|&p| own(p)));
    }

    /// A grainline drawn outside `path` goes back to the middle of the piece.
    pub(crate) fn keep_grain_within(&mut self, path: &Path) {
        if let Some(placement) = self.grainline.placement()
            && !path.contains(placement.center, 0.1)
        {
            let angle = self.grainline.angle();
            self.grainline.set(angle, None);
        }
    }
}

/// One side of a cut: its part of the outline, and the line.
struct Side {
    /// The old outline segments of this side (by start point).
    own: BTreeSet<PointId>,
    arc: Vec<OutlineSegment>,
    /// The new edge in outline order, in the old points.
    edge: (PointId, PointId),
    /// The line is taken from its end to its start here.
    reversed: bool,
    /// The new IDs of the ends of the line on this side (empty on the side that keeps them).
    renamed: Vec<(PointId, PointId)>,
}

impl Side {
    fn new(arc: Vec<OutlineSegment>, edge: (PointId, PointId), reversed: bool) -> Side {
        Side {
            own: arc.iter().map(|s| s.start).collect(),
            arc,
            edge,
            reversed,
            renamed: Vec::new(),
        }
    }

    fn id(&self, old: PointId) -> PointId {
        rename(&self.renamed, old)
    }

    /// The segments of the line as this side goes along them.
    fn line_segments(&self, cut: &PreparedCut) -> Vec<(Point, Segment)> {
        let forward = cut.path.segments_from().take(cut.path.segments.len());
        if !self.reversed {
            return forward.collect();
        }
        let mut out: Vec<(Point, Segment)> = forward
            .map(|(from, segment)| {
                let back = curve_of(from, segment).reversed();
                (segment.end(), make_segment(segment.end(), from, back))
            })
            .collect();
        out.reverse();
        out
    }

    /// The outline of this side.
    fn path(&self, piece: &Piece, cut: &PreparedCut) -> Path {
        let geometry = |start: PointId| piece.segment(start).expect("an outline segment");
        let mut segments: Vec<Segment> = self.arc.iter().map(|s| geometry(s.start).1).collect();
        segments.extend(self.line_segments(cut).into_iter().map(|(_, s)| s));
        Path::closed(piece.points[&self.arc[0].start], segments)
    }

    /// The parts of `from`'s interfaced strips that are on this side of the cut, on `piece`, the
    /// piece of this side.
    fn strips_of(&self, from: &Piece, piece: &Piece) -> Vec<crate::interfacing::Strip> {
        let mut out = Vec::new();
        let n = piece.outline.len();
        for strip in from.interfaced_edges() {
            let Some(covered) = from.span_indices(strip.from, strip.to) else {
                continue;
            };
            let covered: BTreeSet<PointId> = covered
                .into_iter()
                .map(|i| from.outline[i].start)
                .filter(|s| self.own.contains(s))
                .map(|s| self.id(s))
                .collect();
            let has = |i: usize| covered.contains(&piece.outline[i % n].start);
            // Each run of covered segments is a strip of its own.
            for first in (0..n).filter(|&i| has(i) && !has(i + n - 1)) {
                let past = (first..first + n).find(|&i| !has(i)).unwrap_or(first);
                out.push(crate::interfacing::Strip {
                    from: piece.outline[first].start,
                    to: piece.outline[past % n].start,
                    ..*strip
                });
            }
        }
        out
    }

    /// The piece of this side, and the place of the middle of the line on its new edge.
    #[allow(clippy::too_many_arguments)]
    fn build(
        &self,
        from: &Piece,
        cut: &PreparedCut,
        id: PieceId,
        fold: Option<PointId>,
        lines: Vec<Chain>,
        path: &Path,
        used: &mut BTreeSet<PointId>,
        ids: &mut IdSource,
    ) -> (Piece, (PointId, f64)) {
        let mut piece = from.clone();
        piece.id = id;
        piece.points = BTreeMap::new();
        piece.outline = Vec::new();
        for s in &self.arc {
            let new = self.id(s.start);
            piece.points.insert(new, from.points[&s.start]);
            piece.outline.push(OutlineSegment {
                start: new,
                curve: s.curve,
            });
        }
        let line = self.line_segments(cut);
        let mut starts = Vec::new();
        for (j, &(at, segment)) in line.iter().enumerate() {
            let start = if j == 0 {
                self.id(self.edge.0)
            } else {
                ids.point()
            };
            let at = if j == 0 {
                from.points[&self.edge.0]
            } else {
                at
            };
            starts.push(start);
            piece.points.insert(start, at);
            piece.outline.push(OutlineSegment {
                start,
                curve: curve_of(at, segment),
            });
        }
        piece.keep_only(&|p| self.own.contains(&p));
        piece.rekey_steps(|p| self.id(p));
        // The edges along the cut are new: their handles have no correction.
        for start in &starts {
            piece.bends.remove(start);
        }
        piece.allowance.rekey(|s| self.id(s));
        piece.interfaced_edges = self.strips_of(from, &piece);
        for notch in &mut piece.notches {
            notch.put(self.id(notch.segment()), notch.fraction());
        }
        piece.fold = fold;
        piece.internal_lines = Vec::new();
        for chain in lines {
            let points: Vec<PointId> = chain
                .points
                .iter()
                .map(|&(at, old)| {
                    // An original point stays in the first part that has it.
                    let point = match old {
                        Some(old) if used.insert(old) => old,
                        _ => ids.point(),
                    };
                    piece.points.insert(point, at);
                    point
                })
                .collect();
            // The line keeps its ID in the first part of it.
            let original = chain.line.id();
            // (IDs are unique over all kinds, so one set holds both.)
            let line_id = if used.insert(PointId(original.0)) {
                original
            } else {
                ids.line()
            };
            piece
                .internal_lines
                .push(InternalLine::new(line_id, points, chain.curves).folding_as(&chain.line));
        }
        piece.keep_grain_within(path);
        piece.prune_steps();
        // The corners of a bent cut line get the steps of their place.
        piece.take_steps_of(from);
        // The middle of the line by its length.
        let lengths: Vec<f64> = line.iter().map(|&(at, s)| s.length(at)).collect();
        let mut rest = lengths.iter().sum::<f64>() / 2.0;
        let mut j = 0;
        while j + 1 < lengths.len() && rest > lengths[j] {
            rest -= lengths[j];
            j += 1;
        }
        let middle = (starts[j], (rest / lengths[j]).clamp(0.0, 1.0));
        (piece, middle)
    }
}
