//! A piece outline while the user draws it with the Draw tool, before it is a piece.
//!
//! The draft is UI state, like the view and the selection: it is not in the project, not in the
//! undo history and not saved. Only the finished outline becomes a command
//! ([`Draft::command`], one undo step). The frontend keeps one draft per canvas and draws it
//! (the placed points, and the "rubber band" line from the last point to the pointer).
//!
//! Undo and Redo act on the draft first (ticket 43): Undo removes the last point
//! ([`Draft::remove_last`], also Backspace), Redo puts it back ([`Draft::put_back`]) while nothing
//! else changed: no point was added since, and the project has the same revision.

use crate::command::Command;
use crate::geometry::{Path, Point, Segment};
use crate::piece::MIN_SEGMENT_LENGTH;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    points: Vec<Point>,
    /// Where the next point goes: the pointer, snapped. `None` when the pointer is not on the
    /// canvas.
    cursor: Option<Point>,
    /// True when the cursor is on the first point and a click closes the outline.
    closing: bool,
    /// The points that `remove_last` removed (the last one removed last), for `put_back`.
    removed: Vec<Point>,
    /// The project revision when `removed` got its last point.
    removed_at: u64,
}

/// What a click did to the draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftClick {
    /// The click added a point.
    Added,
    /// The click was on the first point: send [`Draft::command`] to close the outline.
    Close,
    /// Nothing: the click was on the last point or on the first point too soon.
    Ignored,
}

impl Draft {
    /// The placed points, in mm, in order.
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn cursor(&self) -> Option<Point> {
        self.cursor
    }

    /// True when the cursor is on the first point: a click there closes the outline.
    pub fn closing(&self) -> bool {
        self.closing
    }

    /// True when the outline has enough points to close (3).
    pub fn can_close(&self) -> bool {
        self.points.len() >= 3
    }

    /// Moves the cursor to the pointer at `at` (mm). If the outline can close and `at` is within
    /// `close_distance` mm of the first point, the cursor goes to the first point. Else, with a
    /// `grid` step (mm), it goes to the nearest grid point.
    pub fn hover(&mut self, at: Point, close_distance: f64, grid: Option<f64>) {
        if !at.is_finite() {
            self.leave();
            return;
        }
        let first = self.points.first().copied().filter(|_| self.can_close());
        match first {
            Some(first) if first.distance(at) <= close_distance => {
                self.closing = true;
                self.cursor = Some(first);
            }
            _ => {
                self.closing = false;
                self.cursor = Some(grid.map_or(at, |step| at.snap_to_grid(step)));
            }
        }
    }

    /// The pointer left the canvas: no cursor and no rubber band.
    pub fn leave(&mut self) {
        self.cursor = None;
        self.closing = false;
    }

    /// A click or a tap at `at` (mm): adds a point at the cursor, or asks to close. A point at
    /// the position of the last or the first point is not added (no zero-length segments).
    pub fn click(&mut self, at: Point, close_distance: f64, grid: Option<f64>) -> DraftClick {
        self.hover(at, close_distance, grid);
        if self.closing {
            return DraftClick::Close;
        }
        let Some(point) = self.cursor else {
            return DraftClick::Ignored;
        };
        let same =
            |other: Option<&Point>| other.is_some_and(|o| o.distance(point) < MIN_SEGMENT_LENGTH);
        if same(self.points.last()) || same(self.points.first()) {
            return DraftClick::Ignored;
        }
        self.points.push(point);
        self.removed.clear();
        DraftClick::Added
    }

    /// Removes the last point (Backspace, Undo). False if there was none. `revision` is the
    /// project's revision now: [`Draft::put_back`] puts the point back only at the same revision.
    pub fn remove_last(&mut self, revision: u64) -> bool {
        let Some(point) = self.points.pop() else {
            return false;
        };
        if self.removed_at != revision {
            self.removed.clear();
            self.removed_at = revision;
        }
        self.removed.push(point);
        if !self.can_close() {
            self.closing = false;
        }
        true
    }

    /// True if [`Draft::put_back`] can put a removed point back at the project's `revision`.
    pub fn can_put_back(&self, revision: u64) -> bool {
        !self.removed.is_empty() && self.removed_at == revision
    }

    /// Puts back the last point that [`Draft::remove_last`] removed (Redo). False if no point was
    /// removed, or if a point was added or the project changed since (then it forgets them).
    pub fn put_back(&mut self, revision: u64) -> bool {
        if !self.can_put_back(revision) {
            self.removed.clear();
            return false;
        }
        let Some(point) = self.removed.pop() else {
            return false;
        };
        self.points.push(point);
        self.closing = false;
        true
    }

    /// Removes all points (Esc, a tool change, or after the piece was added). Nothing can be put
    /// back after it.
    pub fn clear(&mut self) {
        self.points.clear();
        self.removed.clear();
        self.closing = false;
    }

