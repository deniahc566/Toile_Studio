//! Interfacing (v2 ticket 27, keo dựng): a stiffer layer fused to a whole piece, or to a strip of
//! a given width along an edge (a placket, a waist). The cloth there bends less, is a little
//! heavier and stretches less ([`Weight::added`]; the cloth solver adds these to the fabric's
//! numbers, `toile_sim::ClothPiece`). A worn collar is held in its shape (v2 ticket 21), so its
//! interfacing only shows in the pattern, the exports and the tech pack.
//!
//! Commands (one undo step each): [`Command::SetInterfacing`] (whole pieces) and
//! [`Command::SetEdgeInterfacing`] (a strip along an edge). A strip is named by the two outline
//! points at its ends, so it stays with its edge when a point is put into it; without one of its
//! ends it is gone.
//!
//! File (version 24): a piece has `"interfacing": "medium"` and
//! `"interfacedEdges": [{ "from": 3, "to": 4, "width": 30.0, "weight": "light" }]`, each written
//! only if there is one.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use crate::command::Command;
use crate::error::CommandError;
use crate::geometry::{Path, Point};
use crate::id::{PieceId, PointId};
use crate::piece::{Piece, crossing};
use crate::project::Project;

/// The widths of a strip, mm.
pub const MIN_STRIP_WIDTH: f64 = 5.0;
pub const MAX_STRIP_WIDTH: f64 = 300.0;

/// How stiff an interfacing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Weight {
    Light,
    Medium,
    Firm,
}

/// What an interfacing adds to the fabric it is fused to: in the units of
/// [`crate::FabricProperties`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Added {
    /// µN·m, along the warp and along the weft alike.
    pub bend: f64,
    /// g/m².
    pub density: f64,
    /// N/m.
    pub stretch: f64,
    pub shear: f64,
}

impl Added {
    pub const NONE: Added = Added {
        bend: 0.0,
        density: 0.0,
        stretch: 0.0,
        shear: 0.0,
    };
}

impl Weight {
    pub const ALL: [Weight; 3] = [Weight::Light, Weight::Medium, Weight::Firm];

    /// Assumed, not measured: no source with the bending rigidity of fused cloth per weight class
    /// was found. The weights are those of fusible interlinings with their glue (about 40, 70 and
    /// 130 g/m²); the bending added gives a shirting (about 10 µN·m) about 3, 9 and 26 times its own bending.
    pub fn added(self) -> Added {
        let (bend, density, stretch, shear) = match self {
            Weight::Light => (25.0, 40.0, 500.0, 50.0),
            Weight::Medium => (80.0, 70.0, 1000.0, 100.0),
            Weight::Firm => (250.0, 130.0, 2000.0, 200.0),
        };
        Added {
            bend,
            density,
            stretch,
            shear,
        }
    }

    /// The key of its name in the app's catalogs.
    pub fn text_key(self) -> &'static str {
        match self {
            Weight::Light => "interfacing.light",
            Weight::Medium => "interfacing.medium",
            Weight::Firm => "interfacing.firm",
        }
    }
}

/// An interfaced strip along the outline, from the point `from` to the point `to` in outline
/// order.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Strip {
    pub from: PointId,
    pub to: PointId,
    /// Into the piece, mm.
    pub width: f64,
    pub weight: Weight,
    /// The template's strip that only the pattern has: the 3D view does not drape it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_draped: bool,
}

impl Piece {
    /// The interfacing of the whole piece (v2 ticket 27).
    pub fn interfacing(&self) -> Option<Weight> {
        self.interfacing
    }

    /// The interfaced strips whose ends the piece still has.
    pub fn interfaced_edges(&self) -> impl Iterator<Item = &Strip> {
        self.interfaced_edges
            .iter()
            .filter(|s| self.span_indices(s.from, s.to).is_some())
    }

