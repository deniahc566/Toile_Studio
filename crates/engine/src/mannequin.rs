//! The mannequin's measurements of the project (ticket 44, v2 tickets 01 and 02): the kind of body,
//! height, bust, waist and hip and the details, cm. The avatar (`toile_avatar::Shape`, its mesh,
//! its collision field and its arrangement points) is made from them; the engine keeps and checks
//! them (each in its plausible range for the body: `toile_avatar::Measurements::check`). How the
//! details follow the main measurements: `body.rs`.
//!
//! Command (one undo step, "Change avatar measurements"): [`Command::SetMannequin`].
//!
//! File (version 11): the project has `"mannequin": { "height": 175.0, "bust": 88.0, "waist":
//! 70.0, "hip": 96.0 }`. A file without it (version 10 or older) opens with the default
//! measurements, the mannequin of those versions. Version 14 adds the neck, shoulder, back length
//! and arm length; version 16 the kind, the under-bust, upper arm, thigh and crotch height, and
//! `set` (see `document.rs`, `body_details`). Loading checks the plausible ranges.

use toile_avatar::{BodyKind, Measurement, Measurements};

use crate::command::Command;
use crate::error::CommandError;
use crate::project::Project;

/// Checks the mannequin's measurements (`toile_avatar::Measurements::check`: height 150–195, bust
/// 76–124, waist 56–112, hip 82–128 cm, each detail in its plausible range for the body): the
/// engine's message for the first one out of its range.
pub fn check_mannequin(mannequin: &Measurements) -> Result<(), CommandError> {
    mannequin.check().map_err(CommandError::MannequinNotValid)
}

/// The key of the name of a measurement in a sentence (`error.mannequinNotValid`).
pub(crate) fn value_key(kind: BodyKind, measurement: Measurement) -> &'static str {
    match measurement {
        Measurement::Bust if kind == BodyKind::Male => "mannequinValue.chest",
        Measurement::Height => "mannequinValue.height",
        Measurement::Bust => "mannequinValue.bust",
        Measurement::Waist => "mannequinValue.waist",
        Measurement::Hip => "mannequinValue.hip",
        Measurement::Neck => "mannequinValue.neck",
        Measurement::Shoulder => "mannequinValue.shoulder",
        Measurement::BackLength => "mannequinValue.backLength",
        Measurement::ArmLength => "mannequinValue.armLength",
        Measurement::UnderBust => "mannequinValue.underBust",
        Measurement::UpperArm => "mannequinValue.upperArm",
        Measurement::Thigh => "mannequinValue.thigh",
        Measurement::CrotchHeight => "mannequinValue.crotchHeight",
    }
}

/// The keys of [`value_key`] (ticket 39: the app's catalogs have them).
pub(crate) const VALUE_KEYS: &[&str] = &[
    "mannequinValue.height",
    "mannequinValue.bust",
    "mannequinValue.chest",
    "mannequinValue.waist",
    "mannequinValue.hip",
    "mannequinValue.neck",
    "mannequinValue.shoulder",
    "mannequinValue.backLength",
    "mannequinValue.armLength",
    "mannequinValue.underBust",
    "mannequinValue.upperArm",
    "mannequinValue.thigh",
    "mannequinValue.crotchHeight",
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
        if self.mannequin == mannequin && self.designs.iter().all(|d| d.body.is_none()) {
            return Ok(None);
        }
        // Every design is on the same mannequin again (v2 ticket 12).
        self.mannequin = mannequin;
        for design in &mut self.designs {
            design.body = None;
        }
        Ok(Some("undo.changeMannequin"))
    }
}

