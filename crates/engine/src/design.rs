//! Designs (v2 ticket 01): a garment of the project made from a template, which keeps its recipe.
//!
//! A design ([`Design`]) has a recipe ([`Recipe`]): the template (its id and version), the size
//! (a size of a size chart, or body measurements), the option values and the fabric. Its pieces
//! and seams are ordinary pieces and seams of the project, made from the recipe by the template's
//! evaluator (`template/`). A change of the recipe (`SetDesignSize`, `SetDesignOption`) makes them
//! again, in one command: one undo step.
//!
//! What a remake keeps of each piece (by its template key): its ID, name, placement on the avatar
//! if the user moved it (else it takes the template's placement again: a neckband follows the
//! neck, a long sleeve goes further down the arm than a short one),
//! fabric, print (v2 ticket 11; its logos keep their place by the piece's ID), mesh edge length and
//! layer, and the place of the design's pieces on the pattern (the
//! pieces are laid out again from the top-left corner of the old ones). The design's seams keep
//! their IDs and tags. Everything else comes from the template again.
//!
//! Detached: an edit that a remake would undo (a point, a curve, an internal line, a notch, the
//! grain, the fold, the seam allowance, a dart or a pleat of one of its pieces, or a delete or
//! flip of one of its seams) detaches the design in the same undo step: from then on its pieces
//! are plain pieces, as in the MVP, and the design keeps its recipe only as a record. A design
//! whose pieces are all deleted goes. Moving a whole piece does not detach.
//!
//! A new seam on one of the design's pieces detaches it too (v2 ticket 15): a remake would drop it.
//! A new piece does not: a remake keeps it. But the app asks before it too, as before every change
//! of the pattern: [`Engine::detaches_design`] says which commands the app asks about, and after
//! the user's answer [`Engine::apply_off_template`] makes the change and takes the design off its
//! template in one undo step.
//!
//! The mannequin follows the size: making a design and changing its size set the project's
//! mannequin to the size's measurements (the same undo step), so the garment drapes on the body
//! it was drafted for.
//!
//! File (version 14): `project.designs`, in the order they were made:
//!
//! ```json
//! "designs": [{
//!   "id": 40, "name": "T-shirt",
//!   "recipe": {
//!     "template": "t-shirt", "templateVersion": 1,
//!     "size": { "type": "chart", "chart": "vn-women", "size": "M" },
//!     "options": { "fit": "loose", "length": 62.0 },
//!     "fabric": 41
//!   },
//!   "pieces": [{ "piece": 42, "key": "back" }, { "piece": 50, "key": "front" }],
//!   "seams": [60, 61]
//! }]
//! ```
//!
//! `"detached": true` only for a detached design. A design without a recipe is detached: an older
//! file (version 13 or older) opens as one such design with all its pieces and seams.

mod steps;

pub use steps::{Chosen, Drafting, DraftingFormula, DraftingStep};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use toile_avatar::Measurements;

use crate::colorway::{ColorwayPiece, ColorwaySnapshot, Colorways};
use crate::command::Command;
use crate::error::CommandError;
use crate::fabric::Fabric;
use crate::geometry::{Point, Rect};
use crate::id::{DesignId, FabricId, IdSource, PieceId, PointId, SeamId, TrimId};
use crate::piece::{Piece, clean_name};
use crate::placement::Placement;
use crate::project::Project;
use crate::seam::{EdgeSpan, Seam, SeamEase, is_false};
use crate::template::{
    Detail, Drafted, DraftedPlace, OptionKind, OptionValue, ResolvedOption, Template,
    TemplateErrorKind, detail, offered, size_chart, template,
};
use crate::trim::Trim;
use crate::{Engine, Snapshot};

/// The room between the pieces already in the project and a new design's pieces, mm.
pub(crate) const NEW_DESIGN_GAP: f64 = 100.0;

/// A design of the project. File format: see the module documentation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Design {
    /// An older file's design gets its ID when the file opens (`document.rs`): 0 until then.
    pub(crate) id: DesignId,
    pub(crate) name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) recipe: Option<Recipe>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub(crate) detached: bool,
    /// The mannequin it is shown on, if not the project's (v2 ticket 12, `collection.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) body: Option<Measurements>,
    /// Its colorways (v2 ticket 12, `colorway.rs`).
    #[serde(flatten)]
    pub(crate) looks: Colorways,
    /// The size table of a detached design (v2 ticket 33, `grade.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) grading: Option<crate::grade::Grading>,
    #[serde(default)]
    pub(crate) pieces: Vec<DesignPiece>,
    #[serde(default)]
    pub(crate) seams: Vec<SeamId>,
}

/// A piece of a design, with its template key (none in a design of an older file).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DesignPiece {
    pub(crate) piece: PieceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) key: Option<String>,
}

/// What a design is made from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recipe {
    /// A built-in template's id (`template::templates`).
    pub template: String,
    /// The template's version when the pieces were made.
    pub template_version: u32,
    pub size: DesignSize,
    /// The options that differ from the template's defaults.
    #[serde(default)]
    pub options: BTreeMap<String, OptionValue>,
    /// The details on the template's attach points (v2 ticket 05, file version 17), at most one
    /// for each kind.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<AppliedDetail>,
    /// The fabric of the project that the design's pieces get.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fabric: Option<FabricId>,
    /// Which declared trims are on or off (v2 ticket 17, file version 18): a key not here takes
    /// the template's `start`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub trims: BTreeMap<String, bool>,
    /// The lining (v2 ticket 27, file version 24).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lining: Option<crate::lining::Lining>,
}

/// A detail on a design (v2 ticket 05): its id (`template::details`) and the options that differ
/// from its defaults. The attach point is the detail's own `attach`. File format:
/// `{ "id": "sleeve-long", "options": { "sleeveLength": 58.0 } }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppliedDetail {
    pub id: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, OptionValue>,
}

/// The body a design is drafted for. Wire and file format:
/// `{ "type": "chart", "chart": "vn-women", "size": "M" }` or
/// `{ "type": "body", "measurements": { "height": 160.0, … } }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DesignSize {
    /// A size of a built-in size chart (`template::size_charts`).
    Chart { chart: String, size: String },
    /// A person's measurements, cm.
    Body { measurements: Measurements },
}

impl DesignSize {
    /// The measurements of the size, checked (in their ranges).
    pub fn measurements(&self) -> Result<Measurements, CommandError> {
        let measurements = match self {
            DesignSize::Chart { chart, size } => size_chart(chart)
                .and_then(|c| c.measurements(size))
                .ok_or_else(|| CommandError::SizeNotFound(format!("{chart} {size}")))?,
            DesignSize::Body { measurements } => *measurements,
        };
        crate::mannequin::check_mannequin(&measurements)?;
        Ok(measurements)
    }
}

/// The key in [`Command::SetDesignOption`]'s names for the name of a lining fabric that must be
/// made again.
const LINING_FABRIC_NAME: &str = "liningFabric";

/// The lining of a design as the Design panel shows it (v2 ticket 27).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct LiningSnapshot {
    /// The lining is this much shorter than the garment at the hem, mm; `None`: no lining.
    pub shorter: Option<f64>,
}

/// The names of a new design's parts, in the language of the user (ticket 39: the app gives
/// them from its catalogs). Wire format: `{ "design": "T-shirt", "fabric": "Cotton jersey",
/// "pieces": { "front": "Front", … } }`. A piece without a name gets its template key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignNames {
    pub design: String,
    pub fabric: String,
    #[serde(default)]
    pub pieces: BTreeMap<String, String>,
}

