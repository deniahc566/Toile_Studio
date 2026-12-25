//! Elastic (v2 ticket 37): an outline segment or an internal line is held by an elastic that is
//! cut to a share of the edge's length, its ratio (0.6 to 1). The pattern does not change: the
//! cloth along the edge takes the elastic's length in the 3D view ([`Piece::elastic_bands`],
//! `toile_sim`), and the PDF, the DXF and the tech pack name the elastic and its cut length.
//!
//! One command, [`Command::SetElastic`], one undo step. The ratio of an outline segment is kept
//! with the segment's seam allowance (`piece/allowance.rs`: it follows the segment through the
//! same edits), that of an internal line with the line (`piece/lines.rs`).
//!
//! File (version 25): `"allowance": { …, "elastic": { "<start point>": 0.85 } }` and
//! `"elastic": 0.85` of an internal line, written only if there is one.

use std::sync::Arc;

use serde::Serialize;

use crate::command::Command;
use crate::error::CommandError;
use crate::geometry::{Path, Point};
use crate::id::{InternalLineId, PointId};
use crate::piece::{Piece, PieceGeometry};
use crate::project::Project;

/// The smallest and largest ratio of an elastic's length to its edge's.
pub const ELASTIC_RANGE: (f64, f64) = (0.6, 1.0);

/// True if `ratio` is one that an elastic can have (1 is no elastic, and is not kept).
pub(crate) fn is_valid_ratio(ratio: f64) -> bool {
    ratio.is_finite() && (ELASTIC_RANGE.0..1.0).contains(&ratio)
}

/// One edge or line with an elastic, as the inspector and the exports show it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElasticSnapshot {
    /// The outline segment, by its start point; or `None` for an internal line.
    pub segment: Option<PointId>,
    pub line: Option<InternalLineId>,
    /// The elastic's length as a share of the edge's.
    pub ratio: f64,
    /// The length of the edge on the full piece, mm (a piece on a fold: both halves).
    pub length: f64,
}

/// One run of elastic on the full piece (a folded piece has each half): its path in pattern
/// coordinates, mm.
#[derive(Debug, Clone, PartialEq)]
pub struct ElasticBand {
    pub path: Vec<Point>,
    pub ratio: f64,
    /// On an outline edge (else on an internal line, with cloth on both sides).
    pub edge: bool,
}

impl ElasticBand {
    /// The length of the edge it is on, mm.
    pub fn length(&self) -> f64 {
        self.path
            .windows(2)
            .map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y))
            .sum()
    }
}

/// How close the polyline of a band is to the curve, mm.
const BAND_TOLERANCE: f64 = 0.2;

impl Piece {
    /// The elastics of the full piece, in the pattern plane.
    pub fn elastic_bands(&self) -> Vec<ElasticBand> {
        self.keyed_bands(&self.geometry())
            .into_iter()
            .map(|(_, band)| band)
            .collect()
    }

    /// The bands of `geometry`, each with the edge or line it is on.
    fn keyed_bands(&self, geometry: &PieceGeometry) -> Vec<(ElasticKey, ElasticBand)> {
        let flat = |path: &Path| {
            let mut points = Vec::new();
            path.flatten(BAND_TOLERANCE, |p| points.push(p));
            points
        };
        let edges = geometry
            .outline
            .segments_from()
            .zip(&geometry.segments)
            .filter_map(|((from, segment), full)| {
                let ratio = self.allowance().elastic(full.segment)?;
                let path = Path {
                    start: from,
                    segments: vec![segment],
                    closed: false,
                };
                let band = ElasticBand {
                    path: flat(&path),
                    ratio,
                    edge: true,
                };
                Some(((Some(full.segment), None), band))
            });
        let lines = geometry.internal_lines.iter().filter_map(|full| {
            let ratio = self.internal_line(full.line)?.elastic()?;
            let band = ElasticBand {
                path: flat(&full.path),
                ratio,
                edge: false,
            };
            Some(((None, Some(full.line)), band))
        });
        edges.chain(lines).collect()
    }
}

