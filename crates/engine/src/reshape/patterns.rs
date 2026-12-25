//! Move a dart, slash and spread, and the princess seam (v2 ticket 29). The geometry is in
//! `piece/spread.rs`; here is what else belongs to the piece.
//!
//! - **Move a dart** ([`Command::MoveDart`]): the part between the dart and the new place turns
//!   about the apex. No edge changes its length.
//! - **Slash and spread** ([`Command::SlashSpread`]): straight cut lines, each opened by an angle
//!   about its closed end or by a distance. Seams on an opened edge get longer on that side; the
//!   app shows the difference.
//! - **Princess seam** ([`Command::PrincessSeam`]): the bust dart turns to the shoulder or the
//!   armhole about the bust point, the two darts meet there, and their legs, made smooth, cut the
//!   piece in two. On a piece on the fold, the side part gets its mirror image for the other side
//!   of the body, with the same seams.

use std::sync::Arc;

use super::{CUT_GAP, keep_place};
use crate::error::CommandError;
use crate::geometry::{Path, Point};
use crate::id::{IdSource, PieceId, PointId, SeamId};
use crate::piece::{Motion, Opened, Piece, Renames, rename};
use crate::project::Project;
use crate::seam::{EdgeSpan, Seam};
use crate::{Command, DartId, Engine, MirrorAxis};

/// What a command of this module would make, for the app to draw before the person applies it.
pub struct Preview {
    /// The outline of each piece that changes or is new.
    pub paths: Vec<Path>,
    /// The outline of each piece that changes, as it is now.
    pub old: Vec<Path>,
    /// The cut lines of a slash and spread, two points for each.
    pub lines: Vec<Point>,
    /// The largest distance that smoothing moves the outline, mm.
    pub smoothed: f64,
    /// The largest difference of length that a seam gets between its two sides, mm.
    pub difference: f64,
}

impl Engine {
    /// The preview of a trace that is refused: the chosen edges and lines only.
    pub fn preview_of_parts(&self, parts: &[crate::TracePart]) -> Preview {
        Preview {
            paths: Vec::new(),
            old: Vec::new(),
            lines: (self.project.as_ref()).map_or_else(Vec::new, |p| p.trace_lines(parts)),
            smoothed: 0.0,
            difference: 0.0,
        }
    }

    /// The edge or inner line within `tolerance` mm of `at`, as a part of a trace.
    pub fn trace_part_at(&self, at: Point, tolerance: f64) -> Option<crate::TracePart> {
        let hit = self.segment_at(at, tolerance)?;
        let piece = self.piece(hit.piece)?;
        let line = piece.line_of_point(hit.segment).map(|l| l.id());
        let part = crate::TracePart {
            piece: hit.piece,
            edge: line.is_none().then_some(hit.segment),
            line,
            offset: 0.0,
        };
        self.project.as_ref()?.canonical(part).ok()
    }

    /// Tries `command` on a copy of the project (cheap: the pieces are shared).
    pub fn preview(&self, command: &Command) -> Result<Preview, CommandError> {
        let before = self.project.as_ref().ok_or(CommandError::NoProject)?;
        if let Command::TracePiece {
            parts,
            width,
            sew,
            name,
        } = command
        {
            // Drawn where it is traced, not where the new piece goes. The command is tried too:
            // the preview refuses what Apply would.
            let shape = before.trace_shape(parts, *width)?;
            (before.clone()).add_traced(&shape, *sew, name, &mut self.ids.clone())?;
            return Ok(Preview {
                paths: shape.outline(),
                old: Vec::new(),
                lines: before.trace_lines(parts),
                smoothed: 0.0,
                difference: 0.0,
            });
        }
        let mut after = before.clone();
        after.apply(command.clone(), &mut self.ids.clone())?;
        let lines = match command {
            Command::SlashSpread {
                piece,
                lines,
                count,
                across,
                flip,
                ..
            } if lines.is_empty() => (self.piece(*piece))
                .map(|p| p.even_lines(*count, *across, *flip))
                .unwrap_or_default()
                .into_iter()
                .flat_map(|(_, line)| line)
                .collect(),
            Command::SlashSpread { lines, .. } => lines.clone(),
            _ => Vec::new(),
        };
        let changed = |a: &Project, b: &Project| {
            (a.pieces.iter())
                .filter(|p| !b.pieces.iter().any(|other| Arc::ptr_eq(other, p)))
                .map(|p| p.full_path())
                .collect()
        };
        let was = before.seam_snapshots();
        let difference = (after.seam_snapshots().iter())
            .filter(|s| {
                was.iter()
                    .all(|w| w.id != s.id || (s.difference - w.difference).abs() > 0.5)
            })
            .map(|s| s.difference)
            .fold(0.0, f64::max);
        Ok(Preview {
            paths: changed(&after, before),
            old: changed(before, &after),
            lines,
            smoothed: after.smoothed,
            difference,
        })
    }
}

