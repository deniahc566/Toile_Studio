//! Messages for the user (ticket 39). The engine has no text for the user: an error, the label of
//! an undo step and the name of a value in a sentence are a key of the app's catalogs
//! (`app/src/i18n/`, English and Vietnamese) and the values that the text needs. The app shows
//! them in the language of the user. The names that the engine gives to new things (a project,
//! a piece, a fabric) come in the command, in the language of the user.
//!
//! Wire format: `{ "key": "error.pieceNotFound", "values": { "piece": 4 } }`. A value is a number
//! (the app writes it in the language: "3,4" in Vietnamese), a text (a name, a unit), or
//! `{ "key": … }`: another key whose text goes in (a field name).
//!
//! [`keys`] lists every key that the engine can give; the app's tests check that both catalogs
//! have each of them. A new key goes into its list here and into both catalogs.

use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;

/// A key of the app's catalogs and the values of its text.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Message {
    pub key: &'static str,
    pub values: BTreeMap<&'static str, Value>,
}

/// One value of a message.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Value {
    Number(f64),
    Text(String),
    /// The text of another key (a field name in a sentence).
    Key {
        key: &'static str,
    },
}

impl Message {
    /// A message without values.
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            values: BTreeMap::new(),
        }
    }

    /// Adds a number.
    pub fn number(mut self, name: &'static str, value: f64) -> Self {
        self.values.insert(name, Value::Number(value));
        self
    }

    /// Adds a text (a name or a unit, as it is).
    pub fn text(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.values.insert(name, Value::Text(value.into()));
        self
    }

    /// Adds the text of another key.
    pub fn key(mut self, name: &'static str, key: &'static str) -> Self {
        self.values.insert(name, Value::Key { key });
        self
    }
}

/// For logs and the developer console: the key and the values, not a text for the user.
impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key)?;
        if self.values.is_empty() {
            return Ok(());
        }
        let values: Vec<String> = self
            .values
            .iter()
            .map(|(name, value)| match value {
                Value::Number(n) => format!("{name}: {n}"),
                Value::Text(t) => format!("{name}: {t:?}"),
                Value::Key { key } => format!("{name}: {key}"),
            })
            .collect();
        write!(f, " {{ {} }}", values.join(", "))
    }
}

