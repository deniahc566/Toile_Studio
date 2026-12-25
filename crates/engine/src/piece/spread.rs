//! Opening a piece and closing it again (v2 ticket 29): a dart moved about its apex, and cuts
//! spread open (slash and spread). Parts of the outline turn or slide as rigid bodies, so the
//! lengths of their edges stay. A point between two parts that move differently becomes two
//! points; a seam or a trim that ends there keeps the point of the part that it is on
//! ([`Renames`]).

use super::cut::{path_samples, polygon_crosses_itself, samples};
use super::lines::inside_or_on;
use super::{Curve, Motion, OutlineSegment, Piece, SegmentAt, VERTEX_SNAP};
use crate::error::CommandError;
use crate::geometry::{Path, Point, Segment, distance_to_segment};
use crate::id::{DartId, IdSource, PieceId, PointId};

/// The most cut lines of one slash and spread.
const MAX_SLASHES: usize = 16;
/// The largest angle that one cut line opens, degrees.
const MAX_SPREAD_ANGLE: f64 = 90.0;
/// The largest distance that one cut line opens, mm.
const MAX_SPREAD: f64 = 600.0;
/// An apex of a dart that shares its pivot with another one stops this far short of it, mm.
const APEX_SHORT: f64 = 15.0;
/// A tapped end of a cut line this near the outline is on it, mm.
const SNAP_END: f64 = 25.0;
/// A place this near an outline point is that point, mm.
const CORNER_SNAP: f64 = 6.0;
/// An even line stays this far from a dart, a pleat or a corner, mm: a very short edge there would
/// leave a gap in its seam.
const BESIDE_A_DART: f64 = 12.0;

/// The new IDs of the ends of seam and trim sides: a side from (or to) the point `.0` is from
/// (or to) `.1` now.
#[derive(Debug, Default)]
pub(crate) struct Renames {
    pub(crate) from: Vec<(PointId, PointId)>,
    pub(crate) to: Vec<(PointId, PointId)>,
}

/// What opening a piece did beside the piece itself.
#[derive(Debug, Default)]
pub(crate) struct Opened {
    pub(crate) renames: Renames,
    /// The parts that moved (as polygons of the piece before), in the order that they moved.
    pub(crate) moved: Vec<(Vec<Point>, Motion)>,
    /// The largest distance that smoothing moved the outline, mm.
    pub(crate) smoothed: f64,
}

impl Opened {
    /// Where the point `p` of the piece before is now, and how much it turned.
    pub(crate) fn place(&self, mut p: Point) -> (Point, f64) {
        let (start, mut turn) = (p, 0.0);
        for (region, motion) in &self.moved {
            if inside_or_on(region, start) {
                p = motion.point(p);
                turn += motion.degrees;
            }
        }
        (p, turn)
    }
}

/// The angle from `a` to `b`, degrees (positive clockwise on the screen).
fn angle_between(a: Point, b: Point) -> f64 {
    (a.x * b.y - a.y * b.x)
        .atan2(a.x * b.x + a.y * b.y)
        .to_degrees()
}

fn minus(a: Point, b: Point) -> Point {
    Point::new(a.x - b.x, a.y - b.y)
}

fn toward(p: Point, q: Point, by: f64) -> Point {
    let d = p.distance(q);
    if d < 1e-9 { p } else { p.lerp(q, by / d) }
}

impl Piece {
    /// The distance along the outline from its first point to the place nearest to `at`, mm.
    pub fn outline_distance(&self, at: Point) -> f64 {
        let mut before = 0.0;
        let mut best = (f64::INFINITY, 0.0);
        for (_, from, segment) in self.segments() {
            let (t, distance) = segment.nearest(from, at, 1e-4);
            let length = segment.length(from);
            if distance < best.0 {
                let along = if t <= 0.0 {
                    0.0
                } else if t >= 1.0 {
                    length
                } else {
                    segment.split(from, t).0.length(from)
                };
                best = (distance, before + along);
            }
            before += length;
        }
        best.1
    }

    /// The place `distance` mm along the outline from its first point.
    pub fn point_along(&self, distance: f64) -> Point {
        let mut rest = distance.rem_euclid(self.path().length().max(f64::EPSILON));
        let mut end = Point::new(0.0, 0.0);
        for (_, from, segment) in self.segments() {
            let length = segment.length(from);
            if rest <= length {
                let t = segment.t_at_length(from, rest);
                return segment.split(from, t).0.end();
            }
            rest -= length;
            end = segment.end();
        }
        end
    }

