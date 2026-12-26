//! The seams on the 2D canvas and the Sew tool (ticket 10).
//!
//! Drawing (design system, PatternCanvas): each side of a seam has a band in its seam color
//! (`seam-1` … `seam-8` at 35 %, 6 px) inside the piece along the edge, and two arrow heads on the
//! edge (at 1/4 and 3/4 of its length) in the sewing direction: side A from `a.from` to `a.to`,
//! side B from its start ([`Seam::b_start`]). The start of A is sewn to the start of B. The
//! selected seams (UI state, from the seams list) have both sides in the selection color. The tag
//! chips ("S1") are HTML over the canvas: `seamTags()` gives their positions after each frame.
//! The mirror of a seam between two folded pieces (ticket 36, `Engine::mirror_seams`) is drawn
//! the same way, with the same color and tag, on the other side of the fold lines.
//!
//! The Sew tool (UI state, not commands; only the finished seam is a command):
//! - A click or a tap on a segment picks it as side A. A click on a point, then on another point
//!   of the same piece, picks the outline between them (the shorter way; on a folded piece the
//!   way that does not go over the fold line) as a side.
//! - On a folded piece (ticket 36) the segments and points of the mirrored half are picked as
//!   those of the drawn half: the side is on the mirrored half (`EdgeSpan::mirrored`). A fold
//!   end is on both halves: with a point of the mirrored half, the side is on the mirrored half.
//! - While side A is picked: a click on the segment just before or just after it on the same
//!   half of the same piece, or a Shift-click on any segment of that half, adds the segments to
//!   side A (it walks along the outline the shorter way, not over a fold line).
//! - A click on another segment (or a second point pair) picks side B, and `sewClick` gives the
//!   `addSeam` command: one undo step. Esc (`sewCancel`) cancels.
//! - Undo and Redo act on the picks first (ticket 43): `sewUndo` steps back one click that
//!   changed side A or the first point, `sewRedo` steps forward again while the project has the
//!   same revision. The seam, Esc and another tool end the steps.
//!
//! Positions come in CSS px from the top-left corner of the canvas, tolerances in CSS px.

use std::collections::BTreeMap;

use serde::Serialize;
use toile_engine::geometry::Point;
use toile_engine::redo::RedoStack;
use toile_engine::{
    Command, EdgeSpan, Engine, Piece, PieceId, PointId, SEAM_COLORS, Seam, SeamId, SewnEdge,
    TakenIn,
};
use toile_render::{SEAM_BANDS, SEAM_MARKS, StrokeStyle, Strokes};
use wasm_bindgen::prelude::*;

use crate::pattern_canvas::PatternCanvas;
use crate::to_js;

#[wasm_bindgen(typescript_custom_section)]
const SEW_TYPES: &'static str = r#"
/** A stable seam ID, from the same counter as pieces and points. */
export type SeamId = number;

/** One side of a seam: the outline of a piece from the point `from` to the point `to`, in outline order (one or more segments; it can go over the end of the outline list). With `mirrored` (ticket 36), the mirror image of that outline on the mirrored half of a folded piece, from the image of `from` to the image of `to`; a side on the drawn half has no `mirrored`. */
export interface EdgeSpan {
  piece: PieceId;
  from: PointId;
  to: PointId;
  mirrored?: boolean;
}

/** One side of a seam in the snapshot. */
export interface SeamSideSnapshot {
  piece: PieceId;
  from: PointId;
  to: PointId;
  /** True if the side is on the mirrored half of a folded piece (ticket 36). */
  mirrored: boolean;
  /** The segments of the side (by start point, on the drawn half), in outline order. */
  segments: PointId[];
  /** The arc length, mm. */
  length: number;
}

/** Two edges sewn together. Side A runs from a.from to a.to; side B from b.to to b.from, or from b.from to b.to if reversed. The two starts are sewn together. */
export interface SeamSnapshot {
  id: SeamId;
  /** The tag number: "S1" is 1. It does not change when another seam is deleted. */
  number: number;
  /** "S1". */
  tag: string;
  /** The color pair, 0 to 7: the CSS variable --seam-{color + 1}. */
  color: number;
  a: SeamSideSnapshot;
  b: SeamSideSnapshot;
  reversed: boolean;
  /** The length difference of the two sides, mm (not negative). */
  difference: number;
  /** Side A minus side B, mm (v2 ticket 05). */
  signedDifference: number;
  /** The ease the template plans for the seam, mm (side A minus side B from min to max; a band stretched on has less than 0), or null (v2 ticket 05). */
  ease: { min: number; max: number } | null;
  /** True if the difference is a problem: more than the tolerance (3 mm), or, for a seam with planned ease, outside its range. */
  unequal: boolean;
  /** True if the seam's two sides are on folded pieces, so the mirror of the seam is sewn too (ticket 36): the same edges on the other side of the fold lines. */
  mirrorSewn: boolean;
  /** The fold angle of the seam (v2 ticket 25), degrees: 0 is flat, negative turns a facing inside. */
  fold: number;
}

/** What a click with the Sew tool did: picked side A, added segments to side A, picked the first point of a side, made a seam (send the command), or nothing. */
export type SewClick =
  | { kind: "sideA" }
  | { kind: "extended" }
  | { kind: "point" }
  | { kind: "sew"; command: Command }
  | { kind: "ignored" };

/** The Sew tool's state (UI state). */
export interface SewSnapshot {
  /** "a": the next side is side A. "b": side A is picked; the next side is side B. */
  side: "a" | "b";
  /** True after a click on a point: a click on another point of the same piece ends the side. */
  point: boolean;
  /** The length of side A, mm, once it is picked: what the seam sews, without the segments that a dart or a pleat takes in (ticket 47). */
  length: number | null;
  /** The number of segments of side A that the seam sews. */
  segments: number;
  /** The tag of the seam that the tool makes: "S3". */
  tag: string;
  /** What sewUndo() steps back (ticket 43): a click that picked "edge"s of side A, or a first "point"; null with nothing to step back. */
  undo: SewStep | null;
  /** What sewRedo() steps forward again; null with nothing, or after the project changed. */
  redo: SewStep | null;
}