/// The labels of the undo steps (`Snapshot::undo`, `Snapshot::redo`).
pub const UNDO_LABELS: &[&str] = &[
    "undo.changeElastic",
    "undo.removeElastic",
    // Cut, join, duplicate, rotate and mirror (v2 ticket 28).
    "undo.cutPiece",
    "undo.transferDart",
    "undo.slashSpread",
    "undo.princessSeam",
    "undo.tracePiece",
    "undo.roundCorner",
    "undo.setSizes",
    "undo.gradePoints",
    "undo.showSize",
    "undo.gradeByHand",
    "undo.joinPieces",
    "undo.duplicatePiece",
    "undo.duplicatePieces",
    "undo.rotatePiece",
    "undo.rotatePieces",
    "undo.mirrorPiece",
    "undo.mirrorPieces",
    "undo.addColorway",
    "undo.addDart",
    "undo.addDesign",
    "undo.addFabric",
    "undo.addImage",
    "undo.addInternalLine",
    "undo.changeFoldAngle",
    "undo.addLogo",
    "undo.addTrim",
    "undo.changeTrim",
    "undo.removeTrim",
    "undo.addMeasuredFabric",
    "undo.addNotch",
    "undo.addPiece",
    "undo.addPleat",
    "undo.addPoint",
    "undo.addPrint",
    "undo.centerGrainline",
    "undo.changeDart",
    "undo.changeDesignOption",
    "undo.addLining",
    "undo.removeLining",
    "undo.changeLining",
    "undo.changeDetailOption",
    "undo.changeDesignSize",
    "undo.changeFabric",
    "undo.changeFabricColor",
    "undo.changeQuilt",
    "undo.changeGrainAngle",
    "undo.changeLayer",
    "undo.changeInterfacing",
    "undo.changeClothCollision",
    "undo.changeLength",
    "undo.changeLogo",
    "undo.changeMannequin",
    "undo.changeMeshEdgeLength",
    "undo.changePlacement",
    "undo.changePleat",
    "undo.changePrint",
    "undo.changeSeamAllowance",
    "undo.changeSegmentAllowance",
    "undo.changeToCurve",
    "undo.changeToLine",
    "undo.clearFoldLine",
    "undo.deleteColorway",
    "undo.deleteDart",
    "undo.deleteDarts",
    "undo.deleteDartsAndPleats",
    "undo.deleteBody",
    "undo.deleteFabric",
    "undo.deleteImage",
    "undo.deleteInternalLine",
    "undo.deleteInternalLines",
    "undo.deleteLogo",
    "undo.deleteLogos",
    "undo.deleteNotch",
    "undo.deleteNotches",
    "undo.deleteDesign",
    "undo.duplicateDesign",
    "undo.outfit",
    "undo.moveDesign",
    "undo.renameDesign",
    "undo.deletePiece",
    "undo.deletePieces",
    "undo.deletePleat",
    "undo.deletePleats",
    "undo.deletePoint",
    "undo.deletePoints",
    "undo.deletePrint",
    "undo.deleteSeam",
    "undo.deleteSeams",
    "undo.drawGrainline",
    "undo.edit",
    "undo.flipSeam",
    "undo.setSeamFold",
    "undo.moveDart",
    "undo.moveHandle",
    "undo.moveNotch",
    "undo.movePleat",
    "undo.movePoint",
    "undo.movePoints",
    "undo.placePiece",
    "undo.placePieces",
    "undo.removeDesignDetail",
    "undo.removeFromAvatar",
    "undo.renameColorway",
    "undo.renameFabric",
    "undo.renamePiece",
    "undo.renamePrint",
    "undo.renameProject",
    "undo.saveBody",
    "undo.resetSegmentAllowance",
    "undo.setDesignDetail",
    "undo.setFabric",
    "undo.setFoldLine",
    "undo.setPrint",
    "undo.sewEdges",
    "undo.switchColorway",
    "undo.unfold",
];

/// Every key that the engine can give: errors, undo labels, the names of values in a sentence.
pub fn keys() -> Vec<&'static str> {
    let mut keys = Vec::new();
    keys.extend_from_slice(crate::error::KEYS);
    keys.extend_from_slice(UNDO_LABELS);
    keys.extend_from_slice(crate::document::LOAD_KEYS);
    keys.extend_from_slice(crate::offset::ALLOWANCE_KEYS);
    keys.extend_from_slice(crate::pattern::PATTERN_KEYS);
    keys.extend_from_slice(crate::tech_pack::TECH_PACK_KEYS);
    keys.extend_from_slice(crate::tech_pack::POINT_KEYS);
    keys.extend_from_slice(crate::fabric::VALUE_KEYS);
    keys.extend_from_slice(crate::measure::KEYS);
    keys.extend_from_slice(crate::mannequin::VALUE_KEYS);
    keys.extend_from_slice(crate::darts::VALUE_KEYS);
    keys.extend_from_slice(crate::print::VALUE_KEYS);
    keys.extend_from_slice(crate::trim::VALUE_KEYS);
    keys
}