    /// The edge of each interfaced strip as a polyline, mm, with the strip, on the drawn half.
    fn strip_edges(&self, tolerance: f64) -> Vec<(Vec<Point>, Strip)> {
        let path = self.path();
        let mut out = Vec::new();
        for strip in self.interfaced_edges() {
            let Some(indices) = self.span_indices(strip.from, strip.to) else {
                continue;
            };
            let mut line: Vec<Point> = Vec::new();
            for i in indices {
                let from = if i == 0 {
                    path.start
                } else {
                    path.segments[i - 1].end()
                };
                let part = Path {
                    start: from,
                    segments: vec![path.segments[i]],
                    closed: false,
                };
                // The point where the segment before ended is there already.
                let mut skip = !line.is_empty();
                part.flatten(tolerance, |p| {
                    if !std::mem::take(&mut skip) {
                        line.push(p);
                    }
                });
            }
            out.push((line, *strip));
        }
        out
    }

    /// The line of each interfaced strip along its edge, mm, with its width and weight; on a
    /// folded piece also its image on the mirrored half.
    pub fn strip_lines(&self, tolerance: f64) -> Vec<(Vec<Point>, f64, Weight)> {
        self.lines_of(tolerance, |_| true)
    }

    /// The lines of the strips that the 3D view drapes.
    pub fn draped_strip_lines(&self, tolerance: f64) -> Vec<(Vec<Point>, f64, Weight)> {
        self.lines_of(tolerance, |s| self.strip_draped(s))
    }

    pub fn strip_draped(&self, strip: &Strip) -> bool {
        !strip.not_draped
    }

    fn lines_of(
        &self,
        tolerance: f64,
        take: impl Fn(&Strip) -> bool,
    ) -> Vec<(Vec<Point>, f64, Weight)> {
        let mirror = self.image_mirror();
        let mut out = Vec::new();
        for (line, strip) in self.strip_edges(tolerance) {
            if !take(&strip) {
                continue;
            }
            if let Some(mirror) = mirror {
                let image = line.iter().map(|&p| mirror.point(p)).collect();
                out.push((image, strip.width, strip.weight));
            }
            out.push((line, strip.width, strip.weight));
        }
        out
    }

    /// Where each strip of the drawn half ends inside the piece, for the pattern: its edge moved
    /// in by its width.
    pub(crate) fn strip_inner_lines(&self, tolerance: f64) -> Vec<Vec<Point>> {
        (self.strip_edges(tolerance))
            .into_iter()
            .map(|(line, strip)| moved_in(&line, strip.width))
            .map(|line| clipped(line, &self.path()))
            .filter(|line| line.len() > 1)
            .collect()
    }

    /// False where the interfacing of the whole piece is the template's and only the pattern has it
    /// (the shirt's placket and cuffs: in the 3D view it pushed the collars out of their place). The user's own
    /// choice is always draped.
    pub fn interfacing_draped(&self) -> bool {
        !self.interfacing_not_draped
    }

    pub(crate) fn set_interfacing(&mut self, weight: Option<Weight>) {
        self.interfacing = weight;
    }

    /// Adds a strip, in place of one with the same ends.
    pub(crate) fn set_strip(&mut self, from: PointId, to: PointId, strip: Option<(f64, Weight)>) {
        self.interfaced_edges
            .retain(|s| !(s.from == from && s.to == to));
        if let Some((width, weight)) = strip {
            self.interfaced_edges.push(Strip {
                from,
                to,
                width,
                weight,
                not_draped: false,
            });
        }
    }

    /// The strips over the segment that starts at `start`: width, weight and draping, in order.
    pub(crate) fn strips_on(&self, start: PointId) -> Vec<(u64, Weight, bool)> {
        let Some(at) = self.segment_index(start) else {
            return Vec::new();
        };
        let mut on: Vec<_> = self
            .interfaced_edges
            .iter()
            .filter(|s| (self.span_indices(s.from, s.to)).is_some_and(|span| span.contains(&at)))
            .map(|s| (s.width.to_bits(), s.weight, s.not_draped))
            .collect();
        on.sort();
        on
    }

    /// Before the outline point `v` goes, where the segments beside it have the same strips: a
    /// strip that ends at `v` and the one that goes on from it become one.
    pub(crate) fn unsplit_strips(&mut self, v: PointId) {
        while let Some(i) = self.interfaced_edges.iter().position(|s| s.to == v) {
            let first = self.interfaced_edges[i];
            let next = self.interfaced_edges.iter().position(|s| {
                s.from == v
                    && (s.width, s.weight, s.not_draped)
                        == (first.width, first.weight, first.not_draped)
            });
            let Some(next) = next else {
                break;
            };
            self.interfaced_edges[i].to = self.interfaced_edges[next].to;
            self.interfaced_edges.remove(next);
        }
    }