/// An outline segment (by its start point) or an internal line.
type ElasticKey = (Option<PointId>, Option<InternalLineId>);

/// One edge or line of the drawn piece with an elastic.
pub(crate) struct ElasticRun {
    pub segment: Option<PointId>,
    line: Option<InternalLineId>,
    /// The drawn edge or line, mm.
    pub drawn: Vec<Point>,
    pub ratio: f64,
    /// The length of the edge on the full piece, mm: both halves of a piece on a fold.
    pub length: f64,
}

impl Piece {
    /// The elastics of the drawn piece: its edges in outline order, then its lines.
    pub(crate) fn elastic_runs(&self) -> Vec<ElasticRun> {
        if self.allowance().elastics().next().is_none()
            && self.internal_lines().iter().all(|l| l.elastic().is_none())
        {
            return Vec::new();
        }
        let mut runs: Vec<ElasticRun> = Vec::new();
        for ((segment, line), band) in self.keyed_bands(&self.geometry()) {
            match runs
                .iter_mut()
                .find(|r| r.segment == segment && r.line == line)
            {
                // The mirrored half: its length too.
                Some(run) => run.length += band.length(),
                None => runs.push(ElasticRun {
                    segment,
                    line,
                    length: band.length(),
                    ratio: band.ratio,
                    drawn: band.path,
                }),
            }
        }
        runs
    }
}

/// The elastics of a piece for its snapshot.
pub(crate) fn elastic_snapshots(piece: &Piece) -> Vec<ElasticSnapshot> {
    piece
        .elastic_runs()
        .into_iter()
        .map(|run| ElasticSnapshot {
            segment: run.segment,
            line: run.line,
            ratio: run.ratio,
            length: run.length,
        })
        .collect()
}