/// One design as the Design panel shows it. Wire format (camelCase): `{ "id", "name",
/// "template", "templateVersion", "size", "options", "fabric", "live", "pieces", "seams" }`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignSnapshot {
    pub id: DesignId,
    pub name: String,
    /// The template's id, or `None` for a design of an older file.
    pub template: Option<String>,
    pub template_version: Option<u32>,
    pub size: Option<DesignSize>,
    /// Every option of the template with its value, range or choices (empty for a detached
    /// design). The options of the details are with their attach points.
    pub options: Vec<ResolvedOption>,
    /// The template's attach points with the detail on each and the details that fit (v2
    /// ticket 05; empty for a detached design).
    pub attach: Vec<AttachSnapshot>,
    /// The trims that the template and the details declare (v2 ticket 17; empty for a detached
    /// design).
    pub trims: Vec<DesignTrimSnapshot>,
    /// The lining (v2 ticket 27): `None` if the design takes none (no lining piece in its
    /// template, or detached).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lining: Option<LiningSnapshot>,
    /// Why the template takes no lining (`"noLining"`, v2 ticket 35): the key of the app's
    /// message for it.
    #[serde(rename = "noLining", skip_serializing_if = "Option::is_none")]
    pub no_lining: Option<String>,
    pub fabric: Option<FabricId>,
    /// True if a change of the recipe makes the pieces again; false: detached.
    pub live: bool,
    /// True for the one design on screen (v2 ticket 12).
    pub shown: bool,
    /// Its colorways (v2 ticket 12).
    pub colorways: Vec<ColorwaySnapshot>,
    /// The fabric and the print of each of its pieces now (v2 ticket 12: the line sheet).
    pub look: Vec<ColorwayPiece>,
    pub pieces: Vec<PieceId>,
    pub seams: Vec<SeamId>,
}

/// An attach point of a design as the Details list shows it. Wire format (camelCase):
/// `{ "kind": "neckline", "detail": "neckline-round", "start": "neckline-round", "offered": [...],
/// "options": [...] }`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachSnapshot {
    pub kind: String,
    /// The detail on it, or `None`: the template as it is (a raw edge).
    pub detail: Option<String>,
    /// The detail that a new design starts with.
    pub start: Option<String>,
    /// The ids of the details that fit the template here, in the order of the list.
    pub offered: Vec<String>,
    /// The options of the detail on it.
    pub options: Vec<ResolvedOption>,
    /// The design's pieces that the detail adds: the part of the garment that it is (v2 ticket
    /// 08; the design's other pieces are its body).
    pub pieces: Vec<PieceId>,
}

/// A declared trim of a design (v2 ticket 17). Wire format: `{ "key": "frontButtons", "kind":
/// "buttons", "on": false }`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignTrimSnapshot {
    pub key: String,
    pub kind: String,
    pub on: bool,
}

impl Design {
    /// A design without a recipe and without pieces yet (`collection.rs` gives it its pieces).
    pub(crate) fn detached(id: DesignId, name: String) -> Self {
        Self {
            id,
            name,
            recipe: None,
            detached: false,
            body: None,
            looks: Colorways::default(),
            grading: None,
            pieces: Vec::new(),
            seams: Vec::new(),
        }
    }

    /// True if its pieces follow its recipe.
    pub(crate) fn is_live(&self) -> bool {
        self.recipe.is_some() && !self.detached
    }
}

impl Project {
    pub(crate) fn design_index(&self, id: DesignId) -> Result<usize, CommandError> {
        self.designs
            .iter()
            .position(|d| d.id == id)
            .ok_or(CommandError::DesignNotFound(id))
    }

