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
//!   `G` (gf/(cm·degree)) × 56.19 = N/m per radian.
//! - Thickness, mm: as measured (KES-FB3 T0 or FAST-1 T2). Friction: not measured by these
//!   instruments; 0.3 for all (ticket 15 uses it).
//!
//! The README has the table of presets, sources and solver values; `crates/sim/tests/lab.rs`
//! runs every preset through the lab tests.

use crate::fabric::{FabricProperties, STANDARD_GRAVITY, gf_per_cm, stretch_stiffness};

/// The fabric of a piece that has none.
pub const DEFAULT_PRESET: &str = "cotton-poplin";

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
}

/// One fabric of the library.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FabricPreset {
    /// A stable key (saved in a project fabric).
    pub key: &'static str,
    /// For the UI: "Cotton poplin".
    pub name: &'static str,
    /// A typical color of the fabric in the 3D view, sRGB `#rrggbb` (product data, not a token).
    pub color: &'static str,
    /// The source of the numbers: the paper, its table and the fabric in it.
    pub source: &'static str,
    /// Which values the source does not give, and what the preset takes for them.
    pub assumed: &'static str,
    /// g/m².
    pub weight: f64,
    pub bending: Bending,
    pub stretch: Stretch,
    pub shear: Shear,
    /// mm.
    pub thickness: f64,
    pub friction: f64,
    /// The drape coefficient that the source measured (Cusick: a 30 cm circle on an 18 cm disc),
    /// %, if it gives one.
    pub drape: Option<f64>,
}

/// gf·cm²/cm in µN·m.
pub const KES_BENDING: f64 = STANDARD_GRAVITY * 1.0e-3 * 1.0e-2 * 1.0e6;
/// gf/(cm·degree) in N/m per radian.
pub const KES_SHEAR: f64 = STANDARD_GRAVITY * 1.0e-3 / 1.0e-2 * 180.0 / std::f64::consts::PI;

impl FabricPreset {
    /// The bending rigidity along the warp and the weft, µN·m.
    pub fn bending_rigidity(&self) -> (f64, f64) {
        match self.bending {
            Bending::Kes { warp, weft } => (warp * KES_BENDING, weft * KES_BENDING),
            Bending::Fast { warp, weft } => (warp, weft),
            Bending::Length { warp, weft } => {
                // B = W g c³: g/m² → kg/m², mm → m, N·m → µN·m.
                let b = |c: f64| self.weight * 1.0e-3 * STANDARD_GRAVITY * (c * 1.0e-3).powi(3);
                (b(warp) * 1.0e6, b(weft) * 1.0e6)
            }
        }
    }

    /// The measured strain (0–1) and its load (N/m), along the warp and the weft.
    pub fn stretch_points(&self) -> [(f64, f64); 2] {
        match self.stretch {
            Stretch::E100 { warp, weft } => {
                let load = gf_per_cm(100.0);
                [(warp / 100.0, load), (weft / 100.0, load)]
            }
            Stretch::Emt { warp, weft, load } => {
                [(warp / 100.0, gf_per_cm(load)), (weft / 100.0, gf_per_cm(load))]
            }
        }
    }

    /// The shear rigidity, N/m.
    pub fn shear_rigidity(&self) -> f64 {
        match self.shear {
            Shear::Fast(g) => g,
            Shear::Kes(g) => g * KES_SHEAR,
        }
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
        }
    }
}

/// The preset with this key.
pub fn preset(key: &str) -> Option<&'static FabricPreset> {
    PRESETS.iter().find(|p| p.key == key)
}

/// The library, in UI order (lightest first).
pub const PRESETS: &[FabricPreset] = &[
    // TODO(data): replace with published measurements.
    FabricPreset {
        key: "cotton-poplin",
        name: "Cotton poplin",
        color: "#f3f1ea",
        source: "TODO",
        assumed: "TODO",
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
    },
];

#[cfg(test)]
mod tests {
    use super::*;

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
    }

    #[test]
    fn every_preset_is_valid_and_has_a_source() {
        assert!(preset(DEFAULT_PRESET).is_some());
        let mut keys = std::collections::HashSet::new();
        for preset in PRESETS {
            assert!(keys.insert(preset.key), "{} twice", preset.key);
            assert!(!preset.source.is_empty() && !preset.name.is_empty());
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
            // The solver keeps a hinge's stiffness positive for a warp/weft bending ratio up to
            // 5.8 (`toile_sim` setup.rs, `bend_stiffness`).
            let ratio = properties.bend_warp / properties.bend_weft;
            assert!((1.0 / 5.8..5.8).contains(&ratio), "{}: {ratio}", preset.key);
        }
    }
}
