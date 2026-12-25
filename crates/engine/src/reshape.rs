//! Cut, join, duplicate, rotate and mirror pieces (v2 ticket 28). The geometry is in
//! `piece/cut.rs`, `piece/join.rs` and `piece/motion.rs`; here is what else belongs to a piece:
//! its seams, trims, logos, colorways, design and place on the avatar go with it.
//!
//! - **Cut** ([`Command::CutPiece`], [`Command::CutAlongLine`]): the line goes from edge to edge.
//!   The larger part keeps the piece's ID and name; the other gets the next free name ("Back 2")
//!   and is drawn a little away. A new seam sews the two edges, with a notch on each at the
//!   middle. A seam or a trim that the line crosses becomes two, and the other side of a seam
//!   gets a point at the matching place.
//! - **Join** ([`Command::JoinSeam`]): the two pieces of a seam become one, if the two edges fit
//!   within [`JOIN_TOLERANCE`](crate::JOIN_TOLERANCE). The larger piece stays (its ID, name, fabric, print, grain,
//!   layer and place); the smaller one moves to it. What a cut split is one again.
//! - **Duplicate, rotate, mirror**: a rotation or a mirror turns the paper: the grain turns with
//!   it. A mirrored piece is the opposite piece with its right side still up, so a fold keeps the
//!   side that it folds to.
//!
//! A part of a piece stays where it was on the avatar (its placement is shifted by what the
//! middle of its outline moved). Each command takes a design that has the piece off its template.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use toile_avatar::arrange;

use crate::command::Command;
use crate::error::CommandError;
use crate::geometry::{Path, Point};
use crate::id::{IdSource, InternalLineId, PieceId, PointId, SeamId};
use crate::piece::{Motion, Piece, SegmentAt, VERTEX_SNAP};
use crate::placement::{MAX_SHIFT_MM, Placement, normalize_rotation};
use crate::project::Project;
use crate::seam::{EdgeSpan, Seam, SeamEase};

use crate::trim::{ButtonRow, Trim, TrimSpec, ZIP_LENGTH_RANGE, edge_line};

/// Which way [`Command::MirrorPieces`] turns a piece over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MirrorAxis {
    /// Left and right change places.
    Horizontal,
    /// Top and bottom change places.
    Vertical,
}

/// The two pieces and the seam of a cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cut {
    pub(crate) kept: PieceId,
    pub(crate) new: PieceId,
    pub(crate) seam: SeamId,
}

/// The pattern space between the two pieces after a cut, over their seam allowances, mm.
const CUT_GAP: f64 = 20.0;
/// A shorter cut gets no notches, mm.
const NOTCHED_CUT: f64 = 20.0;