    /// The outline point `distance` mm along the outline from its first point, made if there is
    /// none near. A place on a dart or a pleat is refused.
    pub(crate) fn outline_point_at(
        &mut self,
        distance: f64,
        ids: &mut IdSource,
    ) -> Result<PointId, CommandError> {
        if !distance.is_finite() {
            return Err(CommandError::PositionNotValid);
        }
        let total = self.path().length();
        let mut rest = distance.rem_euclid(total.max(f64::EPSILON));
        for i in 0..self.outline.len() {
            let start = self.outline[i].start;
            let (from, segment) = self.segment(start).expect("an outline segment");
            let length = segment.length(from);
            if rest > length && i + 1 < self.outline.len() {
                rest -= length;
                continue;
            }
            let end = self.outline[(i + 1) % self.outline.len()].start;
            let run = self.runs().any(|(_, run)| run.contains(&start));
            // A very short edge would leave a gap in its seam: a place beside a point is the
            // point.
            if rest.min(length - rest) <= CORNER_SNAP {
                let id = if rest <= 0.5 * length { start } else { end };
                if self.runs().any(|(_, run)| run.contains(&id)) {
                    return Err(CommandError::CutDartOrPleat);
                }
                return Ok(id);
            }
            if run && self.runs().any(|(_, run)| run.contains(&end)) {
                return Err(CommandError::CutDartOrPleat);
            }
            let id = ids.point();
            let t = segment.t_at_length(from, rest);
            let folded = self.fold == Some(start);
            self.insert_point(SegmentAt::Outline(i), t, id)?;
            if folded {
                return Err(CommandError::OnFoldSegment);
            }
            return Ok(id);
        }
        Err(CommandError::PositionNotValid)
    }

    /// The outline point at the place nearest to `at`, for an end of a cut line.
    pub(crate) fn line_end(
        &mut self,
        at: Point,
        ids: &mut IdSource,
    ) -> Result<PointId, CommandError> {
        let distance = self.outline_distance(at);
        let on = self
            .outline_point_at(distance, ids)
            .map_err(|error| match error {
                CommandError::OnFoldSegment => CommandError::SlashFold,
                other => other,
            })?;
        if self.points[&on].distance(at) > SNAP_END {
            return Err(CommandError::CutNotAcross);
        }
        Ok(on)
    }

    /// The outline indices from the point `from` forward to the point `to`.
    fn arc(&self, from: PointId, to: PointId) -> Vec<usize> {
        self.span_indices(from, to).unwrap_or_default()
    }

    /// The closed polygon of the segments `arc` and the chord back.
    fn region(&self, arc: &[usize], via: Option<Point>) -> Vec<Point> {
        let mut out = Vec::new();
        for &i in arc {
            let start = self.outline[i].start;
            let (from, segment) = self.segment(start).expect("an outline segment");
            out.extend(samples(from, segment).into_iter().map(|(_, p)| p));
        }
        out.extend(via);
        out
    }

    /// The segment that started at `old` in the piece `before` starts at `new` now: its width of
    /// allowance and its notches go with it.
    fn carry_segment(&mut self, before: &Piece, old: PointId, new: PointId) {
        let width = before.segment_allowance(old);
        if width != self.allowance.width() {
            self.set_segment_allowance(new, Some(width));
        }
        for notch in &mut self.notches {
            if notch.segment() == old {
                notch.put(new, notch.fraction());
            }
        }
    }

    fn move_curve(&mut self, index: usize, motion: Motion) {
        if let Curve::Cubic { ctrl1, ctrl2 } = &mut self.outline[index].curve {
            *ctrl1 = motion.vector(*ctrl1);
            *ctrl2 = motion.vector(*ctrl2);
        }
    }