/// The darts of a princess seam aim at one place: no farther from either apex than this, mm.
const APEXES_APART: f64 = 80.0;

impl Renames {
    fn apply(&self, span: &mut EdgeSpan) {
        span.from = rename(&self.from, span.from);
        span.to = rename(&self.to, span.to);
    }
}

impl Project {
    /// Puts `piece`, opened from the piece of the same ID, in its place: its place on the
    /// avatar, its seams, trims and logos follow.
    fn put_opened(
        &mut self,
        mut piece: Piece,
        opened: &Opened,
        renames: &Renames,
    ) -> Result<(), CommandError> {
        let id = piece.id();
        let index = self.index_of(id)?;
        let old = Arc::clone(&self.pieces[index]);
        let center = piece.center();
        keep_place(&mut piece, old.center(), center);
        self.for_spans(id, &mut |span| renames.apply(span));
        for (i, at) in self.logo_places(index) {
            let (at, turn) = opened.place(at);
            self.turn_logo(i, turn);
            self.put_logo(i, &piece, at);
        }
        self.pieces[index] = Arc::new(piece);
        Ok(())
    }

    /// Calls `change` for each side of a seam and each place of a trim on `piece`.
    fn for_spans(&mut self, piece: PieceId, change: &mut dyn FnMut(&mut EdgeSpan)) {
        let mut one = |span: &mut EdgeSpan| {
            if span.piece == piece {
                change(span);
            }
        };
        for seam in &mut self.seams {
            one(&mut seam.a);
            one(&mut seam.b);
        }
        for trim in &mut self.trims {
            trim.places.iter_mut().for_each(&mut one);
        }
    }

    pub(super) fn move_dart(
        &mut self,
        piece: PieceId,
        dart: DartId,
        at: f64,
        share: f64,
        ids: &mut IdSource,
    ) -> Result<(), CommandError> {
        let mut shape = (*self.pieces[self.index_of(piece)?]).clone();
        let to = shape
            .outline_point_at(at, ids)
            .map_err(|error| match error {
                CommandError::CutDartOrPleat => CommandError::DartPlace,
                other => other,
            })?;
        let (opened, _) = shape.move_dart(dart, to, share, ids)?;
        self.put_opened(shape, &opened, &opened.renames)
    }

    /// Spreads the piece along `lines` (two points for each) by `amounts` (one for all, or one for
    /// each line).
    pub(super) fn slash_spread(
        &mut self,
        piece: PieceId,
        lines: &[Point],
        amounts: &[f64],
        parallel: bool,
        smooth: bool,
        ids: &mut IdSource,
    ) -> Result<(), CommandError> {
        let mut shape = (*self.pieces[self.index_of(piece)?]).clone();
        let count = lines.len() / 2;
        if count == 0
            || !lines.len().is_multiple_of(2)
            || !(amounts.len() == 1 || amounts.len() == count)
        {
            return Err(CommandError::SlashLines);
        }
        let old: Vec<PointId> = shape.outline().iter().map(|s| s.start).collect();
        let mut cuts = Vec::with_capacity(count);
        for (i, line) in lines.chunks_exact(2).enumerate() {
            let closed = shape.line_end(line[0], ids)?;
            let open = shape.line_end(line[1], ids)?;
            cuts.push((closed, open, amounts[i.min(amounts.len() - 1)]));
        }
        let inserted: Vec<PointId> = (shape.outline().iter().map(|s| s.start))
            .filter(|p| !old.contains(p))
            .collect();
        let opened = shape.spread(&cuts, &inserted, parallel, smooth, ids)?;
        self.smoothed = opened.smoothed;
        self.put_opened(shape, &opened, &opened.renames)
    }