impl Project {
    pub(crate) fn apply_reshape(
        &mut self,
        command: Command,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::CutPiece { piece, points } => {
                if points.len() < 2 || points.iter().any(|p| !p.is_finite()) {
                    return Err(CommandError::CutNotAcross);
                }
                // On a piece on the fold the line may be drawn over both halves.
                let points = self.pieces[self.index_of(piece)?]
                    .folded_cut(&points)
                    .points;
                if points.len() < 2 {
                    return Err(CommandError::CutNotAcross);
                }
                let path = Path {
                    start: points[0],
                    segments: points[1..]
                        .iter()
                        .map(|&to| crate::geometry::Segment::Line { to })
                        .collect(),
                    closed: false,
                };
                self.cut_piece(piece, &path, ids)?;
                Ok(Some("undo.cutPiece"))
            }
            Command::CutAlongLine { line } => {
                let (piece, path) = self.cut_line(line)?;
                self.cut_piece(piece, &path, ids)?;
                Ok(Some("undo.cutPiece"))
            }
            Command::JoinSeam { seam } => {
                self.join_seam(seam)?;
                Ok(Some("undo.joinPieces"))
            }
            Command::DuplicatePieces { pieces } => self.duplicate_pieces(&pieces, ids),
            Command::RotatePieces { pieces, angle } => self.rotate_pieces(&pieces, angle),
            Command::MirrorPieces { pieces, axis } => self.mirror_pieces(&pieces, axis),
            other => unreachable!("not a command of pieces: {other:?}"),
        }
    }

    /// The piece of an inner line and the line as a path. A fold line is not cut along: a seam
    /// does not keep its angle.
    fn cut_line(&self, line: InternalLineId) -> Result<(PieceId, Path), CommandError> {
        let (piece, found) = self
            .pieces
            .iter()
            .find_map(|p| Some((p, p.internal_line(line)?)))
            .ok_or(CommandError::InternalLineNotFound(line))?;
        if found.fold_angle() != 0.0 {
            return Err(CommandError::CutFoldLine);
        }
        Ok((piece.id(), piece.line_path(found)))
    }

    /// Cuts a piece in two along `path`, which goes from edge to edge.
    pub(crate) fn cut_piece(
        &mut self,
        id: PieceId,
        path: &Path,
        ids: &mut IdSource,
    ) -> Result<Cut, CommandError> {
        let index = self.index_of(id)?;
        let old = Arc::clone(&self.pieces[index]);
        let mut pointed = (*old).clone();
        let prepared = pointed.prepare_cut(path, ids)?;
        self.pieces[index] = Arc::new(pointed);
        let ends = [prepared.p, prepared.q];
        self.split_seams(id, ends, ids)?;
        self.split_trims(id, ends, ids);
        let new_id = ids.piece();
        let split = self.pieces[index].split(&prepared, new_id, ids)?;
        let (mut kept, mut new) = (split.kept, split.new);
        // The name: the next free one.
        new.set_name(self.next_copy_name(old.name()));

        // Where each part is on the avatar, before the new one moves aside.
        let center = old.center();
        for part in [&mut kept, &mut new] {
            let now = part.center();
            keep_place(part, center, now);
        }

        let aside = aside(&kept, &new, path);
        new.move_by(Motion::shift(aside));

        // The seams and trims of the piece that are on the new part now.
        let moved = |span: &mut EdgeSpan| {
            if span.piece == id && split.moved.contains(&span.from) {
                let new_point = |p: PointId| split.renamed.get(&p).copied().unwrap_or(p);
                *span = EdgeSpan {
                    piece: new_id,
                    from: new_point(span.from),
                    to: new_point(span.to),
                    mirrored: span.mirrored,
                };
            }
        };
        for seam in &mut self.seams {
            moved(&mut seam.a);
            moved(&mut seam.b);
        }
        for trim in &mut self.trims {
            trim.places.iter_mut().for_each(moved);
        }

        // Logos go to the part that has their middle.
        let centers: Vec<(usize, Point)> = self
            .logos
            .iter()
            .enumerate()
            .filter(|(_, l)| l.piece == id)
            .map(|(i, l)| (i, l.center(&old)))
            .collect();
        for (i, at) in centers {
            let to_new = new
                .full_path()
                .contains(Point::new(at.x + aside.x, at.y + aside.y), 0.01)
                && !kept.full_path().contains(at, 0.01);
            let (piece, at) = if to_new {
                (&new, Point::new(at.x + aside.x, at.y + aside.y))
            } else {
                (&kept, at)
            };
            self.put_logo(i, piece, at);
        }

        // The new seam and its notches.
        let a = EdgeSpan::new(id, split.kept_edge.0, split.kept_edge.1);
        let b = EdgeSpan::new(new_id, split.new_edge.0, split.new_edge.1);
        let length: f64 = path
            .segments_from()
            .take(path.segments.len())
            .map(|(from, s)| s.length(from))
            .sum();
        if length > NOTCHED_CUT {
            kept.add_notch(ids.notch(), split.kept_middle.0, split.kept_middle.1)?;
            new.add_notch(ids.notch(), split.new_middle.0, split.new_middle.1)?;
        }
        let seam = Seam {
            id: ids.seam(),
            number: self.next_seam_number(),
            a,
            b,
            reversed: false,
            ease: None,
        };
        let seam_id = seam.id;
        self.seams.push(seam);

        self.pieces[index] = Arc::new(kept);
        self.pieces.insert(index + 1, Arc::new(new));
        self.copy_looks(id, new_id);
        for design in &mut self.designs {
            if design.pieces.iter().any(|p| p.piece == id) {
                design.pieces.push(crate::design::DesignPiece {
                    piece: new_id,
                    key: None,
                });
                design.seams.push(seam_id);
                design.detached |= design.recipe.is_some();
            }
        }
        Ok(Cut {
            kept: id,
            new: new_id,
            seam: seam_id,
        })
    }

    /// Splits each seam that has a side over an end of the cut line, both sides at the same
    /// fraction of their sewn lengths.
    fn split_seams(
        &mut self,
        piece: PieceId,
        ends: [PointId; 2],
        ids: &mut IdSource,
    ) -> Result<(), CommandError> {
        for s in 0..self.seams.len() {
            let seam = self.seams[s].clone();
            let (la, lb) = (self.sewn_length(&seam.a), self.sewn_length(&seam.b));
            // The fractions of the seam (from the start of side A) where an end is inside a side.
            let mut at: Vec<f64> = Vec::new();
            for (span, turn) in [(seam.a, false), (seam.b, !seam.reversed)] {
                if span.piece != piece {
                    continue;
                }
                for end in ends {
                    if let Some(f) = self.fraction_of(&span, end) {
                        at.push(if turn { 1.0 - f } else { f });
                    }
                }
            }
            let near = VERTEX_SNAP / la.max(lb).max(1.0);
            at.retain(|&f| f > near && f < 1.0 - near);
            at.sort_by(f64::total_cmp);
            at.dedup_by(|a, b| *a - *b < near);
            if at.is_empty() {
                continue;
            }
            // The points of both sides, from the start of the seam to its end.
            let mut on_a = vec![seam.a.from];
            let (first, last) = if seam.reversed {
                (seam.b.from, seam.b.to)
            } else {
                (seam.b.to, seam.b.from)
            };
            let mut on_b = vec![first];
            for &f in &at {
                on_a.push(self.point_at_fraction(&seam.a, f, ids)?);
                let along = if seam.reversed { f } else { 1.0 - f };
                on_b.push(self.point_at_fraction(&seam.b, along, ids)?);
            }
            on_a.push(seam.a.to);
            on_b.push(last);
            let mut bounds = vec![0.0];
            bounds.extend(&at);
            bounds.push(1.0);
            for i in 0..bounds.len() - 1 {
                let share = bounds[i + 1] - bounds[i];
                let part = Seam {
                    a: EdgeSpan {
                        from: on_a[i],
                        to: on_a[i + 1],
                        ..seam.a
                    },
                    b: EdgeSpan {
                        from: on_b[if seam.reversed { i } else { i + 1 }],
                        to: on_b[if seam.reversed { i + 1 } else { i }],
                        ..seam.b
                    },
                    ease: seam.ease.map(|e| SeamEase {
                        min: e.min * share,
                        max: e.max * share,
                    }),
                    ..seam.clone()
                };
                if i == 0 {
                    self.seams[s] = part;
                } else {
                    let part = Seam {
                        id: ids.seam(),
                        number: self.next_seam_number(),
                        ..part
                    };
                    for design in &mut self.designs {
                        if design.seams.contains(&seam.id) {
                            design.seams.push(part.id);
                        }
                    }
                    self.seams.push(part);
                }
            }
        }
        Ok(())
    }

    /// The segments of a side that are sewn, with their lengths.
    fn sewn_segments(&self, span: &EdgeSpan) -> Vec<(PointId, f64)> {
        let Some(piece) = self.piece(span.piece) else {
            return Vec::new();
        };
        let taken = piece.taken_in();
        piece.span(span.from, span.to).map_or_else(Vec::new, |g| {
            g.segments
                .iter()
                .zip(&g.lengths)
                .filter(|(s, _)| !taken.contains(s.0))
                .map(|(s, &length)| (s.0, length))
                .collect()
        })
    }

    fn sewn_length(&self, span: &EdgeSpan) -> f64 {
        self.sewn_segments(span).iter().map(|s| s.1).sum()
    }

    /// The fraction of the sewn length of `span` at the outline point `at`, if it is inside it.
    fn fraction_of(&self, span: &EdgeSpan, at: PointId) -> Option<f64> {
        let piece = self.piece(span.piece)?;
        let inside = piece.span_segments(span.from, span.to)?;
        let k = inside.iter().position(|&s| s == at).filter(|&k| k > 0)?;
        let before: f64 = self
            .sewn_segments(span)
            .iter()
            .filter(|(s, _)| inside[..k].contains(s))
            .map(|s| s.1)
            .sum();
        Some(before / self.sewn_length(span).max(f64::EPSILON))
    }

    /// The outline point at the fraction `f` of the sewn length of `span`, made if there is none
    /// near.
    fn point_at_fraction(
        &mut self,
        span: &EdgeSpan,
        f: f64,
        ids: &mut IdSource,
    ) -> Result<PointId, CommandError> {
        let segments = self.sewn_segments(span);
        let mut rest = f * segments.iter().map(|s| s.1).sum::<f64>();
        let index = self.index_of(span.piece)?;
        for &(start, length) in &segments {
            if rest > length + VERTEX_SNAP {
                rest -= length;
                continue;
            }
            let piece = &self.pieces[index];
            let end = piece.segment_end(start).ok_or(CommandError::SpanNotValid)?;
            if rest <= VERTEX_SNAP {
                return Ok(start);
            }
            if rest >= length - VERTEX_SNAP {
                return Ok(end);
            }
            let (from, segment) = piece.segment(start).ok_or(CommandError::SpanNotValid)?;
            let t = segment.t_at_length(from, rest);
            let id = ids.point();
            let at = piece.locate_segment(start).unwrap_or(SegmentAt::Outline(0));
            Arc::make_mut(&mut self.pieces[index]).insert_point(at, t, id)?;
            return Ok(id);
        }
        Err(CommandError::SpanNotValid)
    }

    /// Splits each trim on an edge that an end of the cut line is on. Buttons stay where they
    /// are; a zip that goes over the cut becomes two zips.
    fn split_trims(&mut self, piece: PieceId, ends: [PointId; 2], ids: &mut IdSource) {
        let Some(shape) = self.piece(piece).cloned() else {
            return;
        };
        let mut out: Vec<Trim> = Vec::with_capacity(self.trims.len());
        for trim in std::mem::take(&mut self.trims) {
            let inside = |span: &EdgeSpan| -> Vec<PointId> {
                if span.piece != piece {
                    return Vec::new();
                }
                let segments = shape.span_segments(span.from, span.to).unwrap_or_default();
                segments
                    .into_iter()
                    .skip(1)
                    .filter(|s| ends.contains(s))
                    .collect()
            };
            if trim.places.iter().all(|p| inside(p).is_empty()) {
                out.push(trim);
                continue;
            }
            let parts = |span: &EdgeSpan| -> Vec<EdgeSpan> {
                let mut points = vec![span.from];
                points.extend(inside(span));
                points.push(span.to);
                points
                    .windows(2)
                    .map(|w| EdgeSpan {
                        from: w[0],
                        to: w[1],
                        ..*span
                    })
                    .collect()
            };
            if let TrimSpec::Topstitch { .. } = trim.spec {
                let places = trim.places.iter().flat_map(parts).collect();
                out.push(Trim { places, ..trim });
                continue;
            }
            // Buttons and zips are measured along an edge: each part has its own.
            let mut whole: Vec<EdgeSpan> = Vec::new();
            let mut own: Vec<Trim> = Vec::new();
            for place in &trim.places {
                if inside(place).is_empty() {
                    whole.push(*place);
                    continue;
                }
                for (part, spec) in split_spec(&shape, place, &parts(place), trim.spec) {
                    own.push(Trim {
                        places: vec![part],
                        spec,
                        ..trim.clone()
                    });
                }
            }
            if !whole.is_empty() {
                own.insert(
                    0,
                    Trim {
                        places: whole,
                        ..trim.clone()
                    },
                );
            }
            for (i, mut part) in own.into_iter().enumerate() {
                if i > 0 {
                    part.id = ids.trim();
                    part.key = None;
                }
                out.push(part);
            }
        }
        self.trims = out;
    }

    /// Puts the logo `index` on `piece` with its middle at `at`.
    fn put_logo(&mut self, index: usize, piece: &Piece, at: Point) {
        let bounds = piece.full_path().bounds();
        let logo = &mut self.logos[index];
        logo.piece = piece.id();
        logo.x = at.x - (bounds.min.x + bounds.max.x) / 2.0;
        logo.y = at.y - bounds.min.y;
    }

    /// Gives the piece `new` the fabric and print of `old` in every colorway.
    fn copy_looks(&mut self, old: PieceId, new: PieceId) {
        let all =
            std::iter::once(&mut self.looks).chain(self.designs.iter_mut().map(|d| &mut d.looks));
        for looks in all {
            for colorway in &mut looks.list {
                if let Some(mut entry) = colorway.pieces.iter().find(|e| e.piece == old).copied() {
                    entry.piece = new;
                    colorway.pieces.push(entry);
                }
            }
        }
    }

    /// "Back 2" for a part or a copy of "Back"; "Piece 2" for one of "Piece 1".
    fn next_copy_name(&self, name: &str) -> String {
        let base = match name.rsplit_once(' ') {
            Some((base, n)) if n.parse::<u32>().is_ok() && !base.is_empty() => base,
            _ => name,
        };
        let base: String = base
            .chars()
            .take(crate::error::MAX_NAME_LENGTH - 8)
            .collect();
        (2..)
            .map(|n| format!("{base} {n}"))
            .find(|candidate| self.pieces.iter().all(|p| p.name() != candidate))
            .expect("a free name")
    }

    /// Joins the two pieces of a seam into one. Returns the piece.
    pub(crate) fn join_seam(&mut self, id: SeamId) -> Result<PieceId, CommandError> {
        let mut seam = self
            .seams
            .iter()
            .find(|s| s.id == id)
            .cloned()
            .ok_or(CommandError::SeamNotFound(id))?;
        if seam.a.mirrored != seam.b.mirrored {
            return Err(CommandError::JoinFold);
        }
        seam.a.mirrored = false;
        seam.b.mirrored = false;
        if seam.a.piece == seam.b.piece {
            return Err(CommandError::JoinSamePiece);
        }
        // Edges that run the same way have both pieces on the same side.
        if seam.reversed {
            return Err(CommandError::JoinOverlap);
        }
        let area = |p: PieceId| {
            self.piece(p)
                .map_or(0.0, |p| p.full_path().signed_area().abs())
        };
        if area(seam.b.piece) > area(seam.a.piece) {
            std::mem::swap(&mut seam.a, &mut seam.b);
        }
        let (a, b) = (seam.a, seam.b);
        let first = Arc::clone(&self.pieces[self.index_of(a.piece)?]);
        let second = Arc::clone(&self.pieces[self.index_of(b.piece)?]);
        let joined = first.join(&a, &second, &b)?;
        let mut piece = joined.piece;

        // Seams and trims on an edge that is gone go with it; the others go to the piece.
        let gone = |span: &EdgeSpan| {
            [&first, &second].iter().any(|p| {
                p.id() == span.piece
                    && p.span_segments(span.from, span.to)
                        .is_some_and(|s| s.iter().any(|s| joined.removed.contains(s)))
            })
        };
        self.seams
            .retain(|s| s.id != id && !gone(&s.a) && !gone(&s.b));
        for trim in &mut self.trims {
            trim.places.retain(|p| !gone(p));
        }
        self.trims.retain(|t| !t.places.is_empty());
        let renamed: BTreeMap<PointId, PointId> = joined.junctions.into();
        let to_piece = |span: &mut EdgeSpan| {
            if span.piece == b.piece {
                let point = |p: PointId| renamed.get(&p).copied().unwrap_or(p);
                span.piece = a.piece;
                span.from = point(span.from);
                span.to = point(span.to);
            }
        };
        for seam in &mut self.seams {
            to_piece(&mut seam.a);
            to_piece(&mut seam.b);
        }
        for trim in &mut self.trims {
            trim.places.iter_mut().for_each(to_piece);
        }

        // The place on the avatar stays.
        if first.placement().is_some() {
            let now = piece.center();
            keep_place(&mut piece, first.center(), now);
        } else if let Some(placement) = second.placement() {
            let mut placement = placement.clone();
            let turn = if placement.flip { -1.0 } else { 1.0 };
            placement.rotation =
                normalize_rotation(placement.rotation + turn * joined.motion.degrees);
            let back = joined.motion.back(piece.center());
            shift_placement(
                &mut placement,
                second.placement().unwrap(),
                second.center(),
                back,
            );
            piece.set_placement(Some(placement));
        }

        // Logos keep their places on the cloth.
        let logos: Vec<(usize, Point, f64)> = self
            .logos
            .iter()
            .enumerate()
            .filter_map(|(i, l)| {
                if l.piece == a.piece {
                    Some((i, l.center(&first), 0.0))
                } else if l.piece == b.piece {
                    Some((
                        i,
                        joined.motion.point(l.center(&second)),
                        joined.motion.degrees,
                    ))
                } else {
                    None
                }
            })
            .collect();
        for (i, at, turn) in logos {
            self.turn_logo(i, turn);
            self.put_logo(i, &piece, at);
        }

        for design in &mut self.designs {
            if design
                .pieces
                .iter()
                .any(|p| p.piece == a.piece || p.piece == b.piece)
            {
                design.detached |= design.recipe.is_some();
            }
        }
        let seam_path = first
            .span(a.from, a.to)
            .map(|s| s.path())
            .unwrap_or_else(|| first.path());
        while piece.rejoin_lines(|p| seam_path.distance_to(p, 0.01) <= 0.1) {}
        let index = self.index_of(a.piece)?;
        self.pieces[index] = Arc::new(piece);
        let index = self.index_of(b.piece)?;
        self.pieces.remove(index);
        for (_, junction) in joined.junctions {
            self.make_whole(a.piece, junction);
        }
        Ok(a.piece)
    }

    /// The seam sides that end at the point `at` of `piece`: the seam's index, and true for side
    /// B.
    fn sides_at(&self, piece: PieceId, at: PointId) -> Vec<(usize, bool)> {
        self.seams
            .iter()
            .enumerate()
            .flat_map(|(i, s)| [(i, false, s.a), (i, true, s.b)])
            .filter(|(.., span)| span.piece == piece && (span.from == at || span.to == at))
            .map(|(i, b, _)| (i, b))
            .collect()
    }

    /// Takes out the point `at` that a cut put in: the two segments beside it are one again, and
    /// so are the two parts of a seam or of a row of topstitch that met there (with the point
    /// that matches it on the other side). Nothing changes if that is not exact.
    fn make_whole(&mut self, piece: PieceId, at: PointId) {
        // Each half of a piece on a fold has its own seams that meet there: none, or two.
        let sides = self.sides_at(piece, at);
        let mut merged: Vec<MergedSeam> = Vec::new();
        for half in [false, true] {
            let here: Vec<(usize, bool)> = sides
                .iter()
                .copied()
                .filter(|&(i, b)| self.side(i, b).mirrored == half)
                .collect();
            match here[..] {
                [] => {}
                [first, second] => match self.merged_seam(first, second, at) {
                    Some(seam) => merged.push(seam),
                    None => return,
                },
                _ => return,
            }
        }
        let Some(index) = self.pieces.iter().position(|p| p.id() == piece) else {
            return;
        };
        let mut changed: BTreeMap<usize, Piece> = BTreeMap::new();
        let mut whole = (*self.pieces[index]).clone();
        if !whole.unsplit(at, None) {
            return;
        }
        changed.insert(index, whole);
        // The matching points on the other sides.
        let mut done = BTreeSet::from([(piece, at)]);
        for seam in &merged {
            let (other_id, k) = seam.partner;
            if !done.insert(seam.partner) {
                continue;
            }
            let trimmed = self
                .trims
                .iter()
                .flat_map(|t| &t.places)
                .any(|p| p.piece == other_id && (p.from == k || p.to == k));
            // Only the seams that become one end there.
            let users = self
                .sides_at(other_id, k)
                .iter()
                .filter(|&&(i, _)| !merged.iter().any(|m| m.keep == i || m.drop == i))
                .count();
            let Some(other) = self.pieces.iter().position(|p| p.id() == other_id) else {
                return;
            };
            let partner = changed
                .entry(other)
                .or_insert_with(|| (*self.pieces[other]).clone());
            if users != 0 || trimmed || !partner.unsplit(k, None) {
                return;
            }
        }
        let Some(trims) = self.merged_trims(piece, at, &changed[&index]) else {
            return;
        };
        self.trims = trims;
        for (index, piece) in changed {
            self.pieces[index] = Arc::new(piece);
        }
        let dropped: BTreeSet<SeamId> = merged.iter().map(|m| self.seams[m.drop].id).collect();
        for m in merged {
            self.seams[m.keep] = m.seam;
        }
        self.seams.retain(|s| !dropped.contains(&s.id));
    }

    /// The trims once the outline point `at` of `piece` is gone, as `whole` is then: the parts
    /// of a row of topstitch, a row of buttons or a zip that met there are one again. `None` if
    /// a trim ends there that cannot be made whole.
    fn merged_trims(&self, piece: PieceId, at: PointId, whole: &Piece) -> Option<Vec<Trim>> {
        let old = self.piece(piece)?;
        let mut trims = self.trims.clone();
        // The places that end at the point go together by what they are: each row of topstitch
        // by itself; buttons and zips with their like.
        let family = |trims: &[Trim], t: usize| -> (usize, String) {
            let trim = &trims[t];
            match trim.spec {
                TrimSpec::Buttons { size, offset, .. } => (
                    usize::MAX,
                    format!("buttons {size} {offset} {:?}", trim.color),
                ),
                TrimSpec::Zip { invisible, .. } => {
                    (usize::MAX, format!("zip {invisible} {:?}", trim.color))
                }
                TrimSpec::Topstitch { .. } => (t, String::new()),
            }
        };
        let ends = |p: &EdgeSpan| p.piece == piece && (p.from == at || p.to == at);
        loop {
            let Some((of, half)) = trims.iter().enumerate().find_map(|(t, trim)| {
                let place = trim.places.iter().find(|p| ends(p))?;
                Some((family(&trims, t), place.mirrored))
            }) else {
                return Some(trims);
            };
            // The places of the family that end at the point, and that start there.
            let find = |from: bool| -> Vec<(usize, usize)> {
                trims
                    .iter()
                    .enumerate()
                    .filter(|&(t, _)| family(&trims, t) == of)
                    .flat_map(|(t, trim)| {
                        trim.places.iter().enumerate().map(move |(i, p)| (t, i, *p))
                    })
                    .filter(|(.., p)| {
                        p.piece == piece
                            && p.mirrored == half
                            && (if from { p.from } else { p.to }) == at
                    })
                    .map(|(t, i, _)| (t, i))
                    .collect()
            };
            let (before, after) = (find(false), find(true));
            if before.len() > 1 || after.len() > 1 {
                return None;
            }
            let (x, y) = (before.first().copied(), after.first().copied());
            let (t, i) = x.or(y)?;
            let one = trims[t].clone();
            let other = x.and(y).map(|(u, j)| (trims[u].clone(), u, j));
            // The one place that the two parts are.
            let mut place = one.places[i];
            match (&other, x) {
                (Some((trim, _, j)), _) => place.to = trim.places[*j].to,
                (None, Some(_)) => {
                    let next = old.segment_before(at).and_then(|_| old.segment_end(at))?;
                    place.to = next;
                }
                (None, None) => place.from = old.segment_before(at)?,
            }
            if place.from == place.to {
                return None;
            }
            if let TrimSpec::Topstitch { .. } = one.spec {
                let (_, u, j) = other?;
                if u != t {
                    return None;
                }
                trims[t].places[i] = place;
                trims[t].places.remove(j);
                continue;
            }
            let mut parts = vec![(one.places[i], one.spec)];
            if let Some((trim, _, j)) = &other {
                if trim.color != one.color {
                    return None;
                }
                parts.push((trim.places[*j], trim.spec));
            }
            let spec = joined_spec(old, whole, &place, &parts)?;
            // The trim that keeps the key of a template stays.
            let second = other.as_ref().map(|(_, u, _)| *u);
            let keep = match second {
                Some(u) if trims[u].key.is_some() && trims[t].key.is_none() => u,
                _ => t,
            };
            if trims[t].places.len() != 1 || second.is_some_and(|u| trims[u].places.len() != 1) {
                return None;
            }
            trims[keep].spec = spec;
            trims[keep].places = vec![place];
            if let Some(u) = second
                && u != t
            {
                trims.remove(if keep == t { u } else { t });
            }
        }
    }

    fn side(&self, seam: usize, b: bool) -> EdgeSpan {
        if b {
            self.seams[seam].b
        } else {
            self.seams[seam].a
        }
    }

    /// The one seam of two seams that go on from each other at the point `at`.
    fn merged_seam(&self, x: (usize, bool), y: (usize, bool), at: PointId) -> Option<MergedSeam> {
        // Each seam with its side at the point as side A.
        let turned = |(i, b): (usize, bool)| {
            let mut s = self.seams[i].clone();
            if b {
                std::mem::swap(&mut s.a, &mut s.b);
            }
            (i, s)
        };
        let (mut first, mut second) = (turned(x), turned(y));
        if first.1.a.to != at {
            std::mem::swap(&mut first, &mut second);
        }
        let ((i, s), (j, t)) = (first, second);
        if i == j
            || s.a.to != at
            || t.a.from != at
            || s.a.mirrored != t.a.mirrored
            || s.b.mirrored != t.b.mirrored
            || s.b.piece != t.b.piece
            || s.reversed != t.reversed
        {
            return None;
        }
        let k = if s.reversed { s.b.to } else { s.b.from };
        let next = if t.reversed { t.b.from } else { t.b.to };
        if k != next {
            return None;
        }
        let b = if s.reversed {
            EdgeSpan { to: t.b.to, ..s.b }
        } else {
            EdgeSpan {
                from: t.b.from,
                ..s.b
            }
        };
        let a = EdgeSpan { to: t.a.to, ..s.a };
        if a.from == a.to || b.from == b.to {
            return None;
        }
        let (keep, drop) = if s.number < t.number { (i, j) } else { (j, i) };
        let named = &self.seams[keep];
        // The sides as the seam that stays has them.
        let swapped = [x, y].iter().any(|&(index, b)| index == keep && b);
        let (a, b) = if swapped { (b, a) } else { (a, b) };
        let ease = match (s.ease, t.ease) {
            (Some(x), Some(y)) => Some(SeamEase {
                min: x.min + y.min,
                max: x.max + y.max,
            }),
            (x, y) => x.or(y),
        };
        Some(MergedSeam {
            keep,
            drop,
            partner: (s.b.piece, k),
            seam: Seam {
                id: named.id,
                number: named.number,
                a,
                b,
                reversed: s.reversed,
                ease,
            },
        })
    }

    /// Copies of pieces, beside the pattern, with their marks; seams and trims among them too.
    fn duplicate_pieces(
        &mut self,
        pieces: &[PieceId],
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        let indices = self.indices(pieces)?;
        if indices.is_empty() {
            return Ok(None);
        }
        let right = self
            .pieces
            .iter()
            .map(|p| p.full_path().bounds().max.x)
            .fold(f64::NEG_INFINITY, f64::max);
        let left = indices
            .iter()
            .map(|&i| self.pieces[i].full_path().bounds().min.x)
            .fold(f64::INFINITY, f64::min);
        let motion = Motion::shift(Point::new(right - left + 2.0 * CUT_GAP, 0.0));
        let mut copies: BTreeMap<PieceId, (PieceId, BTreeMap<PointId, PointId>)> = BTreeMap::new();
        for index in indices {
            let old = Arc::clone(&self.pieces[index]);
            if copies.contains_key(&old.id()) {
                continue;
            }
            let (mut copy, map) = old.copy_with_new_ids(ids);
            copy.set_name(self.next_copy_name(old.name()));
            copy.move_by(motion);
            copy.set_placement(None);
            let new = copy.id();
            self.pieces.push(Arc::new(copy));
            self.copy_looks(old.id(), new);
            for i in 0..self.logos.len() {
                if self.logos[i].piece == old.id() {
                    let mut logo = self.logos[i].clone();
                    logo.id = ids.logo();
                    logo.piece = new;
                    self.logos.push(logo);
                }
            }
            for design in &mut self.designs {
                if design.pieces.iter().any(|p| p.piece == old.id()) {
                    design.pieces.push(crate::design::DesignPiece {
                        piece: new,
                        key: None,
                    });
                    design.detached |= design.recipe.is_some();
                }
            }
            copies.insert(old.id(), (new, map));
        }
        let copied = |span: &EdgeSpan| {
            let (piece, map) = copies.get(&span.piece)?;
            Some(EdgeSpan {
                piece: *piece,
                from: *map.get(&span.from)?,
                to: *map.get(&span.to)?,
                mirrored: span.mirrored,
            })
        };
        for i in 0..self.seams.len() {
            let seam = self.seams[i].clone();
            if let (Some(a), Some(b)) = (copied(&seam.a), copied(&seam.b)) {
                let copy = Seam {
                    id: ids.seam(),
                    number: self.next_seam_number(),
                    a,
                    b,
                    ..seam.clone()
                };
                for design in &mut self.designs {
                    if design.seams.contains(&seam.id) {
                        design.seams.push(copy.id);
                    }
                }
                self.seams.push(copy);
            }
        }
        for i in 0..self.trims.len() {
            let places: Option<Vec<EdgeSpan>> = self.trims[i].places.iter().map(copied).collect();
            if let Some(places) = places {
                let trim = Trim {
                    id: ids.trim(),
                    places,
                    key: None,
                    ..self.trims[i].clone()
                };
                self.trims.push(trim);
            }
        }
        Ok(Some(if copies.len() == 1 {
            "undo.duplicatePiece"
        } else {
            "undo.duplicatePieces"
        }))
    }

    /// Turns pieces by `angle` degrees (clockwise on the screen), each about its middle.
    fn rotate_pieces(
        &mut self,
        pieces: &[PieceId],
        angle: f64,
    ) -> Result<Option<&'static str>, CommandError> {
        if !angle.is_finite() {
            return Err(CommandError::AngleNotValid);
        }
        let indices: BTreeSet<usize> = self.indices(pieces)?.into_iter().collect();
        if angle.rem_euclid(360.0) == 0.0 || indices.is_empty() {
            return Ok(None);
        }
        for &index in &indices {
            let logos = self.logo_places(index);
            let center = self.pieces[index].center();
            turn(Arc::make_mut(&mut self.pieces[index]), angle);
            let motion = Motion::turn(angle, center, center);
            let piece = Arc::clone(&self.pieces[index]);
            for (i, at) in logos {
                self.turn_logo(i, angle);
                self.put_logo(i, &piece, motion.point(at));
            }
        }
        Ok(Some(if indices.len() == 1 {
            "undo.rotatePiece"
        } else {
            "undo.rotatePieces"
        }))
    }

    /// The logos of the piece at `index`, with their middles on the pattern.
    fn logo_places(&self, index: usize) -> Vec<(usize, Point)> {
        let piece = &self.pieces[index];
        self.logos
            .iter()
            .enumerate()
            .filter(|(_, l)| l.piece == piece.id())
            .map(|(i, l)| (i, l.center(piece)))
            .collect()
    }

    fn turn_logo(&mut self, index: usize, degrees: f64) {
        let logo = &mut self.logos[index];
        logo.angle = crate::print::turn_angle(logo.angle + degrees).unwrap_or(logo.angle);
    }

    /// Turns pieces over: each becomes the opposite piece, in its place.
    fn mirror_pieces(
        &mut self,
        pieces: &[PieceId],
        axis: MirrorAxis,
    ) -> Result<Option<&'static str>, CommandError> {
        let indices: BTreeSet<usize> = self.indices(pieces)?.into_iter().collect();
        if indices.is_empty() {
            return Ok(None);
        }
        for &index in &indices {
            let logos = self.logo_places(index);
            let piece = Arc::make_mut(&mut self.pieces[index]);
            let center = piece.center();
            piece.turn_over(center.x);
            if let Some(mut placement) = piece.placement().cloned() {
                placement.rotation = normalize_rotation(-placement.rotation);
                placement.shift.x = -placement.shift.x;
                placement.point = twin(&placement.point).to_owned();
                piece.set_placement(Some(placement));
            }
            if axis == MirrorAxis::Vertical {
                turn(piece, 180.0);
            }
            let piece = Arc::clone(&self.pieces[index]);
            for (i, at) in logos {
                // The image on the logo is not turned over, and stays upright.
                let angle = self.logos[i].angle;
                self.turn_logo(i, -2.0 * angle);
                let at = match axis {
                    MirrorAxis::Horizontal => Point::new(2.0 * center.x - at.x, at.y),
                    MirrorAxis::Vertical => Point::new(at.x, 2.0 * center.y - at.y),
                };
                self.put_logo(i, &piece, at);
            }
        }
        let turned = |span: &mut EdgeSpan| {
            let on = pieces.contains(&span.piece);
            if on {
                std::mem::swap(&mut span.from, &mut span.to);
            }
            on
        };
        for seam in &mut self.seams {
            // Each side that is turned over runs the other way.
            seam.reversed ^= turned(&mut seam.a);
            seam.reversed ^= turned(&mut seam.b);
        }
        for trim in &mut self.trims {
            for place in &mut trim.places {
                turned(place);
            }
        }
        Ok(Some(if indices.len() == 1 {
            "undo.mirrorPiece"
        } else {
            "undo.mirrorPieces"
        }))
    }
}