    /// The inner lines and the grain that are in a part that moves go with it. A line that goes
    /// out of its part refuses.
    fn move_marks(&mut self, before: &Piece, opened: &Opened) -> Result<(), CommandError> {
        for line in &before.internal_lines {
            let points = line.points();
            for (region, _) in &opened.moved {
                let inside = |p: &PointId| inside_or_on(region, before.points[p]);
                if points.iter().any(inside) != points.iter().all(inside) {
                    return Err(CommandError::LineInTheWay);
                }
            }
            for &p in points {
                let (at, _) = opened.place(before.points[&p]);
                self.points.insert(p, at);
            }
        }
        for line in &mut self.internal_lines {
            let first = before.points[&line.points()[0]];
            let turn = opened.place(first).1;
            let motion = Motion::turn(turn, Point::default(), Point::default());
            for curve in line.curves_mut() {
                if let Curve::Cubic { ctrl1, ctrl2 } = curve {
                    *ctrl1 = motion.vector(*ctrl1);
                    *ctrl2 = motion.vector(*ctrl2);
                }
            }
        }
        Ok(())
    }

    /// The outline does not cross itself and the piece keeps the rules of its marks.
    pub(crate) fn check_opened(&self) -> Result<(), CommandError> {
        let outline = path_samples(&self.path());
        // Coarser than the samples: about 3 mm chords.
        let mut polygon: Vec<Point> = Vec::new();
        for &p in &outline[..outline.len() - 1] {
            if polygon.last().is_none_or(|q| q.distance(p) > 3.0) {
                polygon.push(p);
            }
        }
        if polygon_crosses_itself(&polygon) {
            return Err(CommandError::PatternOverlaps);
        }
        // A part that turns over the fold would lie on its own image.
        if let Some(mirror) = self.image_mirror()
            && self.points.values().any(|&p| mirror.side(p) > 0.05)
        {
            return Err(CommandError::PatternOverlaps);
        }
        self.check()?;
        self.check_loaded_runs()
            .map_err(|_| CommandError::CutDartOrPleat)
    }

    /// Moves the dart `dart` to the outline point `to`: the part of the piece between them turns
    /// about the apex, the old dart closes and the new one opens at `to`, with the same angle.
    /// The fold, or the larger part, stays. `share` below 1 moves that part of the angle: two
    /// darts, their apexes short of the pivot. Returns the new dart too.
    pub(crate) fn move_dart(
        &mut self,
        dart: DartId,
        to: PointId,
        share: f64,
        ids: &mut IdSource,
    ) -> Result<(Opened, DartId), CommandError> {
        if !(share > 0.0 && share <= 1.0) {
            return Err(CommandError::SlashNumbers);
        }
        let dart = *self.dart(dart).ok_or(CommandError::DartNotFound(dart))?;
        let [s, a, e] = dart.points();
        if self.runs().any(|(_, run)| run.contains(&to)) || self.fold == Some(to) {
            return Err(CommandError::DartPlace);
        }
        let before = self.clone();
        let apex = self.points[&a];
        let (ps, pe) = (self.points[&s], self.points[&e]);
        let angle = angle_between(minus(pe, apex), minus(ps, apex)) * share;
        // The part from the dart forward to the new place, or from the new place to the dart.
        let forward = self.arc(e, to);
        let back = self.arc(to, s);
        let holds_fold = |arc: &[usize]| {
            arc.iter()
                .any(|&i| Some(self.outline[i].start) == self.fold)
        };
        let area = |arc: &[usize]| Path {
            start: apex,
            segments: (self.region(arc, None).iter())
                .map(|&to| Segment::Line { to })
                .collect(),
            closed: true,
        };
        let go_forward = !holds_fold(&forward)
            && (holds_fold(&back)
                || area(&forward).signed_area().abs() <= area(&back).signed_area().abs());
        let (arc, degrees) = if go_forward {
            (forward, angle)
        } else {
            (back, -angle)
        };
        let motion = Motion::turn(degrees, apex, apex);
        let region = self.region(&arc, Some(apex));
        let copy = ids.point();
        // The points of the moving part (its ends too), before the outline changes.
        let n = self.outline.len();
        let mut moving: Vec<PointId> = arc.iter().map(|&i| self.outline[i].start).collect();
        for &i in &arc {
            self.move_curve(i, motion);
        }
        if go_forward {
            moving.remove(0);
            let e_to = motion.point(pe);
            self.points.insert(e, e_to);
            for p in moving {
                let at = motion.point(self.points[&p]);
                self.points.insert(p, at);
            }
            self.points.insert(copy, motion.point(self.points[&to]));
        } else {
            let to_at = self.points[&to];
            for p in moving.into_iter().skip(1) {
                let at = motion.point(self.points[&p]);
                self.points.insert(p, at);
            }
            self.points.insert(s, motion.point(ps));
            self.points.insert(copy, motion.point(to_at));
        }
        debug_assert_eq!(n, self.outline.len());

        let mut opened = Opened {
            moved: vec![(region, motion)],
            ..Opened::default()
        };
        let legs = |start: PointId| OutlineSegment {
            start,
            curve: Curve::Line,
        };
        let whole = share >= 1.0;
        if whole {
            // The old dart closes: its legs go, and its two points are one.
            self.darts.retain(|d| d.id() != dart.id());
            let (i, kept, gone) = (self.segment_index(a).expect("the apex"), s, e);
            self.outline.remove(i);
            let (kept, gone) = if go_forward {
                (kept, gone)
            } else {
                (gone, kept)
            };
            if self.points[&s].distance(self.points[&e]) < VERTEX_SNAP {
                let dead = self.segment_index(gone).expect("an outline point");
                let segment = self.outline.remove(dead);
                if go_forward {
                    let at = self.segment_index(kept).expect("an outline point");
                    self.outline[at].curve = segment.curve;
                    self.carry_segment(&before, gone, kept);
                }
                self.points.remove(&gone);
                opened.renames.from.push((gone, kept));
                opened.renames.to.push((gone, kept));
            } else {
                // Legs of unlike lengths leave a small step on the edge.
                let at = self.segment_index(s).expect("an outline point");
                self.outline[at].curve = Curve::Line;
            }
        }
        // The new dart: from the fixed point to the moved one (or the other way round).
        let new_apex = if whole { a } else { ids.point() };
        self.points.insert(new_apex, apex);
        let at = self.segment_index(to).expect("an outline point");
        let points = if go_forward {
            // ... moved part, copy of `to`, apex, `to`, fixed part ...
            self.outline.insert(at, legs(new_apex));
            self.outline.insert(at, legs(copy));
            opened.renames.to.push((to, copy));
            [copy, new_apex, to]
        } else {
            // ... fixed part, `to`, apex, copy of `to`, moved part ...
            self.outline[at].start = copy;
            self.outline.insert(at, legs(new_apex));
            self.outline.insert(at, legs(to));
            self.carry_segment(&before, to, copy);
            opened.renames.from.push((to, copy));
            [to, new_apex, copy]
        };
        let id = if whole {
            dart.id()
        } else {
            // Each apex stops short of the pivot, on the middle line of its dart, so that the
            // two darts do not touch.
            for (apex_id, [first, last]) in [(a, [s, e]), (new_apex, [points[0], points[2]])] {
                let middle = self.points[&first].lerp(self.points[&last], 0.5);
                let short = APEX_SHORT.min(0.25 * apex.distance(middle));
                self.points.insert(apex_id, toward(apex, middle, short));
            }
            ids.dart()
        };
        self.darts.push(super::Dart::new(id, points));
        self.move_marks(&before, &opened)?;
        self.prune_allowance();
        self.check_opened()?;
        Ok((opened, id))
    }

