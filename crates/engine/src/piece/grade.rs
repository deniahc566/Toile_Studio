//! The sizes of one piece (v2 ticket 33, `grade.rs`). The piece's points are its base size. Each
//! point can have a **step** for each size: how far it is from its base place in that size (zero
//! in the base size).
//!
//! - A curve keeps its shape: its handles turn and stretch with the line between its two points,
//!   plus a correction for each size (`bends`) that makes a template's own drafts and a split
//!   curve exact. A smooth joint stays smooth.
//! - A point without a step of its own does not move, except a point of a dart, a pleat or an
//!   inner line: it follows the outline around it (mean value coordinates), so it stays inside.
//! - A point on the fold stays on the fold in every size.

use std::collections::{BTreeMap, BTreeSet};

use super::edit::curve_of;
use super::{Curve, OutlineSegment, Piece};
use crate::geometry::{Point, Segment, add, cross, dot, scale, sub};
use crate::id::PointId;

/// Samples of each outline segment for the field.
const SAMPLES: usize = 16;
/// A joint whose two handles are this near to one line is smooth (the sine of the angle).
const SMOOTH: f64 = 0.03;

/// The handle `v` turned and stretched as the chord `a` became `b`.
fn follow_chord(a: Point, b: Point, v: Point) -> Point {
    let length2 = dot(a, a);
    if length2 < 1e-12 {
        return v;
    }
    let (re, im) = (dot(a, b) / length2, cross(a, b) / length2);
    Point::new(re * v.x - im * v.y, im * v.x + re * v.y)
}

/// The curve of a segment whose chord `a` became `b` in a size, with the size's corrections of
/// its two handles.
fn sized_curve(curve: Curve, a: Point, b: Point, bend: [Point; 2]) -> Curve {
    match curve {
        Curve::Line => Curve::Line,
        Curve::Cubic { ctrl1, ctrl2 } => Curve::Cubic {
            ctrl1: add(follow_chord(a, b, ctrl1), bend[0]),
            ctrl2: add(follow_chord(a, b, ctrl2), bend[1]),
        },
    }
}

fn unit(v: Point) -> Option<Point> {
    let length = v.x.hypot(v.y);
    (length > 1e-9).then(|| scale(v, 1.0 / length))
}

impl Piece {
    /// How many sizes the piece's steps are for (0: it has none).
    pub(crate) fn size_count(&self) -> usize {
        (self.steps.values().map(Vec::len))
            .chain(self.bends.values().map(|b| b.len() / 2))
            .max()
            .unwrap_or(0)
    }

    /// The corrections of the two handles of the segment from `start` in the size `size`.
    fn bend(&self, start: PointId, size: usize) -> [Point; 2] {
        let at = |i| (self.bends.get(&start)).and_then(|b| b.get(i)).copied();
        [at(2 * size), at(2 * size + 1)].map(Option::unwrap_or_default)
    }

    /// The point's own steps, one for each size.
    pub(crate) fn own_step(&self, point: PointId) -> Option<&[Point]> {
        self.steps.get(&point).map(Vec::as_slice)
    }

    pub(crate) fn set_step(&mut self, point: PointId, step: Vec<Point>) {
        self.steps.insert(point, step);
    }

    pub(crate) fn clear_step(&mut self, point: PointId) {
        self.steps.remove(&point);
    }

    pub(crate) fn clear_bend(&mut self, segment: PointId) {
        self.bends.remove(&segment);
    }

    /// True if `self` is `other` (without sizes) with sizes.
    pub(crate) fn same_but_new_sizes(&self, other: &Piece) -> bool {
        other.size_count() == 0 && self.size_count() > 0 && {
            let mut plain = self.clone();
            plain.clear_grade();
            &plain == other
        }
    }