    pub(crate) fn apply_design(
        &mut self,
        command: Command,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::AddDesign {
                template,
                size,
                options,
                names,
            } => self
                .add_design(&template, size, options, &names, ids)
                .map(Some),
            Command::SetDesignSize {
                design,
                size,
                names,
            } => {
                let index = self.live_design(design)?;
                let recipe = self.designs[index].recipe.as_mut().expect("a live design");
                if recipe.size == size {
                    return Ok(None);
                }
                let measurements = size.measurements()?;
                let previous = recipe.clone();
                recipe.size = size;
                self.dress(index, measurements);
                self.make_design_named(index, &previous, None, &names, ids)?;
                Ok(Some("undo.changeDesignSize"))
            }
            Command::SetDesignOption {
                design,
                option,
                value,
                names,
            } => {
                let index = self.live_design(design)?;
                let recipe = self.designs[index].recipe.as_mut().expect("a live design");
                let template = template(&recipe.template)
                    .ok_or_else(|| CommandError::TemplateNotFound(recipe.template.clone()))?;
                if template.option(&option).is_none() {
                    return Err(CommandError::DesignOptionNotValid(option));
                }
                let before = recipe.options.get(&option).cloned();
                if before == value {
                    return Ok(None);
                }
                let previous = recipe.clone();
                match value {
                    Some(value) => recipe.options.insert(option.clone(), value),
                    None => recipe.options.remove(&option),
                };
                // In the same undo step (v2 ticket 24): an elastic waist takes the pleats off.
                drop_misfits(template, recipe);
                self.make_design_named(index, &previous, Some(&option), &names, ids)?;
                Ok(Some("undo.changeDesignOption"))
            }
            Command::SetDesignDetail {
                design,
                attach,
                detail,
                names,
            } => {
                let index = self.live_design(design)?;
                let recipe = self.designs[index].recipe.as_mut().expect("a live design");
                let base = template(&recipe.template)
                    .ok_or_else(|| CommandError::TemplateNotFound(recipe.template.clone()))?;
                if base.attach_point(&attach).is_none() {
                    return Err(CommandError::DesignDetailNotValid(attach));
                }
                let previous = recipe.clone();
                let before = recipe.details.clone();
                recipe
                    .details
                    .retain(|d| detail_def(&d.id).is_none_or(|def| def.attach != attach));
                let label = match &detail {
                    Some(id) => {
                        // Refused: a detail of another place or template, and one that does
                        // not go with the design's choices and details (v2 ticket 24).
                        let others = ids_of(recipe);
                        let takes = detail_def(id).is_some_and(|def| {
                            def.attach == attach
                                && base.offers(def)
                                && fits(base, &recipe.options, &others, def)
                        });
                        if !takes {
                            recipe.details = before;
                            return Err(CommandError::DesignDetailNotValid(id.clone()));
                        }
                        recipe.details.push(AppliedDetail {
                            id: id.clone(),
                            options: BTreeMap::new(),
                        });
                        "undo.setDesignDetail"
                    }
                    None => "undo.removeDesignDetail",
                };
                // In the order of the template's attach points, whatever order they came in.
                recipe.details.sort_by_key(|d| {
                    base.attach
                        .iter()
                        .position(|a| detail_def(&d.id).is_some_and(|def| def.attach == a.kind))
                });
                // A detail that does not go with the new one comes off with this step.
                drop_misfits(base, recipe);
                if recipe.details == before {
                    return Ok(None);
                }
                self.make_design_named(index, &previous, None, &names, ids)?;
                Ok(Some(label))
            }
            Command::SetDetailOption {
                design,
                attach,
                option,
                value,
            } => {
                let index = self.live_design(design)?;
                let recipe = self.designs[index].recipe.as_mut().expect("a live design");
                let previous = recipe.clone();
                let applied = recipe
                    .details
                    .iter_mut()
                    .find(|d| detail_def(&d.id).is_some_and(|def| def.attach == attach))
                    .ok_or_else(|| CommandError::DesignDetailNotValid(attach.clone()))?;
                let def = detail_def(&applied.id).expect("a detail of the recipe");
                if !def.option_names.contains(&option) {
                    return Err(CommandError::DesignOptionNotValid(option));
                }
                let before = applied.options.get(&option).cloned();
                if before == value {
                    return Ok(None);
                }
                match value {
                    Some(value) => applied.options.insert(option.clone(), value),
                    None => applied.options.remove(&option),
                };
                self.make_design(index, &previous, Some(&option), ids)?;
                Ok(Some("undo.changeDetailOption"))
            }
            Command::SetDesignLining {
                design,
                shorter,
                names,
                fabric_name,
            } => {
                let index = self.live_design(design)?;
                let recipe = self.designs[index].recipe.clone().expect("a live design");
                if let Some(shorter) = shorter {
                    let range = crate::lining::MIN_SHORTER..=crate::lining::MAX_SHORTER;
                    if !range.contains(&shorter) {
                        return Err(CommandError::LiningNotValid);
                    }
                    let measurements = recipe.size.measurements()?;
                    let base = template(&recipe.template)
                        .ok_or_else(|| CommandError::TemplateNotFound(recipe.template.clone()))?;
                    let merged = merged_template(base, &recipe)?;
                    let (drafted, _) =
                        draft(&merged, &measurements, combined_options(&recipe), None)?;
                    if refuses_lining(&recipe) || drafted.pieces.iter().all(|p| p.lining.is_none())
                    {
                        return Err(CommandError::LiningNotOffered);
                    }
                }
                if recipe.lining.map(|l| l.shorter) == shorter {
                    return Ok(None);
                }
                let fabric = match (shorter, recipe.lining.and_then(|l| l.fabric)) {
                    (Some(_), None) => {
                        Some(self.preset_fabric(crate::lining::LINING_FABRIC, &fabric_name, ids)?)
                    }
                    (_, fabric) => fabric,
                };
                let label = match (recipe.lining, shorter) {
                    (None, _) => "undo.addLining",
                    (_, None) => "undo.removeLining",
                    _ => "undo.changeLining",
                };
                self.designs[index]
                    .recipe
                    .as_mut()
                    .expect("a live design")
                    .lining = shorter.map(|shorter| crate::lining::Lining { shorter, fabric });
                self.make_design_named(index, &recipe, None, &names, ids)?;
                Ok(Some(label))
            }
            Command::SetDesignTrim { design, key, on } => {
                let index = self.live_design(design)?;
                self.set_design_trim(index, &key, on, ids)
            }
            other => unreachable!("not a design command: {other:?}"),
        }
    }

    /// The index of a design whose pieces follow its recipe.
    /// v2 ticket 24: a file can hold a detail that does not fit its design (written by hand).
    /// It comes off, and the pieces are made again. A design that cannot be made so stays as it
    /// was in the file.
    pub(crate) fn drop_misfit_details(&mut self, ids: &mut IdSource) {
        for index in 0..self.designs.len() {
            if !self.designs[index].is_live() {
                continue;
            }
            let Some(recipe) = self.designs[index].recipe.as_mut() else {
                continue;
            };
            let previous = recipe.clone();
            if let Some(base) = template(&previous.template)
                && drop_misfits(base, recipe)
            {
                let before = self.clone();
                if self.make_design(index, &previous, None, ids).is_err() {
                    *self = before;
                }
            }
        }
    }

    fn live_design(&self, id: DesignId) -> Result<usize, CommandError> {
        let index = self.design_index(id)?;
        if !self.designs[index].is_live() {
            return Err(CommandError::DesignDetached);
        }
        Ok(index)
    }

    fn add_design(
        &mut self,
        template_id: &str,
        size: DesignSize,
        options: BTreeMap<String, OptionValue>,
        names: &DesignNames,
        ids: &mut IdSource,
    ) -> Result<&'static str, CommandError> {
        let template = template(template_id)
            .ok_or_else(|| CommandError::TemplateNotFound(template_id.to_owned()))?;
        let measurements = size.measurements()?;
        let name = clean_name(&names.design)?;
        // The pieces that are in no design yet get one: they show with it only (v2 ticket 12).
        self.adopt_loose_pieces(ids);
        let name = self.free_design_name(&name);
        // The template's library fabric: the project's fabric of that preset, or a new one.
        let fabric = match &template.fabric {
            None => None,
            Some(key) => Some(self.preset_fabric(key, &names.fabric, ids)?),
        };
        let design = Design {
            grading: None,
            id: ids.design(),
            name,
            recipe: Some(Recipe {
                template: template.id.clone(),
                template_version: template.version,
                size,
                options,
                details: template
                    .attach
                    .iter()
                    .filter_map(|a| a.start.clone())
                    .map(|id| AppliedDetail {
                        id,
                        options: BTreeMap::new(),
                    })
                    .collect(),
                fabric,
                trims: BTreeMap::new(),
                lining: None,
            }),
            detached: false,
            body: None,
            // The colorways of the drawn pieces of a project that had no design.
            looks: std::mem::take(&mut self.looks),
            pieces: Vec::new(),
            seams: Vec::new(),
        };
        let id = design.id;
        self.designs.push(design);
        let index = self.designs.len() - 1;
        self.dress(index, measurements);
        self.shown = Some(id);
        let recipe = self.designs[index].recipe.clone().expect("a live design");
        self.make_design_named(index, &recipe, None, &names.pieces, ids)?;
        Ok("undo.addDesign")
    }

    /// The project's fabric of a library preset, or a new one named `name`.
    fn preset_fabric(
        &mut self,
        key: &str,
        name: &str,
        ids: &mut IdSource,
    ) -> Result<FabricId, CommandError> {
        if let Some(fabric) = self
            .fabrics
            .iter()
            .find(|f| f.preset.as_deref() == Some(key) && f.measurements.is_none())
        {
            return Ok(fabric.id);
        }
        let preset = crate::fabric::preset(key)
            .ok_or_else(|| CommandError::PresetNotFound(key.to_owned()))?;
        let fabric = Fabric {
            id: ids.fabric(),
            name: self.free_fabric_name(&clean_name(name)?),
            preset: Some(preset.key.to_owned()),
            color: preset.color.to_owned(),
            properties: preset.properties(),
            measurements: None,
            quilt: None,
        };
        let id = fabric.id;
        self.push_fabric(fabric, &[]);
        Ok(id)
    }

    /// Makes the pieces and seams of a live design from its recipe again (see the module
    /// documentation). `changed`: the option the user changed; another option whose value the
    /// new recipe does not take (a sleeve length out of the new range after a change from long
    /// to short sleeves) goes back to its default.
    fn make_design(
        &mut self,
        index: usize,
        previous: &Recipe,
        changed: Option<&str>,
        ids: &mut IdSource,
    ) -> Result<(), CommandError> {
        self.make_design_named(index, previous, changed, &BTreeMap::new(), ids)
    }

    fn make_design_named(
        &mut self,
        index: usize,
        previous: &Recipe,
        changed: Option<&str>,
        names: &BTreeMap<String, String>,
        ids: &mut IdSource,
    ) -> Result<(), CommandError> {
        let mut recipe = self.designs[index].recipe.clone().expect("a live design");
        let base = template(&recipe.template)
            .ok_or_else(|| CommandError::TemplateNotFound(recipe.template.clone()))?;
        let template = merged_template(base, &recipe)?;
        let measurements = recipe.size.measurements()?;
        let (drafted, options) = draft_garment(&recipe, &template, &measurements, changed)?;

        // The lining's fabric was deleted: its new pieces take the library's one again.
        let without = |p: &crate::template::DraftedPiece| p.lines_piece.is_some();
        if recipe.lining.is_some_and(|l| l.fabric.is_none()) && drafted.pieces.iter().any(without) {
            let name = names
                .get(LINING_FABRIC_NAME)
                .map_or("Lining", String::as_str);
            let id = self.preset_fabric(crate::lining::LINING_FABRIC, name, ids)?;
            if let Some(lining) = &mut recipe.lining {
                lining.fabric = Some(id);
            }
            self.designs[index].recipe = Some(recipe.clone());
        }

        // The old pieces and seams of the design, by key and by order.
        let design = &self.designs[index];
        let old_pieces: BTreeMap<String, Arc<Piece>> = design
            .pieces
            .iter()
            .filter_map(|dp| {
                let piece = self.pieces.iter().find(|p| p.id() == dp.piece)?;
                Some((dp.key.clone()?, Arc::clone(piece)))
            })
            .collect();
        let old_ids: BTreeSet<PieceId> = design.pieces.iter().map(|dp| dp.piece).collect();
        let old_seams: Vec<Seam> = design
            .seams
            .iter()
            .filter_map(|id| self.seams.iter().find(|s| s.id == *id).cloned())
            .collect();
        let old_seam_ids: BTreeSet<SeamId> = design.seams.iter().copied().collect();
        // The new pieces go where the old ones were: their top-left corner; a new design's to
        // the right of the pieces of the project.
        let anchor = match bounds(old_pieces.values().map(Arc::as_ref)) {
            Some(rect) => rect.min,
            None => match bounds(self.pieces.iter().map(Arc::as_ref)) {
                Some(rect) => Point::new(rect.max.x + NEW_DESIGN_GAP, 0.0),
                None => Point::new(0.0, 0.0),
            },
        };
        let insert_at = self
            .pieces
            .iter()
            .position(|p| old_ids.contains(&p.id()))
            .unwrap_or(self.pieces.len());

        // The garment of the recipe before this change (none for a new design).
        let before = (!old_pieces.is_empty())
            .then(|| {
                previous
                    .size
                    .measurements()
                    .and_then(|measurements| draft_recipe(previous, &measurements))
                    .ok()
            })
            .flatten();
        // Where it put each piece: a piece still there was not moved by the user, so it takes
        // the template's new placement.
        let defaults: BTreeMap<String, Option<Placement>> = before
            .iter()
            .flat_map(|drafted| &drafted.pieces)
            .map(|p| (p.key.clone(), p.placement.clone()))
            .collect();
        // A piece that lies on another one (v2 ticket 26) and is where its seam put it was not
        // moved by the user either.
        let laid: Vec<PieceId> = (self.seams.iter())
            .filter(|s| old_seam_ids.contains(&s.id))
            .filter_map(|s| self.placed_over(s.a, s.b))
            .filter(|(id, put)| {
                let now = self.piece(*id).and_then(|p| p.placement());
                same_placement(put.placement(), now)
            })
            .map(|(id, _)| id)
            .collect();
        // The user's trims on the old pieces, by the template names of their points (the new
        // pieces have new point IDs).
        let named = self.named_places(&old_pieces, before.as_ref());
        // The seams the user turned (v2 ticket 25), by the template names of their two sides.
        let turned: Vec<(NamedPlace, NamedPlace, f64)> = (old_seams.iter())
            .filter(|seam| seam.fold != 0.0)
            .filter_map(|seam| {
                let side = |span: EdgeSpan| {
                    let (key, piece) = old_pieces.iter().find(|(_, p)| p.id() == span.piece)?;
                    named_side(before.as_ref()?, key, piece, span)
                };
                Some((side(seam.a)?, side(seam.b)?, seam.fold))
            })
            .collect();

        let mut pieces = Vec::with_capacity(drafted.pieces.len());
        let mut point_ids: Vec<Vec<PointId>> = Vec::with_capacity(drafted.pieces.len());
        for drafted_piece in &drafted.pieces {
            let old = old_pieces.get(&drafted_piece.key);
            let id = old.map_or_else(|| ids.piece(), |p| p.id());
            let name = match old {
                Some(old) => old.name().to_owned(),
                None => clean_name(
                    names
                        .get(&drafted_piece.key)
                        .map_or(drafted_piece.key.as_str(), String::as_str),
                )?,
            };
            let (mut piece, points) = Piece::drafted(id, name, drafted_piece, ids)
                .map_err(|_| template_failed(&format!("pieces.{}", drafted_piece.piece)))?;
            match old {
                Some(old) => {
                    let untouched = laid.contains(&old.id())
                        || defaults
                            .get(&drafted_piece.key)
                            .is_some_and(|d| same_placement(d.as_ref(), old.placement()));
                    if !untouched {
                        piece.set_placement(old.placement().cloned());
                    }
                    piece.set_fabric(old.fabric());
                    piece.set_mesh_edge_length(old.mesh_edge_length());
                    piece.set_layer(old.layer());
                    // What the template gave the old piece, to see what the user changed.
                    let was = before.as_ref().and_then(|drafted| {
                        let was = drafted.pieces.iter().find(|p| p.key == drafted_piece.key)?;
                        let (given, _) = Piece::drafted(
                            id,
                            old.name().to_owned(),
                            was,
                            &mut IdSource::default(),
                        )
                        .ok()?;
                        Some((was, given))
                    });
                    match was {
                        Some((was, given)) if was.points.len() == old.outline().len() => {
                            piece.carry_interfacing(old, &was.points, &drafted_piece.points, &given)
                        }
                        _ => piece.keep_interfacing(old),
                    }
                    piece.set_print(old.print());
                    piece.keep_dart_ids(old);
                    piece.keep_line_ids(old);
                }
                None => piece.set_fabric(match &drafted_piece.lines_piece {
                    Some(_) => recipe.lining.and_then(|l| l.fabric),
                    // A piece cut from its own cloth (v2 ticket 35: a waistcoat's back).
                    None => match drafted_piece.fabric.as_deref() {
                        Some(key) if drafted_piece.own_fabric => {
                            let name = names
                                .get(LINING_FABRIC_NAME)
                                .map_or("Lining", String::as_str);
                            Some(self.preset_fabric(key, name, ids)?)
                        }
                        _ => recipe.fabric,
                    },
                }),
            }
            pieces.push(piece);
            point_ids.push(points);
        }
        if let Some(rect) = bounds(pieces.iter()) {
            let delta = Point::new(anchor.x - rect.min.x, anchor.y - rect.min.y);
            for piece in &mut pieces {
                piece.translate(delta);
            }
        }
        // A lining lies inside its piece (v2 ticket 27): the simulation finds it by these.
        for (i, drafted_piece) in drafted.pieces.iter().enumerate() {
            let source = drafted_piece.lines_piece.as_ref().and_then(|key| {
                let at = drafted.pieces.iter().position(|p| &p.key == key)?;
                Some(pieces[at].name().to_owned())
            });
            if let Some(source) = source {
                pieces[i].set_lining_of(source);
            }
        }
        let new_ids: Vec<PieceId> = pieces.iter().map(Piece::id).collect();

        self.pieces.retain(|p| !old_ids.contains(&p.id()));
        let insert_at = insert_at.min(self.pieces.len());
        self.pieces.splice(
            insert_at..insert_at,
            pieces.into_iter().map(Arc::new).collect::<Vec<_>>(),
        );
        self.seams.retain(|s| !old_seam_ids.contains(&s.id));
        let mut seam_ids = Vec::with_capacity(drafted.seams.len());
        for (k, seam) in drafted.seams.iter().enumerate() {
            // A side on a named line (v2 ticket 26): the whole line of the piece.
            let line = |side: &crate::template::DraftedSide| {
                let at = side.line?;
                let piece = self.piece(new_ids[side.piece])?;
                let points = piece.internal_lines().get(at)?.points();
                Some((*points.first()?, *points.last()?))
            };
            let span = |side: &crate::template::DraftedSide| {
                let (from, to) = line(side).unwrap_or_else(|| {
                    let points = &point_ids[side.piece];
                    (points[side.from], points[side.to])
                });
                EdgeSpan {
                    piece: new_ids[side.piece],
                    from,
                    to,
                    mirrored: side.mirrored,
                }
            };
            let old = old_seams.get(k);
            let side = |span: EdgeSpan, at: usize| {
                named_side(
                    &drafted,
                    &drafted.pieces[at].key,
                    self.piece(span.piece)?,
                    span,
                )
            };
            let sides = (span(&seam.a), span(&seam.b));
            let sides = side(sides.0, seam.a.piece).zip(side(sides.1, seam.b.piece));
            // The user's turn of a seam goes with its two sides, wherever it is in the list.
            let fold = sides
                .and_then(|(a, b)| turned.iter().find(|(x, y, _)| *x == a && *y == b))
                .map_or(0.0, |&(.., fold)| fold);
            let seam = Seam {
                id: old.map_or_else(|| ids.seam(), |s| s.id),
                number: old.map_or_else(|| self.next_seam_number(), |s| s.number),
                a: span(&seam.a),
                b: span(&seam.b),
                // Side A runs from `from` to `to`; side B as the template says, turned with A.
                reversed: seam.a.forward == seam.b.forward,
                ease: seam.ease.map(|(min, max)| SeamEase { min, max }),
                fold,
            };
            seam_ids.push(seam.id);
            let (a, b) = (seam.a, seam.b);
            self.seams.push(seam);
            // A piece sewn onto a line goes on the avatar over it (v2 ticket 26).
            self.place_over(a, b);
        }
        self.check_seams()
            .map_err(|error| template_failed(&format!("seams: {error}")))?;
        let remade = Remade {
            drafted: &drafted,
            pieces: &new_ids,
            points: &point_ids,
        };
        let on = self.designs[index]
            .recipe
            .as_ref()
            .expect("a live design")
            .trims
            .clone();
        self.follow_trims(&old_ids, &named, &remade, &on, ids);

        let design = &mut self.designs[index];
        design.pieces = drafted
            .pieces
            .iter()
            .zip(&new_ids)
            .map(|(p, &piece)| DesignPiece {
                piece,
                key: Some(p.key.clone()),
            })
            .collect();
        design.seams = seam_ids;
        let recipe = design.recipe.as_mut().expect("a live design");
        // Each option goes back to the recipe's template or to its detail.
        for applied in &mut recipe.details {
            let names = detail_def(&applied.id).map(|d| d.option_names.as_slice());
            applied.options = options
                .iter()
                .filter(|(name, _)| names.is_some_and(|n| n.contains(name)))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect();
        }
        recipe.options = options
            .into_iter()
            .filter(|(name, _)| base.option(name).is_some())
            .collect();
        recipe.template_version = base.version;
        Ok(())
    }

    /// After a command that is not a design command: detaches each live design that the command
    /// edited in a way a remake would undo (see the module documentation), and forgets the pieces,
    /// seams and fabric that are gone. `before`: the pieces and seams before the command.
    pub(crate) fn follow_design_edits(&mut self, before: Option<(&[Arc<Piece>], &[Seam])>) {
        let pieces = &self.pieces;
        let seams = &self.seams;
        let fabrics = &self.fabrics;
        for design in &mut self.designs {
            if let (true, Some((old_pieces, old_seams))) = (design.is_live(), before) {
                let edited_piece = design.pieces.iter().any(|dp| {
                    let old = old_pieces.iter().find(|p| p.id() == dp.piece);
                    let new = pieces.iter().find(|p| p.id() == dp.piece);
                    match (old, new) {
                        (Some(old), Some(new)) => {
                            !Arc::ptr_eq(old, new) && !old.same_drafted_part(new)
                        }
                        (Some(_), None) => true,
                        _ => false,
                    }
                });
                let edited_seam = design.seams.iter().any(|id| {
                    // A seam's fold angle is kept by a remake (v2 ticket 25): no edit.
                    let flat = |s: &Seam| Seam {
                        fold: 0.0,
                        ..s.clone()
                    };
                    old_seams.iter().find(|s| s.id == *id).map(flat)
                        != seams.iter().find(|s| s.id == *id).map(flat)
                });
                let sewn = seams.iter().any(|s| {
                    old_seams.iter().all(|old| old.id != s.id)
                        && (design.pieces.iter())
                            .any(|dp| dp.piece == s.a.piece || dp.piece == s.b.piece)
                });
                if edited_piece || edited_seam || sewn {
                    design.detached = true;
                }
            }
            design
                .pieces
                .retain(|dp| pieces.iter().any(|p| p.id() == dp.piece));
            design.seams.retain(|id| seams.iter().any(|s| s.id == *id));
            if let Some(lining) = design.recipe.as_mut().and_then(|r| r.lining.as_mut())
                && lining
                    .fabric
                    .is_some_and(|id| !fabrics.iter().any(|f| f.id == id))
            {
                lining.fabric = None;
            }
            if let Some(recipe) = &mut design.recipe
                && recipe
                    .fabric
                    .is_some_and(|id| !fabrics.iter().any(|f| f.id == id))
            {
                recipe.fabric = None;
            }
        }
        self.designs.retain(|d| !d.pieces.is_empty());
    }

    /// True if a design follows its recipe: the commands that are not design commands are
    /// watched for edits of its pieces.
    pub(crate) fn has_live_designs(&self) -> bool {
        self.designs.iter().any(Design::is_live)
    }

    pub(crate) fn design_snapshots(&self) -> Vec<DesignSnapshot> {
        let shown = self.shown_id();
        self.designs
            .iter()
            .map(|design| {
                let recipe = design.recipe.as_ref();
                let (options, attach, trims, takes_lining) = match (design.is_live(), recipe) {
                    (true, Some(recipe)) => resolved_options(recipe).unwrap_or_default(),
                    _ => (Vec::new(), Vec::new(), Vec::new(), false),
                };
                let lining = takes_lining.then(|| LiningSnapshot {
                    shorter: recipe.and_then(|r| r.lining).map(|l| l.shorter),
                });
                let attach = attach
                    .into_iter()
                    .map(|mut point| {
                        let keys = point
                            .detail
                            .as_deref()
                            .and_then(detail_def)
                            .map_or(&[][..], |def| def.piece_keys.as_slice());
                        point.pieces = design
                            .pieces
                            .iter()
                            .filter(|p| p.key.as_ref().is_some_and(|k| keys.contains(k)))
                            .map(|p| p.piece)
                            .collect();
                        point
                    })
                    .collect();
                DesignSnapshot {
                    id: design.id,
                    name: design.name.clone(),
                    template: recipe.map(|r| r.template.clone()),
                    template_version: recipe.map(|r| r.template_version),
                    size: recipe.map(|r| r.size.clone()),
                    options,
                    attach,
                    trims,
                    lining,
                    no_lining: recipe
                        .filter(|_| design.is_live())
                        .and_then(|r| template(&r.template))
                        .and_then(|t| t.no_lining.clone()),
                    fabric: recipe.and_then(|r| r.fabric),
                    live: design.is_live(),
                    shown: Some(design.id) == shown,
                    colorways: design.looks.snapshots(),
                    look: design
                        .pieces
                        .iter()
                        .filter_map(|dp| self.piece(dp.piece))
                        .map(|piece| ColorwayPiece {
                            piece: piece.id(),
                            fabric: piece.fabric(),
                            print: piece.print(),
                        })
                        .collect(),
                    pieces: design.pieces.iter().map(|dp| dp.piece).collect(),
                    seams: design.seams.clone(),
                }
            })
            .collect()
    }

    /// Checks the designs of a project file: each piece and seam of a design exists and is in one
    /// design only; a design whose template this engine does not have is detached (its pieces
    /// stay). Returns the IDs of the designs (0 for a design of an older file).
    pub(crate) fn check_designs(&mut self) -> Result<Vec<u64>, String> {
        let mut pieces = BTreeSet::new();
        let mut seams = BTreeSet::new();
        for design in &mut self.designs {
            let id = design.id.0;
            design.name =
                clean_name(&design.name).map_err(|e| format!("design {id}: name: {e}"))?;
            for dp in &design.pieces {
                if self.pieces.iter().all(|p| p.id() != dp.piece) {
                    return Err(format!("design {id}: no piece {}", dp.piece.0));
                }
                if !pieces.insert(dp.piece) {
                    return Err(format!("piece {} is in two designs", dp.piece.0));
                }
            }
            for seam in &design.seams {
                if self.seams.iter().all(|s| s.id != *seam) {
                    return Err(format!("design {id}: no seam {}", seam.0));
                }
                if !seams.insert(*seam) {
                    return Err(format!("seam {} is in two designs", seam.0));
                }
            }
            if design
                .body
                .is_some_and(|body| crate::mannequin::check_loaded(&body).is_err())
            {
                return Err(format!("design {id}: the body is not valid"));
            }
            if let Some(recipe) = &mut design.recipe {
                if recipe
                    .fabric
                    .is_some_and(|f| self.fabrics.iter().all(|x| x.id != f))
                {
                    return Err(format!(
                        "design {id}: no fabric {}",
                        recipe.fabric.unwrap().0
                    ));
                }
                if let Some(lining) = recipe.lining {
                    let range = crate::lining::MIN_SHORTER..=crate::lining::MAX_SHORTER;
                    if !range.contains(&lining.shorter) {
                        return Err(format!("design {id}: the lining is not valid"));
                    }
                    if lining
                        .fabric
                        .is_some_and(|f| self.fabrics.iter().all(|x| x.id != f))
                    {
                        return Err(format!("design {id}: no fabric for the lining"));
                    }
                }
                if recipe.size.measurements().is_err() {
                    return Err(format!("design {id}: the size is not valid"));
                }
                match template(&recipe.template) {
                    None => design.detached = true,
                    Some(base) => {
                        // A detail that the engine does not have, or that does not fit, or two
                        // on one attach point: the design follows its recipe no more.
                        let mut kinds = Vec::new();
                        for applied in &recipe.details {
                            match detail_def(&applied.id) {
                                Some(def)
                                    if !kinds.contains(&def.attach.as_str())
                                        && base.offers(def) =>
                                {
                                    kinds.push(def.attach.as_str());
                                }
                                _ => design.detached = true,
                            }
                        }
                    }
                }
            }
        }
        Ok(self.designs.iter().map(|d| d.id.0).collect())
    }

    /// Gives the designs of an older file their IDs, from `next` on. Returns the next free ID.
    pub(crate) fn number_designs(&mut self, mut next: u64) -> u64 {
        for design in &mut self.designs {
            if design.id.0 == 0 {
                design.id = DesignId(next);
                next += 1;
            }
        }
        next
    }
}

