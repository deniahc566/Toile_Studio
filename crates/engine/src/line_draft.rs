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
//! for the Draw tool's outline ([`crate::draft::Draft::put_back`]).

use crate::Engine;
use crate::command::Command;
use crate::geometry::{Path, Point, Segment};
use crate::id::PieceId;
use crate::piece::MIN_SEGMENT_LENGTH;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LineDraft {
    piece: Option<PieceId>,
    points: Vec<Point>,
    /// Where the next point goes. `None` when the pointer is not on the canvas.
    cursor: Option<Point>,
    /// True when the cursor is on the last point and a click finishes the line.
    finishing: bool,
    /// The points that `remove_last` removed (the last one removed last), for `put_back`.
    removed: Vec<Point>,
    /// The piece of the removed points, and the project revision when `removed` got its last point.
    removed_piece: Option<PieceId>,
    removed_at: u64,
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
    /// The piece of the line: chosen by the first click.
    pub fn piece(&self) -> Option<PieceId> {
        self.piece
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
        let piece = self.piece.or_else(|| engine.piece_at(at, tolerance));
        self.cursor = Some(match piece {
            Some(piece) => place(engine, piece, at, tolerance, grid),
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
        let Some(id) = self.piece.or_else(|| engine.piece_at(at, tolerance)) else {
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
        let inside = match self.points.last() {
            Some(&last) => piece.chord_inside(last, point),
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
        if self.removed_at != revision {
            self.removed.clear();
            self.removed_at = revision;
        }
        self.removed.push(point);
        self.removed_piece = self.piece;
        if self.points.is_empty() {
            self.piece = None;
        }
        if !self.can_finish() {
            self.finishing = false;
        }
        true
    }

    /// True if [`LineDraft::put_back`] can put a removed point back at the project's `revision`.
    pub fn can_put_back(&self, revision: u64) -> bool {
        !self.removed.is_empty() && self.removed_at == revision
    }

    /// Puts back the last point that [`LineDraft::remove_last`] removed (Redo), with its piece.
    /// False if no point was removed, or if a point was added or the project changed since (then
    /// it forgets them).
    pub fn put_back(&mut self, revision: u64) -> bool {
        if !self.can_put_back(revision) {
            self.removed.clear();
            return false;
        }
        let Some(point) = self.removed.pop() else {
            return false;
        };
        self.points.push(point);
        self.piece = self.piece.or(self.removed_piece);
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
        let piece = self.piece?;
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

/// Where a point at `at` goes in `piece`: an outline point, the outline, the grid, or `at`.
fn place(engine: &Engine, piece: PieceId, at: Point, tolerance: f64, grid: Option<f64>) -> Point {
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
    if let Some((segment, fraction, distance)) = piece.nearest_outline_position(at, flatten)
        && distance <= tolerance
        && let Some((on, _)) = piece.outline_position(segment, fraction)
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
        // Not after the project changed, and not after a new point.
        assert!(draft.remove_last(3));
        assert!(!draft.put_back(4));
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