/// The keys of the texts of the fabric library (ticket 39), which the app shows next to a preset's
/// or a fabric type's key: `preset.<key>.name`, `preset.<key>.source`, `preset.<key>.assumed`,
/// `fabricType.<key>` and `fabricTypeHeading.<key>` (the library's headings, ticket 45).
pub fn data_keys() -> Vec<String> {
    let mut keys = Vec::new();
    for preset in crate::presets::PRESETS {
        for part in ["name", "source", "assumed"] {
            keys.push(format!("preset.{}.{part}", preset.key));
        }
    }
    for fabric_type in crate::measure::FABRIC_TYPES {
        keys.push(format!("fabricType.{}", fabric_type.key));
        keys.push(format!("fabricTypeHeading.{}", fabric_type.key));
    }
    // The texts of the built-in templates (v2 ticket 01): names, options, choices, pieces and
    // measurements.
    for template in crate::template::templates() {
        for key in template.text_keys() {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    // The texts of the built-in details (v2 ticket 05): names, options, pieces and the attach
    // points' group names ("Necklines", "Sleeves").
    for detail in crate::template::details() {
        for key in detail.text_keys() {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    for kind in crate::template::ATTACH_KINDS {
        keys.push(format!("details.{kind}"));
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_message_is_a_key_and_its_values() {
        let message = Message::new("error.fabricValueNotValid")
            .key("value", "fabricValue.stretch")
            .number("min", 10.0)
            .text("unit", " N/m");
        assert_eq!(
            serde_json::to_value(&message).unwrap(),
            json!({
                "key": "error.fabricValueNotValid",
                "values": { "min": 10.0, "unit": " N/m", "value": { "key": "fabricValue.stretch" } }
            })
        );
        assert_eq!(
            message.to_string(),
            "error.fabricValueNotValid { min: 10, unit: \" N/m\", value: fabricValue.stretch }"
        );
        assert_eq!(
            Message::new("error.noProject").to_string(),
            "error.noProject"
        );
    }

    #[test]
    fn keys_are_unique_and_named_by_their_list() {
        let keys = keys();
        let unique: std::collections::BTreeSet<_> = keys.iter().collect();
        assert_eq!(unique.len(), keys.len(), "a key is in two lists");
        for key in UNDO_LABELS {
            assert!(key.starts_with("undo."), "{key}");
        }
        let data = data_keys();
        let templates: std::collections::BTreeSet<String> = crate::template::templates()
            .iter()
            .flat_map(|t| t.text_keys())
            .collect();
        // The details' texts that no template has, and a group name for each attach kind.
        let details: std::collections::BTreeSet<String> = crate::template::details()
            .iter()
            .flat_map(|d| d.text_keys())
            .filter(|key| !templates.contains(key))
            .collect();
        assert_eq!(
            data.len(),
            3 * crate::presets::PRESETS.len()
                + 2 * 6
                + templates.len()
                + details.len()
                + crate::template::ATTACH_KINDS.len()
        );
        assert!(data.contains(&"detail.neckline-v".to_owned()));
        assert!(data.contains(&"template.t-shirt".to_owned()));
        assert!(data.contains(&"fabricTypeHeading.knit".to_owned()));
        assert!(data.contains(&"preset.denim.name".to_owned()));
        assert!(data.contains(&"fabricType.knit".to_owned()));
        assert!(data.iter().all(|key| !keys.contains(&key.as_str())));
    }

    /// The key of each load error, allowance error, measurement field and fabric value is in its
    /// list (the app's tests check the lists against the catalogs).
    #[test]
    fn every_key_that_the_enums_give_is_in_a_list() {
        use crate::document::LoadError;
        use crate::fabric::{Direction, FabricValue};
        use crate::measure::MeasurementField::*;
        use crate::offset::AllowanceError;
        let loads = [
            LoadError::NotToile,
            LoadError::NewerVersion(99),
            LoadError::Damaged(String::new()),
            LoadError::TooLarge,
        ];
        let allowances = [AllowanceError::OutlineCrosses, AllowanceError::Failed];
        let fields = [
            Date,
            FabricType,
            Square,
            OverhangWarp,
            OverhangWeft,
            StretchWarpMass,
            StretchWarpLength,
            StretchWeftMass,
            StretchWeftLength,
            BiasMass,
            BiasLength,
        ];
        let values = [
            FabricValue::Stretch,
            FabricValue::Shear,
            FabricValue::Bending,
            FabricValue::Weight,
            FabricValue::Thickness,
            FabricValue::Friction,
        ];
        let given = loads
            .iter()
            .map(|e| e.message().key)
            .chain(allowances.iter().map(|e| e.message().key))
            .chain(fields.map(|f| f.key()))
            .chain(values.iter().flat_map(|v| {
                [None, Some(Direction::Warp), Some(Direction::Weft)].map(|d| v.key_along(d))
            }));
        let keys = keys();
        for key in given {
            assert!(keys.contains(&key), "{key} is in no list");
        }
    }
}
