//! The layer of a piece (ticket 46): where two pieces of the cloth overlap, the piece of the
//! higher layer stays outside the other one, on the side away from the body (a pocket or a
//! jacket over a front, a lining under it). 0 by default, at most [`MAX_LAYER`]. The cloth
//! solver reads it (`toile_sim::ClothPiece::layer`); the engine only keeps and checks it.
//!
//! Command (one undo step for all the pieces, "Change layer"): [`Command::SetPieceLayer`].
//!
//! File (version 12): a piece on a layer above 0 has `"layer": 1` (written only then). A file
//! without it (version 11 or older) opens with every piece on layer 0.

use std::sync::Arc;

use crate::command::Command;
use crate::error::CommandError;
use crate::project::Project;

/// The highest layer of a piece.
pub const MAX_LAYER: u32 = 9;

/// The serde test of `Piece::layer`: a piece on layer 0 does not write it.
pub(crate) fn is_bottom(layer: &u32) -> bool {
    *layer == 0
}

impl Project {
    /// [`Command::SetPieceLayer`]. Returns the label of the undo step, or `None` if nothing
    /// changed.
    pub(crate) fn apply_layer(
        &mut self,
        command: Command,
    ) -> Result<Option<&'static str>, CommandError> {
        let Command::SetPieceLayer { pieces, layer } = command else {
            unreachable!("not a layer command: {command:?}")
        };
        if layer > MAX_LAYER {
            return Err(CommandError::LayerNotValid);
        }
        let indices = pieces
            .iter()
            .map(|&id| self.index_of(id))
            .collect::<Result<Vec<_>, _>>()?;
        let mut changed = false;
        for index in indices {
            if self.pieces[index].layer() != layer {
                Arc::make_mut(&mut self.pieces[index]).set_layer(layer);
                changed = true;
            }
        }
        Ok(changed.then_some("undo.changeLayer"))
    }
}