    /// Opens the piece along the cut lines `lines` (each between two outline points: the closed
    /// end, the open end, and how much it opens: degrees about the closed end, or mm when
    /// `parallel`). The fold, or the part with the middle of the piece, stays.
    pub(crate) fn spread(
        &mut self,
        lines: &[(PointId, PointId, f64)],
        inserted: &[PointId],
        parallel: bool,
        smooth: bool,
        ids: &mut IdSource,
    ) -> Result<Opened, CommandError> {
        if lines.is_empty() || lines.len() > MAX_SLASHES {
            return Err(CommandError::SlashLines);
        }
        let limit = if parallel {
            MAX_SPREAD
        } else {
            MAX_SPREAD_ANGLE
        };
        if lines.iter().any(|l| !(l.2 > 0.0 && l.2 <= limit)) {
            return Err(CommandError::SlashNumbers);
        }
        let before = self.clone();
        let n = self.outline.len();
        let middle = before.path().bounds().center();
        let polygon = before.outline_polygon();
        // The lines that move each segment, as bits.
        let mut moves = vec![0u32; n];
        let mut motions = Vec::with_capacity(lines.len());
        let mut sizes = Vec::with_capacity(lines.len());
        let mut moved = Vec::with_capacity(lines.len());
        for (k, &(h, o, amount)) in lines.iter().enumerate() {
            let (hinge, open) = (before.points[&h], before.points[&o]);
            // The line goes through the piece, and crosses no other line.
            let inside = |f: f64| {
                let p = hinge.lerp(open, f);
                inside_or_on(&polygon, p)
                    && polygon.len() > 2
                    && (0..polygon.len()).all(|i| {
                        distance_to_segment(p, polygon[i], polygon[(i + 1) % polygon.len()]) > 0.05
                    })
            };
            if h == o || !(1..20).all(|i| inside(f64::from(i) / 20.0)) {
                return Err(CommandError::CutLeavesPiece);
            }
            let (one, other) = (before.arc(h, o), before.arc(o, h));
            let holds_fold = |arc: &[usize]| {
                arc.iter()
                    .any(|&i| Some(before.outline[i].start) == before.fold)
            };
            let holds_middle = |arc: &[usize]| inside_or_on(&before.region(arc, None), middle);
            let (arc, from_open) = if before.fold.is_some() {
                if holds_fold(&one) && holds_fold(&other) {
                    return Err(CommandError::SlashFold);
                }
                if holds_fold(&one) {
                    (other, true)
                } else {
                    (one, false)
                }
            } else if holds_middle(&one) {
                (other, true)
            } else {
                (one, false)
            };
            // A point of the moving part beside the open end says to which side it goes.
            let near = if from_open {
                let (from, segment) = before.segment_of(arc[0]);
                segment.split(from, 0.02).0.end()
            } else {
                let (from, segment) = before.segment_of(arc[arc.len() - 1]);
                segment.split(from, 0.98).0.end()
            };
            let (v, w) = (minus(open, hinge), minus(near, hinge));
            let side = if v.x * w.y - v.y * w.x >= 0.0 {
                1.0
            } else {
                -1.0
            };
            let motion = if parallel {
                let by = side * amount / v.x.hypot(v.y);
                Motion::shift(Point::new(-v.y * by, v.x * by))
            } else {
                Motion::turn(side * amount, hinge, hinge)
            };
            for &i in &arc {
                moves[i] |= 1 << k;
            }
            sizes.push(arc.len());
            motions.push(motion);
            moved.push(before.region(&arc, None));
        }
        // Two lines that cross: each part is in the other only half.
        for i in 0..lines.len() {
            for j in 0..i {
                let at = |k: usize| (before.points[&lines[k].0], before.points[&lines[k].1]);
                let ((a, b), (c, d)) = (at(i), at(j));
                let side = |p: Point, q: Point, r: Point| {
                    (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x)
                };
                if side(a, b, c) * side(a, b, d) < -1e-6 && side(c, d, a) * side(c, d, b) < -1e-6 {
                    return Err(CommandError::SlashLines);
                }
            }
        }
        // The inner part moves first: the smaller parts before the larger.
        let mut order: Vec<usize> = Vec::with_capacity(lines.len());
        while order.len() < lines.len() {
            let next = (0..lines.len())
                .filter(|k| !order.contains(k))
                .min_by_key(|&k| sizes[k])
                .expect("a line");
            order.push(next);
        }
        let apply = |mask: u32, mut p: Point| {
            for &k in &order {
                if mask & (1 << k) != 0 {
                    p = motions[k].point(p);
                }
            }
            p
        };
        let turn = |mask: u32| -> Motion {
            let degrees = (0..lines.len())
                .filter(|k| mask & (1 << k) != 0)
                .map(|k| motions[k].degrees)
                .sum();
            Motion::turn(degrees, Point::default(), Point::default())
        };

        let mut opened = Opened {
            moved: order
                .iter()
                .map(|&k| (moved[k].clone(), motions[k]))
                .collect(),
            ..Opened::default()
        };
        for (i, &mask) in moves.iter().enumerate() {
            self.move_curve(i, turn(mask));
        }
        let mut outline = Vec::with_capacity(n + 2 * lines.len());
        // The points made in the middle of an edge: there the edge stays smooth.
        let mut joints = Vec::new();
        let mut rekeys: Vec<(PointId, PointId)> = Vec::new();
        let mut bridges: Vec<(PointId, PointId)> = Vec::new();
        for i in 0..n {
            let segment = self.outline[i];
            let p = segment.start;
            let (into, out) = (moves[(i + n - 1) % n], moves[i]);
            let (a, b) = (
                apply(into, before.points[&p]),
                apply(out, before.points[&p]),
            );
            let new = inserted.contains(&p);
            if a.distance(b) < 0.01 {
                self.points.insert(p, b);
                outline.push(segment);
                if new && into != out {
                    joints.push(p);
                }
                continue;
            }
            if smooth && new {
                // One point in the middle of the gap.
                self.points.insert(p, a.lerp(b, 0.5));
                outline.push(segment);
                joints.push(p);
                continue;
            }
            let copy = ids.point();
            let (first, second) = if into.count_ones() <= out.count_ones() {
                opened.renames.from.push((p, copy));
                rekeys.push((p, copy));
                (p, copy)
            } else {
                opened.renames.to.push((p, copy));
                (copy, p)
            };
            self.points.insert(first, a);
            self.points.insert(second, b);
            outline.push(OutlineSegment {
                start: first,
                curve: Curve::Line,
            });
            outline.push(OutlineSegment {
                start: second,
                curve: segment.curve,
            });
            bridges.push((second, first));
            if new {
                joints.push(first);
                joints.push(second);
            }
        }
        // The segments whose start point is new now, and the widths of the gaps.
        for &(old, new) in &rekeys {
            self.carry_segment(&before, old, new);
        }
        for &(after, bridge) in &bridges {
            let width = self.segment_allowance(after);
            if width != self.allowance.width() {
                self.set_segment_allowance(bridge, Some(width));
            }
        }
        self.outline = outline;
        self.move_marks(&before, &opened)?;
        if smooth {
            let sharp = self.path();
            self.smooth_at(&joints);
            let to = path_samples(&self.path());
            opened.smoothed = path_samples(&sharp)
                .into_iter()
                .map(|p| {
                    to.windows(2)
                        .map(|w| distance_to_segment(p, w[0], w[1]))
                        .fold(f64::INFINITY, f64::min)
                })
                .fold(0.0, f64::max);
        }
        self.prune_allowance();
        self.check_opened()?;
        Ok(opened)
    }