struct MergedSeam {
    keep: usize,
    drop: usize,
    /// The point on the other side that matches: its piece and ID.
    partner: (PieceId, PointId),
    seam: Seam,
}

/// Turns one piece about its middle; it stays where it was on the avatar.
fn turn(piece: &mut Piece, degrees: f64) {
    let center = piece.center();
    let motion = Motion::turn(degrees, center, center);
    piece.move_by(motion);
    if let Some(old) = piece.placement().cloned() {
        let mut placement = old.clone();
        let sign = if old.flip { -1.0 } else { 1.0 };
        placement.rotation = normalize_rotation(old.rotation + sign * degrees);
        shift_placement(&mut placement, &old, center, motion.back(piece.center()));
        piece.set_placement(Some(placement));
    }
}

/// The arrangement point on the other side of the body, or the same one in the middle.
fn twin(point: &str) -> &str {
    arrange::TWINS
        .iter()
        .find_map(|&(right, left)| {
            if point == right {
                Some(left)
            } else if point == left {
                Some(right)
            } else {
                None
            }
        })
        .unwrap_or(point)
}

/// Shifts `placement` (made from `old`) so that what was at `center + d` on the avatar is still
/// there, where `to` is the old place of the new middle of the piece.
fn shift_placement(placement: &mut Placement, old: &Placement, center: Point, to: Point) {
    let u = if old.flip { -1.0 } else { 1.0 } * (to.x - center.x);
    let v = -(to.y - center.y);
    let (sin, cos) = old.rotation.to_radians().sin_cos();
    let clamp = |x: f64| x.clamp(-MAX_SHIFT_MM, MAX_SHIFT_MM);
    placement.shift = Point::new(
        clamp(old.shift.x + u * cos - v * sin),
        clamp(old.shift.y + u * sin + v * cos),
    );
}