    /// True if the two have the same outline segments and inner lines, point for point.
    pub(crate) fn same_shape(&self, other: &Piece) -> bool {
        let curved =
            |p: &Piece| -> Vec<bool> { p.outline.iter().map(|s| s.curve != Curve::Line).collect() };
        let lines = |p: &Piece| -> Vec<usize> {
            p.internal_lines.iter().map(|l| l.points().len()).collect()
        };
        curved(self) == curved(other) && lines(self) == lines(other)
    }

    /// The steps of the sizes of a new table: for each, the old size that it was, or none (then
    /// it goes on by its neighbors' steps). The base size `base` becomes the drawn piece.
    pub(crate) fn resize_steps(&mut self, from: &[Option<usize>], base: usize) {
        let table = |steps: &[Point]| -> Vec<Point> {
            let known: Vec<Option<Point>> = (from.iter())
                .map(|f| f.and_then(|f| steps.get(f).copied()))
                .collect();
            extrapolate(&known)
        };
        for step in self.steps.values_mut() {
            *step = table(step);
        }
        for bend in self.bends.values_mut() {
            let [a, z] = [0, 1].map(|k| {
                let one: Vec<Point> = bend.iter().copied().skip(k).step_by(2).collect();
                table(&one)
            });
            *bend = a.into_iter().zip(z).flat_map(|(a, z)| [a, z]).collect();
        }
        let moved = |p: &Point| *p != Point::default();
        if (self.steps.values()).any(|s| moved(&s[base]))
            || (self.bends.values()).any(|b| b[2 * base..2 * base + 2].iter().any(moved))
        {
            self.rebase(base);
        }
    }

    /// Draws the piece in the size `base`: every size stays as it is.
    fn rebase(&mut self, base: usize) {
        let n = self.size_count();
        let sizes: Vec<Piece> = (0..n).map(|s| self.sized(s)).collect();
        let stepped: BTreeSet<PointId> = self.steps.keys().copied().collect();
        let mut new = sizes[base].clone();
        new.steps_from(&sizes);
        // A point that followed the outline still does.
        new.steps.retain(|p, _| stepped.contains(p));
        *self = new;
    }

    pub(crate) fn clear_grade(&mut self) {
        self.steps.clear();
        self.bends.clear();
    }

    /// The points of darts and pleats.
    fn run_points(&self) -> BTreeSet<PointId> {
        self.runs().flat_map(|(_, points)| points).collect()
    }

    /// True if a point without a step of its own follows the outline around it.
    pub(crate) fn follows(&self, point: PointId, runs: &BTreeSet<PointId>) -> bool {
        runs.contains(&point) || self.segment_index(point).is_none()
    }

    /// Where the point moves in the size `size`, mm.
    pub(crate) fn step_of(&self, point: PointId, size: usize) -> Point {
        let runs = self.run_points();
        let field = match !self.steps.contains_key(&point) && self.follows(point, &runs) {
            true => self.boundary_field(size, &runs),
            false => Vec::new(),
        };
        self.step_in(point, size, &runs, &field)
    }

    /// The point's own step in the size, if it has one.
    fn own_in(&self, point: PointId, size: usize) -> Option<Point> {
        let step = self.steps.get(&point)?;
        Some(step.get(size).copied().unwrap_or_default())
    }

    /// [`Piece::step_of`] with the field of the size.
    fn step_in(
        &self,
        point: PointId,
        size: usize,
        runs: &BTreeSet<PointId>,
        field: &[(Point, Point)],
    ) -> Point {
        let raw = match self.own_in(point, size) {
            Some(step) => step,
            None if self.follows(point, runs) => self.follower_step(point, size, field),
            None => Point::default(),
        };
        self.on_fold_only(point, raw)
    }

