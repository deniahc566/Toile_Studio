//! Fabrics (ticket 18): the fabrics of a project, the fabric of a piece, and the library of
//! presets that a fabric starts from.
//!
//! - A project has a list of [`Fabric`]s (a name, a color and its [`FabricProperties`] in
//!   physical units). A piece refers to one of them (`Piece::fabric`), or to none: then it has the
//!   default fabric, the preset [`DEFAULT_PRESET`] in the 3D view's cloth color (the
//!   `viewport-cloth` token).
//! - The library ([`PRESETS`], `presets.rs`) has fabrics measured in a textile lab and published
//!   (KES-F, FAST or the cantilever bending length of ASTM D1388). Each preset keeps its source
//!   and its measured values; [`FabricPreset::properties`] converts them to the solver's units.
//!   `AddFabric` copies a preset into the project; then its values can change.
//!
//! Commands (one undo step each):
//! - [`Command::AddFabric`]: a new fabric from a preset, put on pieces.
//! - [`Command::SetPieceFabric`]: put a fabric of the project (or the default) on pieces.
//! - [`Command::EditFabric`]: change a fabric's name, color and physical properties.
//! - [`Command::DeleteFabric`]: delete a fabric; its pieces get the default fabric.
//! - [`Command::AddMeasuredFabric`]: a new fabric from the user's own measurements (ticket 26,
//!   `measure.rs`), put on pieces. The fabric keeps the measurements and their date.
//!
//! File (version 8): the project has `"fabrics": [{ "id", "name", "preset", "color",
//! "properties": { "stretchWarp", … } }]`, a piece has `"fabric": <FabricId>` if it has one. A
//! file of version 1 to 7 has no fabrics: every piece has the default fabric. Version 9 (ticket
//! 26) adds `"measurements"` to a measured fabric (written only for one that has them).
//!
//! Units of [`FabricProperties`] are the solver's (`toile_sim::Fabric`), except bending, which is
//! in µN·m (the FAST unit; the solver takes N·m): stretch and shear N/m, density g/m², thickness
//! mm. The stretch stiffness is on the Green strain: a strip under a tension `T` (N/m) stretches
//! by `λ = 1 + ε` with `T = k λ (λ² − 1) / 2` (see [`stretch_stiffness`]).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::error::CommandError;
use crate::id::{FabricId, IdSource, PieceId};
use crate::measure::FabricMeasurements;
use crate::mesh_edge::MIN_MESH_EDGE_LENGTH;
use crate::piece::clean_name;
use crate::project::Project;

pub use crate::presets::{
    Bending, BendingFrom, DEFAULT_PRESET, FabricPreset, PRESETS, Shear, Stretch, preset,
};

/// Standard gravity, m/s²: a gram-force is 9.80665 mN.
pub const STANDARD_GRAVITY: f64 = 9.80665;

/// The mechanical properties of a fabric in physical units (the solver's, but bending in µN·m).
/// Warp and weft are the two thread directions; on a piece they come from its grainline. Wire and
/// file format (camelCase): `{ "stretchWarp": 2900.0, "stretchWeft": 1600.0, "shear": 40.0,
/// "bendWarp": 8.0, "bendWeft": 5.0, "density": 120.0, "thickness": 0.25, "friction": 0.3 }`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FabricProperties {
    /// Membrane stiffness along the warp and along the weft, N/m (on the Green strain).
    pub stretch_warp: f64,
    pub stretch_weft: f64,
    /// In-plane shear rigidity, N/m (FAST's G: per unit of engineering shear strain).
    pub shear: f64,
    /// Bending rigidity for a curvature along the warp and along the weft, µN·m (moment per metre
    /// of width per unit of curvature, 1/m).
    pub bend_warp: f64,
    pub bend_weft: f64,
    /// Areal density (weight), g/m².
    pub density: f64,
    /// Thickness, mm (ticket 15: the collision offset).
    pub thickness: f64,
    /// Coulomb friction coefficient against the avatar (ticket 15).
    pub friction: f64,
    /// The elongation (%) past which the fabric gets much stiffer (v2 ticket 37: a knit is soft
    /// while its loops open, then it holds); 0: it follows the same law at any stretch. Written
    /// only if it is not 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stretch_limit: f64,
}

fn is_zero(value: &f64) -> bool {
    *value == 0.0
}

/// The range of each value of [`FabricProperties`]: wider than any apparel fabric, narrow
/// enough to keep the solver's numbers finite.
pub const STRETCH_RANGE: (f64, f64) = (10.0, 1.0e6);
pub const SHEAR_RANGE: (f64, f64) = (0.1, 1.0e5);
pub const BEND_RANGE: (f64, f64) = (0.01, 1.0e4);
pub const DENSITY_RANGE: (f64, f64) = (10.0, 2000.0);
pub const THICKNESS_RANGE: (f64, f64) = (0.01, 20.0);
pub const FRICTION_RANGE: (f64, f64) = (0.0, 2.0);
/// The range of a stretch limit that is not 0, %.
pub const STRETCH_LIMIT_RANGE: (f64, f64) = (5.0, 300.0);

/// A thread direction of a measured value (for an error message).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Warp,
    Weft,
}

/// One kind of value of [`FabricProperties`] (for an error message).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FabricValue {
    Stretch,
    Shear,
    Bending,
    Weight,
    Thickness,
    Friction,
    StretchLimit,
}

/// The keys of the names of the values in a sentence ([`FabricValue::key`]; a measured value
/// along the warp or the weft: [`FabricValue::key_along`]).
pub const VALUE_KEYS: &[&str] = &[
    "fabricValue.stretch",
    "fabricValue.shear",
    "fabricValue.bending",
    "fabricValue.weight",
    "fabricValue.thickness",
    "fabricValue.friction",
    "fabricValue.stretchLimit",
    "fabricValue.stretch.warp",
    "fabricValue.stretch.weft",
    "fabricValue.bending.warp",
    "fabricValue.bending.weft",
];

