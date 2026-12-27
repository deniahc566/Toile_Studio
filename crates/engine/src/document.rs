//! The project file (`.toile`): the open project as bytes ([`Engine::save`]) and back
//! ([`Engine::load`]). The app stores these bytes (autosave) and exports them as a file.
//!
//! A file is a JSON document (UTF-8, pretty-printed, so a person can read and diff it):
//!
//! ```json
//! {
//!   "format": "toile",
//!   "version": 10,
//!   "nextId": 10,
//!   "project": {
//!     "name": "Untitled",
//!     "pieces": [{
//!       "id": 1,
//!       "name": "Piece 1",
//!       "points": { "2": { "x": 0.0, "y": 0.0 }, "3": { "x": 30.0, "y": 0.0 }, "4": { "x": 0.0, "y": 40.0 } },
//!       "outline": [
//!         { "start": 2, "curve": { "type": "line" } },
//!         { "start": 3, "curve": { "type": "cubic", "ctrl1": { "x": 0.0, "y": 10.0 }, "ctrl2": { "x": 10.0, "y": 0.0 } } },
//!         { "start": 4, "curve": { "type": "line" } }
//!       ],
//!       "internalLines": [{ "id": 6, "points": [7, 8], "curves": [{ "type": "line" }] }],
//!       "notches": [{ "id": 9, "segment": 2, "fraction": 0.5 }],
//!       "grainline": { "angle": 0.0, "placement": null },
//!       "meshEdgeLength": 20.0,
//!       "placement": { "point": "torso-front", "offset": 30.0, "shift": { "x": 0.0, "y": 0.0 }, "rotation": 0.0, "flip": false },
//!       "allowance": { "width": 10.0, "segments": { "3": 15.0 } },
//!       "fabric": 10,
//!       "darts": [{ "id": 20, "start": 17, "apex": 18, "end": 19 }],
//!       "pleats": [{ "id": 30, "kind": "knife", "points": [25, 26, 27, 28], "length": 120.0 }],
//!       "layer": 1
//!     }],
//!     "seams": [{
//!       "id": 5, "number": 1, "reversed": false,
//!       "a": { "piece": 1, "from": 2, "to": 3 }, "b": { "piece": 1, "from": 4, "to": 2 }
//!     }, {
//!       "id": 12, "number": 2, "reversed": true,
//!       "a": { "piece": 1, "from": 3, "to": 4 }, "b": { "piece": 13, "from": 14, "to": 15, "mirrored": true }
//!     }],
//!     "fabrics": [{
//!       "id": 10, "name": "Denim", "preset": "denim", "color": "#34425e",
//!       "properties": { "stretchWarp": 2900.0, "stretchWeft": 1700.0, "shear": 60.0, "bendWarp": 60.0, "bendWeft": 40.0, "density": 400.0, "thickness": 0.9, "friction": 0.3 }
//!     }, {
//!       "id": 11, "name": "Linen", "preset": null, "color": "#f3f1ea",
//!       "properties": { … },
//!       "measurements": { "date": "2026-12-16", "fabricType": "medium-woven", "square": 1.85, "overhangWarp": 50.0, "overhangWeft": 44.0, "stretchWarp": { "mass": 500.0, "length": 102.5 }, "stretchWeft": { "mass": 500.0, "length": 104.0 }, "bias": { "mass": 25.0, "length": 102.0 } }
//!     }]
//!   }
//! }
//! ```
//!
//! - `format` is always `"toile"`. `version` is [`FILE_VERSION`] when this engine writes the file.
//! - A folded piece (ticket 09) also has `"fold"`: its fold segment by its start point. A piece
//!   above layer 0 (ticket 46) has `"layer"`, and a project with the cloth collision on (ticket
//!   46) has `"clothCollision": true`.
//! - `nextId` is the engine's ID counter, so new pieces and points never get an ID of the file.
//!   If it is too small (a file edited by hand), the engine uses the largest ID + 1.
//! - `project` is the serde shape of `Project` and its parts (camelCase; enums tagged with
//!   `"type"`). UI state (selection, view, tool, draft) and the undo history are not in the file.
//! - Version 2 (ticket 10) adds `seams` to the project (see `seam.rs`). A version 1 file has none.
//! - Version 3 (ticket 08) adds `internalLines`, `notches` and `grainline` to a piece (see
//!   `piece/lines.rs`, `piece/notches.rs`, `piece/grain.rs`). A version 1 or 2 file has none: no
//!   internal lines, no notches, a vertical grainline at the center.
//! - Version 4 (ticket 11) adds `meshEdgeLength` to a piece (see `mesh_edge.rs`): the target edge
//!   length of its triangle mesh, 5 to 100 mm. An older file gets 20 mm.
//! - Version 5 (ticket 14) adds `placement` to a piece (see `placement.rs`): its arrangement point
//!   on the avatar and how it lies there, or `null`. An older file has no piece placed.
//! - Version 6 (ticket 09) adds `fold` to a piece (see `piece/fold.rs`).
//! - Version 7 (ticket 07) adds `allowance` to a piece (see `piece/allowance.rs`): the seam
//!   allowance of the piece and of single outline segments (by their start point), 0 to 100 mm.
//!   An older file gets 10 mm and no segment widths.
//! - Version 8 (ticket 18) adds `fabrics` to the project and `fabric` to a piece (see
//!   `fabric.rs`): the fabrics of the project and the fabric of each piece (written only for a
//!   piece that has one). An older file has no fabrics: every piece has the default fabric.
//! - Version 9 (ticket 26) adds `measurements` to a fabric that the user measured (see
//!   `measure.rs`): what they typed and the date (written only for a fabric that has them). An
//!   older file has no measured fabric.
//! - Version 10 (ticket 36) adds `mirrored` to a seam side on the mirrored half of a folded piece
//!   (see `seam.rs`; written only for such a side). An older file has every side on the drawn
//!   half, as before.
//! - Version 11 (ticket 44) adds `mannequin` to the project (see `mannequin.rs`): the
//!   measurements of the avatar, cm. An older file has the default measurements, the mannequin
//!   of the older versions.
//! - Version 12 (ticket 47) adds `darts` and `pleats` to a piece (see `piece/darts.rs`,
//!   `piece/pleats.rs`; written only for a piece that has them): runs of its outline points. An
//!   older file has none.
//! - Version 13 (ticket 46) adds `layer` to a piece and `clothCollision` to the project (see
//!   `layer.rs`; written only for a piece above layer 0 and a project with the cloth collision
//!   on). An older file has every piece on layer 0 and the cloth collision off.
//! - Version 14 (v2 ticket 01) adds `designs` to the project (see `design.rs`): the designs and
//!   their recipes (template, size, options, fabric), pieces and seams. The mannequin has four
//!   more measurements (`neck`, `shoulder`, `backLength`, `armLength`; an older file has the
//!   default's). An older file opens as one detached design with all its pieces and seams (the
//!   migration adds it with ID 0; it gets a free ID when the file opens), or none if it has no
//!   pieces.
//! - Version 15 (v2 ticket 11) adds `images`, `prints`, `logos`, `colorways` and `colorway` to
//!   the project and `print` to a piece (see `image.rs`, `print.rs`, `colorway.rs`; each written
//!   only when there is one). An image's file is base64 in `data`. An older file has none.
//! - Version 16 (v2 ticket 02) adds to the mannequin and to a design's body measurements the
//!   `kind` ("female"), the details `underBust`, `upperArm`, `thigh` and `crotchHeight`, and
//!   `set` (the details the user set; written only when there is one), and `bodies` to the
//!   project (see `body.rs`; written only when there is one). The body now follows every
//!   measurement, so an older file's details are made plausible ([`body_details`]).
//! - Version 17 (v2 ticket 05) adds `ease` to a seam (`{ "min", "max" }` in mm, side A minus side B;
//!   written only for a seam with planned ease, see `seam.rs`) and `details` to a recipe (the
//!   details on the template's attach points, see `design.rs`; written only if there are any).
//!   Version 16 is ticket 02's (the avatar's body). An older file has none of them; a T-shirt
//!   design of an older file is detached (its template changed in version 17).
//!
//! - Version 18 (v2 ticket 17) adds `trims` to the project (see `trim.rs`; written only when
//!   there is one) and `trims` to a recipe (which declared trims are on; written only when set).
//!   An older file has none; its designs stay as they are (a T-shirt's trims are off).
//!
//! - Version 19 (v2 ticket 12) puts `colorways` and `colorway` in each design (they were on the
//!   project, which keeps them only without designs) and adds `body` to a design (its mannequin,
//!   if not the project's) and `shown` beside `project` (the design on screen; written when there
//!   are several). See `collection.rs`.
//!
//! Load: bytes → JSON → check `format` and `version` → migrate an older version one step at a time
//! ([`MIGRATIONS`]) → the typed project → check it (references, positions, unique IDs). Damaged
//! data gives a [`LoadError`], never a panic, and the engine state does not change.
//!
//! Rules for a change to the saved data (a new field in `Project`, `Piece` …):
//! 1. Give the new field `#[serde(default)]` (or `default = "…"`), so older files load. Data that
//!    the engine makes from other data (a cache, a mesh) gets `#[serde(skip)]`.
//! 2. Increase [`FILE_VERSION`] and add one step to [`MIGRATIONS`] (`no_change` if the serde
//!    default is enough). Then an older Toile (an old cached app) refuses the new file with a clear
//!    error: it cannot open it and save it again without the new data.
//! 3. A rename or a new structure: the migration step changes the JSON of the older version.
//! 4. Add checks for the new data to `check_project` or `Piece::check_loaded` (for example, a seam
//!    refers to pieces and points that exist).
//! 5. Keep the fixture test of each older version (`VERSION_1`, `VERSION_2`, `VERSION_3`) and add
//!    one for the new version.
//!
//! Versions: 1 (tickets 03–05), 2 (ticket 10: seams), 3 (ticket 08: internal lines, notches,
//! grainline), 4 (ticket 11: `meshEdgeLength` of each piece, default 20 mm), 5 (ticket 14:
//! `placement` of each piece, default none), 6 (ticket 09: the `fold` of a piece, default none;
//! its fixture test is in `fold.rs`), 7 (ticket 07: `allowance` of each piece, default 10 mm),
//! 8 (ticket 18: `fabrics` of the project and the `fabric` of a piece, default none; its
//! fixture test is in `fabric.rs`), 9 (ticket 26: the `measurements` of a fabric, default none;
//! its fixture test is in `measure.rs`), 10 (ticket 36: `mirrored` of a seam side, default false;
//! its fixture test is in `seam.rs`), 11 (ticket 44: the project's `mannequin`, default the
//! measurements of the older versions; its fixture test is in `mannequin.rs`), 12 (ticket 47: the
//! `darts` and `pleats` of a piece, default none; its fixture test is in `darts.rs`), 13 (ticket
//! 46: the `layer` of a piece, default 0, and the project's `clothCollision`, default off; its
//! fixture test is in `layer.rs`), 14 (v2 ticket 01: the project's `designs`; an older file is one
//! detached design; its fixture tests are in `design/tests.rs`), 15 (v2 ticket 11: images,
//! prints, logos and colorways, default none; its fixture test is in `print.rs`), 16 (v2 ticket
//! 02: the body's kind and details and the saved bodies; its fixture test is in `body.rs`), 17 (v2
//! ticket 05: `ease` of a seam and `details` of a recipe, default none; its fixture test is in
//! `design/tests.rs`), 18 (v2 ticket 17: `trims` of the project and of a recipe, default none;
//! its fixture test is in `trim/tests.rs`), 19 (v2 ticket 12: the colorways in the designs,
//! a design's `body` and the document's `shown`; its fixture tests are in `collection/tests.rs`),
//! 20 (v2 ticket 23: `foldAngle` of an internal line), 21 (v2 ticket 30: `tracedFrom` of a
//! piece), 22 (v2 ticket 33: the size tables, and a piece's `steps` and `bends`), 23 (v2 ticket
//! 26: a seam side may be a span of an inner line, its two points; its fixture test is in
//! `seam.rs`), 24 (v2 ticket 36: `quilt` of a quilted fabric; its fixture test is in
//! `fabric.rs`), 25 (v2 ticket 24: `pressed` of a pleat, default false; its fixture test is in
//! `darts.rs`), 26 (v2 ticket 27: `interfacing`,
//! `interfacedEdges` and `lining` of a piece; its fixture test is in `interfacing/tests.rs`), 27 (v2 ticket 37: `stretchLimit` of a fabric, its test is in
//! `fabric.rs`; the `elastic` of outline segments and internal lines, its test is in
//! `elastic.rs`), 28 (v2 ticket 34: the outfit),
//! 29 (v2 ticket 25: `fold` of a seam, default 0, and `turned` of an internal line), 30
//! (v2 ticket 35: the option `neckline` of the jacket; an older jacket keeps no collar).
//!
//! Later, the bytes can also be compressed: `load` can look at the first bytes (`{` is JSON).

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::id::{DesignId, IdSource};
use crate::message::Message;
use crate::piece::clean_name;
use crate::project::Project;
use crate::{Engine, Snapshot};