    /// The step of a point that follows the outline. The apex of a dart stays as far to the side
    /// of the dart's middle line as it was, so that equal legs are equal in every size.
    fn follower_step(&self, point: PointId, size: usize, field: &[(Point, Point)]) -> Point {
        let at = self.points[&point];
        let free = mean_value(field, at);
        let Some([s, _, e]) = (self.darts.iter())
            .map(|d| d.points())
            .find(|d| d[1] == point)
        else {
            return free;
        };
        let moved = |p: PointId| {
            let base = self.points[&p];
            let step = (self.own_in(p, size)).unwrap_or_else(|| mean_value(field, base));
            add(base, self.on_fold_only(p, step))
        };
        let (s0, e0) = (self.points[&s], self.points[&e]);
        let (s1, e1) = (moved(s), moved(e));
        let (Some(u0), Some(u1)) = (unit(sub(e0, s0)), unit(sub(e1, s1))) else {
            return free;
        };
        let side = dot(sub(at, s0.lerp(e0, 0.5)), u0) * s1.distance(e1) / s0.distance(e0);
        let apex = add(at, free);
        let now = dot(sub(apex, s1.lerp(e1, 0.5)), u1);
        sub(add(apex, scale(u1, side - now)), at)
    }

    /// The steps of a point of a new piece, whose edge from `to[0]` to `to[1]` lies where the edge
    /// of `self` from `from[0]` to `from[1]` is (turned over first, with `mirrored`): the steps of
    /// that place, turned with the edge.
    pub(crate) fn steps_through(
        &self,
        from: [Point; 2],
        to: [Point; 2],
        mirrored: bool,
        point: Point,
    ) -> Vec<Point> {
        let flip = |v: Point| if mirrored { Point::new(v.x, -v.y) } else { v };
        let (Some(u), Some(v)) = (unit(flip(sub(from[1], from[0]))), unit(sub(to[1], to[0])))
        else {
            return Vec::new();
        };
        let place = add(from[0], flip(follow_chord(v, u, sub(point, to[0]))));
        (self
            .steps_at(&[place])
            .pop()
            .unwrap_or_default()
            .into_iter())
        .map(|step| follow_chord(u, v, flip(step)))
        .collect()
    }

    /// A point on the fold moves only along it.
    fn on_fold_only(&self, point: PointId, step: Point) -> Point {
        let Some((a, b)) = self.fold_line() else {
            return step;
        };
        let Some(along) = unit(sub(b, a)) else {
            return step;
        };
        if cross(along, sub(self.points[&point], a)).abs() > 0.05 {
            return step;
        }
        scale(along, dot(along, step))
    }

    /// The outline without its darts and pleats, sampled, with the step of the size at each place.
    fn boundary_field(&self, size: usize, runs: &BTreeSet<PointId>) -> Vec<(Point, Point)> {
        let kept: Vec<PointId> = (self.outline.iter())
            .map(|s| s.start)
            .filter(|p| !runs.contains(p))
            .collect();
        let step = |p: PointId| {
            let raw = (self.steps.get(&p))
                .and_then(|s| s.get(size))
                .copied()
                .unwrap_or_default();
            self.on_fold_only(p, raw)
        };
        let n = kept.len();
        let mut out = Vec::with_capacity(n * SAMPLES);
        for i in 0..n {
            let (from, to) = (kept[i], kept[(i + 1) % n]);
            let (a, b) = (self.points[&from], self.points[&to]);
            let (da, db) = (step(from), step(to));
            let curve = (self.segment_end(from) == Some(to))
                .then(|| self.segment(from))
                .flatten();
            let graded = curve.map(|(_, base)| {
                let chord = sub(b, a);
                let moved = sub(add(b, db), add(a, da));
                let curve = sized_curve(curve_of(a, base), chord, moved, self.bend(from, size));
                (
                    base,
                    super::lines::make_segment(add(a, da), add(b, db), curve),
                )
            });
            for k in 0..SAMPLES {
                let t = k as f64 / SAMPLES as f64;
                out.push(match graded {
                    Some((base, sized)) => {
                        let at = base.point_at(a, t);
                        (at, sub(sized.point_at(add(a, da), t), at))
                    }
                    None => (a.lerp(b, t), da.lerp(db, t)),
                });
            }
        }
        out
    }