/// Checks a layer read from a file (`Piece::check_loaded`).
pub(crate) fn check_loaded(layer: u32) -> Result<(), String> {
    if layer > MAX_LAYER {
        return Err(format!("the layer {layer} is not from 0 to {MAX_LAYER}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;
    use crate::{Engine, Piece, PieceId};
    use serde_json::json;

    fn engine_with_two_pieces() -> (Engine, PieceId, PieceId) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        for x in [0.0, 200.0] {
            engine
                .apply(Command::AddPiece {
                    points: vec![
                        Point::new(x, 0.0),
                        Point::new(x + 100.0, 0.0),
                        Point::new(x + 100.0, 50.0),
                    ],
                    name: "Piece".into(),
                })
                .unwrap();
        }
        let ids: Vec<PieceId> = engine.pieces().map(Piece::id).collect();
        (engine, ids[0], ids[1])
    }

    fn layers(engine: &Engine) -> Vec<u32> {
        engine
            .snapshot()
            .project
            .unwrap()
            .pieces
            .iter()
            .map(|p| p.layer)
            .collect()
    }

    #[test]
    fn a_new_piece_is_on_layer_0() {
        let (engine, _, _) = engine_with_two_pieces();
        assert_eq!(layers(&engine), [0, 0]);
    }

    #[test]
    fn a_layer_change_is_one_undo_step_for_all_the_pieces() {
        let (mut engine, a, b) = engine_with_two_pieces();
        let snapshot = engine
            .apply(Command::SetPieceLayer {
                pieces: vec![a, b],
                layer: 2,
            })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.changeLayer"));
        assert_eq!(layers(&engine), [2, 2]);
        engine.apply(Command::Undo).unwrap();
        assert_eq!(layers(&engine), [0, 0]);
        let snapshot = engine.apply(Command::Redo).unwrap();
        assert_eq!(snapshot.redo, None);
        assert_eq!(layers(&engine), [2, 2]);
        // The same again: no step.
        let revision = engine.revision();
        engine
            .apply(Command::SetPieceLayer {
                pieces: vec![a, b],
                layer: 2,
            })
            .unwrap();
        assert_eq!(engine.revision(), revision);
        // One piece.
        engine
            .apply(Command::SetPieceLayer {
                pieces: vec![b],
                layer: MAX_LAYER,
            })
            .unwrap();
        assert_eq!(layers(&engine), [2, MAX_LAYER]);
    }

    #[test]
    fn a_layer_above_the_highest_or_a_missing_piece_is_refused() {
        let (mut engine, a, _) = engine_with_two_pieces();
        let before = engine.snapshot();
        assert_eq!(
            engine.apply(Command::SetPieceLayer {
                pieces: vec![a],
                layer: MAX_LAYER + 1,
            }),
            Err(CommandError::LayerNotValid)
        );
        assert_eq!(
            engine.apply(Command::SetPieceLayer {
                pieces: vec![a, PieceId(99)],
                layer: 1,
            }),
            Err(CommandError::PieceNotFound(PieceId(99)))
        );
        assert_eq!(
            engine.snapshot(),
            before,
            "a refused command changes nothing"
        );
        let message = CommandError::LayerNotValid.message();
        assert_eq!(
            serde_json::to_value(&message).unwrap(),
            json!({ "key": "error.layerNotValid", "values": { "max": 9.0 } })
        );
    }

    /// A version 12 file (ticket 46): a front on layer 0 and a pocket on layer 1. Keep this test
    /// (the fixture test of the version; see `document.rs`).
    const VERSION_12: &str = r#"{
  "format": "toile",
  "version": 12,
  "nextId": 11,
  "project": {
    "name": "Pocket",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 300.0, "y": 0.0 },
          "4": { "x": 300.0, "y": 400.0 },
          "5": { "x": 0.0, "y": 400.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } },
          { "start": 5, "curve": { "type": "line" } }
        ],
        "placement": { "point": "torso-front", "offset": 30.0, "shift": { "x": 0.0, "y": 0.0 }, "rotation": 0.0, "flip": false }
      },
      {
        "id": 6,
        "name": "Pocket",
        "points": {
          "7": { "x": 400.0, "y": 0.0 },
          "8": { "x": 520.0, "y": 0.0 },
          "9": { "x": 520.0, "y": 140.0 },
          "10": { "x": 400.0, "y": 140.0 }
        },
        "outline": [
          { "start": 7, "curve": { "type": "line" } },
          { "start": 8, "curve": { "type": "line" } },
          { "start": 9, "curve": { "type": "line" } },
          { "start": 10, "curve": { "type": "line" } }
        ],
        "placement": { "point": "torso-front", "offset": 30.0, "shift": { "x": 0.0, "y": 0.0 }, "rotation": 0.0, "flip": false },
        "layer": 1
      }
    ]
  }
}"#;

    #[test]
    fn the_version_12_file_opens_with_its_layers() {
        let mut engine = Engine::new();
        engine.load(VERSION_12.as_bytes()).unwrap();
        assert_eq!(layers(&engine), [0, 1]);
        // Saved again: the pocket writes its layer, the front (layer 0) does not.
        let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert_eq!(file["version"], json!(crate::FILE_VERSION));
        assert_eq!(file["project"]["pieces"][1]["layer"], json!(1));
        assert!(file["project"]["pieces"][0].get("layer").is_none());
        // A layer out of its range, or not a number, is damaged data.
        for to in [
            r#""layer": 10"#,
            r#""layer": -1"#,
            r#""layer": "1""#,
            r#""layer": 1.5"#,
        ] {
            let text = VERSION_12.replace(r#""layer": 1"#, to);
            assert_ne!(text, VERSION_12);
            assert!(
                matches!(
                    Engine::new().load(text.as_bytes()),
                    Err(crate::LoadError::Damaged(_))
                ),
                "{to}"
            );
        }
    }

    #[test]
    fn an_older_file_opens_with_every_piece_on_layer_0() {
        // A version 11 file: the same project without "layer".
        let old = VERSION_12
            .replace(r#""version": 12"#, r#""version": 11"#)
            .replace(",\n        \"layer\": 1", "");
        assert!(!old.contains("\"layer\""));
        let mut engine = Engine::new();
        engine.load(old.as_bytes()).unwrap();
        assert_eq!(layers(&engine), [0, 0]);
        let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert_eq!(file["version"], json!(crate::FILE_VERSION));
        // A newer file is refused.
        let newer = VERSION_12.replace(r#""version": 12"#, r#""version": 13"#);
        assert!(matches!(
            Engine::new().load(newer.as_bytes()),
            Err(crate::LoadError::NewerVersion(13))
        ));
    }
}
