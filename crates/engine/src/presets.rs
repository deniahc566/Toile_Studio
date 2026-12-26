//! The fabric library (ticket 18): fabrics measured in a textile lab and published. Each preset
//! keeps the values as its source gives them (KES-F, FAST or a cantilever bending length) and
//! [`FabricPreset::properties`] converts them to the solver's units:
//!
//! - Weight W, g/m²: as measured. `w = W × g` is the weight per area, N/m².
//! - Bending: KES-FB2 `B` (gf·cm²/cm) × 98.0665 = µN·m; FAST-2 `B` is in µN·m; a bending length
//!   `c` (ASTM D1388, BS 3356, FAST-2) gives `B = w c³`.
//! - Stretch: a measured strain ε at a load T (FAST-3 E100 at 100 gf/cm = 98.07 N/m; KES-FB1 EMT
//!   at its maximum load, 500 gf/cm = 490.3 N/m for wovens) gives the solver's stiffness on the
//!   Green strain `k = 2T / (λ (λ² − 1))`, `λ = 1 + ε` ([`stretch_stiffness`]), so that the
//!   solver's strip stretches ε at T (the lab test of ticket 25). Not the secant `T / ε`.
//! - Shear: FAST `G` (N/m, from the bias extension: `G = 123 / EB5`) is the solver's shear; KES-FB1
//!   `G` (gf/(cm·degree)) × 56.19 = N/m per radian. A bias extension ε at a load T gives
//!   `G = T / (4 ε)` ([`Shear::Bias`]; at 5 gf/cm this is FAST's `123 / EB5`).
//! - Thickness, mm: as measured (KES-FB3 T0 or FAST-1 T2). Friction: not measured by these
//!   instruments; a typical value per fabric type (ticket 15 uses it).
//!
//! The README has the table of presets, sources and solver values; `crates/sim/tests/lab.rs`
//! runs every preset through the lab tests. A fabric that the user measures (ticket 26,
//! `measure.rs`) goes through the same conversions: [`Bending::rigidity`], [`stretch_stiffness`]
//! and [`Shear::rigidity`].

use crate::fabric::{FabricProperties, STANDARD_GRAVITY, gf_per_cm, stretch_stiffness};
use crate::measure::{FabricType, HEAVY_WOVEN, KNIT, LEATHER, LIGHT_WOVEN, MEDIUM_WOVEN, SUITING};

/// The fabric of a piece that has none.
pub const DEFAULT_PRESET: &str = "cotton-poplin";

/// The factors that fit three knits' bending to their measured drapes (ticket 64,
/// [`BendingFrom::FittedToDrape`]): × ticket 45's estimate from the knit range of US patent
/// 5,427,156.
const JERSEY_FIT: f64 = 3.25;
const PIQUE_FIT: f64 = 2.75;
const INTERLOCK_FIT: f64 = 2.0;
/// The other knits' bending is ticket 45's estimate × this: the geometric mean of the three fitted
/// factors, rounded (each fitted knit needed two to three times its estimate).
const KNIT_BENDING_FACTOR: f64 = 2.6;

/// A measured bending rigidity, as the source gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bending {
    /// KES-FB2 `B` along the warp and the weft (a curvature along that direction), gf·cm²/cm.
    Kes { warp: f64, weft: f64 },
    /// FAST-2 `B`, µN·m.
    Fast { warp: f64, weft: f64 },
    /// The cantilever bending length `c` (ASTM D1388, BS 3356, FAST-2 `C`), mm: half the overhang
    /// at which the strip's tip falls 41.5°.
    Length { warp: f64, weft: f64 },
}

/// A measured extension, as the source gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stretch {
    /// FAST-3 `E100`: the strain at 100 gf/cm, %.
    E100 { warp: f64, weft: f64 },
    /// KES-FB1 `EMT`: the strain at the maximum load `load` (gf/cm), %.
    Emt { warp: f64, weft: f64, load: f64 },
}