    fn segment_of(&self, index: usize) -> (Point, Segment) {
        self.segment(self.outline[index].start)
            .expect("an outline segment")
    }

    /// Makes the outline smooth at the points `joints`: the two segments there have one tangent,
    /// along the line from the point before to the point after.
    pub(crate) fn smooth_at(&mut self, joints: &[PointId]) {
        for &joint in joints {
            let n = self.outline.len();
            let Some(i) = self.segment_index(joint) else {
                continue;
            };
            let before = (i + n - 1) % n;
            let at = self.points[&joint];
            let previous = self.points[&self.outline[before].start];
            let next = self.points[&self.outline[(i + 1) % n].start];
            let d = minus(next, previous);
            let length = d.x.hypot(d.y);
            if length < 1e-9 {
                continue;
            }
            let along = |by: f64| Point::new(d.x / length * by, d.y / length * by);
            for (index, incoming) in [(before, true), (i, false)] {
                let (from, segment) = self.segment_of(index);
                let to = segment.end();
                // A third of the chord, as a straight line has its handles.
                let third = Point::new((to.x - from.x) / 3.0, (to.y - from.y) / 3.0);
                let (mut ctrl1, mut ctrl2) = match self.outline[index].curve {
                    Curve::Line => (third, Point::new(-third.x, -third.y)),
                    Curve::Cubic { ctrl1, ctrl2 } => (ctrl1, ctrl2),
                };
                let reach = at.distance(if incoming { from } else { to }) / 3.0;
                if incoming {
                    ctrl2 = along(-reach);
                } else {
                    ctrl1 = along(reach);
                }
                self.outline[index].curve = Curve::Cubic { ctrl1, ctrl2 };
            }
        }
    }

