//! The mannequin's measurements of the project (ticket 44): height, bust, waist and hip, cm. The
//! avatar (`toile_avatar::Shape`, its mesh, its collision field and its arrangement points) is
//! made from them; the engine only keeps and checks the four numbers.
//!
//! Command (one undo step, "Change avatar measurements"): [`Command::SetMannequin`].
//!
//! File (version 11): the project has `"mannequin": { "height": 175.0, "bust": 88.0, "waist":
//! 70.0, "hip": 96.0 }`. A file without it (version 10 or older) opens with the default
//! measurements, the mannequin of those versions. Loading checks the ranges.

use serde::{Deserialize, Serialize};
use toile_avatar::{Measurement, Measurements};

use crate::command::Command;
use crate::error::CommandError;
use crate::project::Project;

/// The mannequin's measurements, cm. Wire and file format (camelCase): `{ "height": 175.0,
/// "bust": 88.0, "waist": 70.0, "hip": 96.0 }`. Each one is in its range
/// (`toile_avatar::Measurement::range`: height 150–195, bust 76–124, waist 56–112, hip 82–128).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mannequin {
    pub height: f64,
    pub bust: f64,
    pub waist: f64,
    pub hip: f64,
}

impl Default for Mannequin {
    fn default() -> Self {
        Mannequin::from(Measurements::DEFAULT)
    }
}

impl From<Measurements> for Mannequin {
    fn from(m: Measurements) -> Self {
        Mannequin {
            height: m.height,
            bust: m.bust,
            waist: m.waist,
            hip: m.hip,
        }
    }
}

impl From<Mannequin> for Measurements {
    fn from(m: Mannequin) -> Self {
        Measurements {
            height: m.height,
            bust: m.bust,
            waist: m.waist,
            hip: m.hip,
        }
    }
}

impl Mannequin {
    /// The measurements for `toile_avatar` (the shape of the avatar).
    pub fn measurements(&self) -> Measurements {
        Measurements::from(*self)
    }

    /// Checks the ranges.
    pub(crate) fn checked(self) -> Result<Self, CommandError> {
        self.measurements()
            .check()
            .map_err(CommandError::MannequinNotValid)?;
        Ok(self)
    }
}

/// The key of the name of a measurement in a sentence (`error.mannequinNotValid`).
pub(crate) fn value_key(measurement: Measurement) -> &'static str {
    match measurement {
        Measurement::Height => "mannequinValue.height",
        Measurement::Bust => "mannequinValue.bust",
        Measurement::Waist => "mannequinValue.waist",
        Measurement::Hip => "mannequinValue.hip",
    }
}

/// The keys of [`value_key`] (ticket 39: the app's catalogs have them).
pub(crate) const VALUE_KEYS: &[&str] = &[
    "mannequinValue.height",
    "mannequinValue.bust",
    "mannequinValue.waist",
    "mannequinValue.hip",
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
        let mannequin = mannequin.checked()?;
        if self.mannequin == mannequin {
            return Ok(None);
        }
        self.mannequin = mannequin;
        Ok(Some("undo.changeMannequin"))
    }
}

/// Checks the measurements read from a file (`check_project`).
pub(crate) fn check_loaded(mannequin: &Mannequin) -> Result<(), String> {
    mannequin.measurements().check().map_err(|measurement| {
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

    fn mannequin(engine: &Engine) -> Mannequin {
        engine.snapshot().project.unwrap().mannequin
    }

    const LARGER: Mannequin = Mannequin {
        height: 168.0,
        bust: 104.0,
        waist: 88.0,
        hip: 112.0,
    };

    #[test]
    fn a_new_project_has_the_default_mannequin() {
        let engine = engine();
        assert_eq!(
            mannequin(&engine),
            Mannequin {
                height: 175.0,
                bust: 88.0,
                waist: 70.0,
                hip: 96.0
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
        let one = Mannequin {
            waist: 90.5,
            ..LARGER
        };
        engine
            .apply(Command::SetMannequin { mannequin: one })
            .unwrap();
        engine.apply(Command::Undo).unwrap();
        assert_eq!(mannequin(&engine), LARGER);
        engine.apply(Command::Undo).unwrap();
        assert_eq!(mannequin(&engine), Mannequin::default());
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
                Mannequin {
                    height: 149.9,
                    ..LARGER
                },
                Measurement::Height,
            ),
            (
                Mannequin {
                    bust: 125.0,
                    ..LARGER
                },
                Measurement::Bust,
            ),
            (
                Mannequin {
                    waist: f64::NAN,
                    ..LARGER
                },
                Measurement::Waist,
            ),
            (
                Mannequin {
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
                match measurement {
                    Measurement::Height => m.height = end,
                    Measurement::Bust => m.bust = end,
                    Measurement::Waist => m.waist = end,
                    Measurement::Hip => m.hip = end,
                }
                engine
                    .apply(Command::SetMannequin {
                        mannequin: Mannequin::from(m),
                    })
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
            json!({ "height": 168.0, "bust": 104.0, "waist": 88.0, "hip": 112.0 })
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
        assert_eq!(snapshot.project.unwrap().mannequin, Mannequin::default());
        // Saved as version 11 with the default measurements.
        let file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert_eq!(file["version"], json!(crate::FILE_VERSION));
        assert_eq!(
            file["project"]["mannequin"],
            json!({ "height": 175.0, "bust": 88.0, "waist": 70.0, "hip": 96.0 })
        );
        // A newer file is refused.
        let newer = VERSION_11.replace(r#""version": 11"#, r#""version": 12"#);
        assert!(matches!(
            Engine::new().load(newer.as_bytes()),
            Err(crate::LoadError::NewerVersion(12))
        ));
    }
}