/** One click of the Sew tool that Undo and Redo step over: side A's edges, or the first point of a side. */
export type SewStep = "edge" | "point";

/**
 * Where the canvas shows the tag of one side of a seam: (x, y) CSS px from the top-left corner of
 * the canvas, a little inside the piece from the middle of the side. (nx, ny) is the unit
 * direction into the piece: the tag goes on that side of (x, y), so it does not cover the edge.
 */
export interface SeamTag {
  seam: SeamId;
  side: "a" | "b";
  /** True for a side of the mirror of the seam (ticket 36), on the other side of the fold lines. */
  mirror: boolean;
  x: number;
  y: number;
  nx: number;
  ny: number;
}
"#;

/// The distance from an edge to its seam tag, CSS px (inside the piece, past the 6 px band).
const TAG_OFFSET: f64 = 9.0;
/// The arrow heads of a side, as fractions of its length.
const ARROWS: [f64; 2] = [0.25, 0.75];

/// What the Sew tool's pointer is on. `mirrored`: on the mirrored half of a folded piece (ticket
/// 36; a fold end is on the drawn half).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pick {
    Segment {
        piece: PieceId,
        segment: PointId,
        mirrored: bool,
    },
    Point {
        piece: PieceId,
        point: PointId,
        mirrored: bool,
    },
}

/// A point of a piece's outline on one half: (piece, point, on the mirrored half).
type HalfPoint = (PieceId, PointId, bool);

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum SewClick {
    SideA,
    Extended,
    Point,
    /// Boxed: a command is large (a body's measurements).
    Sew {
        command: Box<Command>,
    },
    Ignored,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SewSnapshot {
    side: &'static str,
    point: bool,
    length: Option<f64>,
    segments: usize,
    tag: String,
    undo: Option<&'static str>,
    redo: Option<&'static str>,
}

#[derive(Debug, Serialize)]
struct SeamTag {
    seam: SeamId,
    side: &'static str,
    mirror: bool,
    x: f64,
    y: f64,
    nx: f64,
    ny: f64,
}

/// The seams' UI state in the canvas: the selected seams and the Sew tool.
#[derive(Debug, Default)]
pub(crate) struct SewState {
    /// The selected seams, sorted. Drawn in the selection color.
    selected: Vec<SeamId>,
    /// Side A, once it is picked.
    side_a: Option<EdgeSpan>,
    /// The first point of a side that the user picks point by point.
    anchor: Option<HalfPoint>,
    /// What the mouse or the pen is on (hover). Only a hint: nothing depends on it.
    hover: Option<Pick>,
    /// The picks before each click that changed them, the last click last (Undo, ticket 43).
    undo: Vec<Picks>,
    /// The picks that Undo stepped back from (Redo).
    redo: RedoStack<Picks>,
}

/// What the Sew tool has picked: side A and the first point of a side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Picks {
    side_a: Option<EdgeSpan>,
    anchor: Option<HalfPoint>,
}

impl SewState {
    fn picks(&self) -> Picks {
        Picks {
            side_a: self.side_a,
            anchor: self.anchor,
        }
    }

    fn set_picks(&mut self, picks: Picks, engine: &Engine) {
        self.side_a = picks.side_a;
        self.anchor = picks.anchor;
        self.drop_stale(engine);
    }