    /// The command that makes the piece, when the outline has 3 or more points. `name` is the
    /// default name without its number, in the language of the user (`Command::AddPiece`). The
    /// engine checks the other closing rules (no zero-length segment, an area).
    pub fn command(&self, name: &str) -> Option<Command> {
        self.can_close().then(|| Command::AddPiece {
            points: self.points.clone(),
            name: name.to_owned(),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    const CLOSE: f64 = 2.0;

    fn draft(points: &[Point]) -> Draft {
        let mut draft = Draft::default();
        for &point in points {
            assert_eq!(draft.click(point, CLOSE, None), DraftClick::Added);
        }
        draft
    }

    #[test]
    fn clicks_add_points_and_a_click_on_the_first_point_closes() {
        let mut draft = draft(&[p(0.0, 0.0), p(100.0, 0.0), p(100.0, 50.0)]);
        assert!(draft.can_close());
        // Near the first point: the cursor goes to it.
        draft.hover(p(1.0, 1.0), CLOSE, Some(10.0));
        assert!(draft.closing());
        assert_eq!(draft.cursor(), Some(p(0.0, 0.0)));
        assert_eq!(draft.rubber_band(), Some((p(100.0, 50.0), p(0.0, 0.0))));
        assert_eq!(draft.click(p(-1.0, 1.0), CLOSE, None), DraftClick::Close);
        assert_eq!(draft.points().len(), 3, "closing adds no point");
        assert_eq!(
            draft.command("Piece"),
            Some(Command::AddPiece {
                points: vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 50.0)],
                name: "Piece".into(),
            })
        );
    }

    #[test]
    fn the_first_point_does_not_close_before_3_points() {
        let mut draft = draft(&[p(0.0, 0.0), p(100.0, 0.0)]);
        assert!(!draft.can_close());
        assert_eq!(draft.command("Piece"), None);
        draft.hover(p(0.5, 0.0), CLOSE, None);
        assert!(!draft.closing());
        // A click on the first point would make a zero-length segment.
        assert_eq!(draft.click(p(0.0, 0.0), CLOSE, None), DraftClick::Ignored);
        // Near it (but not on it) is a new point.
        assert_eq!(draft.click(p(0.5, 0.0), CLOSE, None), DraftClick::Added);
    }

    #[test]
    fn the_same_point_twice_is_ignored() {
        let mut draft = draft(&[p(0.0, 0.0), p(10.0, 0.0)]);
        assert_eq!(draft.click(p(10.0, 0.0), CLOSE, None), DraftClick::Ignored);
        // With the grid, a click near the last point snaps to it.
        assert_eq!(
            draft.click(p(11.0, 1.0), CLOSE, Some(10.0)),
            DraftClick::Ignored
        );
        assert_eq!(draft.points().len(), 2);
    }

    #[test]
    fn the_grid_snaps_the_cursor_and_the_points() {
        let mut draft = Draft::default();
        draft.hover(p(14.0, 26.0), CLOSE, Some(10.0));
        assert_eq!(draft.cursor(), Some(p(10.0, 30.0)));
        assert_eq!(draft.rubber_band(), None, "no line before the first point");
        draft.click(p(14.0, 26.0), CLOSE, Some(10.0));
        draft.click(p(57.3, 26.0), CLOSE, None);
        assert_eq!(draft.points(), [p(10.0, 30.0), p(57.3, 26.0)]);
        assert_eq!(draft.path().unwrap().segments.len(), 1);
    }

    #[test]
    fn remove_last_clear_and_leave() {
        let mut draft = draft(&[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)]);
        draft.hover(p(0.0, 0.0), CLOSE, None);
        assert!(draft.closing());
        assert!(draft.remove_last(0));
        assert!(!draft.closing(), "2 points cannot close");
        assert_eq!(draft.points().len(), 2);
        draft.leave();
        assert_eq!((draft.cursor(), draft.rubber_band()), (None, None));
        draft.clear();
        assert!(draft.is_empty());
        assert!(!draft.remove_last(0));
        assert!(!draft.can_put_back(0), "clear forgets the removed points");
        assert_eq!(draft.path(), None);
        // A pointer position that is not a number moves no cursor.
        draft.hover(p(f64::NAN, 0.0), CLOSE, None);
        assert_eq!(draft.cursor(), None);
        assert_eq!(
            draft.click(p(f64::NAN, 0.0), CLOSE, None),
            DraftClick::Ignored
        );
    }

    #[test]
    fn put_back_returns_the_removed_points_in_order_while_nothing_else_changed() {
        let a = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)];
        let mut draft = draft(&a);
        assert!(!draft.can_put_back(0), "nothing removed yet");
        assert!(!draft.put_back(0));
        assert!(draft.remove_last(0));
        assert!(draft.remove_last(0));
        assert_eq!(draft.points(), &a[..1]);
        assert!(draft.can_put_back(0));
        assert!(draft.put_back(0));
        assert_eq!(
            draft.points(),
            &a[..2],
            "the last point removed comes back first"
        );
        assert!(draft.put_back(0));
        assert_eq!(draft.points(), a);
        assert!(draft.can_close());
        assert!(!draft.put_back(0), "nothing more to put back");

        // A new point: what was removed before it does not come back.
        assert!(draft.remove_last(0));
        assert_eq!(draft.click(p(20.0, 20.0), CLOSE, None), DraftClick::Added);
        assert!(!draft.can_put_back(0));
        assert!(!draft.put_back(0));
        assert_eq!(draft.points().len(), 3);

        // The project changed (another revision): no put back, and the points are forgotten.
        assert!(draft.remove_last(4));
        assert!(!draft.can_put_back(5));
        assert!(!draft.put_back(5));
        assert!(!draft.can_put_back(4), "forgotten");
        // A removal at a new revision forgets the points removed at the old one.
        assert!(draft.remove_last(5));
        assert!(draft.remove_last(6));
        assert!(draft.put_back(6));
        assert!(
            !draft.put_back(6),
            "the point removed at revision 5 does not come back"
        );
        assert_eq!(draft.points().len(), 1);
    }
}
