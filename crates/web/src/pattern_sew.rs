//! The seams on the 2D canvas and the Sew tool (ticket 10).
//!
//! Drawing (design system, PatternCanvas): each side of a seam has a band in its seam color
//! (`seam-1` … `seam-8` at 35 %, 6 px) inside the piece along the edge, and two arrow heads on the
//! edge (at 1/4 and 3/4 of its length) in the sewing direction: side A from `a.from` to `a.to`,
//! side B from its start ([`Seam::b_start`]). The start of A is sewn to the start of B. The
//! selected seams (UI state, from the seams list) have both sides in the selection color. The tag
//! chips ("S1") are HTML over the canvas: `seamTags()` gives their positions after each frame.
//!
//! The Sew tool (UI state, not commands; only the finished seam is a command):
//! - A click or a tap on a segment picks it as side A. A click on a point, then on another point
//!   of the same piece, picks the outline between them (the shorter way) as a side.
//! - While side A is picked: a click on the segment just before or just after it on the same
//!   piece, or a Shift-click on any segment of that piece, adds the segments to side A (it walks
//!   along the outline the shorter way).
//! - A click on another segment (or a second point pair) picks side B, and `sewClick` gives the
//!   `addSeam` command: one undo step. Esc (`sewCancel`) cancels.
//!
//! Positions come in CSS px from the top-left corner of the canvas, tolerances in CSS px.

use serde::Serialize;
use toile_engine::geometry::Point;
use toile_engine::{Command, EdgeSpan, Engine, Piece, PieceId, PointId, SEAM_COLORS, Seam, SeamId};
use toile_render::{SEAM_BANDS, SEAM_MARKS, StrokeStyle, Strokes};
use wasm_bindgen::prelude::*;

use crate::pattern_canvas::PatternCanvas;
use crate::to_js;

#[wasm_bindgen(typescript_custom_section)]
const SEW_TYPES: &'static str = r#"
/** A stable seam ID, from the same counter as pieces and points. */
export type SeamId = number;

/** One side of a seam: the outline of a piece from the point `from` to the point `to`, in outline order (one or more segments; it can go over the end of the outline list). */
export interface EdgeSpan {
  piece: PieceId;
  from: PointId;
  to: PointId;
}

/** One side of a seam in the snapshot. */
export interface SeamSideSnapshot {
  piece: PieceId;
  from: PointId;
  to: PointId;
  /** The segments of the side (by start point), in outline order. */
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
  /** True if the difference is more than the tolerance (3 mm). */
  unequal: boolean;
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
  /** The length of side A, mm, once it is picked. */
  length: number | null;
  /** The number of segments of side A. */
  segments: number;
  /** The tag of the seam that the tool makes: "S3". */
  tag: string;
}

/**
 * Where the canvas shows the tag of one side of a seam: (x, y) CSS px from the top-left corner of
 * the canvas, a little inside the piece from the middle of the side. (nx, ny) is the unit
 * direction into the piece: the tag goes on that side of (x, y), so it does not cover the edge.
 */
export interface SeamTag {
  seam: SeamId;
  side: "a" | "b";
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

/// What the Sew tool's pointer is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pick {
    Segment { piece: PieceId, segment: PointId },
    Point { piece: PieceId, point: PointId },
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum SewClick {
    SideA,
    Extended,
    Point,
    Sew { command: Command },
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
}

#[derive(Debug, Serialize)]
struct SeamTag {
    seam: SeamId,
    side: &'static str,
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
    anchor: Option<(PieceId, PointId)>,
    /// What the mouse or the pen is on (hover). Only a hint: nothing depends on it.
    hover: Option<Pick>,
}

impl SewState {
    /// Forgets side A and the first point if the project no longer has them (an undo).
    fn drop_stale(&mut self, engine: &Engine) {
        if self.side_a.is_some_and(|a| engine.span(&a).is_none()) {
            self.side_a = None;
        }
        if self
            .anchor
            .is_some_and(|(piece, point)| point_index(engine, piece, point).is_none())
        {
            self.anchor = None;
        }
    }