impl FabricValue {
    /// The key of its name in a sentence for the user (ticket 39: the app has the text).
    pub fn key(self) -> &'static str {
        match self {
            Self::Stretch => "fabricValue.stretch",
            Self::Shear => "fabricValue.shear",
            Self::Bending => "fabricValue.bending",
            Self::Weight => "fabricValue.weight",
            Self::Thickness => "fabricValue.thickness",
            Self::Friction => "fabricValue.friction",
            Self::StretchLimit => "fabricValue.stretchLimit",
        }
    }

    /// The key of its name along a thread direction ("warp stretch"), or [`FabricValue::key`].
    pub fn key_along(self, direction: Option<Direction>) -> &'static str {
        match (self, direction) {
            (Self::Stretch, Some(Direction::Warp)) => "fabricValue.stretch.warp",
            (Self::Stretch, Some(Direction::Weft)) => "fabricValue.stretch.weft",
            (Self::Bending, Some(Direction::Warp)) => "fabricValue.bending.warp",
            (Self::Bending, Some(Direction::Weft)) => "fabricValue.bending.weft",
            _ => self.key(),
        }
    }

    pub fn range(self) -> (f64, f64) {
        match self {
            Self::Stretch => STRETCH_RANGE,
            Self::Shear => SHEAR_RANGE,
            Self::Bending => BEND_RANGE,
            Self::Weight => DENSITY_RANGE,
            Self::Thickness => THICKNESS_RANGE,
            Self::Friction => FRICTION_RANGE,
            Self::StretchLimit => STRETCH_LIMIT_RANGE,
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::Stretch | Self::Shear => "N/m",
            Self::Bending => "µN·m",
            Self::Weight => "g/m²",
            Self::Thickness => "mm",
            Self::Friction => "",
            Self::StretchLimit => "%",
        }
    }
}

impl FabricProperties {
    /// The first value out of its range.
    fn invalid(&self) -> Option<FabricValue> {
        use FabricValue::*;
        let checks = [
            (Stretch, self.stretch_warp),
            (Stretch, self.stretch_weft),
            (Shear, self.shear),
            (Bending, self.bend_warp),
            (Bending, self.bend_weft),
            (Weight, self.density),
            (Thickness, self.thickness),
            (Friction, self.friction),
        ];
        // A stretch limit of 0 is none.
        let limit = (self.stretch_limit != 0.0).then_some((StretchLimit, self.stretch_limit));
        checks.into_iter().chain(limit).find_map(|(kind, value)| {
            let (min, max) = kind.range();
            (!(value.is_finite() && min <= value && value <= max)).then_some(kind)
        })
    }

    pub(crate) fn check(&self) -> Result<(), CommandError> {
        match self.invalid() {
            Some(value) => Err(CommandError::FabricValueNotValid(value)),
            None => Ok(()),
        }
    }

    /// The bending length along the warp and the weft, mm: `c = (B / w)^(1/3)`, w the weight per
    /// area (ASTM D1388: a strip over a table edge by `2c` falls 41.5°).
    pub fn bending_lengths(&self) -> (f64, f64) {
        let w = self.density * 1.0e-3 * STANDARD_GRAVITY;
        let c = |b: f64| (b * 1.0e-6 / w).cbrt() * 1.0e3;
        (c(self.bend_warp), c(self.bend_weft))
    }

    /// The longest mesh edge length (mm) with which the fabric drapes within 10 points of its
    /// drape on a 5 mm mesh (the drape lab, `crates/sim/tests/lab.rs`, tickets 38 and 45; the
    /// inspector warns above it). With c the longer bending length: 1.8 × c, rounded (a limp
    /// fabric drapes too stiffly on a coarser mesh: up to +28 points at 30 and 40 mm), but 19 mm
    /// for c from 19.5 to 31 mm (those drape too softly at 20 mm: −7 to −12 points; at 30 and
    /// 40 mm, and above 31 mm, within 9), and at least [`MIN_MESH_EDGE_LENGTH`].
    pub fn mesh_edge_limit(&self) -> f64 {
        let (warp, weft) = self.bending_lengths();
        let c = warp.max(weft);
        let limit = if (SOFT_BAND.0..=SOFT_BAND.1).contains(&c) {
            SOFT_BAND_LIMIT
        } else {
            (1.8 * c).round()
        };
        limit.max(MIN_MESH_EDGE_LENGTH)
    }
}

/// The longer bending lengths (mm) that drape too softly at the 20 mm default (ticket 45), and
/// their mesh edge limit (mm): see [`FabricProperties::mesh_edge_limit`].
const SOFT_BAND: (f64, f64) = (19.5, 31.0);
const SOFT_BAND_LIMIT: f64 = 19.0;

/// The solver's stretch stiffness (N/m, on the Green strain) for a measured point of a
/// load–strain curve: a strip under the tension `load` (N/m) stretches `strain` (0.03 for 3 %).
/// `k = 2T / (λ (λ² − 1))`, `λ = 1 + strain`, so that the solver's strip stretches exactly
/// `strain` at `load` (the secant `T / strain` is too stiff by about 1.5 × the strain).
pub fn stretch_stiffness(load: f64, strain: f64) -> f64 {
    let stretch = 1.0 + strain;
    2.0 * load / (stretch * (stretch * stretch - 1.0))
}

/// A load in gf/cm (the unit of FAST and KES) as N/m.
pub fn gf_per_cm(load: f64) -> f64 {
    load * STANDARD_GRAVITY * 1.0e-3 / 1.0e-2
}

/// The stitched pattern of a quilted fabric (v2 ticket 36): cells that puff between their seams.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Quilt {
    pub pattern: QuiltPattern,
    /// The distance between two seams, mm ([`QUILT_SIZE_RANGE`]).
    pub size: f64,
}

/// How a quilt is stitched: two sets of bias seams, two along the threads, or one set along the
/// weft (horizontal bands).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QuiltPattern {
    Diamonds,
    Squares,
    Channels,
}