    /// What a step between the picks now and `other` changes: side A's edges, else the first
    /// point.
    fn step_to(&self, other: &Picks) -> &'static str {
        if other.side_a != self.side_a {
            "edge"
        } else {
            "point"
        }
    }

    /// What `step_back` steps back, if anything.
    fn undo_step(&self) -> Option<&'static str> {
        self.undo.last().map(|before| self.step_to(before))
    }

    /// What `step_forward` steps forward again at the project's `revision`, if anything.
    fn redo_step(&self, revision: u64) -> Option<&'static str> {
        self.redo.peek(revision).map(|after| self.step_to(after))
    }

    /// Undo (ticket 43): the picks before the last click that changed them. False if there is no
    /// such click. `revision` is the project's revision now, for `step_forward`.
    fn step_back(&mut self, engine: &Engine, revision: u64) -> bool {
        let Some(before) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.picks(), revision);
        self.set_picks(before, engine);
        true
    }

    /// Redo (ticket 43): the picks that `step_back` stepped back from. False if there are none,
    /// or if a click changed the picks or the project changed since.
    fn step_forward(&mut self, engine: &Engine, revision: u64) -> bool {
        let Some(after) = self.redo.pop(revision) else {
            return false;
        };
        self.undo.push(self.picks());
        self.set_picks(after, engine);
        true
    }

    /// Forgets side A, the first point and the steps (Esc, another tool). False if nothing was
    /// picked.
    fn cancel(&mut self) -> bool {
        self.undo.clear();
        self.redo.clear();
        self.side_a.take().is_some() | self.anchor.take().is_some()
    }

    /// Forgets side A and the first point if the project no longer has them (an undo).
    fn drop_stale(&mut self, engine: &Engine) {
        if self.side_a.is_some_and(|a| engine.span(&a).is_none()) {
            self.side_a = None;
        }
        if self.anchor.is_some_and(|(piece, point, mirrored)| {
            point_index(engine, piece, point).is_none()
                || (mirrored && engine.piece(piece).is_none_or(|p| p.mirror().is_none()))
        }) {
            self.anchor = None;
        }
    }

    /// A click or a tap on `pick`. A click that changes side A or the first point is one step
    /// for Undo; the seam ends the steps.
    fn click(&mut self, engine: &Engine, pick: Option<Pick>, extend: bool) -> SewClick {
        self.drop_stale(engine);
        let before = self.picks();
        let result = self.pick(engine, pick, extend);
        if matches!(result, SewClick::Sew { .. }) {
            self.undo.clear();
            self.redo.clear();
        } else if self.picks() != before {
            self.undo.push(before);
            self.redo.clear();
        }
        result
    }

    fn pick(&mut self, engine: &Engine, pick: Option<Pick>, extend: bool) -> SewClick {
        let Some(pick) = pick else {
            return SewClick::Ignored;
        };
        match pick {
            Pick::Point {
                piece,
                point,
                mirrored,
            } => {
                let here = (piece, point, mirrored);
                if let Some(anchor) = self.anchor {
                    if anchor == here {
                        self.anchor = None;
                        return SewClick::Ignored;
                    }
                    if anchor.0 == piece
                        && let Some(span) = shorter_span(engine, anchor, here)
                    {
                        self.anchor = None;
                        return self.side_done(span);
                    }
                }
                self.anchor = Some(here);
                SewClick::Point
            }
            Pick::Segment {
                piece,
                segment,
                mirrored,
            } => {
                self.anchor = None;
                let Some(owner) = engine.piece(piece) else {
                    return SewClick::Ignored;
                };
                let Some(end) = end_of(owner, segment) else {
                    return SewClick::Ignored;
                };
                // Side A grows on its own half only: the other half is another edge.
                if let Some(a) = self
                    .side_a
                    .filter(|a| a.piece == piece && a.mirrored == mirrored)
                {
                    let in_a = owner
                        .span_segments(a.from, a.to)
                        .is_some_and(|segments| segments.contains(&segment));
                    if in_a {
                        return SewClick::Ignored;
                    }
                    let adjacent = segment == a.to || end == a.from;
                    if (extend || adjacent)
                        && let Some(longer) = extend_span(owner, a, segment, end)
                    {
                        self.side_a = Some(longer);
                        return SewClick::Extended;
                    }
                }
                let span = EdgeSpan::new(piece, segment, end);
                self.side_done(if mirrored { span.mirror() } else { span })
            }
        }
    }

    /// A side is complete: it is side A, or side B and the seam.
    fn side_done(&mut self, span: EdgeSpan) -> SewClick {
        match self.side_a.take() {
            None => {
                self.side_a = Some(span);
                SewClick::SideA
            }
            Some(a) => SewClick::Sew {
                command: Box::new(Command::AddSeam { a, b: span }),
            },
        }
    }

    /// Side A and the first point are drawn in the overlay layer, with what the pointer is on.
    pub(crate) fn draw_overlay(&self, strokes: &mut Strokes, engine: &Engine) {
        let band = SEAM_BANDS[color_of(engine.next_seam_number())];
        let in_a = |piece: PieceId, segment: PointId, mirrored: bool| {
            self.side_a.is_some_and(|a| {
                a.piece == piece
                    && a.mirrored == mirrored
                    && engine
                        .piece(piece)
                        .and_then(|p| p.span_segments(a.from, a.to))
                        .is_some_and(|segments| segments.contains(&segment))
            })
        };
        if let Some(a) = self.side_a
            && let Some(piece) = engine.piece(a.piece)
            && let (Some(geometry), Some(edge)) = (piece.edge(&a), piece.sewn_edge(&a))
        {
            // The band on what the seam will sew (not a dart's legs), the picked edge selected.
            for run in &edge.runs {
                strokes.band(&run.path(), band, piece.turns_clockwise(&a));
            }
            strokes.path(&geometry.path(), StrokeStyle::Selection);
        }
        match self.hover {
            Some(Pick::Segment {
                piece,
                segment,
                mirrored,
            }) if !in_a(piece, segment, mirrored) => {
                if let Some(owner) = engine.piece(piece)
                    && let Some(end) = end_of(owner, segment)
                {
                    let span = EdgeSpan::new(piece, segment, end);
                    let span = if mirrored { span.mirror() } else { span };
                    if let Some(geometry) = owner.edge(&span) {
                        strokes.band(&geometry.path(), band, owner.turns_clockwise(&span));
                    }
                }
            }
            Some(Pick::Point {
                piece,
                point,
                mirrored,
            }) if self.anchor != Some((piece, point, mirrored)) => {
                if let Some(at) = half_point(engine, (piece, point, mirrored)) {
                    strokes.handle(at, false);
                }
            }
            _ => {}
        }
        if let Some(anchor) = self.anchor
            && let Some(at) = half_point(engine, anchor)
        {
            strokes.handle(at, true);
        }
    }
}

/// Where a point of an outline is on its half, mm: on the mirrored half, its image.
fn half_point(engine: &Engine, (piece, point, mirrored): HalfPoint) -> Option<Point> {
    let owner = engine.piece(piece)?;
    let at = owner.point(point)?;
    if mirrored {
        Some(owner.mirror()?.point(at))
    } else {
        Some(at)
    }
}

/// The color pair of a tag number.
fn color_of(number: u32) -> usize {
    (number.saturating_sub(1) % SEAM_COLORS) as usize
}

/// The end of the segment from `start`, on the outline or on an inner line (v2 ticket 26).
fn end_of(piece: &Piece, start: PointId) -> Option<PointId> {
    piece.segment_end(start).or_else(|| {
        let (line, at) = piece.index_in_line(start)?;
        line.points().get(at + 1).copied()
    })
}

/// A point of the outline or of an inner line of a piece.
fn point_index(engine: &Engine, piece: PieceId, point: PointId) -> Option<PointId> {
    engine.piece(piece)?.point(point).map(|_| point)
}