/// The `format` field of every project file.
pub const FILE_FORMAT: &str = "toile";
/// The version of the project file that this engine writes. It opens this version and older ones.
pub const FILE_VERSION: u32 = 30;
/// The largest project file that the engine opens, in bytes.
pub const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;
/// The largest ID in a file: IDs are numbers in JavaScript too (`Number.MAX_SAFE_INTEGER`).
pub const MAX_ID: u64 = (1 << 53) - 1;

/// One migration step: changes the JSON of a version n document into version n + 1. The caller
/// sets `version`. The error says what is wrong, for the developer console.
pub type Migration = fn(&mut Map<String, Value>) -> Result<(), String>;

/// `MIGRATIONS[i]` changes a version `i + 1` document into version `i + 2`.
///
/// - 1 → 2 (ticket 10): `project.seams` (default: none).
/// - 2 → 3 (ticket 08): a piece's `internalLines`, `notches` and `grainline` (defaults: none,
///   none, a vertical grainline at the center).
/// - 3 → 4 (ticket 11): a piece's `meshEdgeLength` (default: 20 mm).
/// - 4 → 5 (ticket 14): a piece's `placement` on the avatar (default: not placed).
/// - 5 → 6 (ticket 09): a piece's `fold` (default: none).
/// - 6 → 7 (ticket 07): a piece's seam `allowance` (default: 10 mm, no segment widths).
/// - 7 → 8 (ticket 18): the project's `fabrics` and a piece's `fabric` (default: none, the
///   default fabric).
/// - 8 → 9 (ticket 26): a fabric's `measurements` (default: none).
/// - 9 → 10 (ticket 36): a seam side's `mirrored` (default: false, the drawn half).
/// - 10 → 11 (ticket 44): the project's `mannequin` (default: the measurements of the mannequin
///   of the older versions, 175, 88, 70 and 96 cm).
/// - 11 → 12 (ticket 47): a piece's `darts` and `pleats` (default: none).
/// - 12 → 13 (ticket 46): a piece's `layer` (default: 0) and the project's `clothCollision`
///   (default: off).
/// - 13 → 14 (v2 ticket 01): the project's `designs`: one detached design with all the pieces
///   and seams ([`one_detached_design`]).
/// - 14 → 15 (v2 ticket 11): the project's `images`, `prints`, `logos`, `colorways` and
///   `colorway`, and a piece's `print` (default: none).
/// - 15 → 16 (v2 ticket 02): the body's details ([`body_details`]); the kind (default female),
///   `set` and the project's `bodies` (default none).
/// - 16 → 17 (v2 ticket 05): a seam's `ease` and a recipe's `details` (default: none). The
///   T-shirt template (version 2) has no sleeves in itself: a T-shirt design of an older file
///   becomes a detached design whose recipe records its sleeve as a detail
///   ([`t_shirt_details`]).
/// - 17 → 18 (v2 ticket 17): the project's `trims` and a recipe's `trims` (default: none).
/// - 18 → 19 (v2 ticket 12): the colorways are on each design
///   ([`colorways_of_the_designs`]); a design's `body` and the document's `shown` (default:
///   none).
/// - 19 → 20 (v2 ticket 23): an internal line's `foldAngle` (default: 0, flat).
/// - 20 → 21 (v2 ticket 30): a piece's `tracedFrom` (default: not traced).
/// - 21 → 22 (v2 ticket 33): the size table `grading` of the project or a design, and a piece's
///   `steps` (a place for each size) and `bends` (two for each size; default: none).
/// - 22 → 23 (v2 ticket 26): a seam side on an inner line has the form of any side.
/// - 23 → 24 (v2 ticket 36): a quilted fabric's `quilt` (default: none).
/// - 24 → 25 (v2 ticket 24): a pleat's `pressed` (default: false, only folded at the top).
/// - 25 → 26 (v2 ticket 27): a piece's `interfacing`, `interfacedEdges` and `lining` (default:
///   none).
/// - 26 → 27 (v2 ticket 37): a fabric's `stretchLimit` (default: 0, none), and the `elastic` of
///   an allowance and of an internal line (default: none).
const MIGRATIONS: &[Migration] = &[
    no_change,
    no_change,
    no_change,
    no_change,
    no_change,
    no_change,
    no_change,
    no_change,
    no_change,
    no_change,
    no_change,
    no_change,
    one_detached_design,
    no_change,
    body_details,
    t_shirt_details,
    no_change,
    colorways_of_the_designs,
    no_change,
    no_change,
    // 21 → 22 (v2 ticket 33): sizes of a pattern.
    no_change,
    // 22 → 23 (v2 ticket 26): a seam side on an inner line has the form of any side.
    no_change,
    // 23 → 24 (v2 ticket 36): a quilted fabric's `quilt`.
    no_change,
    // 24 → 25 (v2 ticket 24): pressed pleats.
    no_change,
    // 25 → 26 (v2 ticket 27): interfacing and lining, default none.
    no_change,
    // 26 → 27 (v2 ticket 37): a fabric's `stretchLimit`, and elastics.
    no_change,
    // 27 → 28 (v2 ticket 34): the outfit, default none.
    no_change,
    // 28 → 29 (v2 ticket 25): a seam's `fold` and a line's `turned`, default none.
    no_change,
    jacket_neckline,
];
const _: () = assert!(
    MIGRATIONS.len() + 1 == FILE_VERSION as usize,
    "add one migration step for each new file version"
);

/// The step for a version that only adds fields with serde defaults.
fn no_change(_: &mut Map<String, Value>) -> Result<(), String> {
    Ok(())
}

/// Version 29 → 30: the jacket got the option `neckline`, and its default is a lapel and a collar
/// (v2 ticket 35). A jacket of an older file was drafted without them: it records that, so that a
/// change of its size or of an option keeps it so.
fn jacket_neckline(document: &mut Map<String, Value>) -> Result<(), String> {
    let Some(Value::Object(project)) = document.get_mut("project") else {
        return Err("no \"project\" object".into());
    };
    let Some(Value::Array(designs)) = project.get_mut("designs") else {
        return Ok(());
    };
    for design in designs {
        let Some(Value::Object(recipe)) = design.get_mut("recipe") else {
            continue;
        };
        if recipe.get("template").and_then(Value::as_str) != Some("jacket") {
            continue;
        }
        let options = recipe
            .entry("options")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(options) = options {
            options
                .entry("neckline")
                .or_insert_with(|| Value::from("collarless"));
        }
    }
    Ok(())
}

/// Version 13 → 14: the project's pieces and seams become one detached design (no recipe), named
/// as the project, with ID 0 (`read` gives it a free ID). A project without pieces has no design.
fn one_detached_design(document: &mut Map<String, Value>) -> Result<(), String> {
    let Some(Value::Object(project)) = document.get_mut("project") else {
        return Err("no \"project\" object".into());
    };
    let ids = |list: Option<&Value>| -> Vec<Value> {
        list.and_then(Value::as_array)
            .map(|items| items.iter().filter_map(|i| i.get("id").cloned()).collect())
            .unwrap_or_default()
    };
    let pieces = ids(project.get("pieces"));
    if pieces.is_empty() {
        return Ok(());
    }
    let seams = ids(project.get("seams"));
    let name = project.get("name").cloned().unwrap_or(Value::Null);
    let design = serde_json::json!({
        "id": 0,
        "name": name,
        "pieces": pieces.into_iter().map(|piece| serde_json::json!({ "piece": piece })).collect::<Vec<_>>(),
        "seams": seams,
    });
    project.insert("designs".into(), Value::Array(vec![design]));
    Ok(())
}