    /// What the interfacing is, by the places of the points in the outline: the same for two
    /// drafts of one piece.
    fn interfacing_by_place(&self) -> impl PartialEq + use<> {
        let at = |id: PointId| self.segment_index(id);
        let strips: Vec<_> = self
            .interfaced_edges
            .iter()
            .map(|s| (at(s.from), at(s.to), s.width, s.weight, s.not_draped))
            .collect();
        (self.interfacing, self.interfacing_not_draped, strips)
    }

    /// Adds the interfacing of `other`, a piece with the same outline points: the stronger weight
    /// of the whole piece, and the strips that this one does not have.
    pub(crate) fn add_interfacing(&mut self, other: &Piece) {
        self.interfacing = self.interfacing.max(other.interfacing);
        for strip in &other.interfaced_edges {
            if !self
                .interfaced_edges
                .iter()
                .any(|s| (s.from, s.to) == (strip.from, strip.to))
            {
                self.interfaced_edges.push(*strip);
            }
        }
    }

    /// Takes over the interfacing of `old`; `to` gives this piece's point for a point of `old`
    /// (a strip without one is gone). `turned`: this piece is `old` turned over.
    pub(crate) fn take_interfacing(
        &mut self,
        old: &Piece,
        to: impl Fn(PointId) -> Option<PointId>,
        turned: bool,
    ) {
        self.interfacing = old.interfacing;
        self.interfacing_not_draped = old.interfacing_not_draped;
        self.interfaced_edges = old
            .interfaced_edges
            .iter()
            .filter_map(|s| {
                let (a, b) = (to(s.from)?, to(s.to)?);
                let (from, to) = if turned { (b, a) } else { (a, b) };
                Some(Strip { from, to, ..*s })
            })
            .collect();
    }

    /// A design made again: keeps what the user changed on `old`, the piece before. `drafted` is
    /// what the template gave `old`; `names` and `new_names` are the template's names of the
    /// outline points of `old` and of this piece. Without a change by the user, this piece keeps
    /// what the template gives it now.
    pub(crate) fn carry_interfacing(
        &mut self,
        old: &Piece,
        names: &[(String, Point)],
        new_names: &[(String, Point)],
        drafted: &Piece,
    ) {
        if old.interfacing_by_place() == drafted.interfacing_by_place() {
            return;
        }
        let new_ids: Vec<PointId> = self.outline().iter().map(|s| s.start).collect();
        let to = |id| {
            let name = &names.get(old.segment_index(id)?)?.0;
            let at = new_names.iter().position(|(n, _)| n == name)?;
            new_ids.get(at).copied()
        };
        self.take_interfacing(old, to, false);
    }

    /// The interfacing of `old`, the piece that a design made before at the same place of its
    /// template (the user may have changed it): a strip keeps its place in the outline. Where the
    /// two outlines differ, the new piece keeps what the template gave it.
    pub(crate) fn keep_interfacing(&mut self, old: &Piece) {
        self.interfacing = old.interfacing;
        self.interfacing_not_draped = old.interfacing_not_draped;
        if self.outline().len() != old.outline().len() {
            return;
        }
        let at = |id: PointId| old.outline().iter().position(|s| s.start == id);
        self.interfaced_edges = old
            .interfaced_edges
            .iter()
            .filter_map(|s| {
                Some(Strip {
                    from: self.outline()[at(s.from)?].start,
                    to: self.outline()[at(s.to)?].start,
                    ..*s
                })
            })
            .collect();
    }
}

/// The line with each end that lies outside the piece (at a sharp corner the square end of a
/// strip does) brought back to where it crosses the outline; an end whose segment does not cross
/// it is dropped.
fn clipped(mut line: Vec<Point>, outline: &Path) -> Vec<Point> {
    let edge = outline.polyline(0.5);
    for _ in 0..2 {
        let out = |p| !outline.contains(p, 0.1) && outline.distance_to(p, 0.1) > 0.2;
        while line.len() > 1 && out(line[0]) {
            let (a, b) = (line[0], line[1]);
            let cross = (0..edge.len())
                .filter_map(|i| crossing(a, b, edge[i], edge[(i + 1) % edge.len()]))
                .map(|(t, _)| t)
                .min_by(f64::total_cmp);
            match cross {
                // Just inside, so that the next look keeps it.
                Some(t) if t < 1.0 => {
                    line[0] = a.lerp(b, t);
                    break;
                }
                _ => {
                    line.remove(0);
                }
            }
        }
        line.reverse();
    }
    line
}

