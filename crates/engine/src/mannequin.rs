//! The mannequin's measurements of the project (ticket 44): height, bust, waist and hip, cm. The
//! avatar (`toile_avatar::Shape`, its mesh, its collision field and its arrangement points) is
//! made from them; the engine only keeps and checks the four numbers.
//!
//! Command (one undo step, "Change avatar measurements"): [`Command::SetMannequin`].
//!
//! File (version 11): the project has `"mannequin": { "height": 175.0, "bust": 88.0, "waist":
//! 70.0, "hip": 96.0 }`. A file without it (version 10 or older) opens with the default
//! measurements, the mannequin of those versions. Loading checks the ranges.

use toile_avatar::{Measurement, Measurements};

use crate::command::Command;
use crate::error::CommandError;
use crate::project::Project;

/// Checks the ranges of the mannequin's measurements (`toile_avatar::Measurement::range`: height
/// 150–195, bust 76–124, waist 56–112, hip 82–128 cm): the engine's message for the first one out
/// of its range.
pub fn check_mannequin(mannequin: &Measurements) -> Result<(), CommandError> {
    mannequin.check().map_err(CommandError::MannequinNotValid)
}

/// The key of the name of a measurement in a sentence (`error.mannequinNotValid`).
pub(crate) fn value_key(measurement: Measurement) -> &'static str {
    match measurement {
        Measurement::Height => "mannequinValue.height",
        Measurement::Bust => "mannequinValue.bust",
        Measurement::Waist => "mannequinValue.waist",
        Measurement::Hip => "mannequinValue.hip",
        Measurement::Neck => "mannequinValue.neck",
        Measurement::Shoulder => "mannequinValue.shoulder",
        Measurement::BackLength => "mannequinValue.backLength",
        Measurement::ArmLength => "mannequinValue.armLength",
    }
}

/// The keys of [`value_key`] (ticket 39: the app's catalogs have them).
pub(crate) const VALUE_KEYS: &[&str] = &[
    "mannequinValue.height",
    "mannequinValue.bust",
    "mannequinValue.waist",
    "mannequinValue.hip",
    "mannequinValue.neck",
    "mannequinValue.shoulder",
    "mannequinValue.backLength",
    "mannequinValue.armLength",
];

impl Project {
    /// [`Command::SetMannequin`]. Returns the label of the undo step, or `None` if nothing
    /// changed.
    pub(crate) fn apply_mannequin(
        &mut self,
        command: Command,
    ) -> Result<Option<&'static str>, CommandError> {
        let Command::SetMannequin { mannequin } = command else {
            unreachable!("not a mannequin command: {command:?}")
        };
        check_mannequin(&mannequin)?;
        if self.mannequin == mannequin {
            return Ok(None);
        }
        self.mannequin = mannequin;
        Ok(Some("undo.changeMannequin"))
    }
}