impl Engine {
    /// The stitched pocket marks of a piece (v2 ticket 18): the internal lines of a piece of a
    /// design with a detail that stitches its marks, as points, with the thread's color. The 3D
    /// view draws a patch pocket and the opening of an in-seam pocket so: nothing is sewn to the
    /// inside of a piece, so no trim can hold these lines. Also for a detached design (its pattern
    /// was edited): then every internal line of its pieces shows.
    pub fn mark_stitches(&self, piece: PieceId) -> Option<(Vec<Vec<Point>>, [u8; 3])> {
        let project = self.project.as_ref()?;
        let design = project
            .designs
            .iter()
            .find(|d| d.pieces.iter().any(|dp| dp.piece == piece))?;
        let both =
            design.recipe.as_ref()?.details.iter().find_map(|applied| {
                match detail_def(&applied.id)?.stitched_marks()? {
                    "both" => Some(true),
                    _ => Some(false),
                }
            })?;
        let piece = project.piece(piece)?;
        let mut lines = piece.internal_polylines(0.2);
        if lines.is_empty() {
            return None;
        }
        if let Some(mirror) = piece.mirror().filter(|_| both) {
            let images: Vec<Vec<Point>> = lines
                .iter()
                .map(|line| line.iter().map(|&p| mirror.point(p)).collect())
                .collect();
            lines.extend(images);
        }
        Some((lines, project.thread_color(piece)))
    }
}