    /// The step of each size at a place of the base piece, from the steps of the outline around
    /// it: for a new point inside the piece, or in a new piece that was drawn on this one.
    pub(crate) fn steps_at(&self, at: &[Point]) -> Vec<Vec<Point>> {
        let n = self.size_count();
        let runs = self.run_points();
        let mut out = vec![Vec::with_capacity(n); at.len()];
        for size in 0..n {
            let field = self.boundary_field(size, &runs);
            for (steps, &p) in out.iter_mut().zip(at) {
                steps.push(mean_value(&field, p));
            }
        }
        out
    }

    /// Gives each outline point of `self` that has no step yet the step of its place on `source`.
    pub(crate) fn take_steps_of(&mut self, source: &Piece) {
        if source.size_count() == 0 {
            return;
        }
        let new: Vec<PointId> = (self.outline.iter())
            .map(|s| s.start)
            .filter(|p| !self.steps.contains_key(p))
            .collect();
        let at: Vec<Point> = new.iter().map(|p| self.points[p]).collect();
        for (p, step) in new.into_iter().zip(source.steps_at(&at)) {
            self.steps.insert(p, step);
        }
    }

    /// The piece in the size `size`, without steps of its own.
    pub(crate) fn sized(&self, size: usize) -> Piece {
        let mut piece = self.clone();
        piece.clear_grade();
        if self.size_count() == 0 {
            return piece;
        }
        let runs = self.run_points();
        let field = self.boundary_field(size, &runs);
        for (&id, p) in &mut piece.points {
            *p = add(*p, self.step_in(id, size, &runs, &field));
        }
        let n = self.outline.len();
        for i in 0..n {
            let (from, to) = (self.outline[i].start, self.outline[(i + 1) % n].start);
            let chord = sub(self.points[&to], self.points[&from]);
            let moved = sub(piece.points[&to], piece.points[&from]);
            let bend = self.bend(from, size);
            piece.outline[i].curve = sized_curve(self.outline[i].curve, chord, moved, bend);
        }
        self.keep_smooth(&mut piece);
        self.keep_square(&mut piece);
        for (line, sized) in self.internal_lines.iter().zip(&mut piece.internal_lines) {
            let points = line.points();
            for (i, curve) in sized.curves_mut().enumerate() {
                let chord = sub(self.points[&points[i + 1]], self.points[&points[i]]);
                let moved = sub(piece.points[&points[i + 1]], piece.points[&points[i]]);
                *curve = sized_curve(*curve, chord, moved, [Point::default(); 2]);
            }
        }
        if let Some(mut grain) = self.grainline.placement() {
            grain.center = add(grain.center, mean_value(&field, grain.center));
            piece.grainline.set(self.grainline.angle(), Some(grain));
        }
        piece
    }

    /// Where the base outline is smooth at a point (the two handles, or a handle and a line, on
    /// one line), the sized one is too.
    fn keep_smooth(&self, sized: &mut Piece) {
        let n = self.outline.len();
        for i in 0..n {
            let before = (i + n - 1) % n;
            // The direction from the point into each of its two segments, and whether it is a
            // handle.
            let sides = |piece: &Piece| {
                let at = piece.points[&piece.outline[i].start];
                let into = match piece.outline[before].curve {
                    Curve::Cubic { ctrl2, .. } => (ctrl2, true),
                    Curve::Line => (sub(piece.points[&piece.outline[before].start], at), false),
                };
                let out = match piece.outline[i].curve {
                    Curve::Cubic { ctrl1, .. } => (ctrl1, true),
                    Curve::Line => (
                        sub(piece.points[&piece.outline[(i + 1) % n].start], at),
                        false,
                    ),
                };
                (into, out)
            };
            let ((a, a_handle), (b, b_handle)) = sides(self);
            let (Some(ua), Some(ub)) = (unit(a), unit(b)) else {
                continue;
            };
            if !(a_handle || b_handle) || dot(ua, ub) > 0.0 || cross(ua, ub).abs() > SMOOTH {
                continue;
            }
            let ((a, _), (b, _)) = sides(sized);
            let (Some(ua), Some(ub)) = (unit(a), unit(b)) else {
                continue;
            };
            let length = |v: Point| v.x.hypot(v.y);
            // The common direction, toward `b`.
            let Some(way) = (match (a_handle, b_handle) {
                (true, true) => unit(sub(ub, ua)),
                (true, false) => Some(ub),
                _ => Some(scale(ua, -1.0)),
            }) else {
                continue;
            };
            if let (true, Curve::Cubic { ctrl2, .. }) = (a_handle, &mut sized.outline[before].curve)
            {
                *ctrl2 = scale(way, -length(a));
            }
            if let (true, Curve::Cubic { ctrl1, .. }) = (b_handle, &mut sized.outline[i].curve) {
                *ctrl1 = scale(way, length(b));
            }
        }
    }