/// Version 18 → 19: the project's colorways become those of each design, about its pieces and
/// the pieces in no design. The first design keeps the colorways' IDs; the others get new ones.
/// A project without designs keeps them.
fn colorways_of_the_designs(document: &mut Map<String, Value>) -> Result<(), String> {
    let mut next = document.get("nextId").and_then(Value::as_u64).unwrap_or(0);
    let Some(Value::Object(project)) = document.get_mut("project") else {
        return Err("no \"project\" object".into());
    };
    let empty = |key: &str| {
        project
            .get(key)
            .and_then(Value::as_array)
            .is_none_or(Vec::is_empty)
    };
    if empty("designs") || empty("colorways") {
        return Ok(());
    }
    let (Some(Value::Array(colorways)), active) =
        (project.remove("colorways"), project.remove("colorway"))
    else {
        return Ok(());
    };
    let in_design: HashSet<u64> = (project["designs"].as_array().into_iter().flatten())
        .flat_map(|d| d["pieces"].as_array().into_iter().flatten())
        .filter_map(|p| p["piece"].as_u64())
        .collect();
    let Some(Value::Array(designs)) = project.get_mut("designs") else {
        return Ok(());
    };
    for (index, design) in designs.iter_mut().enumerate() {
        let Value::Object(design) = design else {
            return Err("a design that is not an object".into());
        };
        let own: HashSet<u64> = (design.get("pieces").and_then(Value::as_array))
            .into_iter()
            .flatten()
            .filter_map(|p| p["piece"].as_u64())
            .collect();
        let mut list = colorways.clone();
        let mut worn = active.clone();
        for colorway in &mut list {
            if let Some(Value::Array(pieces)) = colorway.get_mut("pieces") {
                pieces.retain(|e| {
                    e["piece"]
                        .as_u64()
                        .is_none_or(|id| own.contains(&id) || !in_design.contains(&id))
                });
            }
            if index > 0 && colorway.is_object() {
                if active.as_ref() == colorway.get("id") {
                    worn = Some(Value::from(next));
                }
                colorway["id"] = Value::from(next);
                next = next.saturating_add(1);
            }
        }
        design.insert("colorways".into(), Value::Array(list));
        if let Some(worn) = worn {
            design.insert("colorway".into(), worn);
        }
    }
    document.insert("nextId".into(), Value::from(next));
    Ok(())
}

/// The four details a version 14 or 15 file wrote when nothing set them (v2 ticket 01's
/// defaults): neck, shoulder, back length and arm length.
const VERSION_14_DETAILS: [(&str, f64); 4] = [
    ("neck", 34.0),
    ("shoulder", 38.0),
    ("backLength", 41.0),
    ("armLength", 59.0),
];

/// Version 15 → 16: the body follows every measurement now (v2 ticket 02), so each body of the
/// file (the mannequin, a design's body measurements) gets plausible details. One whose details
/// are missing or the version 14 defaults (nothing set them: the older apps had no field for
/// them) gets the default body's in proportion (`Measurements::proportional`: the default stays
/// the default, the bundled avatar). Otherwise (a size of the chart) the missing details come in
/// proportion and each detail is brought into its plausible range. A body without its four main
/// measurements is left as it is (loading says it is damaged).
fn body_details(document: &mut Map<String, Value>) -> Result<(), String> {
    let Some(Value::Object(project)) = document.get_mut("project") else {
        return Err("no \"project\" object".into());
    };
    if let Some(Value::Object(mannequin)) = project.get_mut("mannequin") {
        plausible_details(mannequin);
    }
    if let Some(Value::Array(designs)) = project.get_mut("designs") {
        for design in designs {
            if let Some(Value::Object(size)) = design.pointer_mut("/recipe/size")
                && size.get("type").and_then(Value::as_str) == Some("body")
                && let Some(Value::Object(body)) = size.get_mut("measurements")
            {
                plausible_details(body);
            }
        }
    }
    Ok(())
}

/// See [`body_details`].
fn plausible_details(body: &mut Map<String, Value>) {
    use toile_avatar::{Measurement, Measurements};
    let number = |name: &str| body.get(name).and_then(Value::as_f64);
    let [Some(height), Some(bust), Some(waist), Some(hip)] =
        Measurement::MAIN.map(|m| number(m.name()))
    else {
        return;
    };
    let proportional = Measurements::proportional(height, bust, waist, hip);
    if proportional.check_mains().is_err() {
        return;
    }
    let defaults = VERSION_14_DETAILS
        .iter()
        .all(|&(name, value)| number(name).is_none_or(|v| v == value));
    let mut values = proportional;
    for detail in Measurement::DETAILS {
        if let (false, Some(value)) = (defaults, number(detail.name())) {
            values.set_value(detail, value);
        }
    }
    if !defaults {
        for detail in Measurement::DETAILS {
            let [low, high] = values.plausible(detail);
            values.set_value(detail, values.get(detail).clamp(low, high));
        }
    }
    for detail in Measurement::DETAILS {
        body.insert(detail.name().into(), Value::from(values.get(detail)));
    }
}

/// Version 16 → 17: the T-shirt template had the sleeve and its length as options of its own;
/// its version 2 takes them as details (`neckline-round` and a sleeve detail). The pieces of an
/// older design have no neckband, so the design is detached (its pieces stay as they are) and its
/// recipe records the details: `sleeve: long` is `sleeve-long`, and `sleeveLength` its option.
fn t_shirt_details(document: &mut Map<String, Value>) -> Result<(), String> {
    let Some(Value::Object(project)) = document.get_mut("project") else {
        return Err("no \"project\" object".into());
    };
    let Some(Value::Array(designs)) = project.get_mut("designs") else {
        return Ok(());
    };
    for design in designs {
        let Some(Value::Object(design)) = Some(design) else {
            continue;
        };
        let Some(Value::Object(recipe)) = design.get_mut("recipe") else {
            continue;
        };
        if recipe.get("template").and_then(Value::as_str) != Some("t-shirt") {
            continue;
        }
        let mut options = match recipe.remove("options") {
            Some(Value::Object(options)) => options,
            _ => Map::new(),
        };
        let long = options
            .remove("sleeve")
            .and_then(|v| v.as_str().map(|s| s == "long"));
        let length = options.remove("sleeveLength");
        let mut sleeve = serde_json::json!({ "id": if long == Some(true) { "sleeve-long" } else { "sleeve-short" } });
        if let Some(length) = length {
            sleeve["options"] = serde_json::json!({ "sleeveLength": length });
        }
        recipe.insert("options".into(), Value::Object(options));
        recipe.insert(
            "details".into(),
            Value::Array(vec![serde_json::json!({ "id": "neckline-round" }), sleeve]),
        );
        design.insert("detached".into(), Value::Bool(true));
    }
    Ok(())
}

/// What the engine writes. The field order is the order in the file.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DocumentOut<'a> {
    format: &'static str,
    version: u32,
    next_id: u64,
    /// The design on screen (v2 ticket 12): written when there is a choice.
    #[serde(skip_serializing_if = "Option::is_none")]
    shown: Option<DesignId>,
    project: &'a Project,
}

/// What the engine reads after the migrations (`format` and `version` are checked before).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DocumentIn {
    next_id: u64,
    #[serde(default)]
    shown: Option<DesignId>,
    project: Project,
}

/// Why a project file did not open. The engine state did not change. [`LoadError::message`] is
/// for the user; [`LoadError::detail`] is for the developer console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// Not a Toile project file: an image, a text, other JSON.
    NotToile,
    /// A file from a newer Toile: its version is larger than [`FILE_VERSION`].
    NewerVersion(u64),
    /// A Toile file that cannot open: incomplete, changed by hand, or wrong data. The text says
    /// what is wrong.
    Damaged(String),
    /// Larger than [`MAX_FILE_BYTES`].
    TooLarge,
}

impl LoadError {
    /// What is wrong, for the developer console (not for the user).
    pub fn detail(&self) -> String {
        match self {
            Self::NotToile => format!("the data is not JSON with \"format\": \"{FILE_FORMAT}\""),
            Self::NewerVersion(version) => {
                format!("file version {version}; this engine opens version {FILE_VERSION} or older")
            }
            Self::Damaged(detail) => detail.clone(),
            Self::TooLarge => format!("larger than {MAX_FILE_BYTES} bytes"),
        }
    }
}

/// The keys of the load errors ([`LoadError::message`]).
pub(crate) const LOAD_KEYS: &[&str] = &[
    "load.notToile",
    "load.newerVersion",
    "load.damaged",
    "load.tooLarge",
];

impl LoadError {
    /// The message for the user (ticket 39: the app has the text of the key).
    pub fn message(&self) -> Message {
        match self {
            Self::NotToile => Message::new("load.notToile"),
            Self::NewerVersion(_) => Message::new("load.newerVersion"),
            Self::Damaged(_) => Message::new("load.damaged"),
            Self::TooLarge => Message::new("load.tooLarge")
                .number("megabytes", (MAX_FILE_BYTES / (1024 * 1024)) as f64),
        }
    }
}

/// For logs: the key and the values ([`LoadError::message`]); [`LoadError::detail`] says more.
impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for LoadError {}

impl Engine {
    /// The open project as a project file (see the module documentation), or `None` if no
    /// project is open. The file has the project and the ID counter; not the undo history and
    /// no UI state.
    pub fn save(&self) -> Option<Vec<u8>> {
        let project = self.project.as_ref()?;
        let document = DocumentOut {
            format: FILE_FORMAT,
            version: FILE_VERSION,
            next_id: self.ids.next(),
            shown: project.shown_id().filter(|_| project.designs.len() > 1),
            project,
        };
        // Into a Vec, a project cannot fail: map keys are IDs and all numbers are finite.
        Some(serde_json::to_vec_pretty(&document).expect("a project serializes to JSON"))
    }