impl Engine {
    /// True if the app must ask before `command` (v2 ticket 15): it would take a live design off
    /// its template (or delete it), or it draws a new piece while a design follows its template.
    /// Changes nothing: it tries the command on a copy (cheap: the pieces are shared). False for a
    /// command that the engine refuses or that changes nothing.
    pub fn detaches_design(&self, command: &Command) -> bool {
        if matches!(
            command,
            Command::NewProject { .. }
                | Command::ShowDesign { .. }
                // Undo brings a deleted design back (v2 ticket 12): no question.
                | Command::DeleteDesign { .. }
                | Command::Undo
                | Command::Redo
                | Command::BeginGesture
                | Command::CommitGesture
                | Command::CancelGesture
        ) {
            return false;
        }
        let Some(project) = self.project.as_ref().filter(|p| p.has_live_designs()) else {
            return false;
        };
        let mut after = project.clone();
        let mut ids = self.ids.clone();
        if !matches!(after.apply(command.clone(), &mut ids), Ok(Some(_))) {
            return false;
        }
        // A new piece asks only beside a design that follows its template (else it goes into
        // the design on screen).
        let drawn_beside_live = project
            .shown_index()
            .is_some_and(|i| project.designs[i].is_live());
        (matches!(command, Command::AddPiece { .. }) && drawn_beside_live)
            || (project.designs.iter())
                .filter(|d| d.is_live())
                .any(|d| !after.designs.iter().any(|a| a.id == d.id && a.is_live()))
    }

