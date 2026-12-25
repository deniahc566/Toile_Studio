//! Where a piece is on the avatar (ticket 14): its arrangement point and how it lies there. The
//! UI says "placement point". A piece without a placement is not in the 3D view.
//!
//! The arrangement points and the wrap math belong to the avatar (`toile_avatar::arrange`); a
//! placement saves the key of its point. [`placed_positions`] gives the 3D start positions of a
//! piece's mesh: the drape (ticket 13) starts from them, collision (15) can rely on them being
//! outside the body, and sewing (16) pulls the placed pieces together.
//!
//! Commands (one undo step each; a 3D drag sends `SetPlacement` between `BeginGesture` and
//! `CommitGesture`):
//! - [`Command::PlacePieces`]: put pieces on a point (or on the point their names suggest).
//! - [`Command::SetPlacement`]: change one piece's offset, shift, rotation, flip or point.
//! - [`Command::UnplacePieces`]: take pieces off the avatar.
//!
//! File (version 5): a piece has `"placement": null` or `{ "point": "torso-front", "offset":
//! 30.0, "shift": { "x": 0.0, "y": 0.0 }, "rotation": 0.0, "flip": false }`. A file without it
//! (version 1 to 4) opens with no piece placed. Loading checks that the point is on the avatar.

use std::sync::Arc;

use glam::{DVec2, Vec3};
use serde::{Deserialize, Serialize};
use toile_avatar::Avatar;
use toile_avatar::arrange::{self, ArrangementPoint, Wrap};

use crate::command::Command;
use crate::error::CommandError;
use crate::geometry::Point;
use crate::id::PieceId;
use crate::project::Project;

pub use toile_avatar::arrange::{DEFAULT_OFFSET_MM, MAX_OFFSET_MM, MIN_OFFSET_MM};

/// The largest shift of a placed piece along or around its cylinder, mm.
pub const MAX_SHIFT_MM: f64 = 3000.0;

/// How a piece lies on the avatar. Wire and file format (camelCase):
/// `{ "point": "torso-front", "offset": 30.0, "shift": { "x": 0.0, "y": 0.0 }, "rotation": 0.0, "flip": false }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    /// The key of the avatar's arrangement point (`toile_avatar::arrange::KEYS`).
    pub point: String,
    /// The distance from the point's wrap cylinder, mm ([`MIN_OFFSET_MM`] to [`MAX_OFFSET_MM`]).
    /// The cylinder touches the body where the part is most prominent, so the piece is at least
    /// this far from the body.
    #[serde(default = "default_offset")]
    pub offset: f64,
    /// Moves the piece on the cylinder, mm: x around it (to the right, seen from outside the
    /// body), y up along the body part.
    #[serde(default)]
    pub shift: Point,
    /// Turns the piece about its center, degrees in (-180, 180], counterclockwise seen from
    /// outside.
    #[serde(default)]
    pub rotation: f64,
    /// Mirrors the piece: its other side faces out.
    #[serde(default)]
    pub flip: bool,
}

/// How much farther out than its host a piece that lies on it is placed, mm (v2 ticket 26).
pub(crate) const OVER_MM: f64 = 4.0;

fn default_offset() -> f64 {
    DEFAULT_OFFSET_MM
}

impl Placement {
    /// A new placement on `point`: the default offset, no shift, no rotation, not flipped.
    pub fn at(point: &str) -> Self {
        Self {
            point: point.to_owned(),
            offset: DEFAULT_OFFSET_MM,
            shift: Point::default(),
            rotation: 0.0,
            flip: false,
        }
    }