/// Checks the measurements read from a file (`check_project`).
pub(crate) fn check_loaded(mannequin: &Measurements) -> Result<(), String> {
    mannequin.check().map_err(|measurement| {
        let [min, max] = measurement.range();
        format!(
            "the mannequin's {} is not from {min} to {max} cm",
            measurement.name()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Engine;
    use serde_json::json;

    fn engine() -> Engine {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
    }

    fn mannequin(engine: &Engine) -> Measurements {
        engine.snapshot().project.unwrap().mannequin
    }

    const LARGER: Measurements = Measurements {
        height: 168.0,
        bust: 104.0,
        waist: 88.0,
        hip: 112.0,
        ..Measurements::DEFAULT
    };

    #[test]
    fn a_new_project_has_the_default_mannequin() {
        let engine = engine();
        assert_eq!(
            mannequin(&engine),
            Measurements {
                height: 175.0,
                bust: 88.0,
                waist: 70.0,
                hip: 96.0,
                ..Measurements::DEFAULT
            }
        );
    }

    #[test]
    fn each_change_is_one_undo_step() {
        let mut engine = engine();
        let snapshot = engine
            .apply(Command::SetMannequin { mannequin: LARGER })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.changeMannequin"));
        assert_eq!(snapshot.project.unwrap().mannequin, LARGER);
        // The same again: no step.
        let revision = engine.revision();
        engine
            .apply(Command::SetMannequin { mannequin: LARGER })
            .unwrap();
        assert_eq!(engine.revision(), revision);
        let one = Measurements {
            waist: 90.5,
            ..LARGER
        };
        engine
            .apply(Command::SetMannequin { mannequin: one })
            .unwrap();
        engine.apply(Command::Undo).unwrap();
        assert_eq!(mannequin(&engine), LARGER);
        engine.apply(Command::Undo).unwrap();
        assert_eq!(mannequin(&engine), Measurements::DEFAULT);
        let snapshot = engine.apply(Command::Redo).unwrap();
        assert_eq!(snapshot.redo.as_deref(), Some("undo.changeMannequin"));
        assert_eq!(mannequin(&engine), LARGER);
    }

    #[test]
    fn values_out_of_range_are_refused() {
        let mut engine = engine();
        let before = engine.snapshot();
        for (bad, measurement) in [
            (
                Measurements {
                    height: 149.9,
                    ..LARGER
                },
                Measurement::Height,
            ),
            (
                Measurements {
                    bust: 125.0,
                    ..LARGER
                },
                Measurement::Bust,
            ),
            (
                Measurements {
                    waist: f64::NAN,
                    ..LARGER
                },
                Measurement::Waist,
            ),
            (
                Measurements {
                    hip: 81.0,
                    ..LARGER
                },
                Measurement::Hip,
            ),
        ] {
            assert_eq!(
                engine.apply(Command::SetMannequin { mannequin: bad }),
                Err(CommandError::MannequinNotValid(measurement))
            );
        }
        assert_eq!(
            engine.snapshot(),
            before,
            "a refused command changes nothing"
        );
        let message = CommandError::MannequinNotValid(Measurement::Bust).message();
        assert_eq!(
            serde_json::to_value(&message).unwrap(),
            json!({
                "key": "error.mannequinNotValid",
                "values": { "value": { "key": "mannequinValue.bust" }, "min": 76.0, "max": 124.0 }
            })
        );
        // The ends of the ranges are valid.
        for measurement in Measurement::ALL {
            for end in measurement.range() {
                let mut m = Measurements::DEFAULT;
                m.set(measurement, end);
                engine
                    .apply(Command::SetMannequin { mannequin: m })
                    .unwrap();
            }
        }
    }

    /// A version 11 file (ticket 44): a project with a larger mannequin. Keep this test (the
    /// fixture test of the version; see `document.rs`).
    const VERSION_11: &str = r#"{
  "format": "toile",
  "version": 11,
  "nextId": 6,
  "project": {
    "name": "Larger mannequin",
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
      }
    ],
    "mannequin": { "height": 168.0, "bust": 104.0, "waist": 88.0, "hip": 112.0 }
  }
}"#;

    #[test]
    fn the_version_11_file_opens_with_its_mannequin() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_11.as_bytes()).unwrap();
        let project = snapshot.project.unwrap();
        assert_eq!(project.mannequin, LARGER);
        assert_eq!(
            project.pieces[0].placement.as_ref().unwrap().point,
            "torso-front"
        );
        // Saved again: the same measurements.
        let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert_eq!(file["version"], json!(crate::FILE_VERSION));
        assert_eq!(
            file["project"]["mannequin"],
            json!({ "height": 168.0, "bust": 104.0, "waist": 88.0, "hip": 112.0, "neck": 34.0, "shoulder": 38.0, "backLength": 41.0, "armLength": 59.0 })
        );
        // A measurement out of its range, or missing, is damaged data.
        for (from, to) in [
            (r#""height": 168.0"#, r#""height": 230.0"#),
            (r#""hip": 112.0"#, r#""hip": -1.0"#),
            (r#", "hip": 112.0"#, ""),
            (r#""bust": 104.0"#, r#""bust": "104""#),
        ] {
            let text = VERSION_11.replace(from, to);
            assert_ne!(text, VERSION_11);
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
    fn an_older_file_opens_with_the_default_mannequin() {
        // A version 10 file: the same project without "mannequin".
        let old = VERSION_11
            .replace(r#""version": 11"#, r#""version": 10"#)
            .replace(
                ",\n    \"mannequin\": { \"height\": 168.0, \"bust\": 104.0, \"waist\": 88.0, \"hip\": 112.0 }",
                "",
            );
        assert!(!old.contains("\"mannequin\""));
        let mut engine = Engine::new();
        let snapshot = engine.load(old.as_bytes()).unwrap();
        assert_eq!(snapshot.project.unwrap().mannequin, Measurements::DEFAULT);
        // Saved as version 11 with the default measurements.
        let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert_eq!(file["version"], json!(crate::FILE_VERSION));
        assert_eq!(
            file["project"]["mannequin"],
            json!({ "height": 175.0, "bust": 88.0, "waist": 70.0, "hip": 96.0, "neck": 34.0, "shoulder": 38.0, "backLength": 41.0, "armLength": 59.0 })
        );
        // A newer file is refused.
        let newer = crate::FILE_VERSION + 1;
        let newer_file = VERSION_11.replace(r#""version": 11"#, &format!(r#""version": {newer}"#));
        assert_eq!(
            Engine::new().load(newer_file.as_bytes()),
            Err(crate::LoadError::NewerVersion(u64::from(newer)))
        );
    }
}
