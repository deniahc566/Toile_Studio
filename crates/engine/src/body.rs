//! The body of the Model tab (v2 ticket 02): how the details follow the main measurements, and
//! the bodies a project keeps ("Save as my body").
//!
//! **Linked** (after CLO 3D's avatar editor: a change keeps the body in proportion, a detail
//! that the user set stays): [`change_body`] sets one measurement. A main measurement (height,
//! bust, waist, hip) moves each detail that the user did not set by the slope of the size chart
//! of the body's kind (`SizeChart::link`: the straight line through the chart's sizes against
//! the detail's main measurement), then into its plausible range
//! (`toile_avatar::Measurements::plausible`). A detail is set: it is marked
//! (`Measurements::set`) and stays. [`reset_detail`] gives a detail its linked value again (the
//! chart's line at the body's main measurement) and takes the mark away.
//!
//! **Saved bodies**: `project.bodies`, `[{ "name": "Lan", "measurements": { … } }]` (file
//! version 16; written only when there is one). Commands [`Command::SaveBody`] (a body of the
//! same name is replaced) and [`Command::DeleteBody`], one undo step each.

use serde::{Deserialize, Serialize};
use toile_avatar::{BodyKind, Measurement, Measurements};

use crate::command::Command;
use crate::error::CommandError;
use crate::piece::clean_name;
use crate::project::Project;
use crate::template::{SizeChart, size_chart};

/// The size chart of a kind of body: its sizes are the Model tab's presets, and its lines link
/// the details.
pub fn chart_of(kind: BodyKind) -> &'static SizeChart {
    match kind {
        BodyKind::Female => size_chart("vn-women").expect("the built-in women's chart"),
        BodyKind::Male => size_chart("vn-men").expect("the built-in men's chart"),
    }
}

/// The linked value of a measurement for this body: a main measurement's value; for a detail,
/// the line of its kind's chart at its main measurement, in its plausible range.
pub fn linked_value(body: &Measurements, measurement: Measurement) -> f64 {
    if measurement.is_main() {
        return body.get(measurement);
    }
    let (main, at_zero, slope) = chart_of(body.kind).link(measurement);
    let [low, high] = body.plausible(measurement);
    (at_zero + slope * body.get(main)).clamp(low, high)
}

/// The body with `measurement` at `value` (one change of the Model tab; see the module
/// documentation). Not checked: the command that takes it checks it.
pub fn change_body(body: &Measurements, measurement: Measurement, value: f64) -> Measurements {
    let mut next = *body;
    next.set_value(measurement, value);
    if !measurement.is_main() {
        next.set.insert(measurement);
        return next;
    }
    let chart = chart_of(body.kind);
    let change = value - body.get(measurement);
    let mains_valid = next.check_mains().is_ok();
    for detail in body.kind.details() {
        if body.set.contains(detail) {
            continue;
        }
        let (main, _, slope) = chart.link(detail);
        let mut moved = body.get(detail);
        if main == measurement && change.is_finite() {
            moved += slope * change;
        }
        if mains_valid {
            let [low, high] = next.plausible(detail);
            moved = moved.clamp(low, high);
        }
        // To 0.01 cm: a value that the fields show and type back.
        next.set_value(detail, (moved * 100.0).round() / 100.0);
    }
    next
}

/// The body with a detail back to its linked value, not marked as set.
pub fn reset_detail(body: &Measurements, detail: Measurement) -> Measurements {
    let mut next = *body;
    if detail.is_main() || next.check_mains().is_err() {
        return next;
    }
    next.set.remove(detail);
    next.set_value(
        detail,
        (linked_value(&next, detail) * 100.0).round() / 100.0,
    );
    next
}

/// A body that the project keeps ("Save as my body"). File and wire: `{ "name", "measurements" }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedBody {
    pub name: String,
    pub measurements: Measurements,
}