    /// Opens a project file: it replaces the open project. Not a [`Command`](crate::Command)
    /// and not an undo step: like `NewProject`, it clears the undo history. The ID counter
    /// continues from the file. The revision increases by one.
    ///
    /// If the file cannot open, the error says why and the state does not change.
    pub fn load(&mut self, bytes: &[u8]) -> Result<Snapshot, LoadError> {
        let (project, next_id) = read(bytes)?;
        self.project = Some(project);
        self.history.clear();
        self.ids = IdSource::starting_at(next_id);
        self.revision += 1;
        self.generation += 1;
        if let Some(project) = &mut self.project {
            project.drop_misfit_details(&mut self.ids);
        }
        self.resize();
        Ok(self.snapshot())
    }
}

/// The project in a file and the next free ID.
fn read(bytes: &[u8]) -> Result<(Project, u64), LoadError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(LoadError::TooLarge);
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let value: Value = serde_json::from_slice(bytes).map_err(|error| {
        // A file that starts like a JSON object is a damaged Toile file more probably.
        if bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{') {
            LoadError::Damaged(format!("not valid JSON: {error}"))
        } else {
            LoadError::NotToile
        }
    })?;
    let Value::Object(mut document) = value else {
        return Err(LoadError::NotToile);
    };
    if document.get("format").and_then(Value::as_str) != Some(FILE_FORMAT) {
        return Err(LoadError::NotToile);
    }
    let version = match document.get("version").and_then(Value::as_u64) {
        Some(version) if version > u64::from(FILE_VERSION) => {
            return Err(LoadError::NewerVersion(version));
        }
        Some(version) if version >= 1 => version,
        _ => return Err(LoadError::Damaged("no valid \"version\"".into())),
    };
    migrate(&mut document, version, MIGRATIONS).map_err(LoadError::Damaged)?;
    let DocumentIn {
        next_id,
        shown,
        mut project,
    } = serde_json::from_value(Value::Object(document))
        .map_err(|error| LoadError::Damaged(error.to_string()))?;
    let largest = check_project(&mut project).map_err(LoadError::Damaged)?;
    if next_id > MAX_ID {
        return Err(LoadError::Damaged(format!("nextId {next_id} is too large")));
    }
    // The design of an older file gets the next free ID.
    let next_id = project.number_designs(next_id.max(largest + 1));
    project.shown = shown;
    project.shown = project.shown_id();
    Ok((project, next_id))
}

/// Runs the steps after `version`: `steps[i]` changes version `i + 1` into `i + 2`. Each step
/// also sets `version`.
fn migrate(
    document: &mut Map<String, Value>,
    version: u64,
    steps: &[Migration],
) -> Result<(), String> {
    let first = usize::try_from(version.saturating_sub(1)).unwrap_or(usize::MAX);
    for (index, step) in steps.iter().enumerate().skip(first) {
        let to = index as u64 + 2;
        step(document).map_err(|error| format!("migration to version {to}: {error}"))?;
        document.insert("version".into(), Value::from(to));
    }
    Ok(())
}