/// Checks the measurements read from a file (`check_project`).
pub(crate) fn check_loaded(mannequin: &Measurements) -> Result<(), String> {
    mannequin
        .check()
        .map_err(|error| format!("the mannequin's measurements: {error}"))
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

    fn larger() -> Measurements {
        Measurements::proportional(168.0, 104.0, 88.0, 112.0)
    }

    #[test]
    fn a_new_project_has_the_default_mannequin() {
        let engine = engine();
        assert_eq!(mannequin(&engine), Measurements::DEFAULT);
    }

    #[test]
    fn each_change_is_one_undo_step() {
        let mut engine = engine();
        let larger = larger();
        let snapshot = engine
            .apply(Command::SetMannequin { mannequin: larger })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.changeMannequin"));
        assert_eq!(snapshot.project.unwrap().mannequin, larger);
        // The same again: no step.
        let revision = engine.revision();
        engine
            .apply(Command::SetMannequin { mannequin: larger })
            .unwrap();
        assert_eq!(engine.revision(), revision);
        let one = Measurements {
            waist: 90.5,
            ..larger
        };
        engine
            .apply(Command::SetMannequin { mannequin: one })
            .unwrap();
        engine.apply(Command::Undo).unwrap();
        assert_eq!(mannequin(&engine), larger);
        engine.apply(Command::Undo).unwrap();
        assert_eq!(mannequin(&engine), Measurements::DEFAULT);
        let snapshot = engine.apply(Command::Redo).unwrap();
        assert_eq!(snapshot.redo.as_deref(), Some("undo.changeMannequin"));
        assert_eq!(mannequin(&engine), larger);
    }

    #[test]
    fn values_out_of_range_are_refused() {
        let mut engine = engine();
        let before = engine.snapshot();
        let larger = larger();
        for (bad, measurement) in [
            (
                Measurements {
                    height: 149.9,
                    ..larger
                },
                Measurement::Height,
            ),
            (
                Measurements {
                    bust: 125.0,
                    ..larger
                },
                Measurement::Bust,
            ),
            (
                Measurements {
                    waist: f64::NAN,
                    ..larger
                },
                Measurement::Waist,
            ),
            (
                Measurements {
                    hip: 81.0,
                    ..larger
                },
                Measurement::Hip,
            ),
            // A detail far from this body's proportions (v2 ticket 02).
            (
                Measurements {
                    shoulder: 31.0,
                    ..larger
                },
                Measurement::Shoulder,
            ),
            (
                Measurements {
                    crotch_height: 90.0,
                    ..larger
                },
                Measurement::CrotchHeight,
            ),
        ] {
            let error = engine
                .apply(Command::SetMannequin { mannequin: bad })
                .unwrap_err();
            assert!(
                matches!(error, CommandError::MannequinNotValid(e) if e.measurement == measurement),
                "{error:?}"
            );
        }
        assert_eq!(
            engine.snapshot(),
            before,
            "a refused command changes nothing"
        );
        let message = CommandError::MannequinNotValid(toile_avatar::OutOfRange {
            kind: BodyKind::Female,
            measurement: Measurement::Bust,
            range: [76.0, 124.0],
        })
        .message();
        assert_eq!(
            serde_json::to_value(&message).unwrap(),
            json!({
                "key": "error.mannequinNotValid",
                "values": { "value": { "key": "mannequinValue.bust" }, "min": 76.0, "max": 124.0 }
            })
        );
        // A man's bust is his chest (v2 ticket 16).
        let error = check_mannequin(&Measurements {
            bust: 125.0,
            ..Measurements::DEFAULT_MALE
        })
        .unwrap_err();
        assert_eq!(
            serde_json::to_value(error.message()).unwrap()["values"]["value"]["key"],
            "mannequinValue.chest"
        );
        // The shoulder's message gives its range for this body.
        let error = check_mannequin(&Measurements {
            shoulder: 31.0,
            ..larger
        })
        .unwrap_err();
        let CommandError::MannequinNotValid(range) = error else {
            panic!("{error:?}")
        };
        assert_eq!(range.range, larger.plausible(Measurement::Shoulder));
        // The ends of the plausible ranges are valid.
        for measurement in Measurement::ALL {
            for end in Measurements::DEFAULT.plausible(measurement) {
                let mut m = Measurements::DEFAULT;
                m.set_value(measurement, end);
                if measurement.is_main() {
                    m = crate::body::change_body(&Measurements::DEFAULT, measurement, end);
                }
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
        // Its details: the default's in proportion (the version 16 migration; the file had none
        // set: v2 ticket 02).
        assert_eq!(project.mannequin, larger());
        assert_eq!(
            project.pieces[0].placement.as_ref().unwrap().point,
            "torso-front"
        );
        // Saved again: the same measurements.
        let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert_eq!(file["version"], json!(crate::FILE_VERSION));
        assert_eq!(
            file["project"]["mannequin"],
            serde_json::to_value(larger()).unwrap()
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
            serde_json::to_value(Measurements::DEFAULT).unwrap()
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