    /// The arrangement point on `avatar` (ticket 44: the mannequin of the project's
    /// measurements), or `None` if the avatar has no point with this key.
    pub fn arrangement_point<'a>(&self, avatar: &'a Avatar) -> Option<&'a ArrangementPoint> {
        avatar.point(&self.point)
    }

    /// The wrap parameters of `toile_avatar::arrange` (everything but the point).
    pub fn wrap(&self) -> Wrap {
        Wrap {
            offset_mm: self.offset,
            shift_mm: DVec2::new(self.shift.x, self.shift.y),
            rotation_deg: self.rotation,
            flip: self.flip,
        }
    }

    /// Checks the values and keeps the rotation in (-180, 180].
    pub(crate) fn checked(mut self) -> Result<Self, CommandError> {
        if !arrange::is_key(&self.point) {
            return Err(CommandError::PlacementPointNotFound(self.point));
        }
        if !(self.offset.is_finite() && (MIN_OFFSET_MM..=MAX_OFFSET_MM).contains(&self.offset)) {
            return Err(CommandError::PlacementOffsetNotValid);
        }
        let shift_ok = |v: f64| v.is_finite() && v.abs() <= MAX_SHIFT_MM;
        if !(shift_ok(self.shift.x) && shift_ok(self.shift.y) && self.rotation.is_finite()) {
            return Err(CommandError::PlacementNotValid);
        }
        self.rotation = normalize_rotation(self.rotation);
        Ok(self)
    }
}

/// Degrees in (-180, 180].
pub(crate) fn normalize_rotation(degrees: f64) -> f64 {
    let turned = degrees.rem_euclid(360.0);
    let turned = if turned > 180.0 {
        turned - 360.0
    } else {
        turned
    };
    // -0.0 is 0.
    turned + 0.0
}

/// THE function that puts a piece on the avatar: the 3D positions (metres, y up) of a piece's
/// mesh vertices (`toile_mesher::Mesh::positions`, pattern mm) for its placement at `point`
/// (`placement.arrangement_point(avatar)`). Same length and order as `positions`.
///
/// The center of the bounding box of `positions` goes to the point (plus the shift); pattern x
/// bends around the point's wrap cylinder at `radius + offset` (arc length kept), pattern y runs
/// down the cylinder axis; the right side of the fabric faces out (a flipped piece shows its
/// other side). So the mesh triangles stay counterclockwise seen from outside, every vertex is at
/// least `offset` from the cylinder, and the cylinder holds the body part.
pub fn placed_positions(
    positions: &[Point],
    placement: &Placement,
    point: &ArrangementPoint,
) -> Vec<Vec3> {
    let pattern: Vec<DVec2> = positions.iter().map(|p| DVec2::new(p.x, p.y)).collect();
    point.wrap(&pattern, &placement.wrap())
}

/// [`placed_positions`] of a piece that starts folded (v2 ticket 23): `lifted` are its vertices
/// after the folds, each a pattern point and its height (mm) over the pattern toward its right
/// side as drawn. They are placed about the center of `positions`, the flat vertices, so the part
/// that the folds do not move stays where it was.
pub fn placed_lifted_positions(
    positions: &[Point],
    lifted: &[(Point, f64)],
    placement: &Placement,
    point: &ArrangementPoint,
) -> Vec<Vec3> {
    let pattern: Vec<DVec2> = positions.iter().map(|p| DVec2::new(p.x, p.y)).collect();
    let lifted: Vec<(DVec2, f64)> = lifted
        .iter()
        .map(|&(p, height)| (DVec2::new(p.x, p.y), height))
        .collect();
    point.wrap_lifted(&pattern, &lifted, &placement.wrap())
}