/// The smallest and largest cell of a quilt, mm.
pub const QUILT_SIZE_RANGE: (f64, f64) = (20.0, 200.0);

/// The pattern of a quilted fabric until the person chooses one.
impl Default for Quilt {
    fn default() -> Self {
        Self {
            pattern: QuiltPattern::Diamonds,
            size: 60.0,
        }
    }
}

/// The preset whose fabrics have a [`Quilt`].
pub const QUILTED_PRESET: &str = "quilted";

impl Fabric {
    /// Its quilt: the chosen or the default one for a quilted fabric, `None` for another.
    pub fn quilting(&self) -> Option<Quilt> {
        (self.preset.as_deref() == Some(QUILTED_PRESET)).then(|| self.quilt.unwrap_or_default())
    }
}

/// One fabric of the project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fabric {
    pub id: FabricId,
    pub name: String,
    /// The key of the preset it was made from (`None`: made another way, ticket 26).
    #[serde(default)]
    pub preset: Option<String>,
    /// The color of the fabric in the 3D view, sRGB `#rrggbb` (lowercase).
    pub color: String,
    pub properties: FabricProperties,
    /// What the user measured to make it (ticket 26), as typed, with the date. An edit of the
    /// properties keeps them: they are the record of the measurement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measurements: Option<FabricMeasurements>,
    /// A quilted fabric's pattern, once the person has chosen one ([`Fabric::quilting`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quilt: Option<Quilt>,
}

/// One fabric as the inspector shows it. Wire format (camelCase):
/// `{ "id", "name", "preset", "color", "properties", "measurements", "pieces" }`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FabricSnapshot {
    pub id: FabricId,
    pub name: String,
    pub preset: Option<String>,
    pub color: String,
    pub properties: FabricProperties,
    /// The measurements it was made from (ticket 26), or `None`.
    pub measurements: Option<FabricMeasurements>,
    /// A quilted fabric's pattern (the default one until chosen), or `None`.
    pub quilt: Option<Quilt>,
    /// The pieces that have this fabric, in drawing order.
    pub pieces: Vec<PieceId>,
}

/// A color as `#rrggbb` in lowercase, if `text` is one (`#RGB` and `#RRGGBB`, any case).
pub fn parse_color(text: &str) -> Option<String> {
    let hex = text.trim().strip_prefix('#')?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let long = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect(),
        6 => hex.to_owned(),
        _ => return None,
    };
    Some(format!("#{}", long.to_ascii_lowercase()))
}

/// The sRGB components of a `#rrggbb` color, 0–255.
pub fn color_bytes(color: &str) -> Option<[u8; 3]> {
    let hex = parse_color(color)?;
    let byte = |i: usize| u8::from_str_radix(&hex[1 + 2 * i..3 + 2 * i], 16).ok();
    Some([byte(0)?, byte(1)?, byte(2)?])
}

impl Project {
    pub(crate) fn fabric(&self, id: FabricId) -> Option<&Fabric> {
        self.fabrics.iter().find(|f| f.id == id)
    }