    /// A handle that is square to the fold at its end stays so, so that the two halves of the
    /// unfolded piece meet without a corner in every size.
    fn keep_square(&self, sized: &mut Piece) {
        let Some((a, b)) = self.fold_line() else {
            return;
        };
        let Some(along) = unit(sub(b, a)) else {
            return;
        };
        let square = |base: Point, sized: &mut Point| {
            if unit(base).is_some_and(|u| dot(u, along).abs() < SMOOTH)
                && let Some(across) = unit(sub(*sized, scale(along, dot(along, *sized))))
            {
                *sized = scale(across, sized.x.hypot(sized.y));
            }
        };
        let n = self.outline.len();
        for i in 0..n {
            let on_fold = |p: PointId| cross(along, sub(self.points[&p], a)).abs() <= 0.05;
            let (from, to) = (self.outline[i].start, self.outline[(i + 1) % n].start);
            if let (
                Curve::Cubic { ctrl1, ctrl2 },
                Curve::Cubic {
                    ctrl1: one,
                    ctrl2: two,
                },
            ) = (self.outline[i].curve, &mut sized.outline[i].curve)
            {
                if on_fold(from) {
                    square(ctrl1, one);
                }
                if on_fold(to) {
                    square(ctrl2, two);
                }
            }
        }
    }

    /// Puts points of inner lines at new places; the curves of the lines follow as in `base`,
    /// the piece in its base size.
    pub(crate) fn set_line_points(&mut self, base: &Piece, places: &[(PointId, Point)]) {
        for &(id, at) in places {
            self.points.insert(id, at);
        }
        for (line, sized) in base.internal_lines.iter().zip(&mut self.internal_lines) {
            let points = line.points();
            for (i, curve) in sized.curves_mut().enumerate() {
                let chord = sub(base.points[&points[i + 1]], base.points[&points[i]]);
                let moved = sub(self.points[&points[i + 1]], self.points[&points[i]]);
                *curve = sized_curve(line.curves()[i], chord, moved, [Point::default(); 2]);
            }
        }
    }

    /// Takes the sizes from pieces that are `self` in each size (`sizes[base]` is `self`): the
    /// same outline points in the same order, the same inner lines.
    pub(crate) fn steps_from(&mut self, sizes: &[Piece]) {
        self.clear_grade();
        let n = sizes.len();
        let mut steps = BTreeMap::new();
        for (k, segment) in self.outline.iter().enumerate() {
            let at = self.points[&segment.start];
            let step: Vec<Point> = (sizes.iter())
                .map(|s| sub(s.points[&s.outline[k].start], at))
                .collect();
            steps.insert(segment.start, step);
        }
        for (l, line) in self.internal_lines.iter().enumerate() {
            for (k, &p) in line.points().iter().enumerate() {
                let at = self.points[&p];
                let step = (sizes.iter())
                    .map(|s| sub(s.points[&s.internal_lines[l].points()[k]], at))
                    .collect();
                steps.insert(p, step);
            }
        }
        self.steps = steps;
        let count = self.outline.len();
        for k in 0..count {
            let Curve::Cubic { ctrl1, ctrl2 } = self.outline[k].curve else {
                continue;
            };
            let (from, to) = (self.outline[k].start, self.outline[(k + 1) % count].start);
            let chord = sub(self.points[&to], self.points[&from]);
            let bends: Vec<Point> = (0..n)
                .flat_map(|size| {
                    let s = &sizes[size];
                    let Curve::Cubic {
                        ctrl1: c1,
                        ctrl2: c2,
                    } = s.outline[k].curve
                    else {
                        return [Point::default(); 2];
                    };
                    let moved = sub(
                        s.points[&s.outline[(k + 1) % count].start],
                        s.points[&s.outline[k].start],
                    );
                    [
                        sub(c1, follow_chord(chord, moved, ctrl1)),
                        sub(c2, follow_chord(chord, moved, ctrl2)),
                    ]
                })
                .collect();
            if bends.iter().any(|b| b.x.hypot(b.y) > 1e-9) {
                self.bends.insert(from, bends);
            }
        }
    }