/// A measured shear rigidity, as the source gives it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shear {
    /// FAST `G` (`123 / EB5`), N/m.
    Fast(f64),
    /// KES-FB1 `G`, gf/(cm·degree).
    Kes(f64),
    /// The extension of a 45° bias strip, %, at a load, gf/cm (FAST-3 EB5: at 5 gf/cm).
    Bias { extension: f64, load: f64 },
}

impl Bending {
    /// The bending rigidity along the warp and the weft, µN·m, of a fabric of `weight` g/m² (a
    /// bending length needs the weight).
    pub fn rigidity(self, weight: f64) -> (f64, f64) {
        match self {
            Self::Kes { warp, weft } => (warp * KES_BENDING, weft * KES_BENDING),
            Self::Fast { warp, weft } => (warp, weft),
            Self::Length { warp, weft } => {
                // B = W g c³: g/m² → kg/m², mm → m, N·m → µN·m.
                let b = |c: f64| weight * 1.0e-3 * STANDARD_GRAVITY * (c * 1.0e-3).powi(3);
                (b(warp) * 1.0e6, b(weft) * 1.0e6)
            }
        }
    }
}

impl Shear {
    /// The shear rigidity, N/m.
    ///
    /// A bias extension: a tension `T` along the bias of a strip gives a shear stress `T / 2` on
    /// the warp and the weft, and, if the threads do not stretch, a shear strain `γ = 2 ε`. So
    /// `G = τ / γ = T / (4 ε)`; at 5 gf/cm (4.903 N/m) and ε = EB5 / 100 this is
    /// `122.6 / EB5`, FAST's `G = 123 / EB5`. The solver's shear is this `G` (energy
    /// `½ G γ²`, γ the engineering shear strain; the lab test of ticket 25).
    pub fn rigidity(self) -> f64 {
        match self {
            Self::Fast(g) => g,
            Self::Kes(g) => g * KES_SHEAR,
            Self::Bias { extension, load } => gf_per_cm(load) / (4.0 * extension / 100.0),
        }
    }
}

/// One fabric of the library.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FabricPreset {
    /// A stable key (saved in a project fabric). The app's catalogs have the texts of the preset
    /// (ticket 39): its name (`preset.<key>.name`: "Cotton poplin"), the source of the numbers
    /// (`preset.<key>.source`: the paper, its table and the fabric in it) and the values that the
    /// source does not give, with what the preset takes for them (`preset.<key>.assumed`). The
    /// README has the same table.
    pub key: &'static str,
    /// The type of the fabric ([`FABRIC_TYPES`](crate::measure::FABRIC_TYPES), ticket 45): the library shows the presets under
    /// its heading (`fabricTypeHeading.<key>` in the app's catalogs), in the types' order.
    pub family: FabricType,
    /// A typical color of the fabric in the 3D view, sRGB `#rrggbb` (product data, not a token).
    pub color: &'static str,
    /// g/m².
    pub weight: f64,
    pub bending: Bending,
    pub stretch: Stretch,
    pub shear: Shear,
    /// mm.
    pub thickness: f64,
    pub friction: f64,
    /// The drape coefficient that the source measured (Cusick: a 30 cm circle on an 18 cm disc),
    /// %, if it gives one: the median if it gives several values of one fabric (ticket 64: the
    /// cotton interlock's four stitch lengths). The lab checks it within 10 points only for a
    /// [`BendingFrom::Measured`] bending; for the others it prints the difference (ticket 45).
    pub drape: Option<f64>,
    /// Where the bending comes from.
    pub bending_from: BendingFrom,
}

