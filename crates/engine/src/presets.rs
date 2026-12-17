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
        }
    }
}

/// The preset with this key.
pub fn preset(key: &str) -> Option<&'static FabricPreset> {
    PRESETS.iter().find(|p| p.key == key)
}

/// The library, in UI order (lightest first).
///
/// Data status: the hosts of the journals were blocked for the work on ticket 18, so only the
/// numbers that a search excerpt quotes come from a source. Each preset says which values are
/// measured and which are assumed; an assumed value is in the range that the named source or the
/// ticket notes give for that fabric type. Replace an assumed value when its table can be read.
pub const PRESETS: &[FabricPreset] = &[
    FabricPreset {
        key: "silk-satin",
        name: "Silk satin",
        color: "#e8dcc8",
        source: "Bending B 0.03 gf·cm²/cm: the typical value for a silk satin in the Misciano \
                 textile guide (a secondary source). Kim & Lee 2024, Fashion and Textiles 11:21 \
                 (30 silks for Hanbok, KES-FB): a virtual drape agrees with the real one when B \
                 < 0.089 gf·cm²/cm.",
        assumed: "Weight 19 momme (81.8 g/m²; 1 momme = 4.3056 g/m²), a usual satin weight. \
                  The same B in the warp and the weft. E100 2 % (warp) and 4 % (weft), shear \
                  20 N/m, thickness 0.15 mm, friction 0.2: not measured, typical of a light \
                  woven silk.",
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
    },
    FabricPreset {
        key: "cotton-poplin",
        name: "Cotton poplin",
        color: "#f3f1ea",
        source: "Range of published woven cotton shirting data in the notes of ticket 18: B \
                 0.02–0.12 gf·cm²/cm, E100 a few percent (no elastane).",
        assumed: "All values are assumed inside that range: B 0.08 (warp) and 0.05 (weft) \
                  gf·cm²/cm, E100 3 % and 5 % (the example values of the ticket), shear 40 N/m, \
                  weight 120 g/m², thickness 0.25 mm, friction 0.3. No table with all values of \
                  one poplin could be read.",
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
    FabricPreset {
        key: "cotton-jersey",
        name: "Cotton jersey",
        color: "#a7adb5",
        source: "Bending range of cotton knits in a patent excerpt (KES-FB2): B 0.002–0.050 \
                 gf·cm²/cm.",
        assumed: "B 0.02 (wales, the warp) and 0.01 (courses, the weft) gf·cm²/cm, inside that \
                  range. E100 8 % (wales) and 20 % (courses): a knit stretches much more than a \
                  woven, most across the courses. Shear 10 N/m, weight 150 g/m², thickness \
                  0.6 mm, friction 0.4: typical of a T-shirt single jersey, not measured.",
        weight: 150.0,
        bending: Bending::Kes {
            warp: 0.02,
            weft: 0.01,
        },
        stretch: Stretch::E100 {
            warp: 8.0,
            weft: 20.0,
        },
        shear: Shear::Fast(10.0),
        thickness: 0.6,
        friction: 0.4,
        drape: None,
    },
    FabricPreset {
        key: "wool-suiting",
        name: "Wool suiting",
        color: "#4a4f57",
        source: "FAST fingerprint of woven worsted fabrics (CSIRO FAST guidance, quoted in drape \
                 studies of outerwear fabrics): limp B < 5 µN·m, average 5–14 µN·m, stiff > 14 \
                 µN·m.",
        assumed: "B 10 (warp) and 8 (weft) µN·m, an average worsted. E100 2 % and 3 %, shear \
                  30 N/m, weight 250 g/m², thickness 0.5 mm, friction 0.35: typical of a \
                  worsted suiting, not measured.",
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
    },
    FabricPreset {
        key: "denim",
        name: "Denim",
        color: "#34425e",
        source: "Bending length (ASTM D1388-14): Akter et al. 2021, Heliyon 7 e08532, four 3/1 \
                 twill denims (cotton warp, core-spun weft with 2 % elastane): warp 3.8, 3.7, \
                 3.5, 3.52 cm (mean 3.63), weft 3.4, 3.5, 2.9, 3.0 cm (mean 3.20).",
        assumed: "Weight 340 g/m² (10 oz/yd², a mid-weight denim; the paper's weight could not be \
                  read), so B = W g c³ keeps the measured bending lengths. E100 1.5 % (warp) and \
                  4 % (weft), shear 120 N/m, thickness 0.9 mm, friction 0.4: typical of denim, \
                  not measured.",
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
    }
}
