//! Hit tests of the Select tool: the point, the segment or the handle under the pointer, and the
//! points in a marquee rectangle. Points and segments are on the outlines and on the internal
//! lines (ticket 08; notches: `marks.rs`). Positions and tolerances are in mm; the canvas converts a
//! tolerance in CSS px with its view. On a tie the piece on top (drawn last) wins. On a folded
//! piece (ticket 09) the mirrored half is hit too and gives the real IDs.

use crate::Engine;
use crate::edit::HandleEnd;
use crate::geometry::{Point, Rect, Segment};
use crate::id::{PieceId, PointId};

/// A point of a piece under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointHit {
    pub piece: PieceId,
    pub point: PointId,
    /// mm.
    pub distance: f64,
    /// True if the hit is the image of the point on the mirrored half of a folded piece (the two
    /// ends of the fold segment are their own images: false).
    pub mirrored: bool,
}

/// A segment under the pointer, and the parameter of the nearest point on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentHit {
    pub piece: PieceId,
    /// The segment's start point.
    pub segment: PointId,
    pub t: f64,
    /// mm.
    pub distance: f64,
}

/// A handle of a curve under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandleHit {
    pub piece: PieceId,
    pub segment: PointId,
    pub handle: HandleEnd,
    /// mm.
    pub distance: f64,
}

impl Engine {
    /// The nearest point (of an outline or an internal line) within `tolerance` mm of `at`.
    pub fn point_at(&self, at: Point, tolerance: f64) -> Option<PointHit> {
        self.nearest_point(at, tolerance, false)
    }

    /// The nearest outline point within `tolerance` mm of `at`: internal line points are not
    /// seen (the Sew tool, ticket 10, sews outlines only).
    pub fn outline_point_at(&self, at: Point, tolerance: f64) -> Option<PointHit> {
        self.nearest_point(at, tolerance, true)
    }

    fn nearest_point(&self, at: Point, tolerance: f64, outline_only: bool) -> Option<PointHit> {
        let mut best: Option<PointHit> = None;
        for piece in self.pieces() {
            // A folded piece: also the mirrored points, which give their real point.
            for (point, position, mirrored) in piece.point_images() {
                if outline_only && piece.segment_index(point).is_none() {
                    continue;
                }
                let distance = position.distance(at);
                if distance <= tolerance && best.is_none_or(|b| distance <= b.distance) {
                    best = Some(PointHit {
                        piece: piece.id(),
                        point,
                        distance,
                        mirrored,
                    });
                }
            }
        }
        best
    }

    /// The nearest segment (of an outline or an internal line) within `tolerance` mm of `at`,
    /// with curves flattened to a quarter of the tolerance.
    pub fn segment_at(&self, at: Point, tolerance: f64) -> Option<SegmentHit> {
        if !at.is_finite() {
            return None;
        }
        let flatten = (tolerance * 0.25).clamp(1e-3, 0.5);
        let mut best: Option<SegmentHit> = None;
        for piece in self.pieces() {
            // A folded piece: also the mirrored segments (the same `t` on the real one).
            for (start, from, segment, _) in piece.segment_images() {
                let (t, distance) = segment.nearest(from, at, flatten);
                if distance <= tolerance && best.is_none_or(|b| distance <= b.distance) {
                    best = Some(SegmentHit {
                        piece: piece.id(),
                        segment: start,
                        t,
                        distance,
                    });
                }
            }
        }
        best
    }

    /// The nearest handle within `tolerance` mm of `at`, among the curves in `segments` (the
    /// handles that the canvas shows).
    pub fn handle_at(&self, at: Point, tolerance: f64, segments: &[PointId]) -> Option<HandleHit> {
        let mut best: Option<HandleHit> = None;
        for piece in self.pieces() {
            for (start, _, segment, _) in piece.segment_images() {
                let Segment::Cubic { ctrl1, ctrl2, .. } = segment else {
                    continue;
                };
                if !segments.contains(&start) {
                    continue;
                }
                for (handle, position) in [(HandleEnd::Start, ctrl1), (HandleEnd::End, ctrl2)] {
                    let distance = position.distance(at);
                    if distance <= tolerance && best.is_none_or(|b| distance <= b.distance) {
                        best = Some(HandleHit {
                            piece: piece.id(),
                            segment: start,
                            handle,
                            distance,
                        });
                    }
                }
            }
        }
        best
    }

