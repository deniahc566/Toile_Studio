//! An internal line while the user draws it with the Internal line tool (ticket 08), before it is
//! a line of the piece.
//!
//! UI state, like [`crate::draft::Draft`]: not in the project, not in the undo history, not saved.
//! Only the finished line is a command ([`LineDraft::command`]: `AddInternalLine`, one undo step).
//! The first click chooses the piece (the piece under the pointer); each next point must be inside
//! that piece or on its outline, and so must the straight line to it, else the click adds nothing
//! and says why ([`LineClick::Outside`]).
//!
//! Where a point goes: on an outline point within the hit tolerance; else on the outline within
//! the tolerance (the nearest position); else on the grid when snap is on and the grid point is
//! inside the piece; else at the pointer. A click on the last point (the second click of a double
//! click) finishes the line.
//!
//! Undo removes the last point and Redo puts it back while nothing else changed (ticket 43), as
//! for the Draw tool's outline ([`crate::draft::Draft::put_back`], [`RedoStack`]).

use crate::Engine;
use crate::command::Command;
use crate::geometry::{Path, Point, Segment};
use crate::id::PieceId;
use crate::piece::{FoldedCut, MIN_SEGMENT_LENGTH, Piece};
use crate::redo::RedoStack;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LineDraft {
    /// The piece of the first point. It stays when the last point goes (Undo), so Redo finds it
    /// again; [`LineDraft::piece`] gives it only while the line has points.
    piece: Option<PieceId>,
    points: Vec<Point>,
    /// Where the next point goes. `None` when the pointer is not on the canvas.
    cursor: Option<Point>,
    /// True when the cursor is on the last point and a click finishes the line.
    finishing: bool,
    /// The points that `remove_last` removed, for `put_back`.
    removed: RedoStack<Point>,
    /// The line is for the Cut tool: on a piece on the fold it may be drawn over both halves
    /// ([`Piece::folded_cut`]).
    cut: bool,
}

/// What a click did to the line draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineClick {
    /// The click added a point.
    Added,
    /// The click was on the last point: send [`LineDraft::command`] to finish the line.
    Finish,
    /// Nothing: the point, or the line to it, is outside the piece.
    Outside,
    /// Nothing: the first click is not on a piece.
    NoPiece,
    /// Nothing: a click on (or within the tolerance of) the only point, or not a position.
    Ignored,
}

impl LineDraft {
    /// The piece of the line: chosen by the first click. None while the line has no points.
    pub fn piece(&self) -> Option<PieceId> {
        self.piece.filter(|_| !self.points.is_empty())
    }

    /// The placed points, in mm, in order.
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    pub fn cursor(&self) -> Option<Point> {
        self.cursor
    }

    /// True when the cursor is on the last point: a click there finishes the line.
    pub fn finishing(&self) -> bool {
        self.finishing
    }

    /// True with 2 or more points: Enter or a click on the last point finishes the line.
    pub fn can_finish(&self) -> bool {
        self.points.len() >= 2
    }

    /// Says which tool draws: the Cut tool (true) or the Internal line tool.
    pub fn set_cut(&mut self, cut: bool) {
        self.cut = cut;
    }

    /// The Cut tool on a piece on the fold: what the line, with the pointer, cuts on the piece's
    /// own half, and the image of it on the other half.
    pub fn folded_cut(&self, engine: &Engine) -> Option<(FoldedCut, Vec<Point>)> {
        let piece = engine.piece(self.piece().filter(|_| self.cut)?)?;
        let mirror = piece.mirror()?;
        let mut points = self.points.clone();
        points.extend(self.cursor.filter(|_| !self.finishing).filter(|&c| {
            points
                .last()
                .is_some_and(|l| l.distance(c) > MIN_SEGMENT_LENGTH)
        }));
        if points.len() < 2 {
            return None;
        }
        let cut = piece.folded_cut(&points);
        let image = cut.points.iter().map(|&p| mirror.point(p)).collect();
        Some((cut, image))
    }