impl Project {
    /// The placement commands. Returns the label of the undo step, or `None` if nothing changed.
    pub(crate) fn apply_placement(
        &mut self,
        command: Command,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::PlacePieces { pieces, point } => self.place_pieces(&pieces, point.as_deref()),
            Command::SetPlacement { piece, placement } => self.set_placement(piece, placement),
            Command::UnplacePieces { pieces } => self.unplace_pieces(&pieces),
            other => unreachable!("not a placement command: {other:?}"),
        }
    }

    /// The indices of `pieces` in the project.
    pub(crate) fn indices(&self, pieces: &[PieceId]) -> Result<Vec<usize>, CommandError> {
        pieces.iter().map(|&id| self.index_of(id)).collect()
    }

    /// Puts pieces on `point`, or each on the point its name suggests (`None`). A piece that is
    /// placed keeps its offset, rotation and flip, and its shift goes back to zero.
    fn place_pieces(
        &mut self,
        pieces: &[PieceId],
        point: Option<&str>,
    ) -> Result<Option<&'static str>, CommandError> {
        if let Some(point) = point
            && !arrange::is_key(point)
        {
            return Err(CommandError::PlacementPointNotFound(point.to_owned()));
        }
        let mut changed = 0;
        for index in self.indices(pieces)? {
            let piece = &self.pieces[index];
            let key = point.unwrap_or_else(|| arrange::suggested_point(piece.name()));
            let placement = match piece.placement() {
                Some(old) => Placement {
                    point: key.to_owned(),
                    shift: Point::default(),
                    ..old.clone()
                },
                None => Placement::at(key),
            };
            if piece.placement() != Some(&placement) {
                Arc::make_mut(&mut self.pieces[index]).set_placement(Some(placement));
                changed += 1;
            }
        }
        Ok(match changed {
            0 => None,
            1 => Some("undo.placePiece"),
            _ => Some("undo.placePieces"),
        })
    }

    fn set_placement(
        &mut self,
        piece: PieceId,
        placement: Placement,
    ) -> Result<Option<&'static str>, CommandError> {
        let index = self.index_of(piece)?;
        let placement = placement.checked()?;
        if self.pieces[index].placement() == Some(&placement) {
            return Ok(None);
        }
        let was_placed = self.pieces[index].placement().is_some();
        Arc::make_mut(&mut self.pieces[index]).set_placement(Some(placement));
        Ok(Some(if was_placed {
            "undo.changePlacement"
        } else {
            "undo.placePiece"
        }))
    }

    fn unplace_pieces(&mut self, pieces: &[PieceId]) -> Result<Option<&'static str>, CommandError> {
        let mut changed = false;
        for index in self.indices(pieces)? {
            if self.pieces[index].placement().is_some() {
                Arc::make_mut(&mut self.pieces[index]).set_placement(None);
                changed = true;
            }
        }
        Ok(changed.then_some("undo.removeFromAvatar"))
    }
}