/// The polyline moved `by` mm to the inside of a clockwise outline (on the screen, y down).
fn moved_in(line: &[Point], by: f64) -> Vec<Point> {
    // The unit normal into the piece of the segment from `a` to `b`.
    let normal = |a: Point, b: Point| {
        let (x, y) = (b.x - a.x, b.y - a.y);
        let long = x.hypot(y).max(1.0e-9);
        Point::new(-y / long, x / long)
    };
    (0..line.len())
        .map(|i| {
            let before = (i > 0).then(|| normal(line[i - 1], line[i]));
            let after = (i + 1 < line.len()).then(|| normal(line[i], line[i + 1]));
            let (a, b) = match (before, after) {
                (Some(a), Some(b)) => (a, b),
                (Some(a), None) | (None, Some(a)) => (a, a),
                (None, None) => return line[i],
            };
            // At a corner, to where the two moved segments meet (not beyond twice the width).
            let scale = by / (1.0 + a.x * b.x + a.y * b.y).max(0.5);
            Point::new(
                line[i].x + (a.x + b.x) * scale,
                line[i].y + (a.y + b.y) * scale,
            )
        })
        .collect()
}

impl Project {
    /// [`Command::SetInterfacing`]. Returns the label of the undo step, or `None` if nothing
    /// changed.
    pub(crate) fn apply_interfacing(
        &mut self,
        pieces: &[PieceId],
        weight: Option<Weight>,
    ) -> Result<Option<&'static str>, CommandError> {
        let indices = self.indices(pieces)?;
        let mut changed = false;
        for index in indices {
            if self.pieces[index].interfacing() != weight {
                let piece = Arc::make_mut(&mut self.pieces[index]);
                piece.set_interfacing(weight);
                piece.interfacing_not_draped = false;
                changed = true;
            }
        }
        Ok(changed.then_some("undo.changeInterfacing"))
    }

    /// [`Command::SetEdgeInterfacing`].
    pub(crate) fn apply_edge_interfacing(
        &mut self,
        segment: PointId,
        width: f64,
        weight: Option<Weight>,
    ) -> Result<Option<&'static str>, CommandError> {
        let (index, at) = self
            .pieces
            .iter()
            .enumerate()
            .find_map(|(index, piece)| Some((index, piece.segment_index(segment)?)))
            .ok_or(CommandError::SegmentNotFound(segment))?;
        if weight.is_some() && !(MIN_STRIP_WIDTH..=MAX_STRIP_WIDTH).contains(&width) {
            return Err(CommandError::InterfacingWidthNotValid);
        }
        let mut piece = Piece::clone(&self.pieces[index]);
        // The strips over this segment: a point put into a strip's edge gives it two segments.
        let over: Vec<(PointId, PointId)> = piece
            .interfaced_edges()
            .filter(|s| {
                piece
                    .span_indices(s.from, s.to)
                    .is_some_and(|indices| indices.contains(&at))
            })
            .map(|s| (s.from, s.to))
            .collect();
        let next = piece.outline()[(at + 1) % piece.outline().len()].start;
        let (from, to) = over.first().copied().unwrap_or((segment, next));
        for &(from, to) in &over {
            piece.set_strip(from, to, None);
        }
        piece.set_strip(from, to, weight.map(|w| (width, w)));
        if piece.interfaced_edges == self.pieces[index].interfaced_edges {
            return Ok(None);
        }
        self.pieces[index] = Arc::new(piece);
        Ok(Some("undo.changeInterfacing"))
    }
}

/// Checks the strips read from a file (`Piece::check_loaded`).
pub(crate) fn check_loaded(strips: &[Strip]) -> Result<(), String> {
    for strip in strips {
        if !(MIN_STRIP_WIDTH..=MAX_STRIP_WIDTH).contains(&strip.width) {
            return Err(format!(
                "the interfacing width {} is not valid",
                strip.width
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