/// The placement of a piece whose outline was part of (or made from) a piece with the same
/// placement and its middle at `center`; `now` is the middle of this outline.
fn keep_place(piece: &mut Piece, center: Point, now: Point) {
    if let Some(old) = piece.placement().cloned() {
        let mut placement = old.clone();
        shift_placement(&mut placement, &old, center, now);
        piece.set_placement(Some(placement));
    }
}

/// How far the new part of a cut moves, so that the two parts and their cutting lines do not lie
/// on each other: square to the cut, or along the fold of a piece on a fold.
fn aside(kept: &Piece, new: &Piece, cut: &Path) -> Point {
    let end = cut.segments.last().map_or(cut.start, |s| s.end());
    let (dx, dy) = (end.x - cut.start.x, end.y - cut.start.y);
    let length = dx.hypot(dy).max(f64::EPSILON);
    let mut normal = Point::new(-dy / length, dx / length);
    let (from, to) = (kept.center(), new.center());
    let away = Point::new(to.x - from.x, to.y - from.y);
    if normal.x * away.x + normal.y * away.y < 0.0 {
        normal = Point::new(-normal.x, -normal.y);
    }
    if let Some((a, b)) = kept.fold_line() {
        let length = a.distance(b).max(f64::EPSILON);
        let along = Point::new((b.x - a.x) / length, (b.y - a.y) / length);
        let sign = if along.x * away.x + along.y * away.y < 0.0 {
            -1.0
        } else {
            1.0
        };
        normal = Point::new(sign * along.x, sign * along.y);
    }
    let gap = kept.allowance().width() + new.allowance().width() + CUT_GAP;
    Point::new(normal.x * gap, normal.y * gap)
}