/// Where the bending of a preset comes from. The knits have one rule for the family (ticket 64):
/// a knit with a measured drape coefficient is [`BendingFrom::FittedToDrape`], the others are
/// [`BendingFrom::Assumed`] with ticket 45's estimate × `KNIT_BENDING_FACTOR`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BendingFrom {
    /// Measured on this fabric (a KES or FAST `B`, a cantilever bending length): its measured
    /// drape coefficient is an independent check of the values.
    Measured,
    /// Fitted to the measured drape coefficient (`drape`): the `B`, with the warp/weft ratio of
    /// the estimate it replaces, at which the preset drapes as measured on the lab's 5 mm mesh
    /// (`DRAPE_AT_5_MM` in `crates/sim/tests/lab.rs`), inside a published range of the fabric.
    /// Several measured values of one fabric: their median. So its drape checks nothing.
    FittedToDrape,
    /// A range, a typical value or an assumption (the catalogs' `preset.<key>.assumed` say
    /// which). A preset whose `B` was chosen with its measured drape known but not fitted to it
    /// (the silk organza) is assumed too.
    Assumed,
}

/// gf·cm²/cm in µN·m.
pub const KES_BENDING: f64 = STANDARD_GRAVITY * 1.0e-3 * 1.0e-2 * 1.0e6;
/// gf/(cm·degree) in N/m per radian.
pub const KES_SHEAR: f64 = STANDARD_GRAVITY * 1.0e-3 / 1.0e-2 * 180.0 / std::f64::consts::PI;

impl FabricPreset {
    /// The bending rigidity along the warp and the weft, µN·m.
    pub fn bending_rigidity(&self) -> (f64, f64) {
        self.bending.rigidity(self.weight)
    }

    /// The measured strain (0–1) and its load (N/m), along the warp and the weft.
    pub fn stretch_points(&self) -> [(f64, f64); 2] {
        match self.stretch {
            Stretch::E100 { warp, weft } => {
                let load = gf_per_cm(100.0);
                [(warp / 100.0, load), (weft / 100.0, load)]
            }
            Stretch::Emt { warp, weft, load } => [
                (warp / 100.0, gf_per_cm(load)),
                (weft / 100.0, gf_per_cm(load)),
            ],
        }
    }

    /// The shear rigidity, N/m.
    pub fn shear_rigidity(&self) -> f64 {
        self.shear.rigidity()
    }

    /// The preset in the solver's units (bending in µN·m).
    pub fn properties(&self) -> FabricProperties {
        let (bend_warp, bend_weft) = self.bending_rigidity();
        let [(warp, warp_load), (weft, weft_load)] = self.stretch_points();
        FabricProperties {
            stretch_warp: stretch_stiffness(warp_load, warp),
            stretch_weft: stretch_stiffness(weft_load, weft),
            shear: self.shear_rigidity(),
            bend_warp,
            bend_weft,
            density: self.weight,
            thickness: self.thickness,
            friction: self.friction,
            stretch_limit: STRETCH_LIMITS
                .iter()
                .find(|(key, _)| *key == self.key)
                .map_or(0.0, |&(_, limit)| limit),
        }
    }
}

/// The presets that get stiffer past a stretch (v2 ticket 37) and that elongation, %. Assumed:
/// no load–extension curve of these fabrics was read. A pattern maker's stretch classes call a
/// knit of 50 % elongation very stretchy and a swim knit of 60 % or more super stretchy; each
/// value is past the preset's own measured point (E100), so that its strip test does not change.
pub const STRETCH_LIMITS: &[(&str, f64)] = &[("swim-knit", 60.0), ("cotton-spandex-jersey", 50.0)];

/// The preset with this key.
pub fn preset(key: &str) -> Option<&'static FabricPreset> {
    PRESETS.iter().find(|p| p.key == key)
}