impl Project {
    /// [`Command::SaveBody`] and [`Command::DeleteBody`].
    pub(crate) fn apply_body(
        &mut self,
        command: Command,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::SaveBody { name, measurements } => {
                let name = clean_name(&name)?;
                crate::mannequin::check_mannequin(&measurements)?;
                let body = SavedBody { name, measurements };
                match self.bodies.iter_mut().find(|b| b.name == body.name) {
                    Some(old) if *old == body => return Ok(None),
                    Some(old) => *old = body,
                    None => self.bodies.push(body),
                }
                Ok(Some("undo.saveBody"))
            }
            Command::DeleteBody { name } => {
                let before = self.bodies.len();
                self.bodies.retain(|b| b.name != name);
                if self.bodies.len() == before {
                    return Err(CommandError::BodyNotFound(name));
                }
                Ok(Some("undo.deleteBody"))
            }
            other => unreachable!("not a body command: {other:?}"),
        }
    }

    /// Checks the saved bodies of a project file: names and measurements valid, no two with one
    /// name.
    pub(crate) fn check_bodies(&mut self) -> Result<(), String> {
        let mut names = std::collections::BTreeSet::new();
        for body in &mut self.bodies {
            body.name = clean_name(&body.name).map_err(|e| format!("a body's name: {e}"))?;
            body.measurements
                .check()
                .map_err(|e| format!("body '{}': {e}", body.name))?;
            if !names.insert(body.name.clone()) {
                return Err(format!("two bodies are named '{}'", body.name));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Engine;

    fn m(name: &str) -> Measurement {
        Measurement::from_name(name).unwrap()
    }

    #[test]
    fn the_chart_links_each_detail_to_one_main_measurement() {
        let chart = chart_of(BodyKind::Female);
        // Neck and shoulder with the bust, back length and arm length with the height: about
        // 1 cm a size.
        let (main, _, slope) = chart.link(Measurement::Neck);
        assert_eq!(main, Measurement::Bust);
        assert!((0.15..0.3).contains(&slope), "{slope}");
        let (main, _, slope) = chart.link(Measurement::ArmLength);
        assert_eq!(main, Measurement::Height);
        assert!((0.2..0.5).contains(&slope), "{slope}");
        for detail in Measurement::DETAILS {
            let (main, _, slope) = chart.link(detail);
            assert!(main.is_main() && slope > 0.0, "{detail:?}");
        }
    }

    #[test]
    fn a_main_measurement_moves_the_details_that_are_not_set() {
        let size_m = chart_of(BodyKind::Female).measurements("M").unwrap();
        let (_, _, neck_slope) = chart_of(BodyKind::Female).link(Measurement::Neck);
        // The bust 4 cm more: the neck and the shoulder follow, the arm length does not.
        let larger = change_body(&size_m, Measurement::Bust, 92.0);
        assert_eq!(larger.bust, 92.0);
        assert!((larger.neck - (size_m.neck + 4.0 * neck_slope)).abs() < 0.01);
        assert!(larger.shoulder > size_m.shoulder);
        assert_eq!(larger.arm_length, size_m.arm_length);
        assert!(larger.set.is_empty());
        assert_eq!(larger.check(), Ok(()));
        // Back: the same body (the change is linear).
        let back = change_body(&larger, Measurement::Bust, 88.0);
        for detail in Measurement::DETAILS {
            assert!(
                (back.get(detail) - size_m.get(detail)).abs() < 0.02,
                "{detail:?}"
            );
        }
    }

    #[test]
    fn a_detail_that_the_user_set_stays_until_a_reset() {
        let size_m = chart_of(BodyKind::Female).measurements("M").unwrap();
        let set = change_body(&size_m, m("neck"), 35.0);
        assert!(set.set.contains(Measurement::Neck));
        assert_eq!(set.neck, 35.0);
        let taller = change_body(&set, Measurement::Bust, 96.0);
        assert_eq!(taller.neck, 35.0, "a set detail stays");
        assert!(taller.shoulder > size_m.shoulder, "the others follow");
        let reset = reset_detail(&taller, Measurement::Neck);
        assert!(!reset.set.contains(Measurement::Neck));
        assert!((reset.neck - linked_value(&taller, Measurement::Neck)).abs() < 0.01);
        assert!(reset.neck > 33.0 && reset.neck < 36.0, "{}", reset.neck);
        // A main measurement has no reset.
        assert_eq!(reset_detail(&taller, Measurement::Bust), taller);
    }

    #[test]
    fn linked_details_stay_plausible_at_the_ends_of_the_ranges() {
        let mut body = Measurements::DEFAULT;
        for (measurement, value) in [
            (Measurement::Height, 150.0),
            (Measurement::Bust, 124.0),
            (Measurement::Waist, 56.0),
            (Measurement::Hip, 128.0),
            (Measurement::Height, 195.0),
            (Measurement::Bust, 76.0),
            (Measurement::Waist, 112.0),
            (Measurement::Hip, 82.0),
        ] {
            body = change_body(&body, measurement, value);
            assert_eq!(body.check(), Ok(()), "{body:?}");
        }
    }

    #[test]
    fn the_men_follow_the_men_s_chart_and_have_no_under_bust() {
        let chart = chart_of(BodyKind::Male);
        assert_eq!(chart.id, "vn-men");
        assert_eq!(chart.sizes, ["S", "M", "L", "XL"]);
        let size_m = chart.measurements("M").unwrap();
        assert_eq!(size_m.kind, BodyKind::Male);
        assert_eq!(size_m.bust, 94.0);
        // Every detail of a man links to one main measurement, with a growing line.
        for detail in BodyKind::Male.details() {
            let (main, _, slope) = chart.link(detail);
            assert!(main.is_main() && slope > 0.0, "{detail:?}");
        }
        assert!(
            BodyKind::Male
                .details()
                .all(|d| d != Measurement::UnderBust)
        );
        // The chest 4 cm more: the neck and the shoulder follow, the arm length does not; the
        // under-bust is not part of the body and stays.
        let larger = change_body(&size_m, Measurement::Bust, 98.0);
        assert!(larger.neck > size_m.neck && larger.shoulder > size_m.shoulder);
        assert_eq!(larger.arm_length, size_m.arm_length);
        assert_eq!(larger.under_bust, size_m.under_bust);
        assert_eq!(larger.check(), Ok(()));
        // A change of the under-bust alone is not a different body.
        let mut other = larger;
        other.under_bust += 5.0;
        assert!(larger.same_body(&other));
        // The ends of the main ranges stay plausible, as for the women.
        let mut body = Measurements::DEFAULT_MALE;
        for (measurement, value) in [
            (Measurement::Height, 150.0),
            (Measurement::Bust, 124.0),
            (Measurement::Waist, 56.0),
            (Measurement::Hip, 128.0),
            (Measurement::Height, 195.0),
            (Measurement::Bust, 76.0),
            (Measurement::Waist, 112.0),
            (Measurement::Hip, 82.0),
        ] {
            body = change_body(&body, measurement, value);
            assert_eq!(body.check(), Ok(()), "{body:?}");
        }
    }

    #[test]
    fn a_male_mannequin_is_kept_in_the_file() {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        let man = chart_of(BodyKind::Male).measurements("L").unwrap();
        engine
            .apply(Command::SetMannequin { mannequin: man })
            .unwrap();
        let bytes = engine.save().unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(text.contains(r#""kind":"male""#) || text.contains(r#""kind": "male""#));
        let project = Engine::new().load(&bytes).unwrap().project.unwrap();
        assert_eq!(project.mannequin, man);
    }

    #[test]
    fn a_saved_body_is_one_undo_step_and_goes_in_the_file() {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        let lan = change_body(&Measurements::DEFAULT, Measurement::Bust, 90.0);
        let snapshot = engine
            .apply(Command::SaveBody {
                name: " Lan ".into(),
                measurements: lan,
            })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.saveBody"));
        let bodies = snapshot.project.unwrap().bodies;
        assert_eq!(
            bodies,
            vec![SavedBody {
                name: "Lan".into(),
                measurements: lan
            }]
        );
        // The same again: no step. Another body under the name: replaced.
        let revision = engine.revision();
        engine
            .apply(Command::SaveBody {
                name: "Lan".into(),
                measurements: lan,
            })
            .unwrap();
        assert_eq!(engine.revision(), revision);
        // A body that is not plausible is refused.
        let mut bad = lan;
        bad.neck = 60.0;
        assert!(matches!(
            engine.apply(Command::SaveBody {
                name: "Bad".into(),
                measurements: bad
            }),
            Err(CommandError::MannequinNotValid(_))
        ));
        // Saved and opened again.
        let bytes = engine.save().unwrap();
        let file: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(file["project"]["bodies"][0]["name"], "Lan");
        let mut other = Engine::new();
        let opened = other.load(&bytes).unwrap();
        assert_eq!(opened.project.unwrap().bodies[0].measurements, lan);
        // Delete, undo.
        engine
            .apply(Command::DeleteBody { name: "Lan".into() })
            .unwrap();
        assert!(engine.snapshot().project.unwrap().bodies.is_empty());
        assert_eq!(
            engine.apply(Command::DeleteBody { name: "Lan".into() }),
            Err(CommandError::BodyNotFound("Lan".into()))
        );
        engine.apply(Command::Undo).unwrap();
        assert_eq!(engine.snapshot().project.unwrap().bodies.len(), 1);
    }

    /// A version 16 file (v2 ticket 02): a mannequin with a set detail, and a saved body. Keep
    /// this test (the fixture test of the version; see `document.rs`).
    const VERSION_16: &str = r#"{
  "format": "toile",
  "version": 16,
  "nextId": 2,
  "project": {
    "name": "Lan's dress",
    "pieces": [],
    "mannequin": { "kind": "female", "height": 158.0, "bust": 84.0, "waist": 66.0, "hip": 90.0, "neck": 32.5, "shoulder": 35.0, "backLength": 36.5, "armLength": 52.5, "underBust": 71.0, "upperArm": 25.0, "thigh": 49.0, "crotchHeight": 70.0, "set": ["neck"] },
    "bodies": [
      { "name": "Lan", "measurements": { "kind": "female", "height": 158.0, "bust": 84.0, "waist": 66.0, "hip": 90.0, "neck": 32.5, "shoulder": 35.0, "backLength": 36.5, "armLength": 52.5, "underBust": 71.0, "upperArm": 25.0, "thigh": 49.0, "crotchHeight": 70.0, "set": ["neck"] } }
    ]
  }
}"#;

    #[test]
    fn the_version_16_file_opens_with_its_bodies() {
        let mut engine = Engine::new();
        let project = engine.load(VERSION_16.as_bytes()).unwrap().project.unwrap();
        let m = project.mannequin;
        assert_eq!(
            (m.kind, m.height, m.neck, m.crotch_height),
            (BodyKind::Female, 158.0, 32.5, 70.0)
        );
        assert!(m.set.contains(Measurement::Neck) && !m.set.contains(Measurement::Thigh));
        assert_eq!(project.bodies.len(), 1);
        assert_eq!(project.bodies[0].measurements, m);
        // Saved again: the same JSON.
        let saved: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        let file: serde_json::Value = serde_json::from_str(VERSION_16).unwrap();
        assert_eq!(saved["project"]["mannequin"], file["project"]["mannequin"]);
        assert_eq!(saved["project"]["bodies"], file["project"]["bodies"]);
        // Damaged: a detail out of its plausible range, an unknown kind or detail name, two
        // bodies of one name.
        for (from, to) in [
            (
                r#""crotchHeight": 70.0, "set""#,
                r#""crotchHeight": 90.0, "set""#,
            ),
            (
                r#""kind": "female", "height": 158.0"#,
                r#""kind": "child", "height": 158.0"#,
            ),
            (r#""set": ["neck"] },"#, r#""set": ["bust"] },"#),
            (r#""name": "Lan""#, r#""name": "  ""#),
        ] {
            let text = VERSION_16.replacen(from, to, 1);
            assert_ne!(text, VERSION_16, "{from}");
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
    fn a_version_15_body_gets_plausible_details() {
        // A version 15 file: the mannequin of a size M design (v2 ticket 01's chart had four
        // details), and a design drafted for a person's measurements with the version 14
        // defaults.
        let old = VERSION_16
            .replace(r#""version": 16"#, r#""version": 15"#)
            .replace(
                r#"{ "kind": "female", "height": 158.0, "bust": 84.0, "waist": 66.0, "hip": 90.0, "neck": 32.5, "shoulder": 35.0, "backLength": 36.5, "armLength": 52.5, "underBust": 71.0, "upperArm": 25.0, "thigh": 49.0, "crotchHeight": 70.0, "set": ["neck"] },
    "bodies""#,
                r#"{ "height": 162.5, "bust": 88.0, "waist": 70.0, "hip": 94.0, "neck": 33.0, "shoulder": 36.0, "backLength": 37.0, "armLength": 54.0 },
    "bodies""#,
            );
        let old = old[..old.find(",\n    \"bodies\"").unwrap()].to_owned() + "\n  }\n}";
        assert!(
            old.contains(r#""version": 15"#) && !old.contains("bodies"),
            "{old}"
        );
        let project = Engine::new().load(old.as_bytes()).unwrap().project.unwrap();
        let m = project.mannequin;
        // The four details it had stay; the new ones come in proportion; all plausible.
        assert_eq!(
            (m.neck, m.shoulder, m.back_length, m.arm_length),
            (33.0, 36.0, 37.0, 54.0)
        );
        let p = Measurements::proportional(162.5, 88.0, 70.0, 94.0);
        assert_eq!((m.under_bust, m.thigh), (p.under_bust, p.thigh));
        assert_eq!(m.check(), Ok(()));
        assert!(m.set.is_empty());
        // The version 14 defaults (nothing set them): the default body's details in proportion.
        let defaults = old.replace(
            r#""neck": 33.0, "shoulder": 36.0, "backLength": 37.0, "armLength": 54.0"#,
            r#""neck": 34.0, "shoulder": 38.0, "backLength": 41.0, "armLength": 59.0"#,
        );
        let project = Engine::new()
            .load(defaults.as_bytes())
            .unwrap()
            .project
            .unwrap();
        assert_eq!(project.mannequin, p);
        let default = defaults.replace(
            r#""height": 162.5, "bust": 88.0, "waist": 70.0, "hip": 94.0"#,
            r#""height": 175.0, "bust": 88.0, "waist": 70.0, "hip": 96.0"#,
        );
        let project = Engine::new()
            .load(default.as_bytes())
            .unwrap()
            .project
            .unwrap();
        assert_eq!(
            project.mannequin,
            Measurements::DEFAULT,
            "the default stays the default"
        );
    }
}