    /// Applies a command that the user confirmed after [`Engine::detaches_design`], in one undo
    /// step. If the command takes no design off its template by itself (a new piece), the design
    /// on screen leaves it.
    pub fn apply_off_template(&mut self, command: Command) -> Result<Snapshot, CommandError> {
        let live = |engine: &Engine| {
            let designs = engine.project.iter().flat_map(|p| &p.designs);
            designs.filter(|d| d.is_live()).count()
        };
        let (before, revision) = (live(self), self.revision);
        let snapshot = self.apply(command)?;
        if self.revision == revision || live(self) < before {
            return Ok(snapshot);
        }
        // The undo step holds the project before the command: Undo brings the design back.
        if let Some(project) = &mut self.project
            && let Some(shown) = project.shown_index()
        {
            project.grade_from_template(shown);
            project.designs[shown].detached = true;
            // With other designs, the new piece is this design's.
            if project.designs.len() > 1 {
                project.adopt_loose_pieces(&mut self.ids);
            }
        }
        self.resize();
        Ok(self.snapshot())
    }
}

/// A place of a trim on a design's piece by the template names of its two points.
#[derive(PartialEq)]
struct NamedPlace {
    piece: String,
    from: String,
    to: String,
    mirrored: bool,
}

/// A place on the piece of key `key`, made from `drafted`, by the template names of its points;
/// an end of an internal line by the line's place among the lines. `None` for another point.
fn named_side(drafted: &Drafted, key: &str, piece: &Piece, span: EdgeSpan) -> Option<NamedPlace> {
    let made = drafted.pieces.iter().find(|p| p.key == key)?;
    let name = |point: PointId| match piece.outline().iter().position(|s| s.start == point) {
        Some(index) => made.points.get(index).map(|(name, _)| name.clone()),
        None => (piece.internal_lines().iter().enumerate()).find_map(|(line, l)| {
            let end = l.points().iter().position(|&p| p == point)?;
            Some(format!("line {line} {end}"))
        }),
    };
    Some(NamedPlace {
        piece: key.to_owned(),
        from: name(span.from)?,
        to: name(span.to)?,
        mirrored: span.mirrored,
    })
}

/// The pieces a remake made, in the order of the drafted pieces.
struct Remade<'a> {
    drafted: &'a Drafted,
    pieces: &'a [PieceId],
    points: &'a [Vec<PointId>],
}

impl Remade<'_> {
    /// The span of a drafted place on the new pieces.
    fn span(&self, place: &DraftedPlace) -> EdgeSpan {
        EdgeSpan {
            piece: self.pieces[place.piece],
            from: self.points[place.piece][place.from],
            to: self.points[place.piece][place.to],
            mirrored: place.mirrored,
        }
    }

    fn named(&self, place: &NamedPlace) -> Option<EdgeSpan> {
        let i = self
            .drafted
            .pieces
            .iter()
            .position(|p| p.key == place.piece)?;
        let points = &self.drafted.pieces[i].points;
        let point = |name: &str| points.iter().position(|(n, _)| n == name);
        Some(self.span(&DraftedPlace {
            piece: i,
            from: point(&place.from)?,
            to: point(&place.to)?,
            mirrored: place.mirrored,
        }))
    }
}