/// The outline between two points of one piece, the shorter way (by length), or the part of an
/// inner line between two of its points; on a folded piece,
/// the way that does not go over the fold line, on the half of the points (ticket 36: a fold end
/// is on both halves). `None` if the points are on different halves (the side would go over the
/// fold line) or there is no such way.
fn shorter_span(engine: &Engine, p: HalfPoint, q: HalfPoint) -> Option<EdgeSpan> {
    let owner = engine.piece(p.0)?;
    let on_fold = |point: PointId| {
        owner
            .fold_ends()
            .is_some_and(|(a, b)| point == a || point == b)
    };
    // A point on the mirrored half puts the side there; the other point must be on it too, or
    // be a fold end.
    if p.2 != q.2 && !on_fold(if p.2 { q.1 } else { p.1 }) {
        return None;
    }
    let mirrored = p.2 || q.2;
    [(p.1, q.1), (q.1, p.1)]
        .into_iter()
        .filter_map(|(from, to)| {
            let span = EdgeSpan::new(p.0, from, to);
            let span = if mirrored { span.mirror() } else { span };
            (!over_fold(owner, &span)).then_some((owner.span(from, to)?.length, span))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, span)| span)
}

/// True if a span of a folded piece covers its fold segment (not an edge of the piece).
fn over_fold(piece: &Piece, span: &EdgeSpan) -> bool {
    piece.fold().is_some_and(|fold| {
        piece
            .span_segments(span.from, span.to)
            .is_some_and(|segments| segments.contains(&fold))
    })
}

/// Side A with the segment from `segment` to `end` added: forward (A ends at `end`) or backward
/// (A starts at `segment`), the way that adds fewer segments. `None` if both ways make the whole
/// outline or go over a fold line.
fn extend_span(piece: &Piece, a: EdgeSpan, segment: PointId, end: PointId) -> Option<EdgeSpan> {
    let current = piece.span_segments(a.from, a.to)?.len();
    let forward = EdgeSpan { to: end, ..a };
    let backward = EdgeSpan { from: segment, ..a };
    [forward, backward]
        .into_iter()
        .filter(|span| !over_fold(piece, span))
        .filter_map(|span| {
            let count = piece.span_segments(span.from, span.to)?.len();
            (count > current).then_some((count, span))
        })
        .min_by_key(|(count, _)| *count)
        .map(|(_, span)| span)
}

/// A seam of the project, or a mirror that is sewn too (ticket 36), with what it sews on each
/// side ([`Piece::sewn_edge`]: over a dart or a pleat, in runs; ticket 47) and the piece of the
/// side.
struct DrawnSeam<'a> {
    seam: Seam,
    mirror: bool,
    /// Sides A and B: `None` for a side that does not resolve.
    sides: [Option<(&'a Piece, SewnEdge)>; 2],
}

/// The seams of the project, then the mirrors that are sewn too, with the taken-in segments of
/// each piece made once.
fn all_seams(engine: &Engine) -> Vec<DrawnSeam<'_>> {
    let mut taken: BTreeMap<PieceId, TakenIn> = BTreeMap::new();
    let mut edge = |side: &EdgeSpan| {
        let piece = engine.piece(side.piece)?;
        let taken = taken.entry(side.piece).or_insert_with(|| piece.taken_in());
        Some((piece, piece.sewn_edge_in(side, taken)?))
    };
    // Of the design on screen (v2 ticket 12).
    let seams = engine
        .seams()
        .iter()
        .filter(|seam| engine.is_shown(seam.a.piece) && engine.is_shown(seam.b.piece))
        .map(|seam| (seam.clone(), false));
    seams
        .chain(engine.mirror_seams().into_iter().map(|seam| (seam, true)))
        .map(|(seam, mirror)| DrawnSeam {
            sides: [edge(&seam.a), edge(&seam.b)],
            seam,
            mirror,
        })
        .collect()
}

/// The seam bands (and those of the mirrors that are sewn too), under the outlines: one band for
/// each run of a side.
pub(crate) fn draw_seam_bands(strokes: &mut Strokes, engine: &Engine) {
    for drawn in all_seams(engine) {
        let band = SEAM_BANDS[drawn.seam.color() as usize];
        for (span, side) in [drawn.seam.a, drawn.seam.b].iter().zip(&drawn.sides) {
            if let Some((piece, edge)) = side {
                for run in &edge.runs {
                    strokes.band(&run.path(), band, piece.turns_clockwise(span));
                }
            }
        }
    }
}

/// The selected seams (with their mirrors) in the selection color and the direction arrows of all
/// seams, over the outlines.
pub(crate) fn draw_seam_marks(strokes: &mut Strokes, engine: &Engine, sew: &SewState) {
    let seams = all_seams(engine);
    for drawn in &seams {
        if sew.selected.binary_search(&drawn.seam.id).is_err() {
            continue;
        }
        for (_, edge) in drawn.sides.iter().flatten() {
            for run in &edge.runs {
                strokes.path(&run.path(), StrokeStyle::Selection);
            }
        }
    }
    for drawn in &seams {
        let mark = SEAM_MARKS[drawn.seam.color() as usize];
        for ((_, forward), side) in sides(&drawn.seam).iter().zip(&drawn.sides) {
            let Some((_, edge)) = side else {
                continue;
            };
            for fraction in ARROWS {
                let (at, direction) = edge.at_length(fraction * edge.length);
                if let Some(d) = direction {
                    let sign = if *forward { 1.0 } else { -1.0 };
                    strokes.arrow(at, Point::new(d.x * sign, d.y * sign), mark);
                }
            }
        }
    }
}

/// The two sides of a seam, each with true if it is sewn in its direction (from `from` to `to`;
/// on the mirrored half, between their images).
fn sides(seam: &Seam) -> [(EdgeSpan, bool); 2] {
    [(seam.a, true), (seam.b, seam.reversed)]
}