    /// The point `id` is about to be put on the outline segment that starts at `start`, at `t`:
    /// gives it the steps of that place and the two halves their shapes, so no size changes
    /// its shape.
    pub(super) fn split_steps(&mut self, start: PointId, id: PointId, t: f64) {
        let n = self.size_count();
        let Some(end) = self.segment_end(start) else {
            return;
        };
        if n == 0
            || [start, end].iter().all(|p| !self.steps.contains_key(p))
                && !self.bends.contains_key(&start)
        {
            return;
        }
        let Some((from, segment)) = self.segment(start) else {
            return;
        };
        let (first, second) = segment.split(from, t);
        let middle = first.end();
        let mut step = Vec::with_capacity(n);
        let mut halves = [Vec::with_capacity(2 * n), Vec::with_capacity(2 * n)];
        for size in 0..n {
            let sized = self.sized(size);
            let Some((a, curve)) = sized.segment(start) else {
                return;
            };
            let (one, two) = curve.split(a, t);
            step.push(sub(one.end(), middle));
            for (half, (base, base_from), (piece, piece_from)) in [
                (0, (first, from), (one, a)),
                (1, (second, middle), (two, one.end())),
            ] {
                let bend = match (base, piece) {
                    (
                        Segment::Cubic { ctrl1, ctrl2, to },
                        Segment::Cubic {
                            ctrl1: c1,
                            ctrl2: c2,
                            to: e,
                        },
                    ) => {
                        let (chord, moved) = (sub(to, base_from), sub(e, piece_from));
                        [
                            sub(
                                sub(c1, piece_from),
                                follow_chord(chord, moved, sub(ctrl1, base_from)),
                            ),
                            sub(sub(c2, e), follow_chord(chord, moved, sub(ctrl2, to))),
                        ]
                    }
                    _ => [Point::default(); 2],
                };
                halves[half].extend(bend);
            }
        }
        self.steps.insert(id, step);
        if matches!(segment, Segment::Cubic { .. }) {
            let [one, two] = halves;
            self.bends.insert(start, one);
            self.bends.insert(id, two);
        }
    }

    /// Turns or flips every step with the piece.
    pub(super) fn map_steps(&mut self, vector: &dyn Fn(Point) -> Point) {
        self.steps
            .values_mut()
            .flatten()
            .for_each(|s| *s = vector(*s));
        (self.bends.values_mut().flatten()).for_each(|s| *s = vector(*s));
    }

    /// Turns the steps of one point, and of the segment that starts there.
    pub(super) fn map_point_steps(&mut self, point: PointId, vector: &dyn Fn(Point) -> Point) {
        if let Some(step) = self.steps.get_mut(&point) {
            step.iter_mut().for_each(|s| *s = vector(*s));
        }
        if let Some(bend) = self.bends.get_mut(&point) {
            bend.iter_mut().for_each(|s| *s = vector(*s));
        }
    }