impl Project {
    /// The places of the trims on the old pieces of a design, by trim.
    fn named_places(
        &self,
        old_pieces: &BTreeMap<String, Arc<Piece>>,
        before: Option<&Drafted>,
    ) -> BTreeMap<TrimId, Vec<NamedPlace>> {
        let Some(before) = before else {
            return BTreeMap::new();
        };
        self.trims
            .iter()
            .map(|trim| {
                let places = trim
                    .places
                    .iter()
                    .filter_map(|place| {
                        let (key, piece) =
                            old_pieces.iter().find(|(_, p)| p.id() == place.piece)?;
                        named_side(before, key, piece, *place)
                    })
                    .collect();
                (trim.id, places)
            })
            .collect()
    }

    /// After a design made its pieces again (or for a new design): its declared trims that are
    /// on go on the new pieces (with the values the trim had), those that are off or declared no
    /// more go, and the user's own trims follow their edges by the point names.
    fn follow_trims(
        &mut self,
        old_ids: &BTreeSet<PieceId>,
        named: &BTreeMap<TrimId, Vec<NamedPlace>>,
        remade: &Remade<'_>,
        on: &BTreeMap<String, bool>,
        ids: &mut IdSource,
    ) {
        let mut wanted: Vec<(&str, Vec<EdgeSpan>)> = remade
            .drafted
            .trims
            .iter()
            .filter(|t| on.get(&t.key).copied().unwrap_or(t.start))
            .map(|t| {
                (
                    t.key.as_str(),
                    t.places.iter().map(|p| remade.span(p)).collect(),
                )
            })
            .collect();
        self.trims.retain_mut(|trim| {
            // A trim of this design: it was on its old pieces.
            if !trim.places.iter().any(|p| old_ids.contains(&p.piece)) {
                return true;
            }
            match &trim.key {
                Some(key) => match wanted.iter().position(|(k, _)| *k == key.as_str()) {
                    Some(i) => {
                        trim.places = wanted.remove(i).1;
                        true
                    }
                    None => false,
                },
                None => {
                    trim.places = named
                        .get(&trim.id)
                        .into_iter()
                        .flatten()
                        .filter_map(|p| remade.named(p))
                        .collect();
                    !trim.places.is_empty()
                }
            }
        });
        for (key, places) in wanted {
            let declared = remade.drafted.trims.iter().find(|t| t.key == key);
            let Some(declared) = declared.filter(|_| !places.is_empty()) else {
                continue;
            };
            self.trims.push(Trim {
                id: ids.trim(),
                spec: declared.spec,
                places,
                color: None,
                key: Some(declared.key.clone()),
            });
        }
    }

    /// `SetDesignTrim`: the trim goes on or off; the design's pieces stay.
    fn set_design_trim(
        &mut self,
        index: usize,
        key: &str,
        on: bool,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        let recipe = self.designs[index].recipe.as_ref().expect("a live design");
        let measurements = recipe.size.measurements()?;
        let drafted = draft_recipe(recipe, &measurements)?;
        let declared = drafted
            .trims
            .iter()
            .find(|t| t.key == key)
            .ok_or_else(|| CommandError::DesignTrimNotValid(key.to_owned()))?;
        if recipe.trims.get(key).copied().unwrap_or(declared.start) == on {
            return Ok(None);
        }
        // The design's pieces by the drafted pieces' keys: a live design's outlines are the
        // drafted ones, point for point.
        let pieces = &self.designs[index].pieces;
        let span = |place: &DraftedPlace| -> Option<EdgeSpan> {
            let key = &drafted.pieces[place.piece].key;
            let id = pieces.iter().find(|p| p.key.as_ref() == Some(key))?.piece;
            let outline = self.pieces.iter().find(|p| p.id() == id)?.outline();
            Some(EdgeSpan {
                piece: id,
                from: outline.get(place.from)?.start,
                to: outline.get(place.to)?.start,
                mirrored: place.mirrored,
            })
        };
        let places: Vec<EdgeSpan> = declared.places.iter().filter_map(span).collect();
        let spec = declared.spec;
        let ours: BTreeSet<PieceId> = pieces.iter().map(|p| p.piece).collect();
        self.trims.retain(|t| {
            t.key.as_deref() != Some(key) || !t.places.iter().any(|p| ours.contains(&p.piece))
        });
        if on && !places.is_empty() {
            self.trims.push(Trim {
                id: ids.trim(),
                spec,
                places,
                color: None,
                key: Some(key.to_owned()),
            });
        }
        let recipe = self.designs[index].recipe.as_mut().expect("a live design");
        recipe.trims.insert(key.to_owned(), on);
        Ok(Some(if on {
            "undo.addTrim"
        } else {
            "undo.removeTrim"
        }))
    }
}

impl Engine {
    /// Where a piece is turned over as a lapel (v2 ticket 35): where `x · n0 + y · n1 > c` on the
    /// pattern (mm), the cloth's back shows as a right side (its facing covers it). `None` on a
    /// piece without a roll line, or in a design without a tailored collar.
    pub fn faced(&self, piece: PieceId) -> Option<[f64; 3]> {
        let project = self.project.as_ref()?;
        let design =
            (project.designs.iter()).find(|d| d.pieces.iter().any(|p| p.piece == piece))?;
        let tailored = |p: &DesignPiece| p.key.as_deref() == Some("tailoredCollar");
        if !design.pieces.iter().any(tailored) {
            return None;
        }
        let piece = self.piece(piece)?;
        let line = (piece.internal_lines().iter())
            .find(|l| l.fold_angle().abs() >= 180.0 && !l.turned())?;
        let [a, b] = [line.points().first()?, line.points().last()?].map(|&p| piece.point(p));
        let (a, b) = (a?, b?);
        let outline = piece.outline();
        let middle = (outline.iter())
            .filter_map(|s| piece.point(s.start))
            .fold((0.0, 0.0), |(x, y), p| (x + p.x, y + p.y));
        let n = outline.len() as f64;
        let (mut x, mut y) = (b.y - a.y, a.x - b.x);
        let length = x.hypot(y).max(1e-9);
        (x, y) = (x / length, y / length);
        let mut c = x * a.x + y * a.y;
        // The middle of the piece is not turned.
        if x * middle.0 / n + y * middle.1 / n > c {
            (x, y, c) = (-x, -y, -c);
        }
        Some([x, y, c])
    }
}

fn detail_def(id: &str) -> Option<&'static Detail> {
    detail(id)
}

/// The template of a recipe with its details merged in.
pub(crate) fn merged_template(base: &Template, recipe: &Recipe) -> Result<Template, CommandError> {
    let mut details: Vec<&Detail> = Vec::new();
    for applied in &recipe.details {
        details.push(
            detail_def(&applied.id)
                .ok_or_else(|| CommandError::DesignDetailNotValid(applied.id.clone()))?,
        );
    }
    if details.is_empty() {
        return Ok(base.clone());
    }
    base.with_details(&details)
        .map_err(|error| template_failed(&error.to_string()))
}

/// The options of a recipe: the template's and its details'.
fn combined_options(recipe: &Recipe) -> BTreeMap<String, OptionValue> {
    let mut options = recipe.options.clone();
    for applied in &recipe.details {
        options.extend(applied.options.clone());
    }
    options
}

/// The options to draft a recipe with, and the names of those that are there only because the
/// recipe's size is a man's (v2 ticket 35): there a choice that the user did not make takes the
/// template's `maleDefault`. They are not stored, so a change of the chart changes them too.
fn sized_options(
    recipe: &Recipe,
    template: &Template,
) -> (BTreeMap<String, OptionValue>, Vec<String>) {
    let mut options = combined_options(recipe);
    let male =
        (recipe.size.measurements().ok()).is_some_and(|m| m.kind == toile_avatar::BodyKind::Male);
    let mut added = Vec::new();
    if male {
        for (name, choice) in &template.male_defaults {
            if !options.contains_key(name) {
                options.insert(name.clone(), OptionValue::Choice(choice.clone()));
                added.push(name.clone());
            }
        }
    }
    (options, added)
}