#[wasm_bindgen]
impl PatternCanvas {
    /// Sets the selected seams (the seams list). UI state.
    #[wasm_bindgen(js_name = setSeamSelection)]
    pub fn set_seam_selection(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "SeamId[]")] seams: JsValue,
    ) -> Result<(), JsError> {
        let mut seams: Vec<SeamId> = serde_wasm_bindgen::from_value(seams)
            .map_err(|e| JsError::new(&format!("Not a list of seam IDs: {e}")))?;
        seams.sort_unstable();
        seams.dedup();
        if seams != self.sew.selected {
            self.sew.selected = seams;
            self.selection_version += 1;
        }
        Ok(())
    }

    /// A click or a tap with the Sew tool at (x, y) CSS px. `extend` (Shift) adds a segment of
    /// side A's piece to side A. `tolerance` is in CSS px.
    #[wasm_bindgen(js_name = sewClick, unchecked_return_type = "SewClick")]
    pub fn sew_click(
        &mut self,
        x: f64,
        y: f64,
        tolerance: f64,
        extend: bool,
    ) -> Result<JsValue, JsError> {
        let engine = self.engine.borrow();
        let pick = self.pick_at(&engine, x, y, tolerance);
        let result = self.sew.click(&engine, pick, extend);
        drop(engine);
        self.overlay_version += 1;
        to_js(&result)
    }

    /// The mouse or the pen moved to (x, y) CSS px with the Sew tool: shows the edge or the point
    /// under it.
    #[wasm_bindgen(js_name = sewHover)]
    pub fn sew_hover(&mut self, x: f64, y: f64, tolerance: f64) {
        let pick = self.pick_at(&self.engine.borrow(), x, y, tolerance);
        if pick != self.sew.hover {
            self.sew.hover = pick;
            self.overlay_version += 1;
        }
    }

    /// The pointer left the canvas, or the tool changed: no hover mark.
    #[wasm_bindgen(js_name = sewLeave)]
    pub fn sew_leave(&mut self) {
        if self.sew.hover.take().is_some() {
            self.overlay_version += 1;
        }
    }

    /// Forgets side A and the first point (Esc, Cancel, another tool). False if there was nothing.
    #[wasm_bindgen(js_name = sewCancel)]
    pub fn sew_cancel(&mut self) -> bool {
        self.overlay_version += 1;
        self.sew.cancel()
    }

    /// Steps back the last click that changed side A or the first point (Undo, ticket 43). False
    /// if there is none.
    #[wasm_bindgen(js_name = sewUndo)]
    pub fn sew_undo(&mut self) -> bool {
        self.overlay_version += 1;
        let engine = self.engine.borrow();
        self.sew.step_back(&engine, engine.revision())
    }

    /// Steps forward again after `sewUndo` (Redo). False if a click or the project changed since.
    #[wasm_bindgen(js_name = sewRedo)]
    pub fn sew_redo(&mut self) -> bool {
        self.overlay_version += 1;
        let engine = self.engine.borrow();
        self.sew.step_forward(&engine, engine.revision())
    }

    /// The Sew tool's state.
    #[wasm_bindgen(js_name = sewState, unchecked_return_type = "SewSnapshot")]
    pub fn sew_state(&mut self) -> Result<JsValue, JsError> {
        let engine = self.engine.borrow();
        self.sew.drop_stale(&engine);
        let edge = self
            .sew
            .side_a
            .and_then(|a| engine.piece(a.piece)?.sewn_edge(&a));
        to_js(&SewSnapshot {
            side: if self.sew.side_a.is_some() { "b" } else { "a" },
            point: self.sew.anchor.is_some(),
            length: edge.as_ref().map(|e| e.length),
            segments: edge.map_or(0, |e| e.segments().count()),
            tag: format!("S{}", engine.next_seam_number()),
            undo: self.sew.undo_step(),
            redo: self.sew.redo_step(engine.revision()),
        })
    }

    /// The tag positions of the seams: at the middle of each side, inside the piece.
    #[wasm_bindgen(js_name = seamTags, unchecked_return_type = "SeamTag[]")]
    pub fn seam_tags(&self) -> Result<JsValue, JsError> {
        let engine = self.engine.borrow();
        let mut tags = Vec::new();
        // A highlight (ticket 14) shows with no seams.
        for drawn in all_seams(&engine)
            .into_iter()
            .filter(|_| self.highlight.is_none())
        {
            let names = [("a", drawn.seam.a), ("b", drawn.seam.b)];
            for ((name, side), sewn) in names.into_iter().zip(&drawn.sides) {
                let Some((piece, edge)) = sewn else {
                    continue;
                };
                let (at, direction) = edge.at_length(0.5 * edge.length);
                // The inside is on the right of the direction of travel for a clockwise outline (a
                // side on the mirrored half turns the other way).
                let side_sign = if piece.turns_clockwise(&side) {
                    1.0
                } else {
                    -1.0
                };
                let inside = direction.map_or(Point::default(), |d| {
                    Point::new(-d.y * side_sign, d.x * side_sign)
                });
                let center = self.view.to_css(at);
                tags.push(SeamTag {
                    seam: drawn.seam.id,
                    side: name,
                    mirror: drawn.mirror,
                    x: center[0] + inside.x * TAG_OFFSET,
                    y: center[1] + inside.y * TAG_OFFSET,
                    nx: inside.x,
                    ny: inside.y,
                });
            }
        }
        to_js(&tags)
    }
}