/// Checks a placement read from a file (`Piece::check_loaded`).
pub(crate) fn check_loaded(placement: &mut Placement) -> Result<(), String> {
    let checked = placement.clone().checked().map_err(|error| match error {
        CommandError::PlacementPointNotFound(key) => {
            format!("the placement point \"{key}\" is not on the avatar")
        }
        _ => "the placement is not valid".to_owned(),
    })?;
    *placement = checked;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Engine, Piece};

    fn engine_with_pieces(names: &[&str]) -> (Engine, Vec<PieceId>) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        for (i, name) in names.iter().enumerate() {
            let x = i as f64 * 300.0;
            engine
                .apply(Command::AddPiece {
                    points: vec![
                        Point::new(x, 0.0),
                        Point::new(x + 200.0, 0.0),
                        Point::new(x + 200.0, 300.0),
                        Point::new(x, 300.0),
                    ],
                    name: "Piece".into(),
                })
                .unwrap();
            let id = engine.pieces().last().unwrap().id();
            engine
                .apply(Command::RenamePiece {
                    piece: id,
                    name: (*name).into(),
                })
                .unwrap();
        }
        let ids = engine.pieces().map(Piece::id).collect();
        (engine, ids)
    }

    fn placement(engine: &Engine, id: PieceId) -> Option<Placement> {
        engine.piece(id).unwrap().placement().cloned()
    }

    #[test]
    fn place_pieces_on_a_point_and_by_name() {
        let (mut engine, ids) = engine_with_pieces(&["Front", "Back", "Sleeve"]);
        assert_eq!(
            placement(&engine, ids[0]),
            None,
            "a new piece is not placed"
        );
        let snapshot = engine
            .apply(Command::PlacePieces {
                pieces: vec![ids[0]],
                point: Some("torso-front".into()),
            })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.placePiece"));
        assert_eq!(
            snapshot.project.unwrap().pieces[0].placement,
            Some(Placement::at("torso-front"))
        );
        // No point: each piece goes where its name says.
        let snapshot = engine
            .apply(Command::PlacePieces {
                pieces: ids.clone(),
                point: None,
            })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.placePieces"));
        let points: Vec<String> = ids
            .iter()
            .map(|&id| placement(&engine, id).unwrap().point)
            .collect();
        assert_eq!(points, ["torso-front", "torso-back", "arm-left"]);

        // The same again: no step.
        let revision = engine.revision();
        engine
            .apply(Command::PlacePieces {
                pieces: ids.clone(),
                point: None,
            })
            .unwrap();
        assert_eq!(engine.revision(), revision);

        // Undo and redo.
        engine.apply(Command::Undo).unwrap();
        assert_eq!(placement(&engine, ids[1]), None);
        assert_eq!(
            placement(&engine, ids[0]),
            Some(Placement::at("torso-front"))
        );
        engine.apply(Command::Undo).unwrap();
        assert_eq!(placement(&engine, ids[0]), None);
        engine.apply(Command::Redo).unwrap();
        engine.apply(Command::Redo).unwrap();
        assert_eq!(placement(&engine, ids[2]).unwrap().point, "arm-left");
    }

    #[test]
    fn a_new_point_keeps_the_offset_rotation_and_flip() {
        let (mut engine, ids) = engine_with_pieces(&["Front"]);
        let changed = Placement {
            point: "torso-front".into(),
            offset: 55.0,
            shift: Point::new(20.0, -10.0),
            rotation: 15.0,
            flip: true,
        };
        let snapshot = engine
            .apply(Command::SetPlacement {
                piece: ids[0],
                placement: changed.clone(),
            })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.placePiece"));
        engine
            .apply(Command::PlacePieces {
                pieces: ids.clone(),
                point: Some("hips-front".into()),
            })
            .unwrap();
        assert_eq!(
            placement(&engine, ids[0]),
            Some(Placement {
                point: "hips-front".into(),
                shift: Point::default(),
                ..changed
            })
        );
    }

    #[test]
    fn set_placement_checks_and_normalizes() {
        let (mut engine, ids) = engine_with_pieces(&["Front"]);
        let id = ids[0];
        engine
            .apply(Command::PlacePieces {
                pieces: vec![id],
                point: Some("torso-back".into()),
            })
            .unwrap();
        let snapshot = engine
            .apply(Command::SetPlacement {
                piece: id,
                placement: Placement {
                    rotation: 270.0,
                    offset: 0.0,
                    ..Placement::at("torso-back")
                },
            })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.changePlacement"));
        assert_eq!(placement(&engine, id).unwrap().rotation, -90.0);
        assert_eq!(normalize_rotation(180.0), 180.0);
        assert_eq!(normalize_rotation(-180.0), 180.0);
        assert_eq!(normalize_rotation(-0.0).to_bits(), 0.0f64.to_bits());

        let before = engine.snapshot();
        for (bad, error) in [
            (
                Placement::at("elbow"),
                CommandError::PlacementPointNotFound("elbow".into()),
            ),
            (
                Placement {
                    offset: 500.5,
                    ..Placement::at("torso-front")
                },
                CommandError::PlacementOffsetNotValid,
            ),
            (
                Placement {
                    offset: -1.0,
                    ..Placement::at("torso-front")
                },
                CommandError::PlacementOffsetNotValid,
            ),
            (
                Placement {
                    offset: f64::NAN,
                    ..Placement::at("torso-front")
                },
                CommandError::PlacementOffsetNotValid,
            ),
            (
                Placement {
                    rotation: f64::INFINITY,
                    ..Placement::at("torso-front")
                },
                CommandError::PlacementNotValid,
            ),
            (
                Placement {
                    shift: Point::new(0.0, 3001.0),
                    ..Placement::at("torso-front")
                },
                CommandError::PlacementNotValid,
            ),
        ] {
            assert_eq!(
                engine.apply(Command::SetPlacement {
                    piece: id,
                    placement: bad
                }),
                Err(error)
            );
        }
        assert_eq!(
            engine.apply(Command::PlacePieces {
                pieces: vec![id],
                point: Some("knee".into())
            }),
            Err(CommandError::PlacementPointNotFound("knee".into()))
        );
        assert_eq!(
            engine.apply(Command::UnplacePieces {
                pieces: vec![id, PieceId(99)]
            }),
            Err(CommandError::PieceNotFound(PieceId(99)))
        );
        assert_eq!(
            engine.snapshot(),
            before,
            "a refused command changes nothing"
        );
        assert_eq!(
            CommandError::PlacementPointNotFound("elbow".into()).to_string(),
            "error.placementPointNotFound { point: \"elbow\" }"
        );
    }

    #[test]
    fn unplace_and_delete() {
        let (mut engine, ids) = engine_with_pieces(&["Front", "Back"]);
        engine
            .apply(Command::PlacePieces {
                pieces: ids.clone(),
                point: None,
            })
            .unwrap();
        let snapshot = engine
            .apply(Command::UnplacePieces {
                pieces: vec![ids[0]],
            })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.removeFromAvatar"));
        assert_eq!(placement(&engine, ids[0]), None);
        assert!(placement(&engine, ids[1]).is_some());
        // Not placed: no step.
        let revision = engine.revision();
        engine
            .apply(Command::UnplacePieces {
                pieces: vec![ids[0]],
            })
            .unwrap();
        assert_eq!(engine.revision(), revision);
        engine.apply(Command::Undo).unwrap();
        assert!(placement(&engine, ids[0]).is_some());
    }

    #[test]
    fn a_drag_is_one_undo_step() {
        let (mut engine, ids) = engine_with_pieces(&["Front"]);
        let id = ids[0];
        engine
            .apply(Command::PlacePieces {
                pieces: vec![id],
                point: Some("torso-front".into()),
            })
            .unwrap();
        engine.apply(Command::BeginGesture).unwrap();
        for step in 1..=5 {
            engine
                .apply(Command::SetPlacement {
                    piece: id,
                    placement: Placement {
                        shift: Point::new(step as f64 * 10.0, 0.0),
                        ..Placement::at("torso-front")
                    },
                })
                .unwrap();
        }
        let snapshot = engine.apply(Command::CommitGesture).unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.changePlacement"));
        assert_eq!(placement(&engine, id).unwrap().shift, Point::new(50.0, 0.0));
        engine.apply(Command::Undo).unwrap();
        assert_eq!(placement(&engine, id), Some(Placement::at("torso-front")));
    }

    #[test]
    fn an_edit_of_the_outline_keeps_the_placement() {
        let (mut engine, ids) = engine_with_pieces(&["Front"]);
        engine
            .apply(Command::PlacePieces {
                pieces: ids.clone(),
                point: None,
            })
            .unwrap();
        let first = engine.piece(ids[0]).unwrap().outline()[0].start;
        engine
            .apply(Command::MovePoints {
                points: vec![first],
                delta: Point::new(-5.0, 0.0),
            })
            .unwrap();
        assert!(placement(&engine, ids[0]).is_some());
    }

    #[test]
    fn placed_positions_put_the_center_at_the_point() {
        let positions = [
            Point::new(0.0, 0.0),
            Point::new(200.0, 0.0),
            Point::new(200.0, 300.0),
            Point::new(0.0, 300.0),
            Point::new(100.0, 150.0),
        ];
        let placement = Placement::at("torso-front");
        let point = placement.arrangement_point(Avatar::sample()).unwrap();
        let placed = placed_positions(&positions, &placement, point);
        assert_eq!(placed.len(), positions.len());
        let radius = point.wrap_radius(placement.offset) as f32;
        let center = point.cylinder.origin + point.facing * radius;
        assert!(placed[4].distance(center) < 1e-5);
        // 300 mm tall: the top edge is 0.3 m above the bottom edge.
        assert!((placed[0].y - placed[3].y - 0.3).abs() < 1e-5);
        assert!(
            placed[1].x > placed[0].x,
            "pattern x goes to the avatar's left from the front"
        );
    }
}