    /// The segment from `to` gets the handle corrections of the segment from `from` of
    /// `before`, turned by `degrees` of each size.
    pub(super) fn turn_bend_of(
        &mut self,
        before: &Piece,
        from: PointId,
        to: PointId,
        degrees: &[f64],
    ) {
        if !before.bends.contains_key(&from) {
            return;
        }
        let bend = (degrees.iter().enumerate())
            .flat_map(|(size, &degrees)| {
                let (sin, cos) = degrees.to_radians().sin_cos();
                (before.bend(from, size))
                    .map(|v| Point::new(cos * v.x - sin * v.y, sin * v.x + cos * v.y))
            })
            .collect();
        self.bends.insert(to, bend);
    }

    /// Renames the points of the steps (a copy, a cut).
    pub(super) fn rekey_steps(&mut self, point: impl Fn(PointId) -> PointId) {
        for map in [&mut self.steps, &mut self.bends] {
            for (p, step) in std::mem::take(map) {
                map.insert(point(p), step);
            }
        }
    }

    /// True if a step is left of a point that is gone.
    pub(crate) fn has_stale_steps(&self) -> bool {
        (self.steps.keys().chain(self.bends.keys())).any(|p| !self.points.contains_key(p))
    }

    /// Forgets the steps of points that are gone.
    pub(crate) fn prune_steps(&mut self) {
        let gone: Vec<PointId> = (self.steps.keys())
            .filter(|p| !self.points.contains_key(p))
            .copied()
            .collect();
        for p in gone {
            self.steps.remove(&p);
        }
        let straight: Vec<PointId> = (self.bends.keys())
            .filter(|&&p| !(self.outline.iter()).any(|s| s.start == p && s.curve != Curve::Line))
            .copied()
            .collect();
        for p in straight {
            self.bends.remove(&p);
        }
    }

    /// The sizes of a join: `self` is the piece that stays (cloned), `moved` the other one in its
    /// place. The other piece's steps move so that the joint stays one in every size.
    pub(super) fn join_steps(
        &mut self,
        moved: &Piece,
        junctions: &[(PointId, PointId); 2],
        theirs_kept: &[OutlineSegment],
        theirs_first: PointId,
        mine_first: PointId,
    ) {
        let n = self.size_count().max(moved.size_count());
        if n == 0 {
            return;
        }
        let shift: Vec<Point> = (0..n)
            .map(|size| {
                let differ = junctions.map(|(theirs, mine)| {
                    sub(self.step_of(mine, size), moved.step_of(theirs, size))
                });
                scale(add(differ[0], differ[1]), 0.5)
            })
            .collect();
        for &point in self.points.keys() {
            if moved.points.contains_key(&point) && !junctions.iter().any(|j| j.1 == point) {
                let runs = moved.run_points();
                if !moved.steps.contains_key(&point) && moved.follows(point, &runs) {
                    continue;
                }
                let step = (0..n)
                    .map(|size| add(moved.step_of(point, size), shift[size]))
                    .collect();
                self.steps.insert(point, step);
            }
        }
        for segment in theirs_kept {
            let old = match segment.start == mine_first {
                true => theirs_first,
                false => segment.start,
            };
            match moved.bends.get(&old) {
                Some(bend) => self.bends.insert(segment.start, bend.clone()),
                None => self.bends.remove(&segment.start),
            };
        }
        // Every step of the piece for all its sizes.
        (self.steps.values_mut()).for_each(|s| s.resize(n, Point::default()));
        (self.bends.values_mut()).for_each(|s| s.resize(2 * n, Point::default()));
        self.prune_steps();
    }

    /// Before the fold goes: a point on it keeps only its step along it.
    pub(super) fn keep_steps_on_fold(&mut self) {
        let points: Vec<PointId> = self.steps.keys().copied().collect();
        for p in points {
            let step = (self.steps[&p].iter())
                .map(|&s| self.on_fold_only(p, s))
                .collect();
            self.steps.insert(p, step);
        }
    }