impl Project {
    /// [`Command::SetElastic`]. `None` if nothing changed.
    pub(crate) fn apply_elastic(
        &mut self,
        command: Command,
    ) -> Result<Option<&'static str>, CommandError> {
        let Command::SetElastic {
            segments,
            lines,
            ratio,
        } = command
        else {
            unreachable!("not an elastic command: {command:?}")
        };
        // A ratio of 1 is no elastic.
        let ratio = ratio.filter(|&r| r != 1.0);
        if ratio.is_some_and(|r| !is_valid_ratio(r)) {
            return Err(CommandError::ElasticNotValid);
        }
        let mut on_segments = Vec::with_capacity(segments.len());
        for &segment in &segments {
            let index = self
                .pieces
                .iter()
                .position(|p| p.segment_index(segment).is_some())
                .ok_or(CommandError::SegmentNotFound(segment))?;
            if self.pieces[index].fold() == Some(segment) {
                return Err(CommandError::ElasticOnFold);
            }
            on_segments.push((index, segment));
        }
        let mut on_lines = Vec::with_capacity(lines.len());
        for &line in &lines {
            let index = self
                .pieces
                .iter()
                .position(|p| p.internal_line(line).is_some())
                .ok_or(CommandError::InternalLineNotFound(line))?;
            on_lines.push((index, line));
        }
        let mut changed = false;
        for (index, segment) in on_segments {
            if self.pieces[index].allowance().elastic(segment) != ratio {
                changed |=
                    Arc::make_mut(&mut self.pieces[index]).set_segment_elastic(segment, ratio);
            }
        }
        for (index, line) in on_lines {
            let piece = &self.pieces[index];
            if piece.internal_line(line).and_then(|l| l.elastic()) != ratio {
                changed |= Arc::make_mut(&mut self.pieces[index]).set_line_elastic(line, ratio);
            }
        }
        Ok(changed.then_some(if ratio.is_some() {
            "undo.changeElastic"
        } else {
            "undo.removeElastic"
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Engine;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// A 200 × 300 mm rectangle with a line across it.
    fn engine() -> (Engine, Vec<PointId>, InternalLineId) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject { name: "P".into() })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                name: "Front".into(),
                points: vec![p(0.0, 0.0), p(200.0, 0.0), p(200.0, 300.0), p(0.0, 300.0)],
            })
            .unwrap();
        let id = engine.project.as_ref().unwrap().pieces[0].id();
        engine
            .apply(Command::AddInternalLine {
                piece: id,
                points: vec![p(0.0, 100.0), p(200.0, 100.0)],
            })
            .unwrap();
        let piece = &engine.project.as_ref().unwrap().pieces[0];
        let points = piece.outline().iter().map(|s| s.start).collect();
        let line = piece.internal_lines()[0].id();
        (engine, points, line)
    }

    fn elastics(engine: &mut Engine) -> Vec<ElasticSnapshot> {
        engine.snapshot().project.unwrap().pieces[0]
            .elastics
            .clone()
    }

    fn set(segments: &[PointId], lines: &[InternalLineId], ratio: Option<f64>) -> Command {
        Command::SetElastic {
            segments: segments.to_vec(),
            lines: lines.to_vec(),
            ratio,
        }
    }

    #[test]
    fn an_elastic_is_set_on_an_edge_and_a_line_in_one_undo_step() {
        let (mut engine, points, line) = engine();
        let before = engine.save().unwrap();
        assert!(!String::from_utf8_lossy(&before).contains("elastic"));
        let snapshot = engine.apply(set(&[points[0]], &[line], Some(0.8))).unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.changeElastic"));
        let list = elastics(&mut engine);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].segment, Some(points[0]));
        assert_eq!((list[0].ratio, list[1].ratio), (0.8, 0.8));
        assert!((list[0].length - 200.0).abs() < 1.0e-6);
        assert_eq!(list[1].line, Some(line));
        // The file keeps it.
        let saved = engine.save().unwrap();
        let mut again = Engine::new();
        again.load(&saved).unwrap();
        assert_eq!(elastics(&mut again), list);
        // One step.
        engine.apply(Command::Undo).unwrap();
        assert!(elastics(&mut engine).is_empty());
        assert_eq!(engine.save().unwrap(), before);
        engine.apply(Command::Redo).unwrap();
        // 1 takes it off.
        engine.apply(set(&[points[0]], &[line], Some(1.0))).unwrap();
        assert!(elastics(&mut engine).is_empty());
    }

    #[test]
    fn a_ratio_out_of_range_and_a_segment_that_is_not_there_are_refused() {
        let (mut engine, points, _) = engine();
        for ratio in [0.59, 1.01, f64::NAN] {
            assert_eq!(
                engine.apply(set(&[points[0]], &[], Some(ratio))),
                Err(CommandError::ElasticNotValid)
            );
        }
        assert!(engine.apply(set(&[PointId(999)], &[], Some(0.8))).is_err());
    }

    #[test]
    fn a_point_added_on_the_edge_leaves_elastic_on_both_parts() {
        let (mut engine, points, _) = engine();
        engine.apply(set(&[points[0]], &[], Some(0.7))).unwrap();
        engine
            .apply(Command::InsertPoint {
                segment: points[0],
                t: 0.5,
            })
            .unwrap();
        let list = elastics(&mut engine);
        assert_eq!(list.len(), 2);
        assert!(
            list.iter()
                .all(|e| e.ratio == 0.7 && (e.length - 100.0).abs() < 1.0e-3)
        );
    }

    #[test]
    fn a_folded_piece_has_a_band_on_each_half() {
        let (mut engine, points, line) = engine();
        engine
            .apply(Command::DeleteInternalLines { lines: vec![line] })
            .unwrap();
        engine
            .apply(Command::SetFold { segment: points[3] })
            .unwrap();
        engine.apply(set(&[points[0]], &[], Some(0.9))).unwrap();
        let piece = &engine.project.as_ref().unwrap().pieces[0];
        let bands = piece.elastic_bands();
        assert_eq!(bands.len(), 2);
        assert!(
            bands
                .iter()
                .all(|b| b.edge && (b.length() - 200.0).abs() < 1.0e-6)
        );
        assert_eq!(elastics(&mut engine).len(), 1);
        // The elastic to cut spans both halves.
        assert!((elastics(&mut engine)[0].length - 400.0).abs() < 1.0e-6);
        // The fold is inside the cloth: no elastic on it.
        assert_eq!(
            engine.apply(set(&[points[3]], &[], Some(0.9))),
            Err(CommandError::ElasticOnFold)
        );
    }

    /// No leg of a dart has an elastic: it is sewn shut, not held.
    fn legs_are_free(engine: &Engine) {
        for piece in &engine.project.as_ref().unwrap().pieces {
            for dart in piece.darts() {
                let [first, apex, _] = dart.points();
                for leg in [first, apex] {
                    assert_eq!(piece.allowance().elastic(leg), None, "leg at {leg:?}");
                }
            }
        }
    }

    #[test]
    fn a_dart_on_an_elastic_edge_leaves_the_elastic_off_its_legs() {
        let (mut engine, points, _) = engine();
        engine.apply(set(&[points[0]], &[], Some(0.8))).unwrap();
        engine
            .apply(Command::AddDart {
                segment: points[0],
                position: 100.0,
                width: 30.0,
                length: 80.0,
                angle: 0.0,
            })
            .unwrap();
        legs_are_free(&engine);
        assert_eq!(elastics(&mut engine).len(), 2);
        // Deleted: the edge is one again, with its elastic. Undo brings the dart back.
        let dart = engine.project.as_ref().unwrap().pieces[0].darts()[0].id();
        engine
            .apply(Command::DeleteDartsAndPleats {
                darts: vec![dart],
                pleats: Vec::new(),
            })
            .unwrap();
        assert_eq!(elastics(&mut engine).len(), 1);
        engine.apply(Command::Undo).unwrap();
        // Moved to another edge that has an elastic: the old edge keeps it, the new legs have none.
        engine.apply(set(&[points[2]], &[], Some(0.9))).unwrap();
        let piece = &engine.project.as_ref().unwrap().pieces[0];
        let (id, dart) = (piece.id(), piece.darts()[0].id());
        engine
            .apply(Command::MoveDart {
                piece: id,
                dart,
                at: 0.6,
                share: 1.0,
            })
            .unwrap();
        legs_are_free(&engine);
        assert!(!elastics(&mut engine).is_empty());
    }

    #[test]
    fn the_flat_dart_of_a_princess_seam_keeps_the_elastic_on_the_edge_alone() {
        let (mut engine, points, _) = engine();
        engine.apply(set(&[points[0]], &[], Some(0.8))).unwrap();
        let mut ids = engine.ids.clone();
        let project = engine.project.as_mut().unwrap();
        let piece = Arc::make_mut(&mut project.pieces[0]);
        piece
            .flat_dart(points[0], p(100.0, 100.0), &mut ids)
            .unwrap();
        legs_are_free(&engine);
        assert_eq!(project_elastics(&engine), 1);
    }

    fn project_elastics(engine: &Engine) -> usize {
        engine.project.as_ref().unwrap().pieces[0]
            .allowance()
            .elastics()
            .count()
    }

    #[test]
    fn two_parts_of_an_edge_with_other_elastics_do_not_become_one() {
        let (mut engine, points, _) = engine();
        engine.apply(set(&[points[0]], &[], Some(0.7))).unwrap();
        engine
            .apply(Command::InsertPoint {
                segment: points[0],
                t: 0.5,
            })
            .unwrap();
        let project = engine.project.as_mut().unwrap();
        let piece = Arc::make_mut(&mut project.pieces[0]);
        let middle = piece.outline()[1].start;
        let mut same = piece.clone();
        assert!(same.unsplit(middle, None));
        piece.set_segment_elastic(middle, Some(0.9));
        assert!(!piece.unsplit(middle, None));
    }
}