    fn click(&mut self, engine: &Engine, pick: Option<Pick>, extend: bool) -> SewClick {
        self.drop_stale(engine);
        let Some(pick) = pick else {
            return SewClick::Ignored;
        };
        match pick {
            Pick::Point { piece, point } => {
                if let Some((anchor_piece, anchor)) = self.anchor {
                    if anchor == point {
                        self.anchor = None;
                        return SewClick::Ignored;
                    }
                    if anchor_piece == piece
                        && let Some(span) = shorter_span(engine, piece, anchor, point)
                    {
                        self.anchor = None;
                        return self.side_done(span);
                    }
                }
                self.anchor = Some((piece, point));
                SewClick::Point
            }
            Pick::Segment { piece, segment } => {
                self.anchor = None;
                let Some(owner) = engine.piece(piece) else {
                    return SewClick::Ignored;
                };
                let Some(end) = owner.segment_end(segment) else {
                    return SewClick::Ignored;
                };
                if let Some(a) = self.side_a.filter(|a| a.piece == piece) {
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
                self.side_done(EdgeSpan {
                    piece,
                    from: segment,
                    to: end,
                })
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
                command: Command::AddSeam { a, b: span },
            },
        }
    }

    /// Side A and the first point are drawn in the overlay layer, with what the pointer is on.
    pub(crate) fn draw_overlay(&self, strokes: &mut Strokes, engine: &Engine) {
        let band = SEAM_BANDS[color_of(engine.next_seam_number())];
        let in_a = |piece: PieceId, segment: PointId| {
            self.side_a.is_some_and(|a| {
                a.piece == piece
                    && engine
                        .piece(piece)
                        .and_then(|p| p.span_segments(a.from, a.to))
                        .is_some_and(|segments| segments.contains(&segment))
            })
        };
        if let Some(a) = self.side_a
            && let (Some(piece), Some(geometry)) = (engine.piece(a.piece), engine.span(&a))
        {
            let path = geometry.path();
            strokes.band(&path, band, piece.is_clockwise());
            strokes.path(&path, StrokeStyle::Selection);
        }
        match self.hover {
            Some(Pick::Segment { piece, segment }) if !in_a(piece, segment) => {
                if let Some(owner) = engine.piece(piece)
                    && let Some((from, curve)) = owner.segment(segment)
                {
                    let path = toile_engine::geometry::Path {
                        start: from,
                        segments: vec![curve],
                        closed: false,
                    };
                    strokes.band(&path, band, owner.is_clockwise());
                }
            }
            Some(Pick::Point { piece, point }) if self.anchor.is_none_or(|a| a.1 != point) => {
                if let Some(at) = engine.piece(piece).and_then(|p| p.point(point)) {
                    strokes.handle(at, false);
                }
            }
            _ => {}
        }
        if let Some((piece, point)) = self.anchor
            && let Some(at) = engine.piece(piece).and_then(|p| p.point(point))
        {
            strokes.handle(at, true);
        }
    }
}

/// The color pair of a tag number.
fn color_of(number: u32) -> usize {
    (number.saturating_sub(1) % SEAM_COLORS) as usize
}

fn point_index(engine: &Engine, piece: PieceId, point: PointId) -> Option<PointId> {
    engine
        .piece(piece)?
        .outline()
        .iter()
        .find(|s| s.start == point)
        .map(|s| s.start)
}

/// The outline between two points of a piece, the shorter way (by length).
fn shorter_span(engine: &Engine, piece: PieceId, p: PointId, q: PointId) -> Option<EdgeSpan> {
    let owner = engine.piece(piece)?;
    let forward = owner.span(p, q)?.length;
    let backward = owner.span(q, p)?.length;
    let (from, to) = if forward <= backward { (p, q) } else { (q, p) };
    Some(EdgeSpan { piece, from, to })
}

/// Side A with the segment from `segment` to `end` added: forward (A ends at `end`) or backward
/// (A starts at `segment`), the way that adds fewer segments. `None` if both ways make the whole
/// outline.
fn extend_span(piece: &Piece, a: EdgeSpan, segment: PointId, end: PointId) -> Option<EdgeSpan> {
    let current = piece.span_segments(a.from, a.to)?.len();
    let forward = EdgeSpan { to: end, ..a };
    let backward = EdgeSpan { from: segment, ..a };
    [forward, backward]
        .into_iter()
        .filter_map(|span| {
            let count = piece.span_segments(span.from, span.to)?.len();
            (count > current).then_some((count, span))
        })
        .min_by_key(|(count, _)| *count)
        .map(|(_, span)| span)
}

/// The seam bands, under the outlines.
pub(crate) fn draw_seam_bands(strokes: &mut Strokes, engine: &Engine) {
    for seam in engine.seams() {
        let band = SEAM_BANDS[seam.color() as usize];
        for side in [seam.a, seam.b] {
            if let (Some(piece), Some(geometry)) = (engine.piece(side.piece), engine.span(&side)) {
                strokes.band(&geometry.path(), band, piece.is_clockwise());
            }
        }
    }
}

/// The selected seams in the selection color and the direction arrows of all seams, over the
/// outlines.
pub(crate) fn draw_seam_marks(strokes: &mut Strokes, engine: &Engine, sew: &SewState) {
    for seam in engine.seams() {
        if sew.selected.binary_search(&seam.id).is_err() {
            continue;
        }
        for side in [seam.a, seam.b] {
            if let Some(geometry) = engine.span(&side) {
                strokes.path(&geometry.path(), StrokeStyle::Selection);
            }
        }
    }
    for seam in engine.seams() {
        let mark = SEAM_MARKS[seam.color() as usize];
        for (side, forward) in sides(seam) {
            let Some(geometry) = engine.span(&side) else {
                continue;
            };
            for fraction in ARROWS {
                let (at, direction) = geometry.at_length(fraction * geometry.length);
                if let Some(d) = direction {
                    let sign = if forward { 1.0 } else { -1.0 };
                    strokes.arrow(at, Point::new(d.x * sign, d.y * sign), mark);
                }
            }
        }
    }
}

/// The two sides of a seam, each with true if it is sewn in its outline order.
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