    /// The fabric commands. Returns the label of the undo step, or `None` if nothing changed.
    pub(crate) fn apply_fabric(
        &mut self,
        command: Command,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::AddFabric {
                preset,
                name,
                pieces,
            } => self.add_fabric(&preset, &name, &pieces, ids).map(Some),
            Command::SetPieceFabric { pieces, fabric } => self.set_piece_fabric(&pieces, fabric),
            Command::EditFabric {
                fabric,
                name,
                color,
                properties,
            } => self.edit_fabric(fabric, &name, &color, properties),
            Command::DeleteFabric { fabric } => self.delete_fabric(fabric),
            Command::SetFabricQuilt { fabric, quilt } => self.set_fabric_quilt(fabric, quilt),
            Command::AddMeasuredFabric {
                name,
                measurements,
                thickness,
                friction,
                pieces,
            } => self
                .add_measured_fabric(&name, measurements, thickness, friction, &pieces, ids)
                .map(Some),
            other => unreachable!("not a fabric command: {other:?}"),
        }
    }

    fn add_fabric(
        &mut self,
        key: &str,
        name: &str,
        pieces: &[PieceId],
        ids: &mut IdSource,
    ) -> Result<&'static str, CommandError> {
        let preset = preset(key).ok_or_else(|| CommandError::PresetNotFound(key.to_owned()))?;
        let name = clean_name(name)?;
        let indices = pieces
            .iter()
            .map(|&id| self.index_of(id))
            .collect::<Result<Vec<_>, _>>()?;
        let fabric = Fabric {
            id: ids.fabric(),
            name: self.free_fabric_name(&name),
            preset: Some(preset.key.to_owned()),
            color: preset.color.to_owned(),
            properties: preset.properties(),
            measurements: None,
            quilt: None,
        };
        self.push_fabric(fabric, &indices);
        Ok("undo.addFabric")
    }

    /// Adds a fabric and puts it on the pieces at `indices`.
    pub(crate) fn push_fabric(&mut self, fabric: Fabric, indices: &[usize]) {
        let id = fabric.id;
        self.fabrics.push(fabric);
        for &index in indices {
            Arc::make_mut(&mut self.pieces[index]).set_fabric(Some(id));
        }
    }

    fn add_measured_fabric(
        &mut self,
        name: &str,
        measurements: FabricMeasurements,
        thickness: f64,
        friction: f64,
        pieces: &[PieceId],
        ids: &mut IdSource,
    ) -> Result<&'static str, CommandError> {
        let name = clean_name(name)?;
        let properties = measurements
            .properties(thickness, friction)
            .map_err(CommandError::MeasurementNotValid)?;
        properties.check()?;
        let fabric_type = measurements.fabric_type().expect("checked by properties()");
        let indices = pieces
            .iter()
            .map(|&id| self.index_of(id))
            .collect::<Result<Vec<_>, _>>()?;
        let fabric = Fabric {
            id: ids.fabric(),
            name: self.free_fabric_name(&name),
            preset: None,
            color: fabric_type.preset().color.to_owned(),
            properties,
            measurements: Some(measurements),
            quilt: None,
        };
        self.push_fabric(fabric, &indices);
        Ok("undo.addMeasuredFabric")
    }

    /// `name`, or "name 2", "name 3" … if a fabric has it.
    pub(crate) fn free_fabric_name(&self, name: &str) -> String {
        std::iter::once(name.to_owned())
            .chain((2..).map(|n| format!("{name} {n}")))
            .find(|candidate| self.fabrics.iter().all(|f| &f.name != candidate))
            .expect("a free name")
    }

    fn set_piece_fabric(
        &mut self,
        pieces: &[PieceId],
        fabric: Option<FabricId>,
    ) -> Result<Option<&'static str>, CommandError> {
        if let Some(id) = fabric
            && self.fabric(id).is_none()
        {
            return Err(CommandError::FabricNotFound(id));
        }
        let mut changed = false;
        for &piece in pieces {
            let index = self.index_of(piece)?;
            if self.pieces[index].fabric() != fabric {
                Arc::make_mut(&mut self.pieces[index]).set_fabric(fabric);
                changed = true;
            }
        }
        Ok(changed.then_some("undo.setFabric"))
    }

    fn edit_fabric(
        &mut self,
        id: FabricId,
        name: &str,
        color: &str,
        properties: FabricProperties,
    ) -> Result<Option<&'static str>, CommandError> {
        let index = self
            .fabrics
            .iter()
            .position(|f| f.id == id)
            .ok_or(CommandError::FabricNotFound(id))?;
        let name = clean_name(name)?;
        let color = parse_color(color).ok_or(CommandError::ColorNotValid)?;
        properties.check()?;
        let fabric = &mut self.fabrics[index];
        let label = if fabric.properties != properties {
            "undo.changeFabric"
        } else if fabric.color != color {
            "undo.changeFabricColor"
        } else if fabric.name != name {
            "undo.renameFabric"
        } else {
            return Ok(None);
        };
        fabric.name = name;
        fabric.color = color;
        fabric.properties = properties;
        Ok(Some(label))
    }

    fn set_fabric_quilt(
        &mut self,
        id: FabricId,
        quilt: Quilt,
    ) -> Result<Option<&'static str>, CommandError> {
        let fabric = self
            .fabrics
            .iter_mut()
            .find(|f| f.id == id)
            .ok_or(CommandError::FabricNotFound(id))?;
        let sizes = QUILT_SIZE_RANGE.0..=QUILT_SIZE_RANGE.1;
        let Some(now) = fabric.quilting().filter(|_| sizes.contains(&quilt.size)) else {
            return Err(CommandError::QuiltNotValid);
        };
        if now == quilt {
            return Ok(None);
        }
        fabric.quilt = Some(quilt);
        Ok(Some("undo.changeQuilt"))
    }

    fn delete_fabric(&mut self, id: FabricId) -> Result<Option<&'static str>, CommandError> {
        let before = self.fabrics.len();
        self.fabrics.retain(|f| f.id != id);
        if self.fabrics.len() == before {
            return Err(CommandError::FabricNotFound(id));
        }
        for piece in &mut self.pieces {
            if piece.fabric() == Some(id) {
                Arc::make_mut(piece).set_fabric(None);
            }
        }
        Ok(Some("undo.deleteFabric"))
    }

    pub(crate) fn fabric_snapshots(&self) -> Vec<FabricSnapshot> {
        self.fabrics
            .iter()
            .map(|fabric| FabricSnapshot {
                id: fabric.id,
                name: fabric.name.clone(),
                preset: fabric.preset.clone(),
                color: fabric.color.clone(),
                properties: fabric.properties,
                measurements: fabric.measurements.clone(),
                quilt: fabric.quilting(),
                pieces: self
                    .pieces
                    .iter()
                    .filter(|p| p.fabric() == Some(fabric.id))
                    .map(|p| p.id())
                    .collect(),
            })
            .collect()
    }

    /// Checks the fabrics of a project file and cleans their names and colors: valid values, and
    /// each piece's fabric is in the project. The IDs are checked with the others.
    pub(crate) fn check_fabrics(&mut self) -> Result<(), String> {
        for fabric in &mut self.fabrics {
            let id = fabric.id.0;
            fabric.name =
                clean_name(&fabric.name).map_err(|e| format!("fabric {id}: name: {e}"))?;
            fabric.color = parse_color(&fabric.color)
                .ok_or_else(|| format!("fabric {id}: the color is not valid"))?;
            if let Some(value) = fabric.properties.invalid() {
                return Err(format!("fabric {id}: the {} is not valid", value.key()));
            }
            if let Some(quilt) = fabric.quilt
                && !(QUILT_SIZE_RANGE.0..=QUILT_SIZE_RANGE.1).contains(&quilt.size)
            {
                return Err(format!("fabric {id}: the quilt's cell size is not valid"));
            }
            if let Some(measurements) = &fabric.measurements {
                measurements
                    .check_loaded()
                    .map_err(|e| format!("fabric {id}: measurements: {e}"))?;
            }
            if let Some(key) = &fabric.preset
                && preset(key).is_none()
            {
                // A preset that this version does not have: keep the fabric, drop the link.
                fabric.preset = None;
            }
        }
        for piece in &self.pieces {
            if let Some(id) = piece.fabric()
                && self.fabric(id).is_none()
            {
                return Err(format!(
                    "piece {}: fabric {} is not in the project",
                    piece.id().0,
                    id.0
                ));
            }
        }
        Ok(())
    }

    /// The IDs of the fabrics (for the unique ID check of a project file).
    pub(crate) fn fabric_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.fabrics.iter().map(|f| f.id.0)
    }
}