    /// The points (of the outlines and the internal lines) inside `rect` (edges included), in
    /// drawing order.
    pub fn points_in(&self, rect: Rect) -> Vec<PointId> {
        let inside = |p: Point| {
            p.x >= rect.min.x && p.x <= rect.max.x && p.y >= rect.min.y && p.y <= rect.max.y
        };
        // A folded piece: a point is inside if it or its mirror is (once).
        let mut seen = std::collections::HashSet::new();
        let mut points: Vec<PointId> = Vec::new();
        for piece in self.pieces() {
            for (id, at, _) in piece.point_images() {
                if inside(at) && seen.insert(id) {
                    points.push(id);
                }
            }
        }
        points
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Command;
    use crate::edit::SegmentKind;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// Two rectangles: 0..100 × 0..50, and 100..200 × 0..50 on top (they share an edge).
    fn engine() -> (Engine, Vec<PointId>, Vec<PointId>) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        for x in [0.0, 100.0] {
            engine
                .apply(Command::AddPiece {
                    points: vec![p(x, 0.0), p(x + 100.0, 0.0), p(x + 100.0, 50.0), p(x, 50.0)],
                    name: "Piece".into(),
                })
                .unwrap();
        }
        let ids = |i: usize| {
            engine
                .pieces()
                .nth(i)
                .unwrap()
                .outline()
                .iter()
                .map(|s| s.start)
                .collect()
        };
        let (first, second) = (ids(0), ids(1));
        (engine, first, second)
    }

    #[test]
    fn point_at_finds_the_nearest_point_and_the_top_piece_on_a_tie() {
        let (engine, first, second) = engine();
        let hit = engine.point_at(p(1.0, 1.0), 2.0).unwrap();
        assert_eq!(hit.point, first[0]);
        assert!((hit.distance - 2f64.sqrt()).abs() < 1e-12);
        assert_eq!(engine.point_at(p(3.0, 3.0), 2.0), None);
        // (100, 0) is a point of both pieces: the piece on top wins.
        let shared = engine.point_at(p(100.0, 0.5), 2.0).unwrap();
        assert_eq!(shared.point, second[0]);
        assert_eq!(shared.piece, engine.pieces().nth(1).unwrap().id());
    }

    #[test]
    fn segment_at_gives_the_parameter() {
        let (mut engine, first, _) = engine();
        let hit = engine.segment_at(p(25.0, -1.0), 2.0).unwrap();
        assert_eq!(hit.segment, first[0]);
        assert!((hit.t - 0.25).abs() < 1e-12);
        assert_eq!(hit.distance, 1.0);
        // The closing segment D -> A.
        let hit = engine.segment_at(p(0.5, 40.0), 2.0).unwrap();
        assert_eq!(hit.segment, first[3]);
        assert!((hit.t - 0.2).abs() < 1e-12);
        assert_eq!(engine.segment_at(p(50.0, 25.0), 2.0), None);
        // A curve: the parameter of a point on it.
        engine
            .apply(Command::ConvertSegment {
                segment: first[0],
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        engine
            .apply(Command::MoveHandle {
                segment: first[0],
                handle: HandleEnd::Start,
                position: p(30.0, -60.0),
            })
            .unwrap();
        let (from, curve) = engine.pieces().next().unwrap().segment(first[0]).unwrap();
        let on = curve.point_at(from, 0.3);
        let hit = engine.segment_at(on, 1.0).unwrap();
        assert_eq!(hit.segment, first[0]);
        assert!(curve.point_at(from, hit.t).distance(on) < 0.5);
        assert_eq!(engine.segment_at(p(f64::NAN, 0.0), 1.0), None);
    }

    #[test]
    fn handle_at_sees_only_the_shown_curves() {
        let (mut engine, first, _) = engine();
        engine
            .apply(Command::ConvertSegment {
                segment: first[0],
                kind: SegmentKind::Cubic,
            })
            .unwrap();
        // The handles are at (33.3, 0) and (66.7, 0).
        let at = p(66.0, 1.0);
        assert_eq!(engine.handle_at(at, 2.0, &[]), None);
        assert_eq!(engine.handle_at(at, 2.0, &[first[1]]), None, "a line");
        let hit = engine.handle_at(at, 2.0, &[first[0]]).unwrap();
        assert_eq!((hit.segment, hit.handle), (first[0], HandleEnd::End));
        let hit = engine.handle_at(p(33.0, 0.0), 2.0, &[first[0]]).unwrap();
        assert_eq!(hit.handle, HandleEnd::Start);
    }

    #[test]
    fn points_in_a_rectangle() {
        let (engine, first, second) = engine();
        let rect = |a: Point, b: Point| {
            let mut r = Rect::at(a);
            r.include(b);
            r
        };
        assert_eq!(
            engine.points_in(rect(p(-1.0, -1.0), p(100.0, 10.0))),
            [first[0], first[1], second[0]]
        );
        assert_eq!(engine.points_in(rect(p(10.0, 10.0), p(20.0, 20.0))), []);
    }
}