/// The values of a button row or a zip for each part of its edge, so that the buttons and the zip
/// stay where they are.
fn split_spec(
    piece: &Piece,
    whole: &EdgeSpan,
    parts: &[EdgeSpan],
    spec: TrimSpec,
) -> Vec<(EdgeSpan, TrimSpec)> {
    let Some(line) = edge_line(piece, whole) else {
        return Vec::new();
    };
    // Trims are measured from the top of the edge.
    let from_first = piece
        .point(whole.from)
        .is_some_and(|p| p.distance(line.sample(0.0).0) < 0.01);
    let mut ordered: Vec<EdgeSpan> = parts.to_vec();
    if !from_first {
        ordered.reverse();
    }
    let lengths: Vec<f64> = ordered
        .iter()
        .map(|p| piece.span(p.from, p.to).map_or(0.0, |g| g.length))
        .collect();
    let mut start = 0.0;
    let mut out = Vec::new();
    for (i, (part, &length)) in ordered.iter().zip(&lengths).enumerate() {
        let end = start + length;
        let last_part = i + 1 == ordered.len();
        match spec {
            TrimSpec::Buttons {
                size,
                row,
                first,
                last,
                offset,
            } => {
                let here: Vec<f64> = line
                    .buttons(row, first, last)
                    .into_iter()
                    .filter(|&s| s >= start && (s < end || last_part))
                    .collect();
                if let (Some(&low), Some(&high)) = (here.first(), here.last()) {
                    let row = match row {
                        ButtonRow::Count(_) => ButtonRow::Count(here.len() as u32),
                        spacing => spacing,
                    };
                    let spec = TrimSpec::Buttons {
                        size,
                        row,
                        first: (low - start).max(0.0),
                        last: (end - high).max(0.0),
                        offset,
                    };
                    out.push((*part, spec));
                }
            }
            TrimSpec::Zip {
                length: zip,
                invisible,
            } => {
                // What would be too short for a zip of its own stays on this one (a zip longer
                // than its edge ends with it).
                let here = if zip - end < ZIP_LENGTH_RANGE.0 {
                    zip - start
                } else {
                    length
                };
                if here >= ZIP_LENGTH_RANGE.0 {
                    let spec = TrimSpec::Zip {
                        length: here,
                        invisible,
                    };
                    out.push((*part, spec));
                }
            }
            TrimSpec::Topstitch { .. } => out.push((*part, spec)),
        }
        start = end;
    }
    out
}