/// The properties and the color of a piece's fabric: its project fabric, or the default preset
/// with no color (`None`: the 3D view's cloth color).
pub fn piece_fabric<'a>(
    fabrics: impl IntoIterator<Item = &'a Fabric>,
    fabric: Option<FabricId>,
) -> (FabricProperties, Option<&'a str>) {
    fabric
        .and_then(|id| fabrics.into_iter().find(|f| f.id == id))
        .map_or_else(
            || {
                let preset = preset(DEFAULT_PRESET).expect("the default preset");
                (preset.properties(), None)
            },
            |f| (f.properties, Some(f.color.as_str())),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;
    use crate::{Engine, Snapshot};

    /// The rule of the mesh edge limit (tickets 38 and 45), and each piece's limit in the
    /// snapshot: its fabric's (ticket 63: the app's proposal and warning take it from there).
    #[test]
    fn each_piece_has_the_mesh_edge_limit_of_its_fabric() {
        // 11.768 µN·m at 150 g/m² is a bending length of 20 mm.
        let base = FabricProperties {
            bend_warp: 11.768,
            bend_weft: 11.768 / 8.0,
            density: 150.0,
            ..crate::preset(crate::DEFAULT_PRESET).unwrap().properties()
        };
        let limit = |bend_warp: f64, bend_weft: f64, density: f64| {
            FabricProperties {
                bend_warp,
                bend_weft,
                density,
                ..base
            }
            .mesh_edge_limit()
        };
        // 1.8 × the longer bending length, rounded, but 19 mm for 19.5–31 mm; at least 5 mm.
        assert_eq!(limit(11.768 * 0.9, 11.768 / 8.0, 150.0), 35.0);
        assert_eq!(base.mesh_edge_limit(), 19.0);
        assert_eq!(limit(11.768 * 8.0, 11.768 / 8.0, 150.0), 72.0);
        assert_eq!(limit(0.01, 0.01, 2000.0), 5.0);

        let (mut engine, pieces) = engine_with_pieces(2);
        engine
            .apply(Command::AddFabric {
                preset: "denim".into(),
                name: "Denim".into(),
                pieces: vec![pieces[1]],
            })
            .unwrap();
        let project = engine.snapshot().project.unwrap();
        let of = |key: &str| crate::preset(key).unwrap().properties().mesh_edge_limit();
        assert_eq!(project.pieces[0].mesh_edge_limit, of(crate::DEFAULT_PRESET));
        assert_eq!(project.pieces[1].mesh_edge_limit, of("denim"));
    }

    fn engine_with_pieces(count: usize) -> (Engine, Vec<PieceId>) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        for i in 0..count {
            let x = i as f64 * 200.0;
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
        let ids = engine.pieces().map(|p| p.id()).collect();
        (engine, ids)
    }

    fn fabrics(snapshot: &Snapshot) -> &[FabricSnapshot] {
        &snapshot.project.as_ref().unwrap().fabrics
    }

    fn piece_fabrics(snapshot: &Snapshot) -> Vec<Option<FabricId>> {
        let project = snapshot.project.as_ref().unwrap();
        project.pieces.iter().map(|p| p.fabric).collect()
    }

    #[test]
    fn the_stiffness_of_a_measured_point_gives_that_strain_under_the_solver_law() {
        let load = gf_per_cm(100.0);
        assert!((load - 98.0665).abs() < 1e-9);
        for strain in [0.01, 0.03, 0.05, 0.2] {
            let k = stretch_stiffness(load, strain);
            let stretch: f64 = 1.0 + strain;
            let tension = k * stretch * (stretch * stretch - 1.0) / 2.0;
            assert!((tension - load).abs() < 1e-9 * load);
            // Softer than the secant by about 1.5 × the strain.
            assert!(k < load / strain);
        }
    }

    #[test]
    fn colors_are_kept_as_lowercase_rrggbb() {
        assert_eq!(parse_color("#A1b2C3").as_deref(), Some("#a1b2c3"));
        assert_eq!(parse_color(" #fa0 ").as_deref(), Some("#ffaa00"));
        for bad in ["", "#", "a1b2c3", "#12345", "#1234567", "#ggg", "red"] {
            assert_eq!(parse_color(bad), None, "{bad}");
        }
        assert_eq!(color_bytes("#ff8000"), Some([255, 128, 0]));
    }

    #[test]
    fn add_fabric_copies_a_preset_onto_pieces_in_one_undo_step() {
        let (mut engine, ids) = engine_with_pieces(3);
        let key = PRESETS[0].key;
        let snapshot = engine
            .apply(Command::AddFabric {
                preset: key.into(),
                name: " Silk satin ".into(),
                pieces: ids[..2].to_vec(),
            })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.addFabric"));
        let list = fabrics(&snapshot);
        assert_eq!(list.len(), 1);
        let fabric = &list[0];
        assert_eq!(
            fabric.name, "Silk satin",
            "the name of the command, cleaned"
        );
        assert_eq!(fabric.preset.as_deref(), Some(key));
        assert_eq!(fabric.color, PRESETS[0].color);
        assert_eq!(fabric.properties, PRESETS[0].properties());
        assert_eq!(fabric.pieces, ids[..2]);
        assert_eq!(
            piece_fabrics(&snapshot),
            [Some(fabric.id), Some(fabric.id), None]
        );
        // A second copy of the same preset gets a free name.
        let snapshot = engine
            .apply(Command::AddFabric {
                preset: key.into(),
                name: "Silk satin".into(),
                pieces: vec![],
            })
            .unwrap();
        assert_eq!(fabrics(&snapshot)[1].name, "Silk satin 2");
        // Undo takes away the copy, then the first fabric and its pieces' links.
        engine.apply(Command::Undo).unwrap();
        let undone = engine.apply(Command::Undo).unwrap();
        assert!(fabrics(&undone).is_empty());
        assert_eq!(piece_fabrics(&undone), [None, None, None]);
        let redone = engine.apply(Command::Redo).unwrap();
        assert_eq!(piece_fabrics(&redone)[0], Some(fabric.id), "the same ID");
    }

    #[test]
    fn fabric_commands_refuse_what_is_not_there_or_not_valid() {
        let (mut engine, ids) = engine_with_pieces(1);
        let before = engine.snapshot();
        assert_eq!(
            engine.apply(Command::AddFabric {
                preset: "tweed".into(),
                name: "Cotton poplin".into(),
                pieces: ids.clone()
            }),
            Err(CommandError::PresetNotFound("tweed".into()))
        );
        assert_eq!(
            engine.apply(Command::AddFabric {
                preset: PRESETS[0].key.into(),
                name: "Cotton poplin".into(),
                pieces: vec![PieceId(999)]
            }),
            Err(CommandError::PieceNotFound(PieceId(999)))
        );
        assert_eq!(
            engine.apply(Command::AddFabric {
                preset: PRESETS[0].key.into(),
                name: " ".into(),
                pieces: vec![]
            }),
            Err(CommandError::EmptyName)
        );
        assert_eq!(
            engine.apply(Command::SetPieceFabric {
                pieces: ids.clone(),
                fabric: Some(FabricId(999))
            }),
            Err(CommandError::FabricNotFound(FabricId(999)))
        );
        assert_eq!(engine.snapshot(), before);

        let snapshot = engine
            .apply(Command::AddFabric {
                preset: PRESETS[0].key.into(),
                name: "Cotton poplin".into(),
                pieces: ids.clone(),
            })
            .unwrap();
        let fabric = fabrics(&snapshot)[0].clone();
        let edit = |name: &str, color: &str, properties: FabricProperties| Command::EditFabric {
            fabric: fabric.id,
            name: name.into(),
            color: color.into(),
            properties,
        };
        assert_eq!(
            engine.apply(edit("  ", &fabric.color, fabric.properties)),
            Err(CommandError::EmptyName)
        );
        assert_eq!(
            engine.apply(edit("Shirt", "blue", fabric.properties)),
            Err(CommandError::ColorNotValid)
        );
        for broken in [
            FabricProperties {
                stretch_warp: 0.0,
                ..fabric.properties
            },
            FabricProperties {
                bend_weft: f64::NAN,
                ..fabric.properties
            },
            FabricProperties {
                density: 5000.0,
                ..fabric.properties
            },
        ] {
            assert!(matches!(
                engine.apply(edit("Shirt", &fabric.color, broken)),
                Err(CommandError::FabricValueNotValid(_))
            ));
        }
        let message = CommandError::FabricValueNotValid(FabricValue::Weight).to_string();
        assert_eq!(
            message,
            "error.fabricValueNotValid { max: 2000, min: 10, unit: \" g/m²\", value: fabricValue.weight }"
        );
        // Friction has no unit.
        let friction = CommandError::FabricValueNotValid(FabricValue::Friction).message();
        assert_eq!(
            friction.values["unit"],
            crate::message::Value::Text(String::new())
        );
    }

    #[test]
    fn edit_fabric_is_one_undo_step_with_a_label_for_what_changed() {
        let (mut engine, ids) = engine_with_pieces(1);
        let snapshot = engine
            .apply(Command::AddFabric {
                preset: PRESETS[0].key.into(),
                name: "Cotton poplin".into(),
                pieces: ids,
            })
            .unwrap();
        let fabric = fabrics(&snapshot)[0].clone();
        let edit = |name: &str, color: &str, properties: FabricProperties| Command::EditFabric {
            fabric: fabric.id,
            name: name.into(),
            color: color.into(),
            properties,
        };
        let same = engine
            .apply(edit(
                &fabric.name,
                &fabric.color.to_uppercase(),
                fabric.properties,
            ))
            .unwrap();
        assert_eq!(same.revision, snapshot.revision, "no change, no step");
        let heavier = FabricProperties {
            density: 300.0,
            ..fabric.properties
        };
        for (command, label) in [
            (
                edit(&fabric.name, "#112233", fabric.properties),
                "undo.changeFabricColor",
            ),
            (
                edit(" Shirt ", "#112233", fabric.properties),
                "undo.renameFabric",
            ),
            (edit("Shirt", "#112233", heavier), "undo.changeFabric"),
        ] {
            let snapshot = engine.apply(command).unwrap();
            assert_eq!(snapshot.undo.as_deref(), Some(label));
        }
        let after = fabrics(&engine.snapshot())[0].clone();
        assert_eq!(
            (after.name.as_str(), after.color.as_str(), after.properties),
            ("Shirt", "#112233", heavier)
        );
        for _ in 0..3 {
            engine.apply(Command::Undo).unwrap();
        }
        assert_eq!(fabrics(&engine.snapshot())[0], fabric);
    }

    #[test]
    fn set_piece_fabric_and_delete_fabric() {
        let (mut engine, ids) = engine_with_pieces(2);
        let snapshot = engine
            .apply(Command::AddFabric {
                preset: PRESETS[0].key.into(),
                name: "Cotton poplin".into(),
                pieces: vec![ids[0]],
            })
            .unwrap();
        let id = fabrics(&snapshot)[0].id;
        let snapshot = engine
            .apply(Command::SetPieceFabric {
                pieces: ids.clone(),
                fabric: Some(id),
            })
            .unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.setFabric"));
        assert_eq!(piece_fabrics(&snapshot), [Some(id), Some(id)]);
        assert_eq!(fabrics(&snapshot)[0].pieces, ids);
        // The same again: no step.
        let same = engine
            .apply(Command::SetPieceFabric {
                pieces: ids.clone(),
                fabric: Some(id),
            })
            .unwrap();
        assert_eq!(same.revision, snapshot.revision);
        // The default fabric.
        let snapshot = engine
            .apply(Command::SetPieceFabric {
                pieces: vec![ids[1]],
                fabric: None,
            })
            .unwrap();
        assert_eq!(piece_fabrics(&snapshot), [Some(id), None]);
        // Delete: the pieces get the default fabric; undo gives both back.
        let snapshot = engine.apply(Command::DeleteFabric { fabric: id }).unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.deleteFabric"));
        assert!(fabrics(&snapshot).is_empty());
        assert_eq!(piece_fabrics(&snapshot), [None, None]);
        assert_eq!(
            engine.apply(Command::DeleteFabric { fabric: id }),
            Err(CommandError::FabricNotFound(id))
        );
        let undone = engine.apply(Command::Undo).unwrap();
        assert_eq!(piece_fabrics(&undone), [Some(id), None]);
    }

    /// A version 8 file (ticket 18): two fabrics, one from a preset; the first piece has the
    /// second fabric, the second piece the default fabric. Keep this test.
    const VERSION_8: &str = r##"{
  "format": "toile",
  "version": 8,
  "nextId": 12,
  "project": {
    "name": "Shirt",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 200.0, "y": 0.0 },
          "4": { "x": 200.0, "y": 300.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } }
        ],
        "meshEdgeLength": 20.0,
        "placement": null,
        "fabric": 11
      },
      {
        "id": 5,
        "name": "Back",
        "points": {
          "6": { "x": 300.0, "y": 0.0 },
          "7": { "x": 500.0, "y": 0.0 },
          "8": { "x": 500.0, "y": 300.0 }
        },
        "outline": [
          { "start": 6, "curve": { "type": "line" } },
          { "start": 7, "curve": { "type": "line" } },
          { "start": 8, "curve": { "type": "line" } }
        ],
        "meshEdgeLength": 20.0,
        "placement": null
      }
    ],
    "fabrics": [
      {
        "id": 9,
        "name": "Shirting",
        "preset": "cotton-poplin",
        "color": "#F3F1EA",
        "properties": { "stretchWarp": 2900.0, "stretchWeft": 1700.0, "shear": 40.0, "bendWarp": 8.0, "bendWeft": 5.0, "density": 120.0, "thickness": 0.25, "friction": 0.3 }
      },
      {
        "id": 11,
        "name": "Heavy twill",
        "preset": null,
        "color": "#34425e",
        "properties": { "stretchWarp": 5000.0, "stretchWeft": 3000.0, "shear": 80.0, "bendWarp": 60.0, "bendWeft": 40.0, "density": 400.0, "thickness": 0.9, "friction": 0.3 }
      }
    ]
  }
}"##;

    #[test]
    fn the_version_8_file_opens_with_its_fabrics() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_8.as_bytes()).unwrap();
        let list = fabrics(&snapshot);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].color, "#f3f1ea", "kept in lowercase");
        assert_eq!(list[0].preset.as_deref(), Some("cotton-poplin"));
        assert_eq!(list[0].pieces, []);
        assert_eq!(list[1].pieces, [PieceId(1)]);
        assert_eq!(list[1].properties.density, 400.0);
        assert_eq!(piece_fabrics(&snapshot), [Some(FabricId(11)), None]);
        // A save and load keep them; only a piece with a fabric writes it.
        let bytes = engine.save().unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert_eq!(text.matches("\"fabric\":").count(), 1);
        let mut again = Engine::new();
        assert_eq!(again.load(&bytes).unwrap().project, snapshot.project);
        // New IDs continue after the fabric IDs.
        let snapshot = engine
            .apply(Command::AddFabric {
                preset: DEFAULT_PRESET.into(),
                name: "Cotton poplin".into(),
                pieces: vec![],
            })
            .unwrap();
        // (12 is the detached design of the older file, v2 ticket 01.)
        assert_eq!(fabrics(&snapshot)[2].id, FabricId(13));
    }

    #[test]
    fn older_files_have_no_fabrics() {
        let old = VERSION_8
            .replace("\"version\": 8", "\"version\": 6")
            .replace(",\n        \"fabric\": 11", "");
        // Cut the fabrics list, the last field of the project.
        let start = old.find(",\n    \"fabrics\"").unwrap();
        let old = format!("{}\n  }}\n}}", &old[..start]);
        assert!(!old.contains("fabric"), "{old}");
        let mut engine = Engine::new();
        let snapshot = engine.load(old.as_bytes()).unwrap();
        assert!(fabrics(&snapshot).is_empty());
        assert_eq!(piece_fabrics(&snapshot), [None, None]);
    }

    #[test]
    fn damaged_fabrics_give_an_error() {
        let damaged = [
            // A piece's fabric that is not in the project.
            VERSION_8.replace("\"fabric\": 11", "\"fabric\": 10"),
            // Two things with one ID.
            VERSION_8.replace("\"id\": 9,", "\"id\": 5,"),
            VERSION_8.replace("\"color\": \"#34425e\"", "\"color\": \"navy\""),
            VERSION_8.replace("\"density\": 400.0", "\"density\": -1.0"),
            VERSION_8.replace("\"bendWarp\": 60.0", "\"bendWarp\": 0.0"),
            VERSION_8.replace("\"name\": \"Heavy twill\"", "\"name\": \" \""),
            VERSION_8.replace(
                ", \"friction\": 0.3 }\n      }\n    ]",
                " }\n      }\n    ]",
            ),
        ];
        for text in damaged {
            assert_ne!(text, VERSION_8);
            assert!(
                matches!(
                    Engine::new().load(text.as_bytes()),
                    Err(crate::LoadError::Damaged(_))
                ),
                "{text}"
            );
        }
        // A preset that this version does not know: the fabric stays, without the link.
        let unknown = VERSION_8.replace("\"preset\": \"cotton-poplin\"", "\"preset\": \"tweed\"");
        let snapshot = Engine::new().load(unknown.as_bytes()).unwrap();
        assert_eq!(fabrics(&snapshot)[0].preset, None);
    }

    #[test]
    fn a_piece_without_a_fabric_has_the_default_preset_and_no_color() {
        let (properties, color) = piece_fabric(&[], None);
        assert_eq!(properties, preset(DEFAULT_PRESET).unwrap().properties());
        assert_eq!(color, None);
        let fabric = Fabric {
            id: FabricId(4),
            name: "Twill".into(),
            preset: None,
            color: "#334455".into(),
            properties: FabricProperties {
                density: 250.0,
                ..properties
            },
            measurements: None,
            quilt: None,
        };
        let (properties, color) = piece_fabric([&fabric], Some(FabricId(4)));
        assert_eq!(properties.density, 250.0);
        assert_eq!(color, Some("#334455"));
    }

    /// A quilted fabric has a pattern of stitched cells that the person chooses (v2 ticket 36):
    /// diamonds of 60 mm until then; a change is one undo step; no other fabric has one.
    #[test]
    fn a_quilt_has_a_pattern_and_a_size() {
        let (mut engine, ids) = engine_with_pieces(1);
        let add = |key: &str| Command::AddFabric {
            preset: key.into(),
            name: key.into(),
            pieces: ids.clone(),
        };
        let poplin = fabrics(&engine.apply(add("cotton-poplin")).unwrap())[0].clone();
        assert_eq!(poplin.quilt, None);
        let id = fabrics(&engine.apply(add("quilted")).unwrap())[1].id;
        assert_eq!(
            fabrics(&engine.snapshot())[1].quilt,
            Some(Quilt {
                pattern: QuiltPattern::Diamonds,
                size: 60.0
            })
        );
        let channels = Quilt {
            pattern: QuiltPattern::Channels,
            size: 45.0,
        };
        let set = |fabric, quilt| Command::SetFabricQuilt { fabric, quilt };
        let snapshot = engine.apply(set(id, channels)).unwrap();
        assert_eq!(fabrics(&snapshot)[1].quilt, Some(channels));
        assert_eq!(snapshot.undo.as_deref(), Some("undo.changeQuilt"));
        // The same again is no undo step, and undo brings the diamonds back.
        engine.apply(set(id, channels)).unwrap();
        let undone = engine.apply(Command::Undo).unwrap();
        assert_eq!(
            fabrics(&undone)[1].quilt.unwrap().pattern,
            QuiltPattern::Diamonds
        );
        for size in [5.0, 500.0, f64::NAN] {
            assert_eq!(
                engine.apply(set(id, Quilt { size, ..channels })),
                Err(CommandError::QuiltNotValid)
            );
        }
        assert_eq!(
            engine.apply(set(poplin.id, channels)),
            Err(CommandError::QuiltNotValid)
        );
        // It is saved and read again.
        engine.apply(set(id, channels)).unwrap();
        let bytes = engine.save().unwrap();
        let mut read = Engine::new();
        read.load(&bytes).unwrap();
        assert_eq!(fabrics(&read.snapshot())[1].quilt, Some(channels));
        // A file with a cell size that no one can choose does not open.
        let text = String::from_utf8(bytes).unwrap();
        for size in ["-5000.0", "5.0", "500.0"] {
            let damaged = text.replace("\"size\": 45.0", &format!("\"size\": {size}"));
            assert_ne!(damaged, text, "{text}");
            assert!(Engine::new().load(damaged.as_bytes()).is_err(), "{size}");
        }
    }

    /// A version 24 file (v2 ticket 36): a quilted fabric with its own cells.
    const VERSION_24: &str = r##"{
  "format": "toile",
  "version": 24,
  "nextId": 7,
  "project": {
    "name": "Quilt",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 200.0, "y": 0.0 },
          "4": { "x": 200.0, "y": 300.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } }
        ],
        "fabric": 6
      }
    ],
    "fabrics": [
      {
        "id": 6,
        "name": "Quilted",
        "preset": "quilted",
        "color": "#35495e",
        "properties": {
          "stretchWarp": 4760.0,
          "stretchWeft": 3127.0,
          "shear": 168.6,
          "bendWarp": 188.9,
          "bendWeft": 188.9,
          "density": 260.0,
          "thickness": 8.0,
          "friction": 0.35
        },
        "quilt": { "pattern": "squares", "size": 90.0 }
      }
    ]
  }
}"##;

    #[test]
    fn the_version_24_file_opens_with_its_quilt() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_24.as_bytes()).unwrap();
        assert_eq!(
            fabrics(&snapshot)[0].quilt,
            Some(Quilt {
                pattern: QuiltPattern::Squares,
                size: 90.0
            })
        );
    }

    /// A version 27 file (v2 ticket 37): a knit that gets stiffer past 45 % of stretch.
    const VERSION_27: &str = r##"{
  "format": "toile",
  "version": 27,
  "nextId": 7,
  "project": {
    "name": "Quilt",
    "pieces": [
      {
        "id": 1,
        "name": "Front",
        "points": {
          "2": { "x": 0.0, "y": 0.0 },
          "3": { "x": 200.0, "y": 0.0 },
          "4": { "x": 200.0, "y": 300.0 }
        },
        "outline": [
          { "start": 2, "curve": { "type": "line" } },
          { "start": 3, "curve": { "type": "line" } },
          { "start": 4, "curve": { "type": "line" } }
        ],
        "fabric": 6
      }
    ],
    "fabrics": [
      {
        "id": 6,
        "name": "Quilted",
        "preset": "quilted",
        "color": "#35495e",
        "properties": {
          "stretchWarp": 4760.0,
          "stretchWeft": 3127.0,
          "shear": 168.6,
          "bendWarp": 188.9,
          "bendWeft": 188.9,
          "density": 260.0,
          "thickness": 8.0,
          "friction": 0.35,
          "stretchLimit": 45.0
        }
      }
    ]
  }
}"##;

    #[test]
    fn the_version_27_file_opens_with_its_stretch_limit() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_27.as_bytes()).unwrap();
        assert_eq!(fabrics(&snapshot)[0].properties.stretch_limit, 45.0);
        // A fabric without one is written as before.
        let none = crate::preset("cotton-poplin").unwrap().properties();
        assert!(
            !serde_json::to_string(&none)
                .unwrap()
                .contains("stretchLimit")
        );
        assert!(
            FabricProperties {
                stretch_limit: 3.0,
                ..none
            }
            .check()
            .is_err()
        );
    }
}