    /// `count` even cut lines through the piece: up and down (or across it when `across`), each
    /// from the closed end (the top or the left; the other one when `flip`) to the open end.
    /// A line that would meet a dart or a pleat is moved beside it.
    pub fn even_lines(&self, count: u32, across: bool, flip: bool) -> Vec<[Point; 2]> {
        let count = count.min(MAX_SLASHES as u32);
        let swap = |p: Point| if across { Point::new(p.y, p.x) } else { p };
        let polygon: Vec<Point> = self.outline_polygon().into_iter().map(swap).collect();
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in &polygon {
            low = low.min(p.x);
            high = high.max(p.x);
        }
        // The legs and folds that a line must not end on.
        let taken: Vec<[f64; 2]> = self
            .runs()
            .map(|(_, run)| {
                let xs = run.iter().map(|p| swap(self.points[p]).x);
                [
                    xs.clone().fold(f64::INFINITY, f64::min) - BESIDE_A_DART,
                    xs.fold(f64::NEG_INFINITY, f64::max) + BESIDE_A_DART,
                ]
            })
            .collect();
        let n = polygon.len();
        (1..=count)
            .filter_map(|k| {
                let even = low + (high - low) * f64::from(k) / f64::from(count + 1);
                // The lowest and the highest crossing of the outline.
                let ends = |x: f64| {
                    let (mut top, mut bottom) = (f64::INFINITY, f64::NEG_INFINITY);
                    for i in 0..n {
                        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
                        if (a.x > x) != (b.x > x) {
                            let y = a.y + (x - a.x) / (b.x - a.x) * (b.y - a.y);
                            top = top.min(y);
                            bottom = bottom.max(y);
                        }
                    }
                    (top < bottom).then(|| [swap(Point::new(x, top)), swap(Point::new(x, bottom))])
                };
                // The even place, or the first one beside it that is clear of the darts and of
                // the corners.
                let ends = (0..40)
                    .map(|i| even + f64::from((i + 1) / 2) * if i % 2 == 0 { 3.0 } else { -3.0 })
                    .filter(|&x| taken.iter().all(|t| x < t[0] || x > t[1]))
                    .filter_map(ends)
                    .find(|ends| {
                        let clear = |p: &Point| {
                            self.outline
                                .iter()
                                .all(|s| self.points[&s.start].distance(*p) >= BESIDE_A_DART)
                        };
                        ends.iter().all(clear)
                    })?;
                Some(if flip { [ends[1], ends[0]] } else { ends })
            })
            .collect()
    }