/// The library, in UI order: by type ([`FABRIC_TYPES`](crate::measure::FABRIC_TYPES)), lightest first in each.
///
/// Data status: the hosts of the journals were blocked for the work on tickets 18, 45 and 64, so
/// only the numbers that a search excerpt quotes come from a source. The texts of each preset in
/// the app's catalogs say which values are measured and which are assumed; an assumed value is in
/// the range that the named source, a trade guide or the neighbouring presets give for that fabric
/// type, and the catalogs name that range. Replace an assumed value when its table can be read.
pub const PRESETS: &[FabricPreset] = &[
    FabricPreset {
        key: "silk-organza",
        family: LIGHT_WOVEN,
        color: "#ece6d8",
        weight: 45.0,
        bending: Bending::Kes {
            warp: 0.12,
            weft: 0.1,
        },
        stretch: Stretch::E100 {
            warp: 2.0,
            weft: 3.0,
        },
        shear: Shear::Kes(0.8),
        thickness: 0.1,
        friction: 0.2,
        drape: Some(87.2),
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "polyester-chiffon",
        family: LIGHT_WOVEN,
        color: "#d9c3cc",
        weight: 50.0,
        bending: Bending::Length {
            warp: 12.0,
            weft: 11.0,
        },
        stretch: Stretch::E100 {
            warp: 3.0,
            weft: 5.0,
        },
        shear: Shear::Kes(0.35),
        thickness: 0.12,
        friction: 0.25,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "cotton-voile",
        family: LIGHT_WOVEN,
        color: "#f5f2ec",
        weight: 70.0,
        bending: Bending::Kes {
            warp: 0.03,
            weft: 0.02,
        },
        stretch: Stretch::E100 {
            warp: 3.0,
            weft: 5.0,
        },
        shear: Shear::Kes(0.5),
        thickness: 0.15,
        friction: 0.3,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "polyester-taffeta",
        family: LIGHT_WOVEN,
        color: "#3d5a80",
        weight: 70.0,
        bending: Bending::Length {
            warp: 22.0,
            weft: 20.0,
        },
        stretch: Stretch::E100 {
            warp: 2.0,
            weft: 3.0,
        },
        shear: Shear::Kes(1.0),
        thickness: 0.12,
        friction: 0.2,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "polyester-georgette",
        family: LIGHT_WOVEN,
        color: "#7a2e3a",
        weight: 75.0,
        bending: Bending::Length {
            warp: 14.0,
            weft: 13.0,
        },
        stretch: Stretch::E100 {
            warp: 4.0,
            weft: 7.0,
        },
        shear: Shear::Kes(0.35),
        thickness: 0.2,
        friction: 0.3,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "silk-satin",
        family: LIGHT_WOVEN,
        color: "#e8dcc8",
        weight: 81.8,
        bending: Bending::Kes {
            warp: 0.03,
            weft: 0.03,
        },
        stretch: Stretch::E100 {
            warp: 2.0,
            weft: 4.0,
        },
        shear: Shear::Fast(20.0),
        thickness: 0.15,
        friction: 0.2,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "polyester-crepe",
        family: LIGHT_WOVEN,
        color: "#1f1f24",
        weight: 110.0,
        bending: Bending::Kes {
            warp: 0.03,
            weft: 0.025,
        },
        stretch: Stretch::E100 {
            warp: 5.0,
            weft: 8.0,
        },
        shear: Shear::Kes(0.35),
        thickness: 0.25,
        friction: 0.3,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "viscose-challis",
        family: LIGHT_WOVEN,
        color: "#c8553d",
        weight: 120.0,
        bending: Bending::Kes {
            warp: 0.025,
            weft: 0.02,
        },
        stretch: Stretch::E100 {
            warp: 4.0,
            weft: 6.0,
        },
        shear: Shear::Kes(0.35),
        thickness: 0.25,
        friction: 0.3,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "cotton-poplin",
        family: MEDIUM_WOVEN,
        color: "#f3f1ea",
        weight: 120.0,
        bending: Bending::Kes {
            warp: 0.08,
            weft: 0.05,
        },
        stretch: Stretch::E100 {
            warp: 3.0,
            weft: 5.0,
        },
        shear: Shear::Fast(40.0),
        thickness: 0.25,
        friction: 0.3,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "stretch-poplin",
        family: MEDIUM_WOVEN,
        color: "#e9e4da",
        weight: 125.0,
        bending: Bending::Kes {
            warp: 0.07,
            weft: 0.04,
        },
        stretch: Stretch::E100 {
            warp: 3.0,
            weft: 12.0,
        },
        shear: Shear::Kes(0.7),
        thickness: 0.27,
        friction: 0.3,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "cotton-oxford",
        family: MEDIUM_WOVEN,
        color: "#a9c4e0",
        weight: 140.0,
        bending: Bending::Kes {
            warp: 0.1,
            weft: 0.08,
        },
        stretch: Stretch::E100 {
            warp: 3.0,
            weft: 5.0,
        },
        shear: Shear::Kes(1.0),
        thickness: 0.32,
        friction: 0.35,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "linen",
        family: MEDIUM_WOVEN,
        color: "#d8cbb3",
        weight: 190.0,
        bending: Bending::Kes {
            warp: 0.25,
            weft: 0.2,
        },
        stretch: Stretch::E100 {
            warp: 2.0,
            weft: 3.0,
        },
        shear: Shear::Kes(0.5),
        thickness: 0.4,
        friction: 0.4,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "cotton-jersey",
        family: KNIT,
        color: "#a7adb5",
        weight: 150.0,
        bending: Bending::Kes {
            warp: 0.02 * JERSEY_FIT,
            weft: 0.01 * JERSEY_FIT,
        },
        stretch: Stretch::E100 {
            warp: 8.0,
            weft: 20.0,
        },
        shear: Shear::Fast(10.0),
        thickness: 0.6,
        friction: 0.4,
        drape: Some(41.0),
        bending_from: BendingFrom::FittedToDrape,
    },
    FabricPreset {
        key: "swim-knit",
        family: KNIT,
        color: "#1f6f78",
        weight: 190.0,
        bending: Bending::Kes {
            warp: 0.02 * KNIT_BENDING_FACTOR,
            weft: 0.015 * KNIT_BENDING_FACTOR,
        },
        stretch: Stretch::E100 {
            warp: 35.0,
            weft: 40.0,
        },
        shear: Shear::Kes(0.4),
        thickness: 0.55,
        friction: 0.4,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "cotton-spandex-jersey",
        family: KNIT,
        color: "#e8e8e6",
        weight: 200.0,
        bending: Bending::Kes {
            warp: 0.03 * KNIT_BENDING_FACTOR,
            weft: 0.015 * KNIT_BENDING_FACTOR,
        },
        stretch: Stretch::E100 {
            warp: 20.0,
            weft: 45.0,
        },
        shear: Shear::Kes(0.3),
        thickness: 0.7,
        friction: 0.45,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "cotton-pique",
        family: KNIT,
        color: "#1f3b63",
        weight: 200.0,
        bending: Bending::Kes {
            warp: 0.04 * PIQUE_FIT,
            weft: 0.02 * PIQUE_FIT,
        },
        stretch: Stretch::E100 {
            warp: 8.0,
            weft: 22.0,
        },
        shear: Shear::Kes(0.4),
        thickness: 0.85,
        friction: 0.45,
        drape: Some(46.8),
        bending_from: BendingFrom::FittedToDrape,
    },
    FabricPreset {
        key: "rib-knit",
        family: KNIT,
        color: "#c9c2b8",
        weight: 220.0,
        bending: Bending::Kes {
            warp: 0.02 * KNIT_BENDING_FACTOR,
            weft: 0.02 * KNIT_BENDING_FACTOR,
        },
        stretch: Stretch::E100 {
            warp: 15.0,
            weft: 50.0,
        },
        shear: Shear::Kes(0.3),
        thickness: 0.9,
        friction: 0.45,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "cotton-interlock",
        family: KNIT,
        color: "#f0d9da",
        weight: 220.0,
        bending: Bending::Kes {
            warp: 0.04 * INTERLOCK_FIT,
            weft: 0.025 * INTERLOCK_FIT,
        },
        stretch: Stretch::E100 {
            warp: 10.0,
            weft: 25.0,
        },
        shear: Shear::Kes(0.4),
        thickness: 0.9,
        friction: 0.4,
        drape: Some(40.5),
        bending_from: BendingFrom::FittedToDrape,
    },
    FabricPreset {
        key: "french-terry",
        family: KNIT,
        color: "#9aa3ad",
        weight: 260.0,
        bending: Bending::Kes {
            warp: 0.06 * KNIT_BENDING_FACTOR,
            weft: 0.04 * KNIT_BENDING_FACTOR,
        },
        stretch: Stretch::E100 {
            warp: 8.0,
            weft: 20.0,
        },
        shear: Shear::Kes(0.5),
        thickness: 1.2,
        friction: 0.5,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "fleece",
        family: KNIT,
        color: "#55606e",
        weight: 300.0,
        bending: Bending::Kes {
            warp: 0.08 * KNIT_BENDING_FACTOR,
            weft: 0.05 * KNIT_BENDING_FACTOR,
        },
        stretch: Stretch::E100 {
            warp: 8.0,
            weft: 20.0,
        },
        shear: Shear::Kes(0.5),
        thickness: 2.0,
        friction: 0.55,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "scuba",
        family: KNIT,
        color: "#d8554b",
        weight: 300.0,
        bending: Bending::Kes {
            warp: 0.15 * KNIT_BENDING_FACTOR,
            weft: 0.15 * KNIT_BENDING_FACTOR,
        },
        stretch: Stretch::E100 {
            warp: 15.0,
            weft: 20.0,
        },
        shear: Shear::Kes(0.8),
        thickness: 1.6,
        friction: 0.45,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "wool-crepe",
        family: SUITING,
        color: "#2b2b33",
        weight: 200.0,
        bending: Bending::Fast {
            warp: 6.0,
            weft: 5.0,
        },
        stretch: Stretch::E100 {
            warp: 4.0,
            weft: 6.0,
        },
        shear: Shear::Kes(0.4),
        thickness: 0.45,
        friction: 0.35,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "wool-suiting",
        family: SUITING,
        color: "#4a4f57",
        weight: 250.0,
        bending: Bending::Fast {
            warp: 10.0,
            weft: 8.0,
        },
        stretch: Stretch::E100 {
            warp: 2.0,
            weft: 3.0,
        },
        shear: Shear::Fast(30.0),
        thickness: 0.5,
        friction: 0.35,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "wool-flannel",
        family: SUITING,
        color: "#8c8c8c",
        weight: 280.0,
        bending: Bending::Fast {
            warp: 16.0,
            weft: 13.0,
        },
        stretch: Stretch::E100 {
            warp: 3.0,
            weft: 4.0,
        },
        shear: Shear::Kes(0.6),
        thickness: 1.0,
        friction: 0.45,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "wool-coating",
        family: SUITING,
        color: "#b08d63",
        weight: 450.0,
        bending: Bending::Length {
            warp: 30.0,
            weft: 27.0,
        },
        stretch: Stretch::E100 {
            warp: 2.0,
            weft: 3.0,
        },
        shear: Shear::Kes(1.0),
        thickness: 2.5,
        friction: 0.5,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "stretch-twill",
        family: HEAVY_WOVEN,
        color: "#6b6f5a",
        weight: 226.0,
        bending: Bending::Length {
            warp: 22.0,
            weft: 18.0,
        },
        stretch: Stretch::E100 {
            warp: 2.0,
            weft: 12.0,
        },
        shear: Shear::Kes(1.2),
        thickness: 0.55,
        friction: 0.4,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "cotton-twill",
        family: HEAVY_WOVEN,
        color: "#c3b091",
        weight: 250.0,
        bending: Bending::Length {
            warp: 26.0,
            weft: 22.0,
        },
        stretch: Stretch::E100 {
            warp: 2.0,
            weft: 4.0,
        },
        shear: Shear::Kes(1.5),
        thickness: 0.6,
        friction: 0.4,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "corduroy",
        family: HEAVY_WOVEN,
        color: "#7b4a2e",
        weight: 290.0,
        bending: Bending::Length {
            warp: 30.0,
            weft: 24.0,
        },
        stretch: Stretch::E100 {
            warp: 2.0,
            weft: 5.0,
        },
        shear: Shear::Kes(1.2),
        thickness: 1.3,
        friction: 0.5,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "velvet",
        family: HEAVY_WOVEN,
        color: "#5a1f2b",
        weight: 300.0,
        bending: Bending::Length {
            warp: 20.0,
            weft: 18.0,
        },
        stretch: Stretch::E100 {
            warp: 2.0,
            weft: 4.0,
        },
        shear: Shear::Kes(0.8),
        thickness: 1.2,
        friction: 0.5,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "denim",
        family: HEAVY_WOVEN,
        color: "#34425e",
        weight: 340.0,
        bending: Bending::Length {
            warp: 36.3,
            weft: 32.0,
        },
        stretch: Stretch::E100 {
            warp: 1.5,
            weft: 4.0,
        },
        shear: Shear::Fast(120.0),
        thickness: 0.9,
        friction: 0.4,
        drape: None,
        bending_from: BendingFrom::Measured,
    },
    FabricPreset {
        key: "canvas",
        family: HEAVY_WOVEN,
        color: "#5d6b4f",
        weight: 340.0,
        bending: Bending::Length {
            warp: 42.0,
            weft: 38.0,
        },
        stretch: Stretch::E100 {
            warp: 1.5,
            weft: 3.0,
        },
        shear: Shear::Kes(2.5),
        thickness: 0.8,
        friction: 0.45,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    // Thick materials (v2 ticket 36). The values that a source gives are thickness and weight
    // ranges (and a drape range for the leather), from search excerpts; the rest is assumed.
    FabricPreset {
        key: "quilted",
        family: LEATHER,
        color: "#35495e",
        weight: 260.0,
        bending: Bending::Length {
            warp: 42.0,
            weft: 42.0,
        },
        stretch: Stretch::E100 {
            warp: 2.0,
            weft: 3.0,
        },
        shear: Shear::Kes(3.0),
        thickness: 8.0,
        friction: 0.35,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "faux-leather",
        family: LEATHER,
        color: "#211f22",
        weight: 420.0,
        bending: Bending::Length {
            warp: 34.0,
            weft: 32.0,
        },
        stretch: Stretch::E100 {
            warp: 3.0,
            weft: 5.0,
        },
        shear: Shear::Fast(200.0),
        thickness: 1.0,
        friction: 0.45,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
    FabricPreset {
        key: "leather",
        family: LEATHER,
        color: "#6b3f26",
        weight: 450.0,
        bending: Bending::Length {
            warp: 34.0,
            weft: 34.0,
        },
        stretch: Stretch::E100 {
            warp: 3.0,
            weft: 4.0,
        },
        shear: Shear::Fast(250.0),
        thickness: 0.9,
        friction: 0.55,
        drape: None,
        bending_from: BendingFrom::Assumed,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::FABRIC_TYPES;

    #[test]
    fn unit_conversions() {
        // 1 gf·cm²/cm = 9.807e-5 N·m; 1 gf/(cm·degree) = 56.19 N/m per radian.
        assert!((KES_BENDING - 98.0665).abs() < 1e-9);
        assert!((KES_SHEAR - 56.188).abs() < 1e-3);
        // A bending length of 20 mm at 150 g/m²: B = 0.15 × 9.80665 × 0.02³ N·m = 11.77 µN·m, and
        // back to 20 mm.
        let preset = FabricPreset {
            bending: Bending::Length {
                warp: 20.0,
                weft: 10.0,
            },
            weight: 150.0,
            ..PRESETS[0]
        };
        let (warp, weft) = preset.bending_rigidity();
        assert!((warp - 11.768).abs() < 1e-3, "{warp}");
        assert!((weft - warp / 8.0).abs() < 1e-9);
        let (c_warp, c_weft) = preset.properties().bending_lengths();
        assert!((c_warp - 20.0).abs() < 1e-9 && (c_weft - 10.0).abs() < 1e-9);
        // A bias strip that stretches 3 % at 5 gf/cm: G = 4.903 N/m / (4 × 0.03) = 40.86 N/m,
        // FAST's 123 / EB5 = 41.0 N/m (FAST rounds 122.6 to 123).
        let g = Shear::Bias {
            extension: 3.0,
            load: 5.0,
        }
        .rigidity();
        assert!((g - 40.861).abs() < 1e-3, "{g}");
        assert!((g / (123.0 / 3.0) - 1.0).abs() < 0.004);
    }

    #[test]
    fn every_preset_is_valid() {
        assert!(preset(DEFAULT_PRESET).is_some());
        let mut keys = std::collections::HashSet::new();
        for preset in PRESETS {
            assert!(keys.insert(preset.key), "{} twice", preset.key);
            assert_eq!(
                crate::fabric::parse_color(preset.color).as_deref(),
                Some(preset.color),
                "{}",
                preset.key
            );
            let properties = preset.properties();
            properties
                .check()
                .unwrap_or_else(|e| panic!("{}: {e}", preset.key));
            // The solver's hinges follow a warp/weft bending ratio up to 9 and keep the geometric
            // mean beyond (`toile_sim::BEND_RATIO`, setup.rs `bend_stiffness`); a preset stays
            // within it.
            let ratio = properties.bend_warp / properties.bend_weft;
            assert!(
                (1.0 / 9.0..=9.0).contains(&ratio),
                "{}: {ratio}",
                preset.key
            );
        }
        // The UI order: the types in their order, lightest first in each; every type has a preset.
        let family = |p: &FabricPreset| FABRIC_TYPES.iter().position(|t| *t == p.family);
        for pair in PRESETS.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            assert!(
                family(a) < family(b) || (family(a) == family(b) && a.weight <= b.weight),
                "{} before {}",
                a.key,
                b.key
            );
        }
        for t in FABRIC_TYPES {
            assert!(PRESETS.iter().any(|p| p.family == *t), "{}", t.key);
        }
    }

    #[test]
    fn the_knit_factor_is_the_geometric_mean_of_the_fitted_ones() {
        // Ticket 64: the knits with no measured drape take the fitted knits' mean factor.
        let mean = (JERSEY_FIT * PIQUE_FIT * INTERLOCK_FIT).cbrt();
        assert!((mean - KNIT_BENDING_FACTOR).abs() < 0.05, "{mean}");
    }

    #[test]
    fn the_mesh_edge_limits_of_the_library() {
        // 1.8 × the longer bending length, but 19 mm for 19.5–31 mm. At the 20 mm default only
        // the presets of that band warn.
        let limit = |key: &str| preset(key).unwrap().properties().mesh_edge_limit();
        assert_eq!(limit("cotton-jersey"), 29.0);
        assert_eq!(limit("silk-satin"), 28.0);
        assert_eq!(limit("cotton-poplin"), 34.0);
        assert_eq!(limit("cotton-twill"), 19.0);
        assert_eq!(limit("denim"), 65.0);
        let warned: Vec<&str> = PRESETS
            .iter()
            .filter(|p| p.properties().mesh_edge_limit() < 20.0)
            .map(|p| p.key)
            .collect();
        assert_eq!(
            warned,
            [
                "silk-organza",
                "polyester-taffeta",
                "linen",
                "scuba",
                "wool-coating",
                "stretch-twill",
                "cotton-twill",
                "corduroy",
                "velvet",
            ]
        );
    }
}