    pub(super) fn princess_seam(
        &mut self,
        id: PieceId,
        at: f64,
        side_name: Option<&str>,
        ids: &mut IdSource,
    ) -> Result<(), CommandError> {
        let mut shape = (*self.pieces[self.index_of(id)?]).clone();
        // The waist dart points up; the other one is the bust dart.
        let (mut bust, mut waist) = (None, None);
        for (dart, d) in shape.dart_shapes() {
            let (dx, dy) = (d.apex.x - d.middle.x, d.apex.y - d.middle.y);
            let slot = if -dy > dx.abs() {
                &mut waist
            } else {
                &mut bust
            };
            if slot.replace((*dart, d.middle, d.apex)).is_some() {
                return Err(CommandError::PrincessDarts);
            }
        }
        // A lone dart that points down is the waist dart of a skirt, not a bust dart.
        if waist.is_none() && bust.is_some_and(|(_, m, a)| a.y - m.y > (a.x - m.x).abs()) {
            return Err(CommandError::PrincessNoDart);
        }
        // The bust point: where the middle lines of the darts cross.
        let apex = match (bust, waist) {
            (None, None) => return Err(CommandError::PrincessNoDart),
            (Some((_, _, a)), None) | (None, Some((_, _, a))) => a,
            (Some((_, m, a)), Some((_, n, b))) => {
                let (u, v) = (
                    Point::new(a.x - m.x, a.y - m.y),
                    Point::new(b.x - n.x, b.y - n.y),
                );
                let cross = u.x * v.y - u.y * v.x;
                let lengths = u.x.hypot(u.y) * v.x.hypot(v.y);
                let point = if cross.abs() > 1e-3 * lengths {
                    let t = ((n.x - m.x) * v.y - (n.y - m.y) * v.x) / cross;
                    Point::new(m.x + u.x * t, m.y + u.y * t)
                } else {
                    // Darts in one line: between their apexes. Side by side: no bust point.
                    let beside = (b.x - m.x) * u.y - (b.y - m.y) * u.x;
                    if beside.abs() > u.x.hypot(u.y) {
                        return Err(CommandError::PrincessDarts);
                    }
                    a.lerp(b, 0.5)
                };
                if !(point.distance(a) < APEXES_APART && point.distance(b) < APEXES_APART) {
                    return Err(CommandError::PrincessDarts);
                }
                point
            }
        };
        // The bust dart goes to the shoulder or the armhole, about the bust point. Without one,
        // the seam starts there with no dart (a dart of no width).
        // A start in the mouth of the bust dart: the dart is where the seam starts already.
        let there = bust.is_some_and(|(dart, ..)| {
            let [start, _, end] = dart.points().map(|p| shape.point(p));
            let place = |p: Option<Point>| p.map_or(0.0, |p| shape.outline_distance(p));
            (place(start) - 6.0..=place(end) + 6.0).contains(&at)
        });
        let top = match bust {
            Some((dart, ..)) if there => dart.points()[0],
            _ => shape
                .outline_point_at(at, ids)
                .map_err(|error| match error {
                    CommandError::CutDartOrPleat => CommandError::PrincessPlace,
                    other => other,
                })?,
        };
        if shape.point(top).is_none_or(|p| p.y > apex.y - 10.0) {
            return Err(CommandError::PrincessPlace);
        }
        let upper = match bust {
            Some((dart, ..)) if there => {
                shape.set_point(dart.points()[1], apex);
                dart
            }
            Some((dart, ..)) => {
                shape.set_point(dart.points()[1], apex);
                let (opened, new) = shape.move_dart(dart.id(), top, 1.0, ids)?;
                self.put_opened(shape, &opened, &opened.renames)?;
                // With its new place on the avatar.
                shape = (*self.pieces[self.index_of(id)?]).clone();
                *shape.dart(new).expect("the new dart")
            }
            None => shape.flat_dart(top, apex, ids)?,
        };
        let lower = match waist {
            Some((dart, ..)) => {
                shape.set_point(dart.points()[1], apex);
                dart
            }
            None => {
                let below = shape.below(apex).ok_or(CommandError::PrincessPlace)?;
                let end = shape.line_end(below, ids)?;
                shape.flat_dart(end, apex, ids)?
            }
        };
        let index = self.index_of(id)?;
        self.pieces[index] = Arc::new(shape.clone());
        let folded = shape.fold().is_some();
        let touches = |s: &Seam| s.a.piece == id || s.b.piece == id;
        let [p, q] = [upper.start(), lower.start()];
        // The seams over the two ends of the new seam are two seams each.
        self.split_seams(id, [p, q], ids)?;
        self.split_trims(id, [p, q], ids);
        // A seam of the piece with itself got a point on it.
        let shape = (*self.pieces[self.index_of(id)?]).clone();
        // What the fold sews by itself is written out, for the side part that loses the fold.
        let mut written: Vec<SeamId> = Vec::new();
        if folded {
            for seam in self.mirror_seams().into_iter().filter(|s| touches(s)) {
                let seam = Seam {
                    id: ids.seam(),
                    number: self.next_seam_number(),
                    ..seam
                };
                written.push(seam.id);
                self.designs_of(id).for_each(|d| d.seams.push(seam.id));
                self.seams.push(seam);
            }
        }
        // A side that is sewn from a dart starts after it, and one to a dart ends before it.
        self.for_spans(id, &mut |span| {
            for dart in [upper, lower] {
                let [start, apex, end] = dart.points();
                if span.from == start || span.from == apex {
                    span.from = end;
                }
                if span.to == end || span.to == apex {
                    span.to = start;
                }
            }
        });

        // The two parts: the outline from one dart to the other, closed by a leg.
        let one = shape.part(upper.end(), lower.end());
        let other = shape.part(lower.end(), upper.end());
        let area = |p: &Piece| p.path().signed_area().abs();
        let one_is_side = if folded {
            one.fold().is_none()
        } else {
            area(&one) < area(&other)
        };
        let (mut center, mut side) = if one_is_side {
            (other, one)
        } else {
            (one, other)
        };
        // The new edge of each part: over the bust point, with a notch there.
        let edge = |part: &mut Piece, ids: &mut IdSource| -> Result<EdgeSpan, CommandError> {
            let own = part.point(upper.apex()).is_some();
            let (from, to) = if own { (upper, lower) } else { (lower, upper) };
            part.smooth_at(&[from.apex()]);
            part.add_notch(ids.notch(), from.start(), 1.0)?;
            Ok(EdgeSpan::new(id, from.start(), to.end()))
        };
        let a = edge(&mut center, ids)?;
        let mut b = edge(&mut side, ids)?;
        let new_id = ids.piece();
        side.set_id(new_id);
        b.piece = new_id;
        center.check_opened()?;
        side.check_opened()?;
        if side.fold().is_some()
            || center.internal_lines().len() + side.internal_lines().len()
                != shape.internal_lines().len()
        {
            return Err(CommandError::LineInTheWay);
        }

        let old_center = shape.center();
        for part in [&mut center, &mut side] {
            let now = part.center();
            keep_place(part, old_center, now);
        }
        // The side part is drawn beside the center, away from it.
        let (c, s) = (center.full_path().bounds(), side.full_path().bounds());
        let gap = CUT_GAP + 2.0 * center.allowance().width();
        let aside = if s.center().x >= c.center().x {
            c.max.x + gap - s.min.x
        } else {
            c.min.x - gap - s.max.x
        };
        let given: String = (side_name.unwrap_or_default().trim().chars())
            .take(crate::error::MAX_NAME_LENGTH - 8)
            .collect();
        side.set_name(if given.is_empty() {
            self.next_copy_name(center.name())
        } else if self.pieces.iter().any(|p| p.name() == given) {
            self.next_copy_name(&given)
        } else {
            given
        });
        let index = self.index_of(id)?;
        for (i, at) in self.logo_places(index) {
            let to_side = side.full_path().contains(at, 0.01);
            self.put_logo(i, if to_side { &side } else { &center }, at);
        }
        side.move_by(Motion::shift(Point::new(aside, 0.0)));

        // With the points of the inner lines that the side has (v2 ticket 26).
        let moved: Vec<PointId> = (side.outline().iter().map(|s| s.start))
            .chain((side.internal_lines().iter()).flat_map(|l| l.points().iter().copied()))
            .collect();
        self.for_spans(id, &mut |span| {
            if moved.contains(&span.from) && !span.mirrored {
                span.piece = new_id;
            }
        });
        let index = self.index_of(id)?;
        self.pieces[index] = Arc::new(center);
        self.pieces.insert(index + 1, Arc::new(side));
        let toward = Point::new(aside.signum(), 0.0);
        let more = self.free_offset(new_id, toward);
        Arc::make_mut(&mut self.pieces[index + 1]).move_by(Motion::shift(more));
        self.copy_looks(id, new_id);
        self.add_design_piece(id, new_id);
        let seam = Seam {
            id: ids.seam(),
            number: self.next_seam_number(),
            a,
            b,
            reversed: false,
            ease: None,
            fold: 0.0,
        };
        self.designs_of(id).for_each(|d| d.seams.push(seam.id));
        self.seams.push(seam.clone());
        if !folded {
            return Ok(());
        }

        // The other side of the body: the mirror image of the side part, sewn to the mirrored
        // half of the center and of what else is on the fold.
        let mirror = Seam {
            id: ids.seam(),
            number: self.next_seam_number(),
            a: EdgeSpan {
                mirrored: true,
                ..seam.a
            },
            b: EdgeSpan {
                mirrored: true,
                ..EdgeSpan::new(id, b.from, b.to)
            },
            ..seam
        };
        self.designs_of(id).for_each(|d| d.seams.push(mirror.id));
        self.seams.push(mirror);
        // Drawn beside the side part.
        let beside = self
            .piece(new_id)
            .map_or(0.0, |p| p.path().bounds().width())
            + gap;
        let copies = self.copy_pieces(&[new_id], Point::new(aside.signum() * beside, 0.0), ids);
        let twin = copies.pieces[&new_id];
        let points = copies.points;
        // The princess seam's mirror still names the old piece for its side.
        for piece in [id, new_id] {
            self.for_spans(piece, &mut |span| {
                if span.mirrored && moved.contains(&span.from) {
                    span.piece = twin;
                    span.from = points[&span.from];
                    span.to = points[&span.to];
                    span.mirrored = false;
                }
            });
        }
        self.mirror_pieces(&[twin], MirrorAxis::Horizontal)?;
        let name = self.next_copy_name(self.pieces[self.index_of(new_id)?].name());
        let index = self.index_of(twin)?;
        Arc::make_mut(&mut self.pieces[index]).set_name(name);
        let more = self.free_offset(twin, toward);
        Arc::make_mut(&mut self.pieces[index]).move_by(Motion::shift(more));
        self.copy_looks(new_id, twin);
        self.add_design_piece(id, twin);
        // What the fold sews by itself again is not written out.
        let on_fold = |p: PieceId| self.piece(p).is_some_and(|p| p.fold().is_some());
        let again: Vec<SeamId> = (self.seams.iter())
            .filter(|s| written.contains(&s.id) && on_fold(s.a.piece) && on_fold(s.b.piece))
            .map(|s| s.id)
            .collect();
        self.seams.retain(|s| !again.contains(&s.id));
        Ok(())
    }
}

impl Project {
    /// `piece` is in the designs that `of` is in.
    fn add_design_piece(&mut self, of: PieceId, piece: PieceId) {
        for design in self.designs_of(of) {
            let entry = crate::design::DesignPiece { piece, key: None };
            design.pieces.push(entry);
        }
    }
}

impl Piece {
    /// The outline place straight below `from`.
    fn below(&self, from: Point) -> Option<Point> {
        let mut path: Vec<Point> = Vec::new();
        self.path().flatten(0.05, |p| path.push(p));
        let n = path.len();
        (0..n)
            .filter_map(|i| {
                let (a, b) = (path[i], path[(i + 1) % n]);
                ((a.x > from.x) != (b.x > from.x))
                    .then(|| a.y + (from.x - a.x) / (b.x - a.x) * (b.y - a.y))
            })
            .filter(|&y| y > from.y)
            .min_by(f64::total_cmp)
            .map(|y| Point::new(from.x, y))
    }
}