impl PatternCanvas {
    /// The outline point or the outline segment under (x, y) CSS px, else the point or the
    /// segment of an inner line there (v2 ticket 26); a point within the tolerance wins.
    fn pick_at(&self, engine: &Engine, x: f64, y: f64, tolerance: f64) -> Option<Pick> {
        let at = self.view.to_mm([x, y]);
        if !at.is_finite() {
            return None;
        }
        let tolerance = tolerance / self.view.scale();
        if let Some(hit) = engine.outline_point_at(at, tolerance) {
            return Some(Pick::Point {
                piece: hit.piece,
                point: hit.point,
                mirrored: hit.mirrored,
            });
        }
        if let Some(hit) = engine.outline_at(at, tolerance) {
            return Some(Pick::Segment {
                piece: hit.piece,
                segment: hit.segment,
                mirrored: hit.mirrored,
            });
        }
        // No outline is near: what is near is on an inner line.
        if let Some(hit) = engine.point_at(at, tolerance) {
            return Some(Pick::Point {
                piece: hit.piece,
                point: hit.point,
                mirrored: hit.mirrored,
            });
        }
        engine.segment_at(at, tolerance).map(|hit| Pick::Segment {
            piece: hit.piece,
            segment: hit.segment,
            mirrored: engine
                .piece(hit.piece)
                .and_then(Piece::mirror)
                .is_some_and(|mirror| mirror.side(at) > 0.0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// Two 100 × 50 mm rectangles, at x = 0 and x = 200, and their points in outline order.
    fn engine() -> (Engine, [PieceId; 2], [[PointId; 4]; 2]) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        for x in [0.0, 200.0] {
            engine
                .apply(Command::AddPiece {
                    points: vec![p(x, 0.0), p(x + 100.0, 0.0), p(x + 100.0, 50.0), p(x, 50.0)],
                    name: "Piece".into(),
                })
                .unwrap();
        }
        let pieces: Vec<&Piece> = engine.pieces().collect();
        let ids = [pieces[0].id(), pieces[1].id()];
        let points = [0, 1].map(|i| [0, 1, 2, 3].map(|k| pieces[i].outline()[k].start));
        (engine, ids, points)
    }

    #[test]
    fn a_seam_over_a_dart_has_its_band_on_each_side_of_the_dart() {
        let (mut engine, [left, right], [l, r]) = engine();
        // A 20 mm dart in the left piece's top (A -> B), its middle at x = 50.
        engine
            .apply(Command::AddDart {
                segment: l[0],
                position: 50.0,
                width: 20.0,
                length: 30.0,
                angle: 0.0,
            })
            .unwrap();
        let side = EdgeSpan::new(left, l[0], l[1]);
        let whole = engine.span(&side).unwrap();
        assert_eq!(whole.segments.len(), 4, "the top with the legs");
        let sewn = engine.piece(left).unwrap().sewn_edge(&side).unwrap();
        assert_eq!(sewn.segments().count(), 2);
        assert!((sewn.length - 80.0).abs() < 1e-9);
        assert_eq!(sewn.runs.len(), 2, "the band on each side of the dart");
        assert_eq!(sewn.runs[0].path().start, p(0.0, 0.0));
        assert_eq!(sewn.runs[1].path().start, p(60.0, 0.0));
        // A seam there: a band for each run; a side without a dart is one.
        engine
            .apply(Command::AddSeam {
                a: side,
                b: EdgeSpan::new(right, r[0], r[1]),
            })
            .unwrap();
        let drawn = all_seams(&engine);
        let runs = drawn[0]
            .sides
            .each_ref()
            .map(|s| s.as_ref().unwrap().1.runs.len());
        assert_eq!(runs, [2, 1]);
    }

    fn segment(piece: PieceId, segment: PointId) -> Option<Pick> {
        Some(Pick::Segment {
            piece,
            segment,
            mirrored: false,
        })
    }

    fn point(piece: PieceId, point: PointId) -> Option<Pick> {
        Some(Pick::Point {
            piece,
            point,
            mirrored: false,
        })
    }

    /// A segment or a point of the mirrored half (ticket 36).
    fn image(pick: Option<Pick>) -> Option<Pick> {
        pick.map(|pick| match pick {
            Pick::Segment { piece, segment, .. } => Pick::Segment {
                piece,
                segment,
                mirrored: true,
            },
            Pick::Point { piece, point, .. } => Pick::Point {
                piece,
                point,
                mirrored: true,
            },
        })
    }

    fn sewn(result: SewClick) -> (EdgeSpan, EdgeSpan) {
        match result {
            SewClick::Sew { command } => match *command {
                Command::AddSeam { a, b } => (a, b),
                other => panic!("not a seam: {other:?}"),
            },
            other => panic!("not a seam: {other:?}"),
        }
    }

    #[test]
    fn two_clicks_make_a_seam() {
        let (engine, [left, right], [l, r]) = engine();
        let mut sew = SewState::default();
        assert!(matches!(sew.click(&engine, None, false), SewClick::Ignored));
        assert!(matches!(
            sew.click(&engine, segment(left, l[1]), false),
            SewClick::SideA
        ));
        let (a, b) = sewn(sew.click(&engine, segment(right, r[3]), false));
        assert_eq!(
            (a, b),
            (
                EdgeSpan::new(left, l[1], l[2]),
                EdgeSpan::new(right, r[3], r[0])
            )
        );
        assert_eq!(sew.side_a, None, "the next click starts a new seam");
    }

    #[test]
    fn side_a_grows_with_the_next_segment_or_shift() {
        let (engine, [left, right], [l, r]) = engine();
        let mut sew = SewState::default();
        sew.click(&engine, segment(left, l[1]), false);
        // The segment after B → C: C → D.
        assert!(matches!(
            sew.click(&engine, segment(left, l[2]), false),
            SewClick::Extended
        ));
        // A segment of side A: nothing.
        assert!(matches!(
            sew.click(&engine, segment(left, l[1]), true),
            SewClick::Ignored
        ));
        // The segment before: A → B (the walk goes back).
        assert!(matches!(
            sew.click(&engine, segment(left, l[0]), false),
            SewClick::Extended
        ));
        assert_eq!(sew.side_a, Some(EdgeSpan::new(left, l[0], l[3])));
        // The last segment would make the whole outline: it is side B.
        let (a, b) = sewn(sew.click(&engine, segment(left, l[3]), true));
        assert_eq!(a.from, l[0]);
        assert_eq!((b.from, b.to), (l[3], l[0]));

        // Shift adds a segment that is not next to side A; without Shift it is side B.
        let mut sew = SewState::default();
        sew.click(&engine, segment(right, r[0]), false);
        let (_, b) = sewn(sew.click(&engine, segment(right, r[2]), false));
        assert_eq!(b.from, r[2]);
        sew.click(&engine, segment(right, r[0]), false);
        assert!(matches!(
            sew.click(&engine, segment(right, r[2]), true),
            SewClick::Extended
        ));
        assert_eq!(sew.side_a, Some(EdgeSpan::new(right, r[0], r[3])));
    }

    #[test]
    fn two_points_pick_the_shorter_way() {
        let (engine, [left, right], [l, r]) = engine();
        let mut sew = SewState::default();
        assert!(matches!(
            sew.click(&engine, point(left, l[0]), false),
            SewClick::Point
        ));
        // A again: no point.
        assert!(matches!(
            sew.click(&engine, point(left, l[0]), false),
            SewClick::Ignored
        ));
        sew.click(&engine, point(left, l[2]), false);
        // C → A: C → D → A (150 mm) is not shorter than A → B → C (150 mm): the outline order.
        assert!(matches!(
            sew.click(&engine, point(left, l[0]), false),
            SewClick::SideA
        ));
        assert_eq!(sew.side_a, Some(EdgeSpan::new(left, l[2], l[0])));
        // On the right piece, A then D: D → A (50) is shorter than A → B → C → D (250).
        sew.click(&engine, point(right, r[0]), false);
        let (_, b) = sewn(sew.click(&engine, point(right, r[3]), false));
        assert_eq!((b.from, b.to), (r[3], r[0]));
        // A point, then a segment: the segment counts.
        sew.click(&engine, point(right, r[0]), false);
        assert!(matches!(
            sew.click(&engine, segment(right, r[1]), false),
            SewClick::SideA
        ));
        assert_eq!(sew.anchor, None);
    }

    /// [`engine`] with the left piece folded on its left side (D → A, x = 0): its mirrored half
    /// is from x = −100 to 0.
    fn folded() -> (Engine, [PieceId; 2], [[PointId; 4]; 2]) {
        let (mut engine, pieces, points) = engine();
        engine
            .apply(Command::SetFold {
                segment: points[0][3],
            })
            .unwrap();
        (engine, pieces, points)
    }

    #[test]
    fn a_segment_of_the_mirrored_half_is_a_side_on_it() {
        // Ticket 36.
        let (mut engine, [left, right], [l, r]) = folded();
        let mut sew = SewState::default();
        assert!(matches!(
            sew.click(&engine, image(segment(left, l[1])), false),
            SewClick::SideA
        ));
        assert_eq!(sew.side_a, Some(EdgeSpan::new(left, l[1], l[2]).mirror()));
        let (a, b) = sewn(sew.click(&engine, segment(right, r[3]), false));
        assert_eq!(
            (a, b),
            (
                EdgeSpan::new(left, l[1], l[2]).mirror(),
                EdgeSpan::new(right, r[3], r[0])
            )
        );
        let snapshot = engine.apply(Command::AddSeam { a, b }).unwrap();
        let seam = &snapshot.project.unwrap().seams[0];
        assert!(seam.a.mirrored && !seam.b.mirrored && !seam.mirror_sewn);
        // The same edge on the drawn half is another edge: side A, then the image is side B.
        sew.click(&engine, segment(left, l[1]), false);
        let (a, b) = sewn(sew.click(&engine, image(segment(left, l[1])), false));
        assert_eq!(
            (a.mirrored, b.mirrored, a.from, b.from),
            (false, true, l[1], l[1])
        );
    }

    #[test]
    fn side_a_grows_on_its_own_half_and_not_over_the_fold() {
        let (engine, [left, _], [l, _]) = folded();
        let mut sew = SewState::default();
        sew.click(&engine, image(segment(left, l[1])), false);
        // The image of the next segment: side A grows on the mirrored half.
        assert!(matches!(
            sew.click(&engine, image(segment(left, l[2])), false),
            SewClick::Extended
        ));
        assert_eq!(sew.side_a, Some(EdgeSpan::new(left, l[1], l[3]).mirror()));
        // The image of the first segment (after the fold segment): side A grows back, not over
        // the fold.
        assert!(matches!(
            sew.click(&engine, image(segment(left, l[0])), true),
            SewClick::Extended
        ));
        assert_eq!(sew.side_a, Some(EdgeSpan::new(left, l[0], l[3]).mirror()));
        // The same segment on the drawn half is not on side A's half: it is side B.
        let (a, b) = sewn(sew.click(&engine, segment(left, l[2]), false));
        assert!(a.mirrored && !b.mirrored);
        // A side cannot grow over the fold segment: from C → D, the segment A → B is two steps
        // away the way without the fold.
        sew.click(&engine, segment(left, l[2]), false);
        assert!(matches!(
            sew.click(&engine, segment(left, l[0]), true),
            SewClick::Extended
        ));
        assert_eq!(sew.side_a, Some(EdgeSpan::new(left, l[0], l[3])));
    }

    #[test]
    fn points_on_the_mirrored_half_pick_a_side_on_it() {
        let (engine, [left, _], [l, _]) = folded();
        let mut sew = SewState::default();
        // The image of B, then A (a fold end, on both halves): the image of A → B.
        assert!(matches!(
            sew.click(&engine, image(point(left, l[1])), false),
            SewClick::Point
        ));
        assert!(matches!(
            sew.click(&engine, point(left, l[0]), false),
            SewClick::SideA
        ));
        assert_eq!(sew.side_a, Some(EdgeSpan::new(left, l[0], l[1]).mirror()));
        // B, then the image of C: the halves differ, so the second point starts again.
        let mut sew = SewState::default();
        sew.click(&engine, point(left, l[1]), false);
        assert!(matches!(
            sew.click(&engine, image(point(left, l[2])), false),
            SewClick::Point
        ));
        // B, then the image of B: the same.
        assert!(matches!(
            sew.click(&engine, point(left, l[1]), false),
            SewClick::Point
        ));
        assert!(matches!(
            sew.click(&engine, image(point(left, l[1])), false),
            SewClick::Point
        ));
        // The two fold ends D and A: the way along the outline, not the fold segment (shorter).
        let mut sew = SewState::default();
        sew.click(&engine, point(left, l[3]), false);
        sew.click(&engine, point(left, l[0]), false);
        assert_eq!(sew.side_a, Some(EdgeSpan::new(left, l[0], l[3])));
    }

    #[test]
    fn a_side_on_a_mirrored_half_that_is_gone_is_forgotten() {
        let (mut engine, [left, right], [l, r]) = folded();
        let mut sew = SewState::default();
        sew.click(&engine, image(segment(left, l[1])), false);
        engine.apply(Command::ClearFold { piece: left }).unwrap();
        assert!(matches!(
            sew.click(&engine, segment(right, r[0]), false),
            SewClick::SideA
        ));
        let mut sew = SewState::default();
        let (mut engine, [left, _], [l, _]) = folded();
        sew.click(&engine, image(point(left, l[1])), false);
        engine.apply(Command::ClearFold { piece: left }).unwrap();
        sew.drop_stale(&engine);
        assert_eq!(sew.anchor, None);
    }

    #[test]
    fn a_side_a_that_is_gone_is_forgotten() {
        let (mut engine, [left, right], [l, r]) = engine();
        let mut sew = SewState::default();
        sew.click(&engine, segment(left, l[1]), false);
        engine
            .apply(Command::DeletePieces { pieces: vec![left] })
            .unwrap();
        assert!(matches!(
            sew.click(&engine, segment(right, r[0]), false),
            SewClick::SideA
        ));
    }
    #[test]
    fn undo_steps_back_one_click_and_redo_steps_forward_until_a_new_click() {
        let (engine, [left, right], [l, r]) = engine();
        let mut sew = SewState::default();
        assert_eq!((sew.undo_step(), sew.redo_step(0)), (None, None));
        assert!(!sew.step_back(&engine, 0));

        // A first point, then side A between two points (one edge), then the next edge.
        sew.click(&engine, point(left, l[0]), false);
        assert_eq!(sew.undo_step(), Some("point"));
        sew.click(&engine, point(left, l[1]), false);
        let one_edge = Some(EdgeSpan::new(left, l[0], l[1]));
        assert_eq!(sew.side_a, one_edge);
        assert_eq!(sew.undo_step(), Some("edge"));
        sew.click(&engine, segment(left, l[1]), false);
        let two_edges = Some(EdgeSpan::new(left, l[0], l[2]));
        assert_eq!(sew.side_a, two_edges);
        // A click that changes nothing (an edge of side A) is not a step.
        sew.click(&engine, segment(left, l[1]), false);
        assert_eq!(sew.undo.len(), 3);

        assert!(sew.step_back(&engine, 7));
        assert_eq!(sew.side_a, one_edge, "Undo: without the last edge");
        assert_eq!(sew.redo_step(7), Some("edge"));
        assert!(sew.step_back(&engine, 7));
        assert_eq!((sew.side_a, sew.anchor), (None, Some((left, l[0], false))));
        assert_eq!(sew.undo_step(), Some("point"));
        assert_eq!(sew.redo_step(7), Some("edge"));
        assert!(sew.step_forward(&engine, 7));
        assert_eq!(sew.side_a, one_edge, "Redo: side A again");
        assert!(sew.step_forward(&engine, 7));
        assert_eq!(sew.side_a, two_edges);
        assert!(!sew.step_forward(&engine, 7));

        // A click that changes the picks: no Redo (the revision rule is RedoStack's, redo.rs).
        assert!(sew.step_back(&engine, 8));
        assert!(sew.step_back(&engine, 8));
        sew.click(&engine, segment(left, l[3]), false);
        assert_eq!(sew.redo_step(8), None);

        // The seam ends the steps (it is a command: Undo undoes it in the engine).
        assert!(matches!(
            sew.click(&engine, segment(right, r[0]), false),
            SewClick::Sew { .. }
        ));
        assert_eq!((sew.undo_step(), sew.redo_step(8)), (None, None));

        // Cancel ends them too.
        sew.click(&engine, segment(left, l[1]), false);
        assert_eq!(sew.undo_step(), Some("edge"));
        assert!(sew.cancel());
        assert_eq!((sew.side_a, sew.undo_step()), (None, None));
        assert!(!sew.cancel());
    }

    /// v2 ticket 26: the tool sews an edge of one piece onto a part of an inner line of another.
    #[test]
    fn an_edge_and_a_line_inside_a_piece_make_a_seam() {
        let (mut engine, [a, b], [_, at_b]) = engine();
        let corner = engine.piece(b).unwrap().point(at_b[0]).unwrap();
        let points = [20.0, 40.0, 60.0].map(|x| p(corner.x + x, corner.y + 30.0));
        engine
            .apply(Command::AddInternalLine {
                piece: b,
                points: points.to_vec(),
            })
            .unwrap();
        let line = engine.piece(b).unwrap().internal_lines()[0]
            .points()
            .to_vec();
        let edge = engine.piece(a).unwrap().outline()[0].start;
        let mut sew = SewState::default();
        assert!(matches!(
            sew.click(&engine, segment(a, edge), false),
            SewClick::SideA
        ));
        // Two points of the line, in either order, give the part between them in line order.
        assert!(matches!(
            sew.click(&engine, point(b, line[2]), false),
            SewClick::Point
        ));
        let (_, side_b) = sewn(sew.click(&engine, point(b, line[0]), false));
        assert_eq!((side_b.from, side_b.to), (line[0], line[2]));
        // A segment of the line, grown by the next one.
        sew.cancel();
        sew.click(&engine, segment(b, line[0]), false);
        assert!(matches!(
            sew.click(&engine, segment(b, line[1]), false),
            SewClick::Extended
        ));
        let (side_a, _) = sewn(sew.click(&engine, segment(a, edge), false));
        assert_eq!((side_a.from, side_a.to), (line[0], line[2]));
    }
}