/// The values of one row of buttons or one zip on `place` of the piece `whole` that looks as
/// the `parts` (places of the piece `old`) do, or `None`.
fn joined_spec(
    old: &Piece,
    whole: &Piece,
    place: &EdgeSpan,
    parts: &[(EdgeSpan, TrimSpec)],
) -> Option<TrimSpec> {
    let line = edge_line(whole, place)?;
    match parts[0].1 {
        TrimSpec::Buttons {
            size, row, offset, ..
        } => {
            // Where the buttons of the parts are, along the whole edge.
            let mut at = Vec::new();
            for (part, spec) in parts {
                let TrimSpec::Buttons {
                    size: s,
                    row,
                    first,
                    last,
                    offset: o,
                } = *spec
                else {
                    return None;
                };
                if s != size || o != offset {
                    return None;
                }
                let own = edge_line(old, part)?;
                for d in own.buttons(row, first, last) {
                    at.push(line.along(own.sample(d).0));
                }
            }
            at.sort_by(f64::total_cmp);
            let (low, high) = (*at.first()?, *at.last()?);
            let (first, last) = (low.max(0.0), (line.length() - high).max(0.0));
            let row = match row {
                ButtonRow::Spacing(_) => row,
                ButtonRow::Count(_) => ButtonRow::Count(at.len() as u32),
            };
            let now = line.buttons(row, first, last);
            let same =
                now.len() == at.len() && now.iter().zip(&at).all(|(a, b)| (a - b).abs() < 0.1);
            same.then_some(TrimSpec::Buttons {
                size,
                row,
                first,
                last,
                offset,
            })
        }
        TrimSpec::Zip { invisible, .. } => {
            // From the top: the part at the top, then the next.
            let top = line.sample(0.0).0;
            let mut total = 0.0;
            for (part, spec) in parts {
                let TrimSpec::Zip { length, .. } = *spec else {
                    return None;
                };
                let own = edge_line(old, part)?;
                let below = own.sample(0.0).0.distance(top) > 0.1;
                total += if parts.len() > 1 && !below {
                    own.length()
                } else {
                    length
                };
            }
            Some(TrimSpec::Zip {
                length: total,
                invisible,
            })
        }
        TrimSpec::Topstitch { .. } => None,
    }
}

#[cfg(test)]
mod tests;