    /// Moves the cursor to the pointer at `at` (mm). `tolerance` (mm) is the hit tolerance: the
    /// distance to the last point that finishes the line, and to the outline that a point snaps
    /// to. `grid` is the snap step (mm), if snap is on.
    pub fn hover(&mut self, engine: &Engine, at: Point, tolerance: f64, grid: Option<f64>) {
        if !at.is_finite() {
            self.leave();
            return;
        }
        let last = self.points.last().copied().filter(|_| self.can_finish());
        if let Some(last) = last
            && last.distance(at) <= tolerance
        {
            self.finishing = true;
            self.cursor = Some(last);
            return;
        }
        self.finishing = false;
        let piece = self.piece().or_else(|| engine.piece_at(at, tolerance));
        self.cursor = Some(match piece {
            Some(piece) => self.place(engine, piece, at, tolerance, grid),
            None => grid.map_or(at, |step| at.snap_to_grid(step)),
        });
    }

    /// The pointer left the canvas: no cursor and no rubber band.
    pub fn leave(&mut self) {
        self.cursor = None;
        self.finishing = false;
    }

    /// A click or a tap at `at` (mm): adds a point at the cursor, asks to finish, or says why it
    /// added nothing.
    pub fn click(
        &mut self,
        engine: &Engine,
        at: Point,
        tolerance: f64,
        grid: Option<f64>,
    ) -> LineClick {
        self.hover(engine, at, tolerance, grid);
        if self.finishing {
            return LineClick::Finish;
        }
        let Some(point) = self.cursor else {
            return LineClick::Ignored;
        };
        let Some(id) = self.piece().or_else(|| engine.piece_at(at, tolerance)) else {
            return LineClick::NoPiece;
        };
        let Some(piece) = engine.piece(id) else {
            // The piece is gone (an undo): start again.
            self.clear();
            return LineClick::NoPiece;
        };
        if self
            .points
            .last()
            .is_some_and(|last| last.distance(point) < tolerance.max(MIN_SEGMENT_LENGTH))
        {
            return LineClick::Ignored;
        }
        // A cut may be drawn over the whole of a piece on the fold.
        let whole = self.cut && piece.fold().is_some();
        let inside = match self.points.last() {
            Some(&last) if whole => piece.full_chord_inside(last, point),
            Some(&last) => piece.chord_inside(last, point),
            None if whole => piece.full_contains_or_on(point),
            None => piece.contains_or_on(point),
        };
        if !inside {
            return LineClick::Outside;
        }
        self.piece = Some(id);
        self.points.push(point);
        self.removed.clear();
        LineClick::Added
    }

    /// Removes the last point (Backspace, Undo). False if there was none. `revision` is the
    /// project's revision now: [`LineDraft::put_back`] puts the point back only at the same
    /// revision.
    pub fn remove_last(&mut self, revision: u64) -> bool {
        let Some(point) = self.points.pop() else {
            return false;
        };
        self.removed.push(point, revision);
        if !self.can_finish() {
            self.finishing = false;
        }
        true
    }

    /// True if [`LineDraft::put_back`] can put a removed point back at the project's `revision`.
    pub fn can_put_back(&self, revision: u64) -> bool {
        self.removed.can(revision)
    }

    /// Puts back the last point that [`LineDraft::remove_last`] removed (Redo); the line keeps its
    /// piece.
    /// False if no point was removed, or if a point was added or the project changed since.
    pub fn put_back(&mut self, revision: u64) -> bool {
        let Some(point) = self.removed.pop(revision) else {
            return false;
        };
        self.points.push(point);
        self.finishing = false;
        true
    }

    /// Removes all points (Esc, a tool change, or after the line was added). Nothing can be put
    /// back after it.
    pub fn clear(&mut self) {
        self.points.clear();
        self.removed.clear();
        self.piece = None;
        self.finishing = false;
    }

    /// The command that adds the line, with 2 or more points.
    pub fn command(&self) -> Option<Command> {
        let piece = self.piece()?;
        self.can_finish().then(|| Command::AddInternalLine {
            piece,
            points: self.points.clone(),
        })
    }

    /// The placed points as an open path (no path for fewer than 2 points).
    pub fn path(&self) -> Option<Path> {
        let (&start, rest) = self.points.split_first()?;
        (!rest.is_empty()).then(|| Path {
            start,
            segments: rest.iter().map(|&to| Segment::Line { to }).collect(),
            closed: false,
        })
    }

    /// The line from the last point to the cursor, if both exist.
    pub fn rubber_band(&self) -> Option<(Point, Point)> {
        Some((*self.points.last()?, self.cursor?))
    }
}