/// True if two placements are the same, within the rounding of a file.
fn same_placement(a: Option<&Placement>, b: Option<&Placement>) -> bool {
    const TOLERANCE: f64 = 1.0e-6;
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.point == b.point
                && a.flip == b.flip
                && (a.offset - b.offset).abs() < TOLERANCE
                && (a.rotation - b.rotation).abs() < TOLERANCE
                && (a.shift.x - b.shift.x).abs() < TOLERANCE
                && (a.shift.y - b.shift.y).abs() < TOLERANCE
        }
        _ => false,
    }
}

/// Drafts the garment of a recipe for these measurements.
pub(crate) fn draft_recipe(
    recipe: &Recipe,
    measurements: &Measurements,
) -> Result<Drafted, CommandError> {
    let base = template(&recipe.template)
        .ok_or_else(|| CommandError::TemplateNotFound(recipe.template.clone()))?;
    let template = merged_template(base, recipe)?;
    Ok(draft_garment(recipe, &template, measurements, None)?.0)
}

/// [`draft`] of a recipe's merged template, with the recipe's lining.
fn draft_garment(
    recipe: &Recipe,
    template: &Template,
    measurements: &Measurements,
    changed: Option<&str>,
) -> Result<(Drafted, BTreeMap<String, OptionValue>), CommandError> {
    let (given, for_men) = sized_options(recipe, template);
    let (mut drafted, mut options) = draft(template, measurements, given, changed)?;
    options.retain(|name, _| !for_men.contains(name));
    if let Some(lining) = recipe.lining {
        crate::lining::add(&mut drafted, lining.shorter);
    }
    Ok((drafted, options))
}

/// Drafts the garment; an option other than `changed` whose value the recipe no longer takes
/// goes back to its default. Returns the garment and the options it was drafted with.
pub(crate) fn draft(
    template: &Template,
    measurements: &Measurements,
    mut options: BTreeMap<String, OptionValue>,
    changed: Option<&str>,
) -> Result<(Drafted, BTreeMap<String, OptionValue>), CommandError> {
    loop {
        match template.draft(measurements, &options) {
            Ok(drafted) => return Ok((drafted, options)),
            Err(error) => {
                let option = error.at.strip_prefix("options.").map(str::to_owned);
                match (&error.kind, option) {
                    (TemplateErrorKind::OptionNotValid(_), Some(option))
                        if Some(option.as_str()) != changed && options.contains_key(&option) =>
                    {
                        options.remove(&option);
                    }
                    (TemplateErrorKind::OptionNotValid(_), Some(option)) => {
                        return Err(CommandError::DesignOptionNotValid(option));
                    }
                    _ => return Err(template_failed(&error.to_string())),
                }
            }
        }
    }
}

/// What the Design panel shows of a recipe: the template's options, the attach points, the
/// trims, and whether it takes a lining.
type Resolved = (
    Vec<ResolvedOption>,
    Vec<AttachSnapshot>,
    Vec<DesignTrimSnapshot>,
    bool,
);

/// The options of a recipe as the Design panel shows them: the template's, and for each attach
/// point its detail's options and the details that fit.
fn resolved_options(recipe: &Recipe) -> Option<Resolved> {
    let base = template(&recipe.template)?;
    let measurements = recipe.size.measurements().ok()?;
    let merged = merged_template(base, recipe).ok()?;
    let (given, _) = sized_options(recipe, &merged);
    let (drafted, _) = draft(&merged, &measurements, given, None).ok()?;
    let offered = offered(base);
    let (own, rest): (Vec<_>, Vec<_>) = drafted
        .options
        .into_iter()
        .partition(|o| base.option(&o.name).is_some());
    let attach = base
        .attach
        .iter()
        .map(|point| {
            let applied = recipe
                .details
                .iter()
                .find(|d| detail_def(&d.id).is_some_and(|def| def.attach == point.kind));
            let names = applied
                .and_then(|d| detail_def(&d.id))
                .map_or(&[][..], |def| def.option_names.as_slice());
            // The details on the other attach points.
            let others: Vec<String> = ids_of(recipe)
                .into_iter()
                .filter(|id| detail_def(id).is_none_or(|def| def.attach != point.kind))
                .collect();
            // It goes with them both ways.
            let goes = |id: &str| {
                detail_def(id).is_some_and(|def| {
                    fits(base, &recipe.options, &others, def)
                        && !others
                            .iter()
                            .filter_map(|other| detail_def(other))
                            .any(|other| other.not_with.contains(&def.id))
                })
            };
            AttachSnapshot {
                kind: point.kind.clone(),
                detail: applied.map(|d| d.id.clone()),
                start: point.start.clone(),
                // Without the details that do not go with the design's choices and details.
                offered: offered
                    .get(&point.kind)
                    .into_iter()
                    .flatten()
                    .filter(|id| goes(id))
                    .map(|id| (*id).to_owned())
                    .collect(),
                options: rest
                    .iter()
                    .filter(|o| names.contains(&o.name))
                    .cloned()
                    .collect(),
                pieces: Vec::new(),
            }
        })
        .collect();
    let trims = drafted
        .trims
        .iter()
        .map(|t| DesignTrimSnapshot {
            key: t.key.clone(),
            kind: t.spec.kind().to_owned(),
            on: recipe.trims.get(&t.key).copied().unwrap_or(t.start),
        })
        .collect();
    let lined = !refuses_lining(recipe) && drafted.pieces.iter().any(|p| p.lining.is_some());
    Some((own, attach, trims, lined))
}

/// The name of the recipe's lining in a detail's `notWith` (v2 ticket 27).
const LINING: &str = "lining";

/// The ids of a recipe's details, and [`LINING`] if it has one: what a detail's `notWith` can
/// name.
fn ids_of(recipe: &Recipe) -> Vec<String> {
    let details = recipe.details.iter().map(|d| d.id.clone());
    details
        .chain(recipe.lining.map(|_| LINING.to_owned()))
        .collect()
}

/// True if a detail of the recipe does not go with a lining: the lining would be pleated too,
/// and it comes through the pleats.
fn refuses_lining(recipe: &Recipe) -> bool {
    recipe
        .details
        .iter()
        .filter_map(|d| detail_def(&d.id))
        .any(|def| def.not_with.iter().any(|id| id == LINING))
}

/// v2 ticket 24: true if a detail goes with the choices of a design (`onlyWith`) and it names
/// none of `others` (`notWith`).
fn fits(
    base: &Template,
    options: &BTreeMap<String, OptionValue>,
    others: &[String],
    def: &Detail,
) -> bool {
    let chosen = |name: &str, choice: &str| match options.get(name) {
        Some(value) => *value == OptionValue::Choice(choice.to_owned()),
        None => matches!(
            base.option(name).map(|o| &o.kind),
            Some(OptionKind::Choice { default, .. }) if default == choice
        ),
    };
    def.only_with
        .iter()
        .all(|(name, choice)| chosen(name, choice))
        && !def.not_with.iter().any(|id| others.contains(id))
}

/// Takes off the recipe each detail that does not [fit](fits) it, so no design holds one. True if
/// it took one off.
fn drop_misfits(base: &Template, recipe: &mut Recipe) -> bool {
    let others = ids_of(recipe);
    let before = recipe.details.len();
    let options = &recipe.options;
    recipe
        .details
        .retain(|d| detail_def(&d.id).is_none_or(|def| fits(base, options, &others, def)));
    recipe.details.len() != before
}

fn template_failed(detail: &str) -> CommandError {
    CommandError::TemplateFailed(detail.to_owned())
}

/// The box around the full outlines of pieces, mm; `None` without pieces.
pub(crate) fn bounds<'a>(pieces: impl Iterator<Item = &'a Piece>) -> Option<Rect> {
    pieces.map(|p| p.full_path().bounds()).reduce(|a, b| Rect {
        min: Point::new(a.min.x.min(b.min.x), a.min.y.min(b.min.y)),
        max: Point::new(a.max.x.max(b.max.x), a.max.y.max(b.max.y)),
    })
}

mod handles;

pub use handles::{DesignHandle, DesignPlace};

#[cfg(test)]
mod tests;