/// Checks a project read from a file and cleans its names. Returns the largest ID in it (0 if
/// none). IDs are unique in the project (one counter for all kinds), from 1 to [`MAX_ID`].
fn check_project(project: &mut Project) -> Result<u64, String> {
    project.name = clean_name(&project.name).map_err(|error| format!("project name: {error}"))?;
    let mut ids = HashSet::new();
    for piece in &mut project.pieces {
        let piece = Arc::make_mut(piece);
        piece.check_loaded()?;
        for id in piece.ids() {
            if id == 0 || id > MAX_ID {
                return Err(format!("ID {id} is out of range"));
            }
            if !ids.insert(id) {
                return Err(format!("ID {id} is used two times"));
            }
        }
    }
    project.check_seams()?;
    project.check_folds()?;
    project.check_fabrics()?;
    project.check_decorations()?;
    for grading in (project.designs.iter().map(|d| &d.grading))
        .chain([&project.grading])
        .flatten()
    {
        grading.check()?;
    }
    let trims = project.check_trims()?;
    crate::mannequin::check_loaded(&project.mannequin)?;
    project.check_bodies()?;
    // A design of an older file has ID 0 until `read` numbers it.
    let designs: Vec<u64> = project
        .check_designs()?
        .into_iter()
        .filter(|&id| id != 0)
        .collect();
    project
        .check_outfit(&project.outfit)
        .map_err(|_| "the outfit is not two designs of the project".to_owned())?;
    let others: Vec<u64> = project
        .seams
        .iter()
        .map(|seam| seam.id.0)
        .chain(project.fabric_ids())
        .chain(designs)
        .chain(project.decoration_ids())
        .chain(trims)
        .collect();
    for id in others {
        if id == 0 || id > MAX_ID {
            return Err(format!("ID {id} is out of range"));
        }
        if !ids.insert(id) {
            return Err(format!("ID {id} is used two times"));
        }
    }
    // The colorways follow the pieces, fabrics and prints of the file (colorway.rs).
    project.tidy_decorations();
    project.tidy_trims();
    Ok(ids.into_iter().max().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;
    use crate::{Command, Curve, EdgeSpan, Piece, PieceId, PointId, SeamId};
    use serde_json::json;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn rectangle(x: f64) -> Command {
        Command::AddPiece {
            points: vec![p(x, 0.0), p(x + 100.0, 0.0), p(x + 100.0, 50.0), p(x, 50.0)],
            name: "Piece".into(),
        }
    }

    fn model(engine: &Engine) -> Vec<Piece> {
        engine.pieces().cloned().collect()
    }

    /// A project with a name, two pieces (one renamed), a gap in the IDs (a deleted piece) and a
    /// seam.
    fn sample() -> Engine {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::RenameProject {
                name: "Shirt".into(),
            })
            .unwrap();
        engine.apply(rectangle(0.0)).unwrap();
        engine.apply(rectangle(200.0)).unwrap();
        engine.apply(rectangle(400.0)).unwrap();
        engine
            .apply(Command::DeletePieces {
                pieces: vec![PieceId(6)],
            })
            .unwrap();
        engine
            .apply(Command::RenamePiece {
                piece: PieceId(11),
                name: "Back".into(),
            })
            .unwrap();
        // A seam (ID 16): the right side of piece 1 to the left side of "Back".
        engine
            .apply(Command::AddSeam {
                a: EdgeSpan::new(PieceId(1), PointId(3), PointId(4)),
                b: EdgeSpan::new(PieceId(11), PointId(15), PointId(12)),
            })
            .unwrap();
        engine
    }

    /// A version 1 file as Toile wrote it, with a curve. Keep this test: files of version 1
    /// must open in every later version (add a migration step instead of changing it).
    const VERSION_1: &str = r#"{
  "format": "toile",
  "version": 1,
  "nextId": 9,
  "project": {
    "name": "Skirt",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 100.0, "y": 0.0 },
          "4": { "x": 100.0, "y": 100.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "cubic", "ctrl1": { "x": -50.0, "y": 0.0 }, "ctrl2": { "x": 0.0, "y": 50.0 } } }
        ]
      },
      {
        "id": 5,
        "name": "Back",
        "points": {
          "6": { "x": 200.0, "y": 0.0 },
          "7": { "x": 300.0, "y": 0.0 },
          "8": { "x": 250.0, "y": 80.5 }
        },
        "outline": [
          { "start": 6, "curve": { "type": "line" } },
          { "start": 7, "curve": { "type": "line" } },
          { "start": 8, "curve": { "type": "line" } }
        ]
      }
    ]
  }
}"#;

    /// A version 4 file (ticket 11): each piece has its mesh edge length (not the default here).
    /// Keep this test.
    const VERSION_4: &str = r#"{
  "format": "toile",
  "version": 4,
  "nextId": 6,
  "project": {
    "name": "Skirt",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 100.0, "y": 0.0 },
          "4": { "x": 100.0, "y": 100.0 },
          "5": { "x": 0.0, "y": 100.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } },
          { "start": 5, "curve": { "type": "line" } }
        ],
        "meshEdgeLength": 12.5
      }
    ]
  }
}"#;

    #[test]
    fn the_version_4_file_opens_with_its_mesh_edge_length() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_4.as_bytes()).unwrap();
        assert_eq!(snapshot.project.unwrap().pieces[0].mesh_edge_length, 12.5);
        assert_eq!(engine.piece(PieceId(1)).unwrap().mesh_edge_length(), 12.5);
        // And it goes through a save and load.
        let mut copy = Engine::new();
        copy.load(&engine.save().unwrap()).unwrap();
        assert_eq!(model(&copy), model(&engine));
    }

    /// A version 5 file (ticket 14): a piece placed on the avatar, one not placed. Keep this test.
    const VERSION_5: &str = r#"{
  "format": "toile",
  "version": 5,
  "nextId": 11,
  "project": {
    "name": "Bodice",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 200.0, "y": 0.0 },
          "4": { "x": 200.0, "y": 300.0 },
          "5": { "x": 0.0, "y": 300.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } },
          { "start": 5, "curve": { "type": "line" } }
        ],
        "meshEdgeLength": 20.0,
        "placement": { "point": "torso-front", "offset": 42.5, "shift": { "x": 10.0, "y": -5.0 }, "rotation": 15.0, "flip": true }
      },
      {
        "id": 6,
        "name": "Back",
        "points": {
          "7": { "x": 300.0, "y": 0.0 },
          "8": { "x": 500.0, "y": 0.0 },
          "9": { "x": 500.0, "y": 300.0 },
          "10": { "x": 300.0, "y": 300.0 }
        },
        "outline": [
          { "start": 7, "curve": { "type": "line" } },
          { "start": 8, "curve": { "type": "line" } },
          { "start": 9, "curve": { "type": "line" } },
          { "start": 10, "curve": { "type": "line" } }
        ],
        "meshEdgeLength": 20.0,
        "placement": null
      }
    ]
  }
}"#;

    #[test]
    fn the_version_5_file_opens_with_its_placements() {
        let mut engine = Engine::new();
        engine.load(VERSION_5.as_bytes()).unwrap();
        assert_eq!(
            engine.piece(PieceId(1)).unwrap().placement(),
            Some(&crate::Placement {
                point: "torso-front".into(),
                offset: 42.5,
                shift: p(10.0, -5.0),
                rotation: 15.0,
                flip: true,
            })
        );
        assert_eq!(engine.piece(PieceId(6)).unwrap().placement(), None);
        let mut copy = Engine::new();
        copy.load(&engine.save().unwrap()).unwrap();
        assert_eq!(model(&copy), model(&engine));
        // Only the point is needed; the rest has defaults.
        let short = VERSION_5.replace(
            r#", "offset": 42.5, "shift": { "x": 10.0, "y": -5.0 }, "rotation": 15.0, "flip": true"#,
            "",
        );
        assert_ne!(short, VERSION_5);
        engine.load(short.as_bytes()).unwrap();
        assert_eq!(
            engine.piece(PieceId(1)).unwrap().placement(),
            Some(&crate::Placement::at("torso-front"))
        );
    }

    #[test]
    fn older_files_have_no_placements() {
        for file in [VERSION_1, VERSION_2, VERSION_3, VERSION_4] {
            let mut engine = Engine::new();
            engine.load(file.as_bytes()).unwrap();
            assert!(engine.pieces().all(|piece| piece.placement().is_none()));
            let saved: Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
            assert_eq!(saved["version"], json!(FILE_VERSION));
            assert_eq!(saved["project"]["pieces"][0]["placement"], json!(null));
        }
    }

    #[test]
    fn a_placement_that_is_not_valid_is_damaged() {
        for (from, to) in [
            (r#""point": "torso-front""#, r#""point": "elbow""#),
            (r#""point": "torso-front""#, r#""point": 3"#),
            (r#""offset": 42.5"#, r#""offset": 501"#),
            (r#""offset": 42.5"#, r#""offset": -1"#),
            (r#""rotation": 15.0"#, r#""rotation": "15""#),
            (r#""x": 10.0, "y": -5.0"#, r#""x": 1e9, "y": -5.0"#),
            (r#""flip": true"#, r#""flip": 1"#),
        ] {
            let text = VERSION_5.replace(from, to);
            assert_ne!(text, VERSION_5);
            let error = Engine::new().load(text.as_bytes()).unwrap_err();
            assert!(matches!(error, LoadError::Damaged(_)), "{to}: {error:?}");
        }
        let error = Engine::new()
            .load(VERSION_5.replace("torso-front", "elbow").as_bytes())
            .unwrap_err();
        assert_eq!(
            error.detail(),
            "piece 1: the placement point \"elbow\" is not on the avatar"
        );
        // A rotation out of range is kept in (-180, 180].
        let mut engine = Engine::new();
        engine
            .load(
                VERSION_5
                    .replace(r#""rotation": 15.0"#, r#""rotation": 375.0"#)
                    .as_bytes(),
            )
            .unwrap();
        assert_eq!(
            engine
                .piece(PieceId(1))
                .unwrap()
                .placement()
                .unwrap()
                .rotation,
            15.0
        );
    }

    /// A version 7 file (ticket 07): a piece with a seam allowance of 15 mm and two segments with
    /// their own (5 mm and none), a piece with no allowance. Keep this test.
    const VERSION_7: &str = r#"{
  "format": "toile",
  "version": 7,
  "nextId": 11,
  "project": {
    "name": "Skirt",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 200.0, "y": 0.0 },
          "4": { "x": 200.0, "y": 300.0 },
          "5": { "x": 0.0, "y": 300.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } },
          { "start": 5, "curve": { "type": "line" } }
        ],
        "meshEdgeLength": 20.0,
        "placement": null,
        "allowance": { "width": 15.0, "segments": { "3": 5.0, "4": 0.0 } }
      },
      {
        "id": 6,
        "name": "Back",
        "points": {
          "7": { "x": 300.0, "y": 0.0 },
          "8": { "x": 500.0, "y": 0.0 },
          "9": { "x": 500.0, "y": 300.0 },
          "10": { "x": 300.0, "y": 300.0 }
        },
        "outline": [
          { "start": 7, "curve": { "type": "line" } },
          { "start": 8, "curve": { "type": "line" } },
          { "start": 9, "curve": { "type": "line" } },
          { "start": 10, "curve": { "type": "line" } }
        ],
        "meshEdgeLength": 20.0,
        "placement": null,
        "allowance": { "width": 0.0, "segments": {} }
      }
    ]
  }
}"#;

    #[test]
    fn the_version_7_file_opens_with_its_seam_allowances() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_7.as_bytes()).unwrap();
        let front = engine.piece(PieceId(1)).unwrap();
        assert_eq!(front.allowance().width(), 15.0);
        assert_eq!(
            front.allowance().segments().collect::<Vec<_>>(),
            [(PointId(3), 5.0), (PointId(4), 0.0)]
        );
        assert_eq!(front.segment_allowance(PointId(2)), 15.0);
        assert_eq!(
            engine.cutting_outline(PieceId(1)).unwrap().unwrap(),
            [
                p(-15.0, -15.0),
                p(205.0, -15.0),
                p(205.0, 300.0),
                p(-15.0, 300.0)
            ]
        );
        assert!(!engine.piece(PieceId(6)).unwrap().has_allowance());
        assert_eq!(snapshot.project.unwrap().pieces[1].allowance.width, 0.0);
        let mut copy = Engine::new();
        copy.load(&engine.save().unwrap()).unwrap();
        assert_eq!(model(&copy), model(&engine));
        // Both fields can be left out.
        let short = VERSION_7.replace(r#""width": 15.0, "segments": { "3": 5.0, "4": 0.0 }"#, "");
        assert_ne!(short, VERSION_7);
        engine.load(short.as_bytes()).unwrap();
        assert_eq!(
            engine.piece(PieceId(1)).unwrap().allowance(),
            &crate::Allowance::default()
        );
    }

    #[test]
    fn older_files_get_the_default_seam_allowance() {
        let version_6 = VERSION_5.replace("\"version\": 5", "\"version\": 6");
        for file in [
            VERSION_1, VERSION_2, VERSION_3, VERSION_4, VERSION_5, &version_6,
        ] {
            let mut engine = Engine::new();
            engine.load(file.as_bytes()).unwrap();
            for piece in engine.pieces() {
                assert_eq!(piece.allowance().width(), crate::DEFAULT_ALLOWANCE);
                assert_eq!(piece.allowance().segments().count(), 0);
            }
            let saved: Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
            assert_eq!(saved["version"], json!(FILE_VERSION));
            assert_eq!(
                saved["project"]["pieces"][0]["allowance"],
                json!({ "width": 10.0, "segments": {} })
            );
        }
    }

    #[test]
    fn a_seam_allowance_that_is_not_valid_is_damaged() {
        for (from, to) in [
            (r#""width": 15.0"#, r#""width": -1"#),
            (r#""width": 15.0"#, r#""width": 100.5"#),
            (r#""width": 15.0"#, r#""width": "15""#),
            (r#""width": 15.0"#, r#""width": null"#),
            (r#""3": 5.0"#, r#""3": 101"#),
            (r#""3": 5.0"#, r#""8": 5.0"#),
            (r#""3": 5.0"#, r#""99": 5.0"#),
            (r#""3": 5.0"#, r#""x": 5.0"#),
        ] {
            let text = VERSION_7.replacen(from, to, 1);
            assert_ne!(text, VERSION_7);
            let error = Engine::new().load(text.as_bytes()).unwrap_err();
            assert!(matches!(error, LoadError::Damaged(_)), "{to}: {error:?}");
        }
        let error = Engine::new()
            .load(
                VERSION_7
                    .replacen(r#""3": 5.0"#, r#""8": 5.0"#, 1)
                    .as_bytes(),
            )
            .unwrap_err();
        assert_eq!(
            error.detail(),
            "piece 1: a seam allowance is for point 8, which does not start an outline segment"
        );
    }

    #[test]
    fn older_files_get_the_default_mesh_edge_length() {
        for file in [VERSION_1, VERSION_2, VERSION_3] {
            let mut engine = Engine::new();
            engine.load(file.as_bytes()).unwrap();
            for piece in engine.pieces() {
                assert_eq!(piece.mesh_edge_length(), crate::DEFAULT_MESH_EDGE_LENGTH);
            }
            let saved: Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
            assert_eq!(saved["version"], json!(FILE_VERSION));
            assert_eq!(saved["project"]["pieces"][1]["meshEdgeLength"], json!(20.0));
        }
    }

    #[test]
    fn a_mesh_edge_length_out_of_range_is_damaged() {
        for bad in ["4.0", "100.5", "-1", "null", "\"20\""] {
            let text = VERSION_4.replace(
                "\"meshEdgeLength\": 12.5",
                &format!("\"meshEdgeLength\": {bad}"),
            );
            assert_ne!(text, VERSION_4);
            assert!(
                matches!(
                    Engine::new().load(text.as_bytes()),
                    Err(LoadError::Damaged(_))
                ),
                "{bad}"
            );
        }
    }

    #[test]
    fn save_and_load_give_the_same_project() {
        let source = sample();
        let bytes = source.save().unwrap();
        let mut copy = Engine::new();
        let snapshot = copy.load(&bytes).unwrap();
        assert_eq!(
            model(&copy),
            model(&source),
            "pieces, point IDs and positions"
        );
        assert_eq!(snapshot.project, source.snapshot().project);
        assert_eq!(snapshot.project.as_ref().unwrap().name, "Shirt");
        assert_eq!(copy.save().unwrap(), bytes, "the same bytes again");
    }

    #[test]
    fn a_curve_goes_through_a_save_and_load() {
        let mut engine = Engine::new();
        engine.load(VERSION_1.as_bytes()).unwrap();
        let bytes = engine.save().unwrap();
        let mut copy = Engine::new();
        copy.load(&bytes).unwrap();
        assert_eq!(model(&copy), model(&engine));
        assert_eq!(
            copy.piece(PieceId(1)).unwrap().outline()[2].curve,
            Curve::Cubic {
                ctrl1: p(-50.0, 0.0),
                ctrl2: p(0.0, 50.0)
            }
        );
    }

    /// A version 2 file (ticket 10: seams). Keep this test too.
    const VERSION_2: &str = r#"{
  "format": "toile",
  "version": 2,
  "nextId": 11,
  "project": {
    "name": "Skirt",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 100.0, "y": 0.0 },
          "4": { "x": 100.0, "y": 100.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } }
        ]
      },
      {
        "id": 5,
        "name": "Back",
        "points": {
          "6": { "x": 200.0, "y": 0.0 },
          "7": { "x": 300.0, "y": 0.0 },
          "8": { "x": 300.0, "y": 100.0 }
        },
        "outline": [
          { "start": 6, "curve": { "type": "line" } },
          { "start": 7, "curve": { "type": "line" } },
          { "start": 8, "curve": { "type": "line" } }
        ]
      }
    ],
    "seams": [
      {
        "id": 9,
        "number": 1,
        "a": { "piece": 1, "from": 2, "to": 3 },
        "b": { "piece": 5, "from": 6, "to": 7 },
        "reversed": true
      },
      {
        "id": 10,
        "number": 3,
        "a": { "piece": 1, "from": 3, "to": 2 },
        "b": { "piece": 5, "from": 7, "to": 6 },
        "reversed": false
      }
    ]
  }
}"#;

    #[test]
    fn the_version_2_file_opens_with_its_seams() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_2.as_bytes()).unwrap();
        let seams = snapshot.project.unwrap().seams;
        let tags: Vec<&str> = seams.iter().map(|s| s.tag.as_str()).collect();
        assert_eq!(tags, ["S1", "S3"]);
        assert_eq!(seams[0].id, SeamId(9));
        assert!(seams[0].reversed);
        assert_eq!((seams[0].a.length, seams[0].b.length), (100.0, 100.0));
        // 3 → 4 → 2 walks over the end of the outline list.
        assert_eq!(seams[1].a.segments, [PointId(3), PointId(4)]);
        assert_eq!(seams[1].color, 2);
        // (+ 1: the detached design of an older file takes the next free ID, v2 ticket 01.)
        assert_eq!(engine.ids.next(), 12);
        assert_eq!(engine.next_seam_number(), 2);
        // A version 2 file has no marks (ticket 08): their defaults.
        for piece in engine.pieces() {
            assert!(piece.internal_lines().is_empty() && piece.notches().is_empty());
            assert_eq!(*piece.grainline(), crate::Grainline::default());
        }
        // A version 1 file has no seams.
        let snapshot = Engine::new().load(VERSION_1.as_bytes()).unwrap();
        assert!(snapshot.project.unwrap().seams.is_empty());
        // Seams go through a save and a load.
        let bytes = engine.save().unwrap();
        let mut copy = Engine::new();
        copy.load(&bytes).unwrap();
        assert_eq!(copy.seams(), engine.seams());
        assert_eq!(copy.save().unwrap(), bytes);
    }

    #[test]
    fn a_damaged_seam_does_not_open() {
        let damaged = [
            // A piece or a point that is not there.
            VERSION_2.replace(
                "\"b\": { \"piece\": 5, \"from\": 6",
                "\"b\": { \"piece\": 50, \"from\": 6",
            ),
            VERSION_2.replace(
                "\"b\": { \"piece\": 5, \"from\": 6",
                "\"b\": { \"piece\": 5, \"from\": 60",
            ),
            // A point of the other piece.
            VERSION_2.replace(
                "\"b\": { \"piece\": 5, \"from\": 6",
                "\"b\": { \"piece\": 5, \"from\": 2",
            ),
            // The same point at the two ends.
            VERSION_2.replace(
                "\"b\": { \"piece\": 5, \"from\": 6, \"to\": 7",
                "\"b\": { \"piece\": 5, \"from\": 7, \"to\": 7",
            ),
            // Two sides on one piece that overlap.
            VERSION_2.replace(
                "\"b\": { \"piece\": 5, \"from\": 6, \"to\": 7",
                "\"b\": { \"piece\": 1, \"from\": 4, \"to\": 3",
            ),
            // Tag numbers: 0, or two times the same.
            VERSION_2.replace("\"number\": 3", "\"number\": 0"),
            VERSION_2.replace("\"number\": 3", "\"number\": 1"),
            // IDs: one that a point has, 0, too large.
            VERSION_2.replace("\"id\": 10", "\"id\": 8"),
            VERSION_2.replace("\"id\": 10", "\"id\": 9"),
            VERSION_2.replace("\"id\": 10", "\"id\": 0"),
            VERSION_2.replace("\"id\": 10", "\"id\": 9007199254740992"),
            // Not the right shape.
            VERSION_2.replace("\"seams\": [", "\"seams\": [7, "),
            VERSION_2.replace("\"a\": { \"piece\": 1, \"from\": 2, \"to\": 3 },", ""),
        ];
        for text in &damaged {
            assert_ne!(text, VERSION_2, "the replace found its text");
            let error = Engine::new().load(text.as_bytes()).unwrap_err();
            assert!(
                matches!(error, LoadError::Damaged(_)),
                "{error:?} for {text}"
            );
        }
        // Without "reversed", a seam is not reversed.
        let without = VERSION_2.replace(",\n        \"reversed\": true", "");
        assert_ne!(without, VERSION_2);
        let mut engine = Engine::new();
        engine.load(without.as_bytes()).unwrap();
        assert!(!engine.seams()[0].reversed);
        // The ID counter continues after the largest seam ID.
        let small = VERSION_2.replace("\"nextId\": 11", "\"nextId\": 3");
        let mut engine = Engine::new();
        engine.load(small.as_bytes()).unwrap();
        // (+ 1: the detached design of an older file takes the next free ID, v2 ticket 01.)
        assert_eq!(engine.ids.next(), 12);
    }

    #[test]
    fn the_version_1_file_opens() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_1.as_bytes()).unwrap();
        let project = snapshot.project.unwrap();
        assert_eq!(project.name, "Skirt");
        let names: Vec<&str> = project.pieces.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Front", "Back"]);
        let front = engine.piece(PieceId(1)).unwrap();
        assert_eq!(front.point(PointId(4)), Some(p(100.0, 100.0)));
        assert_eq!(front.outline()[0].curve, Curve::Line);
        // Version 3 data has its defaults: no internal lines, no notches, a vertical grainline.
        assert!(front.internal_lines().is_empty() && front.notches().is_empty());
        assert_eq!(*front.grainline(), crate::Grainline::default());
        assert_eq!(front.grain_direction(), p(0.0, 1.0));
        assert!(project.pieces[0].grainline.automatic);
        assert!(project.pieces[0].area > 5000.0, "the curve bulges out");
        assert_eq!(
            engine.piece(PieceId(5)).unwrap().point(PointId(8)),
            Some(p(250.0, 80.5))
        );
        // (+ 1: the detached design of an older file takes the next free ID, v2 ticket 01.)
        assert_eq!(engine.ids.next(), 10);
    }

    #[test]
    fn the_file_format() {
        let mut engine = Engine::new();
        assert_eq!(engine.save(), None, "no project, no file");
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![p(0.0, 0.0), p(30.0, 0.0), p(0.0, 40.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let file: Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
        assert_eq!(
            file,
            json!({
                "format": "toile",
                "version": FILE_VERSION,
                "nextId": 5,
                "project": {
                    "name": "Untitled",
                    "pieces": [{
                        "id": 1,
                        "name": "Piece 1",
                        "points": {
                            "2": { "x": 0.0, "y": 0.0 },
                            "3": { "x": 30.0, "y": 0.0 },
                            "4": { "x": 0.0, "y": 40.0 }
                        },
                        "outline": [
                            { "start": 2, "curve": { "type": "line" } },
                            { "start": 3, "curve": { "type": "line" } },
                            { "start": 4, "curve": { "type": "line" } }
                        ],
                        "internalLines": [],
                        "notches": [],
                        "grainline": { "angle": 0.0, "placement": null },
                        "meshEdgeLength": 20.0,
                        "placement": null,
                        "allowance": { "width": 10.0, "segments": {} }
                    }],
                    "seams": [],
                    "fabrics": [],
                    "mannequin": { "kind": "female", "height": 175.0, "bust": 88.0, "waist": 70.0, "hip": 96.0, "neck": 39.4, "shoulder": 35.6, "backLength": 44.5, "armLength": 59.1, "underBust": 75.9, "upperArm": 26.1, "thigh": 50.8, "crotchHeight": 70.6 }
                }
            })
        );
        let text = String::from_utf8(engine.save().unwrap()).unwrap();
        assert!(
            text.starts_with(&format!(
                "{{\n  \"format\": \"toile\",\n  \"version\": {FILE_VERSION},"
            )),
            "readable: {text}"
        );
    }

    #[test]
    fn after_a_load_new_ids_continue_from_the_file() {
        let mut source = sample();
        let bytes = source.save().unwrap();
        let mut copy = Engine::new();
        copy.load(&bytes).unwrap();
        let loaded: HashSet<u64> = model(&copy).iter().flat_map(|p| p.ids()).collect();
        // The next piece gets the same IDs in both engines, and no ID of the file.
        source.apply(rectangle(600.0)).unwrap();
        copy.apply(rectangle(600.0)).unwrap();
        assert_eq!(model(&copy), model(&source));
        let added = model(&copy).last().unwrap().clone();
        assert!(added.ids().all(|id| !loaded.contains(&id)), "{added:?}");
        assert_eq!(added.id(), PieceId(17));
    }

    #[test]
    fn a_next_id_that_is_too_small_becomes_the_largest_id_plus_one() {
        let changed = VERSION_1.replace("\"nextId\": 9", "\"nextId\": 2");
        let mut engine = Engine::new();
        engine.load(changed.as_bytes()).unwrap();
        // (+ 1: the detached design of an older file takes the next free ID, v2 ticket 01.)
        assert_eq!(engine.ids.next(), 10);
        engine.apply(rectangle(500.0)).unwrap();
        assert_eq!(model(&engine).last().unwrap().id(), PieceId(10));
    }

    #[test]
    fn load_replaces_the_project_and_clears_the_history() {
        let mut engine = sample();
        engine.apply(Command::Undo).unwrap();
        let revision = engine.revision();
        assert!(engine.snapshot().undo.is_some() && engine.snapshot().redo.is_some());
        let snapshot = engine.load(VERSION_1.as_bytes()).unwrap();
        assert_eq!(snapshot.revision, revision + 1);
        assert_eq!((snapshot.undo, snapshot.redo), (None, None));
        assert_eq!(engine.history.len(), (0, 0));
        assert_eq!(snapshot.project.unwrap().piece_count, 2);
        // Undo after a load does nothing.
        assert_eq!(engine.apply(Command::Undo).unwrap().revision, revision + 1);
    }

    #[test]
    fn a_file_from_a_newer_version_does_not_open() {
        let mut engine = sample();
        let before = engine.snapshot();
        let next = u64::from(FILE_VERSION) + 1;
        let newer = VERSION_1.replace("\"version\": 1", &format!("\"version\": {next}"));
        let error = engine.load(newer.as_bytes()).unwrap_err();
        assert_eq!(error, LoadError::NewerVersion(next));
        assert_eq!(error.message().key, "load.newerVersion");
        assert!(error.detail().contains(&format!("file version {next}")));
        assert_eq!(engine.snapshot(), before, "the open project stays");
        // Newer is newer, also if the rest is not what this engine knows.
        let future = json!({ "format": "toile", "version": 99, "everything": "new" });
        assert_eq!(
            Engine::new().load(future.to_string().as_bytes()),
            Err(LoadError::NewerVersion(99))
        );
    }

    #[test]
    fn other_files_and_damaged_files_give_an_error_never_a_panic() {
        let not_toile: [&[u8]; 7] = [
            b"",
            b"   ",
            b"hello",
            b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR",
            b"[1, 2]",
            br#"{ "format": "other", "version": 1 }"#,
            br#"{ "version": 1, "nextId": 1, "project": { "name": "A", "pieces": [] } }"#,
        ];
        for bytes in not_toile {
            assert_eq!(
                Engine::new().load(bytes),
                Err(LoadError::NotToile),
                "{bytes:?}"
            );
        }
        let damaged = [
            r#"{ "format": "toile", "version": 1, "#.to_owned(),
            r#"{ "format": "toile" }"#.to_owned(),
            r#"{ "format": "toile", "version": "1" }"#.to_owned(),
            r#"{ "format": "toile", "version": 0 }"#.to_owned(),
            r#"{ "format": "toile", "version": 1.5 }"#.to_owned(),
            r#"{ "format": "toile", "version": 1, "nextId": 1 }"#.to_owned(),
            VERSION_1.replace("\"nextId\": 9", "\"nextId\": -1"),
            VERSION_1.replace("\"nextId\": 9", "\"nextId\": 9007199254740993"),
            VERSION_1.replace("\"start\": 3", "\"start\": 30"),
            VERSION_1.replace("\"start\": 3", "\"start\": 2"),
            VERSION_1.replace("\"id\": 5", "\"id\": 1"),
            VERSION_1.replace("\"id\": 5", "\"id\": 2"),
            VERSION_1.replace("\"id\": 5", "\"id\": 0"),
            VERSION_1.replace("\"id\": 5", "\"id\": 9007199254740992"),
            VERSION_1.replace("\"name\": \"Back\"", "\"name\": \"  \""),
            VERSION_1.replace("\"name\": \"Skirt\"", "\"name\": \"\""),
            VERSION_1.replace("\"y\": 80.5", "\"y\": 1e9"),
            VERSION_1.replace("\"y\": 80.5", "\"y\": 1e999"),
            VERSION_1.replace("\"y\": 80.5", "\"y\": null"),
            VERSION_1.replace("\"ctrl1\": { \"x\": -50.0", "\"ctrl1\": { \"x\": -5e10"),
            VERSION_1.replace("\"type\": \"cubic\"", "\"type\": \"spiral\""),
            VERSION_1.replace(
                "{ \"start\": 8, \"curve\": { \"type\": \"line\" } }",
                "{ \"start\": 8 }",
            ),
            VERSION_1.replace(
                ",\n          { \"start\": 8, \"curve\": { \"type\": \"line\" } }",
                "",
            ),
            VERSION_1.replace("\"pieces\": [", "\"pieces\": [7, "),
        ];
        for text in &damaged {
            assert_ne!(text, VERSION_1, "the replace found its text");
            let error = Engine::new().load(text.as_bytes()).unwrap_err();
            assert!(
                matches!(error, LoadError::Damaged(_)),
                "{error:?} for {text}"
            );
            assert_eq!(error.message().key, "load.damaged");
            assert!(!error.detail().is_empty());
        }
    }

    #[test]
    fn every_cut_or_changed_byte_gives_an_error_or_a_valid_project() {
        let bytes = sample().save().unwrap();
        let mut engine = sample();
        let before = engine.snapshot();
        for end in 0..bytes.len() {
            assert!(engine.load(&bytes[..end]).is_err(), "cut at {end}");
        }
        assert_eq!(engine.snapshot(), before);
        // Change each byte: the engine refuses the file or opens a project that it can draw.
        for i in 0..bytes.len() {
            for replacement in [b'9', b'"', b'}', b'-', b'x', 0xff] {
                let mut changed = bytes.clone();
                changed[i] = replacement;
                let mut engine = Engine::new();
                if engine.load(&changed).is_ok() {
                    for piece in engine.pieces() {
                        let path = piece.path();
                        assert!(path.length().is_finite() && path.signed_area().is_finite());
                    }
                    assert!(engine.save().is_some());
                }
            }
        }
    }

    /// A version 20 file (v2 ticket 23): a line with a fold angle. Keep this test (add a
    /// migration step instead of changing it).
    #[test]
    fn a_fold_angle_goes_through_a_save_and_load() {
        let mut engine = Engine::new();
        let mut source = Engine::new();
        source.load(VERSION_3.as_bytes()).unwrap();
        let line = source.piece(PieceId(1)).unwrap().internal_lines()[0].id();
        source
            .apply(Command::SetFoldAngle {
                lines: vec![line],
                angle: -135.5,
            })
            .unwrap();
        let bytes = source.save().unwrap();
        let file: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(file["version"], json!(FILE_VERSION));
        assert_eq!(
            file["project"]["pieces"][0]["internalLines"][0]["foldAngle"],
            json!(-135.5)
        );
        engine.load(&bytes).unwrap();
        assert_eq!(engine.save().unwrap(), bytes, "the same bytes again");
        assert_eq!(
            engine.piece(PieceId(1)).unwrap().internal_lines()[0].fold_angle(),
            -135.5
        );
        // A line without a fold has no field, and a file of an older version has flat lines.
        let mut old = Engine::new();
        old.load(VERSION_3.as_bytes()).unwrap();
        assert_eq!(
            old.piece(PieceId(1)).unwrap().internal_lines()[0].fold_angle(),
            0.0
        );
        let saved: Value = serde_json::from_slice(&old.save().unwrap()).unwrap();
        assert_eq!(
            saved["project"]["pieces"][0]["internalLines"][0].get("foldAngle"),
            None
        );
        // A fold angle out of range is a damaged file.
        let damaged = String::from_utf8(bytes)
            .unwrap()
            .replace("-135.5", "-190.0");
        assert!(Engine::new().load(damaged.as_bytes()).is_err());
    }

    /// A version 3 file as Toile wrote it (ticket 08): a piece with an internal line (a line and a
    /// curve), two notches and a drawn grainline at 45°, a piece with only a grainline, and a seam
    /// between them (ticket 10). Keep this test (add a migration step instead of changing it).
    const VERSION_3: &str = r#"{
  "format": "toile",
  "version": 3,
  "nextId": 17,
  "project": {
    "name": "Skirt",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 200.0, "y": 0.0 },
          "4": { "x": 200.0, "y": 300.0 },
          "5": { "x": 0.0, "y": 300.0 },
          "7": { "x": 60.0, "y": 0.0 },
          "8": { "x": 80.0, "y": 120.0 },
          "9": { "x": 100.0, "y": 0.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } },
          { "start": 5, "curve": { "type": "line" } }
        ],
        "internalLines": [
          {
            "id": 6,
            "points": [7, 8, 9],
            "curves": [
              { "type": "line" },
              { "type": "cubic", "ctrl1": { "x": 0.0, "y": -40.0 }, "ctrl2": { "x": 0.0, "y": 40.0 } }
            ]
          }
        ],
        "notches": [
          { "id": 10, "segment": 3, "fraction": 0.5 },
          { "id": 11, "segment": 5, "fraction": 0.25 }
        ],
        "grainline": { "angle": 45.0, "placement": { "center": { "x": 150.0, "y": 200.0 }, "length": 120.0 } }
      },
      {
        "id": 12,
        "name": "Back",
        "points": {
          "13": { "x": 300.0, "y": 0.0 },
          "14": { "x": 400.0, "y": 0.0 },
          "15": { "x": 350.0, "y": 80.0 }
        },
        "outline": [
          { "start": 13, "curve": { "type": "line" } },
          { "start": 14, "curve": { "type": "line" } },
          { "start": 15, "curve": { "type": "line" } }
        ],
        "grainline": { "angle": -90.0 }
      }
    ],
    "seams": [
      {
        "id": 16,
        "number": 1,
        "a": { "piece": 1, "from": 2, "to": 3 },
        "b": { "piece": 12, "from": 13, "to": 14 },
        "reversed": true
      }
    ]
  }
}"#;

    #[test]
    fn the_version_3_file_opens_with_its_marks_and_seams() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_3.as_bytes()).unwrap();
        let front = engine.piece(PieceId(1)).unwrap();
        let line = &front.internal_lines()[0];
        assert_eq!(line.points(), [PointId(7), PointId(8), PointId(9)]);
        assert_eq!(
            line.curves()[1],
            Curve::Cubic {
                ctrl1: p(0.0, -40.0),
                ctrl2: p(0.0, 40.0)
            }
        );
        let notches: Vec<Point> = front
            .notches()
            .iter()
            .map(|n| front.notch_frame(n).unwrap().0)
            .collect();
        assert_eq!(notches, [p(200.0, 150.0), p(0.0, 225.0)]);
        assert_eq!(front.grainline().angle(), 45.0);
        assert_eq!(
            front.grainline_placement(),
            crate::GrainPlacement {
                center: p(150.0, 200.0),
                length: 120.0
            }
        );
        // The second piece: no internal lines or notches; -90° is kept as 90°.
        let back = engine.piece(PieceId(12)).unwrap();
        assert!(back.internal_lines().is_empty() && back.notches().is_empty());
        assert_eq!(back.grainline().angle(), 90.0);
        let project = snapshot.project.unwrap();
        let wire = &project.pieces[0];
        assert_eq!(
            wire.internal_lines[0].segments[1].kind,
            crate::SegmentKind::Cubic
        );
        assert_eq!((wire.notches[1].x, wire.notches[1].y), (0.0, 225.0));
        // The seam (ticket 10) opens with the marks.
        assert_eq!(project.seams.len(), 1);
        assert_eq!(project.seams[0].id, SeamId(16));
        assert_eq!(project.seams[0].tag, "S1");
        assert!(project.seams[0].reversed);
        assert_eq!(
            (project.seams[0].a.length, project.seams[0].b.length),
            (200.0, 100.0)
        );
        // (+ 1: the detached design of an older file takes the next free ID, v2 ticket 01.)
        assert_eq!(engine.ids.next(), 18);
        // New IDs continue after the file's, also those of lines, notches and seams.
        engine
            .apply(Command::AddNotch {
                segment: PointId(2),
                fraction: 0.5,
            })
            .unwrap();
        let added = engine.piece(PieceId(1)).unwrap().notches()[2].id();
        assert_eq!(added, crate::NotchId(18));
    }

    /// A project with marks: an internal line with a curve, notches and a drawn grainline.
    fn sample_with_marks() -> Engine {
        let mut engine = Engine::new();
        engine.load(VERSION_3.as_bytes()).unwrap();
        engine
            .apply(Command::InsertPoint {
                segment: PointId(7),
                t: 0.5,
            })
            .unwrap();
        engine
            .apply(Command::SetGrainAngle {
                piece: PieceId(12),
                angle: 30.0,
            })
            .unwrap();
        engine
    }

    #[test]
    fn internal_lines_notches_and_grainlines_go_through_a_save_and_load() {
        let source = sample_with_marks();
        let bytes = source.save().unwrap();
        let mut copy = Engine::new();
        let snapshot = copy.load(&bytes).unwrap();
        assert_eq!(model(&copy), model(&source));
        assert_eq!(snapshot.project, source.snapshot().project);
        assert_eq!(copy.save().unwrap(), bytes, "the same bytes again");
        let file: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(file["version"], json!(FILE_VERSION));
        assert_eq!(
            file["project"]["pieces"][1]["grainline"],
            json!({ "angle": 30.0, "placement": null })
        );
        assert_eq!(
            file["project"]["pieces"][0]["notches"][0],
            json!({ "id": 10, "segment": 3, "fraction": 0.5 })
        );
        assert_eq!(
            file["project"]["pieces"][0]["internalLines"][0]["points"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
    }

    #[test]
    fn damaged_marks_give_an_error() {
        let damaged = [
            // An internal line point that is not in the piece, or that the outline uses.
            VERSION_3.replace("\"points\": [7, 8, 9]", "\"points\": [7, 8, 99]"),
            VERSION_3.replace("\"points\": [7, 8, 9]", "\"points\": [7, 8, 3]"),
            VERSION_3.replace("\"points\": [7, 8, 9]", "\"points\": [7, 8, 8]"),
            // Not one curve fewer than the points.
            VERSION_3.replace("\"points\": [7, 8, 9]", "\"points\": [7, 9]"),
            // A point outside the piece, and a curve outside.
            VERSION_3.replace("\"y\": 120.0", "\"y\": -120.0"),
            VERSION_3.replace("\"y\": -40.0", "\"y\": -400.0"),
            // A notch on a segment that is not on the outline, or not from 0 to 1.
            VERSION_3.replace("\"segment\": 3", "\"segment\": 8"),
            VERSION_3.replace("\"segment\": 3", "\"segment\": 98"),
            VERSION_3.replace("\"fraction\": 0.5", "\"fraction\": 1.5"),
            VERSION_3.replace("\"fraction\": 0.5", "\"fraction\": -0.1"),
            VERSION_3.replace("\"fraction\": 0.5", "\"fraction\": null"),
            // A grainline angle that is not a number, a placement too short.
            VERSION_3.replace("\"angle\": 45.0", "\"angle\": \"45\""),
            VERSION_3.replace("\"angle\": 45.0", "\"angle\": 1e999"),
            VERSION_3.replace("\"length\": 120.0", "\"length\": 0.0"),
            VERSION_3.replace("\"x\": 150.0", "\"x\": 1e9"),
            // IDs used two times.
            VERSION_3.replace("\"id\": 6,", "\"id\": 2,"),
            VERSION_3.replace("\"id\": 11,", "\"id\": 10,"),
            VERSION_3.replace("\"id\": 11,", "\"id\": 12,"),
            // A seam ID that a notch has, and a seam side that ends on an internal line point.
            VERSION_3.replace("\"id\": 16,", "\"id\": 10,"),
            VERSION_3.replace("\"from\": 2, \"to\": 3", "\"from\": 2, \"to\": 7"),
        ];
        for text in &damaged {
            assert_ne!(text, VERSION_3, "the replace found its text");
            let error = Engine::new().load(text.as_bytes()).unwrap_err();
            assert!(
                matches!(error, LoadError::Damaged(_)),
                "{error:?} for {text}"
            );
        }
    }

    #[test]
    fn every_cut_or_changed_byte_of_a_file_with_marks_gives_an_error_or_a_valid_project() {
        let bytes = sample_with_marks().save().unwrap();
        for end in (0..bytes.len()).step_by(7) {
            assert!(Engine::new().load(&bytes[..end]).is_err(), "cut at {end}");
        }
        for i in 0..bytes.len() {
            for replacement in *b"9\"-0" {
                let mut changed = bytes.clone();
                changed[i] = replacement;
                let mut engine = Engine::new();
                if engine.load(&changed).is_ok() {
                    for piece in engine.pieces() {
                        assert!(piece.check_marks().is_ok(), "the marks keep their rules");
                        for notch in piece.notches() {
                            assert!(piece.notch_frame(notch).is_some());
                        }
                        let _ = piece.internal_polylines(0.1);
                        let _ = piece.grainline_placement();
                    }
                    assert!(engine.save().is_some());
                }
            }
        }
    }

    #[test]
    fn a_byte_order_mark_and_spaces_around_the_json_are_accepted() {
        let mut text = b"\xEF\xBB\xBF\n".to_vec();
        text.extend_from_slice(VERSION_1.as_bytes());
        text.extend_from_slice(b"\n\n");
        assert!(Engine::new().load(&text).is_ok());
    }

    #[test]
    fn names_from_a_file_are_trimmed() {
        let changed = VERSION_1.replace("\"name\": \"Back\"", "\"name\": \"  Back \"");
        let mut engine = Engine::new();
        engine.load(changed.as_bytes()).unwrap();
        assert_eq!(engine.piece(PieceId(5)).unwrap().name(), "Back");
    }

    #[test]
    fn a_file_that_is_too_large_does_not_open() {
        let bytes = vec![b' '; MAX_FILE_BYTES + 1];
        assert_eq!(Engine::new().load(&bytes), Err(LoadError::TooLarge));
    }

    #[test]
    fn migrations_run_in_order_from_the_version_of_the_file() {
        // Two fake steps: version 1 to 2 adds "unit", version 2 to 3 renames it to "units".
        fn add_unit(document: &mut Map<String, Value>) -> Result<(), String> {
            document.insert("unit".into(), json!("mm"));
            Ok(())
        }
        fn rename_unit(document: &mut Map<String, Value>) -> Result<(), String> {
            let unit = document.remove("unit").ok_or("no unit")?;
            document.insert("units".into(), unit);
            Ok(())
        }
        let steps: &[Migration] = &[add_unit, rename_unit];
        let object = |value: Value| match value {
            Value::Object(map) => map,
            _ => unreachable!(),
        };

        let mut from_1 = object(json!({ "format": "toile", "version": 1 }));
        migrate(&mut from_1, 1, steps).unwrap();
        assert_eq!(
            Value::Object(from_1),
            json!({ "format": "toile", "version": 3, "units": "mm" })
        );

        let mut from_2 = object(json!({ "format": "toile", "version": 2, "unit": "in" }));
        migrate(&mut from_2, 2, steps).unwrap();
        assert_eq!(
            Value::Object(from_2),
            json!({ "format": "toile", "version": 3, "units": "in" })
        );

        let mut current = object(json!({ "version": 3, "units": "cm" }));
        migrate(&mut current, 3, steps).unwrap();
        assert_eq!(
            Value::Object(current),
            json!({ "version": 3, "units": "cm" })
        );

        let mut broken = object(json!({ "version": 2 }));
        assert_eq!(
            migrate(&mut broken, 2, steps),
            Err("migration to version 3: no unit".to_owned())
        );
        assert_eq!(no_change(&mut Map::new()), Ok(()));
    }

    #[test]
    fn rename_project_is_a_command_with_undo() {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        let rename = |name: &str| Command::RenameProject { name: name.into() };
        let renamed = engine.apply(rename("  Shirt ")).unwrap();
        assert_eq!(renamed.project.unwrap().name, "Shirt");
        assert_eq!(renamed.undo.as_deref(), Some("undo.renameProject"));
        assert_eq!(
            engine.apply(rename("Shirt")).unwrap().revision,
            renamed.revision
        );
        assert_eq!(
            engine.apply(rename(" ")),
            Err(crate::CommandError::EmptyName)
        );
        let undone = engine.apply(Command::Undo).unwrap();
        assert_eq!(undone.project.unwrap().name, "Untitled");
    }
}