impl LineDraft {
    /// [`place`]; for a cut, a pointer on the mirrored half of a piece on the fold is placed as
    /// its image on the own half is, and taken back.
    fn place(
        &self,
        engine: &Engine,
        id: PieceId,
        at: Point,
        tolerance: f64,
        grid: Option<f64>,
    ) -> Point {
        let mirror = engine
            .piece(id)
            .filter(|_| self.cut)
            .and_then(Piece::image_mirror)
            .filter(|m| m.side(at) > 0.0);
        match mirror {
            Some(mirror) => {
                mirror.point(place(engine, id, mirror.point(at), tolerance, grid, true))
            }
            None => place(engine, id, at, tolerance, grid, self.cut),
        }
    }
}

/// Where a point at `at` goes in `piece`: an outline point, the outline, the grid, or `at`.
fn place(
    engine: &Engine,
    piece: PieceId,
    at: Point,
    tolerance: f64,
    grid: Option<f64>,
    cut: bool,
) -> Point {
    let Some(piece) = engine.piece(piece) else {
        return at;
    };
    let corner = piece
        .outline()
        .iter()
        .filter_map(|s| piece.point(s.start))
        .filter(|p| p.distance(at) <= tolerance)
        .min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)));
    if let Some(corner) = corner {
        return corner;
    }
    let flatten = (tolerance * 0.25).clamp(1e-3, 0.5);
    let outline =
        piece
            .nearest_outline_position(at, flatten)
            .and_then(|(segment, fraction, distance)| {
                Some((piece.outline_position(segment, fraction)?.0, distance))
            });
    // The fold is no place for a line inside the piece, but a cut ends on it.
    let fold = piece.fold_line().filter(|_| cut).map(|(a, b)| {
        let (t, distance) = Segment::Line { to: b }.nearest(a, at, flatten);
        (a.lerp(b, t), distance)
    });
    if let Some((on, distance)) = [outline, fold]
        .into_iter()
        .flatten()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        && distance <= tolerance
    {
        return on;
    }
    if let Some(step) = grid {
        let snapped = at.snap_to_grid(step);
        if piece.contains_or_on(snapped) {
            return snapped;
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// A 100 × 100 mm square at the origin.
    fn engine() -> Engine {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 100.0), p(0.0, 100.0)],
                name: "Piece".into(),
            })
            .unwrap();
        engine
    }

    #[test]
    fn a_cut_line_is_drawn_over_both_halves_of_a_piece_on_the_fold() {
        let mut engine = engine();
        let piece = engine.pieces().next().unwrap().id();
        let fold = engine.piece(piece).unwrap().outline()[3].start;
        engine.apply(Command::SetFold { segment: fold }).unwrap();
        // The Internal line tool keeps to the drawn half.
        let mut draft = LineDraft::default();
        assert_eq!(
            draft.click(&engine, p(100.0, 40.0), 1.0, None),
            LineClick::Added
        );
        assert_eq!(
            draft.click(&engine, p(-50.0, 40.0), 1.0, None),
            LineClick::Outside
        );
        assert_eq!(draft.folded_cut(&engine), None);

        let mut draft = LineDraft::default();
        draft.set_cut(true);
        assert_eq!(
            draft.click(&engine, p(-99.6, 40.0), 1.0, None),
            LineClick::Added
        );
        assert_eq!(
            draft.points(),
            [p(-100.0, 40.0)],
            "snapped to the mirrored outline"
        );
        // A click right beside the fold is on it.
        draft.hover(&engine, p(0.7, 40.0), 1.0, None);
        assert_eq!(draft.cursor(), Some(p(0.0, 40.0)), "snapped to the fold");
        draft.hover(&engine, p(100.3, 40.0), 1.0, None);
        let (cut, image) = draft.folded_cut(&engine).unwrap();
        assert_eq!(cut.points, [p(100.0, 40.0), p(0.0, 40.0)]);
        assert_eq!(image, [p(-100.0, 40.0), p(0.0, 40.0)]);
        assert_eq!(
            draft.click(&engine, p(100.3, 40.0), 1.0, None),
            LineClick::Added
        );
        let Some(Command::AddInternalLine { points, .. }) = draft.command() else {
            panic!("no line");
        };
        engine.apply(Command::CutPiece { piece, points }).unwrap();
        assert_eq!(engine.pieces().count(), 2);
    }

    #[test]
    fn clicks_add_points_and_a_click_on_the_last_point_finishes() {
        let mut engine = engine();
        let piece = engine.pieces().next().unwrap().id();
        let mut draft = LineDraft::default();
        assert_eq!(draft.command(), None);
        assert_eq!(
            draft.click(&engine, p(200.0, 50.0), 1.0, None),
            LineClick::NoPiece
        );
        assert_eq!(
            draft.click(&engine, p(21.0, 19.0), 1.0, Some(10.0)),
            LineClick::Added
        );
        assert_eq!(draft.piece(), Some(piece));
        assert_eq!(draft.points(), [p(20.0, 20.0)], "snapped to the grid");
        assert_eq!(
            draft.click(&engine, p(20.5, 20.0), 1.0, None),
            LineClick::Ignored
        );
        // Outside the piece, and a point on the outline near the pointer.
        assert_eq!(
            draft.click(&engine, p(150.0, 50.0), 1.0, None),
            LineClick::Outside
        );
        assert_eq!(
            draft.click(&engine, p(100.8, 50.0), 1.0, Some(10.0)),
            LineClick::Added
        );
        assert_eq!(draft.points()[1], p(100.0, 50.0));
        // Near a corner: on the corner.
        draft.hover(&engine, p(99.5, 99.4), 1.0, None);
        assert_eq!(draft.cursor(), Some(p(100.0, 100.0)));
        assert_eq!(draft.rubber_band(), Some((p(100.0, 50.0), p(100.0, 100.0))));
        // On the last point: finish.
        draft.hover(&engine, p(100.3, 50.2), 1.0, None);
        assert!(draft.finishing());
        assert_eq!(
            draft.click(&engine, p(100.3, 50.2), 1.0, None),
            LineClick::Finish
        );
        let command = draft.command().unwrap();
        assert_eq!(
            command,
            Command::AddInternalLine {
                piece,
                points: vec![p(20.0, 20.0), p(100.0, 50.0)]
            }
        );
        engine.apply(command).unwrap();
        assert_eq!(engine.piece(piece).unwrap().internal_lines().len(), 1);
        assert_eq!(draft.path().unwrap().segments.len(), 1);
        assert!(draft.remove_last(0));
        assert!(draft.remove_last(0));
        assert_eq!(draft.piece(), None);
        assert!(!draft.remove_last(0));
        // Redo puts the points back, and the piece with the first one.
        assert!(draft.put_back(0));
        assert_eq!(draft.piece(), Some(piece));
        assert!(draft.put_back(0));
        assert_eq!(draft.points(), [p(20.0, 20.0), p(100.0, 50.0)]);
        assert!(draft.can_finish());
        assert!(!draft.put_back(0));
        // Not after a new point (the revision rule is RedoStack's, redo.rs).
        assert!(draft.remove_last(4));
        assert_eq!(
            draft.click(&engine, p(30.0, 30.0), 1.0, None),
            LineClick::Added
        );
        assert!(!draft.can_put_back(4));
        draft.clear();
        assert_eq!(draft.piece(), None);
    }

    #[test]
    fn a_line_out_of_a_concave_piece_is_refused_at_the_click() {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        // An L: the square (50..100, 0..50) is outside.
        engine
            .apply(Command::AddPiece {
                points: vec![
                    p(0.0, 0.0),
                    p(50.0, 0.0),
                    p(50.0, 50.0),
                    p(100.0, 50.0),
                    p(100.0, 100.0),
                    p(0.0, 100.0),
                ],
                name: "Piece".into(),
            })
            .unwrap();
        let mut draft = LineDraft::default();
        assert_eq!(
            draft.click(&engine, p(25.0, 25.0), 1.0, None),
            LineClick::Added
        );
        assert_eq!(
            draft.click(&engine, p(90.0, 60.0), 1.0, None),
            LineClick::Outside
        );
        assert_eq!(
            draft.click(&engine, p(25.0, 75.0), 1.0, None),
            LineClick::Added
        );
        assert_eq!(
            draft.click(&engine, p(90.0, 60.0), 1.0, None),
            LineClick::Added
        );
        draft.clear();
        assert_eq!(draft.points(), []);
        assert_eq!(draft.piece(), None);
    }
}