    /// A dart of no width at the outline point `at` with its apex at `apex`: its start is `at`,
    /// its end a new point at the same place. Only while a princess seam is made.
    pub(crate) fn flat_dart(
        &mut self,
        at: PointId,
        apex: Point,
        ids: &mut IdSource,
    ) -> Result<super::Dart, CommandError> {
        if self.fold == Some(at) || self.runs().any(|(_, run)| run.contains(&at)) {
            return Err(CommandError::PrincessPlace);
        }
        let index = self.segment_index(at).ok_or(CommandError::PrincessPlace)?;
        let (tip, end) = (ids.point(), ids.point());
        let curve = self.outline[index].curve;
        self.outline[index] = OutlineSegment { start: end, curve };
        for start in [tip, at] {
            let leg = OutlineSegment {
                start,
                curve: Curve::Line,
            };
            self.outline.insert(index, leg);
        }
        self.points.insert(tip, apex);
        self.points.insert(end, self.points[&at]);
        let before = self.clone();
        self.carry_segment(&before, at, end);
        let dart = super::Dart::new(ids.dart(), [at, tip, end]);
        self.darts.push(dart);
        Ok(dart)
    }

    /// The part of the piece from the outline point `from` forward to the point before `to`,
    /// closed back to `from` by its last segment, with what is on it.
    pub(crate) fn part(&self, from: PointId, to: PointId) -> Piece {
        let arc = self.arc(from, to);
        let mut piece = self.clone();
        piece.outline = arc.iter().map(|&i| self.outline[i]).collect();
        let own: Vec<PointId> = piece.outline.iter().map(|s| s.start).collect();
        // The inner lines in this part.
        let polygon = path_samples(&piece.path());
        piece
            .internal_lines
            .retain(|l| (l.points().iter()).all(|p| inside_or_on(&polygon, self.points[p])));
        piece.points.retain(|p, _| {
            own.contains(p) || (piece.internal_lines.iter()).any(|l| l.points().contains(p))
        });
        piece.allowance.retain(|s| own.contains(&s));
        piece.notches.retain(|n| own.contains(&n.segment()));
        piece
            .darts
            .retain(|d| d.points().iter().all(|p| own.contains(p)));
        piece
            .pleats
            .retain(|p| p.points().iter().all(|p| own.contains(p)));
        piece.fold = self.fold.filter(|f| own.contains(f));
        // A grainline drawn outside the part goes back to its middle.
        if let Some(placement) = piece.grainline.placement()
            && !piece.path().contains(placement.center, 0.1)
        {
            let angle = piece.grainline.angle();
            piece.grainline.set(angle, None);
        }
        piece
    }

    pub(crate) fn set_id(&mut self, id: PieceId) {
        self.id = id;
    }
}