    /// Forgets side A and the first point (Esc, another tool). False if there was nothing.
    #[wasm_bindgen(js_name = sewCancel)]
    pub fn sew_cancel(&mut self) -> bool {
        let had = self.sew.side_a.take().is_some() | self.sew.anchor.take().is_some();
        self.overlay_version += 1;
        had
    }

    /// The Sew tool's state.
    #[wasm_bindgen(js_name = sewState, unchecked_return_type = "SewSnapshot")]
    pub fn sew_state(&mut self) -> Result<JsValue, JsError> {
        let engine = self.engine.borrow();
        self.sew.drop_stale(&engine);
        let geometry = self.sew.side_a.and_then(|a| engine.span(&a));
        to_js(&SewSnapshot {
            side: if self.sew.side_a.is_some() { "b" } else { "a" },
            point: self.sew.anchor.is_some(),
            length: geometry.as_ref().map(|g| g.length),
            segments: geometry.map_or(0, |g| g.segments.len()),
            tag: format!("S{}", engine.next_seam_number()),
        })
    }

    /// The tag positions of the seams: at the middle of each side, inside the piece.
    #[wasm_bindgen(js_name = seamTags, unchecked_return_type = "SeamTag[]")]
    pub fn seam_tags(&self) -> Result<JsValue, JsError> {
        let engine = self.engine.borrow();
        let mut tags = Vec::new();
        for seam in engine.seams() {
            for (name, side) in [("a", seam.a), ("b", seam.b)] {
                let (Some(piece), Some(geometry)) = (engine.piece(side.piece), engine.span(&side))
                else {
                    continue;
                };
                let (at, direction) = geometry.at_length(0.5 * geometry.length);
                // The inside is on the right of the direction of travel for a clockwise outline.
                let side_sign = if piece.is_clockwise() { 1.0 } else { -1.0 };
                let inside = direction.map_or(Point::default(), |d| {
                    Point::new(-d.y * side_sign, d.x * side_sign)
                });
                let center = self.view.to_css(at);
                tags.push(SeamTag {
                    seam: seam.id,
                    side: name,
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
    /// The outline point or the outline segment under (x, y) CSS px: a point within the
    /// tolerance wins. Internal lines (ticket 08) are not edges: the tool does not see them.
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
            });
        }
        engine.outline_at(at, tolerance).map(|hit| Pick::Segment {
            piece: hit.piece,
            segment: hit.segment,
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
        engine.apply(Command::NewProject).unwrap();
        for x in [0.0, 200.0] {
            engine
                .apply(Command::AddPiece {
                    points: vec![p(x, 0.0), p(x + 100.0, 0.0), p(x + 100.0, 50.0), p(x, 50.0)],
                })
                .unwrap();
        }
        let pieces: Vec<&Piece> = engine.pieces().collect();
        let ids = [pieces[0].id(), pieces[1].id()];
        let points = [0, 1].map(|i| [0, 1, 2, 3].map(|k| pieces[i].outline()[k].start));
        (engine, ids, points)
    }

    fn segment(piece: PieceId, segment: PointId) -> Option<Pick> {
        Some(Pick::Segment { piece, segment })
    }

    fn point(piece: PieceId, point: PointId) -> Option<Pick> {
        Some(Pick::Point { piece, point })
    }

    fn sewn(result: SewClick) -> (EdgeSpan, EdgeSpan) {
        match result {
            SewClick::Sew {
                command: Command::AddSeam { a, b },
            } => (a, b),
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
                EdgeSpan {
                    piece: left,
                    from: l[1],
                    to: l[2]
                },
                EdgeSpan {
                    piece: right,
                    from: r[3],
                    to: r[0]
                }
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
        assert_eq!(
            sew.side_a,
            Some(EdgeSpan {
                piece: left,
                from: l[0],
                to: l[3]
            })
        );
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
        assert_eq!(
            sew.side_a,
            Some(EdgeSpan {
                piece: right,
                from: r[0],
                to: r[3]
            })
        );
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
        assert_eq!(
            sew.side_a,
            Some(EdgeSpan {
                piece: left,
                from: l[2],
                to: l[0]
            })
        );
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
}