    /// `copy` is `point` again (a mirror image, a part opened at it), with its steps turned by
    /// `vector`.
    pub(super) fn copy_step(
        &mut self,
        point: PointId,
        copy: PointId,
        vector: &dyn Fn(Point) -> Point,
    ) {
        if let Some(step) = self.steps.get(&point) {
            let step = step.iter().map(|&s| vector(s)).collect();
            self.steps.insert(copy, step);
        }
    }

    /// The segment that started at `old` starts at `new` now.
    pub(super) fn move_bend(&mut self, old: PointId, new: PointId) {
        if let Some(bend) = self.bends.remove(&old) {
            self.bends.insert(new, bend);
        }
    }

    /// The mirrored half of an unfolded piece: `point` gets the image of the steps of `real`, and
    /// the segment from it those of the segment from `bend_of`, seen from its other end.
    pub(super) fn mirror_bend(
        &mut self,
        bend_of: PointId,
        start: PointId,
        vector: &dyn Fn(Point) -> Point,
    ) {
        if let Some(bend) = self.bends.get(&bend_of) {
            let bend = (bend.chunks_exact(2))
                .flat_map(|b| [vector(b[1]), vector(b[0])])
                .collect();
            self.bends.insert(start, bend);
        }
    }

    /// The steps of a file: for points of the piece, of one length, and positions.
    pub(super) fn check_loaded_steps(&self) -> Result<(), String> {
        let n = self.size_count();
        let fine = |p: &Point| p.is_finite() && p.x.abs().max(p.y.abs()) <= super::MAX_COORDINATE;
        let steps = (self.steps.iter())
            .all(|(p, s)| self.points.contains_key(p) && s.len() == n && s.iter().all(fine));
        let bends = (self.bends.iter())
            .all(|(p, s)| self.points.contains_key(p) && s.len() == 2 * n && s.iter().all(fine));
        match steps && bends && n <= crate::grade::MAX_SIZES {
            true => Ok(()),
            false => Err("the steps of the sizes are not valid".into()),
        }
    }
}

/// The unknown steps go on from the nearest two before them (or after them); with no step known,
/// none.
fn extrapolate(known: &[Option<Point>]) -> Vec<Point> {
    let mut out = known.to_vec();
    for _ in 0..2 {
        let mut last: [Option<Point>; 2] = [None; 2];
        for value in &mut out {
            if value.is_none() {
                *value = last[1].map(|b| match last[0] {
                    Some(a) => sub(add(b, b), a),
                    None => b,
                });
            }
            last = [last[1], *value];
        }
        out.reverse();
    }
    out.into_iter().map(Option::unwrap_or_default).collect()
}

/// The value at `p` inside the closed polygon of `(place, value)`, by mean value coordinates:
/// exact on the polygon, and a linear change of the outline stays linear inside.
fn mean_value(polygon: &[(Point, Point)], p: Point) -> Point {
    let n = polygon.len();
    if n == 0 {
        return Point::default();
    }
    let mut sum = Point::default();
    let mut total = 0.0;
    let mut tangents = vec![0.0; n];
    for i in 0..n {
        let ((a, va), (b, vb)) = (polygon[i], polygon[(i + 1) % n]);
        let (da, db) = (sub(a, p), sub(b, p));
        let (ra, rb) = (a.distance(p), b.distance(p));
        if ra < 1e-6 {
            return va;
        }
        let (sin, cos) = (cross(da, db), dot(da, db));
        if sin.abs() < 1e-9 * ra * rb && cos < 0.0 {
            // On this edge.
            return va.lerp(vb, ra / (ra + rb));
        }
        tangents[i] = if ra * rb + cos < 1e-12 {
            0.0
        } else {
            sin / (ra * rb + cos)
        };
    }
    for i in 0..n {
        let (a, value) = polygon[i];
        let weight = (tangents[(i + n - 1) % n] + tangents[i]) / a.distance(p);
        sum = add(sum, scale(value, weight));
        total += weight;
    }
    if total.abs() < 1e-12 {
        return Point::default();
    }
    scale(sum, 1.0 / total)
}
