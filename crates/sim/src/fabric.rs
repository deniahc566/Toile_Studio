//! A fabric in physical units (research notes 5.3), not a 0–99 scale: the fabric library
//! (ticket 18, `toile_engine::PRESETS`) and the inspector give a piece its
//! [`toile_engine::FabricProperties`]; [`Fabric::from`] converts them, and the solver reads them
//! through [`crate::ClothSetup`].

use toile_engine::{DEFAULT_PRESET, FabricProperties, preset};

/// The mechanical properties of a fabric. Warp and weft are the fabric's two thread directions;
/// on a piece they come from its grainline (`Piece::grainline().warp()` / `weft()`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fabric {
    /// Membrane stiffness along the weft and along the warp, N/m: the force per metre of width
    /// for a strain of 1 (Green strain, small-strain limit).
    pub stretch_weft: f32,
    pub stretch_warp: f32,
    /// In-plane shear stiffness, N/m (per unit of engineering shear strain).
    pub shear: f32,
    /// Bending stiffness for a curvature along the weft and along the warp, N·m (moment per metre
    /// of width per unit of curvature, 1/m). A fold line along the weft bends the warp threads:
    /// `bend_warp`.
    pub bend_weft: f32,
    pub bend_warp: f32,
    /// How much of the bending stiffness stays after the fabric folds (0–1). Not used by the
    /// first solver (linear bending); kept so the library has one place for it.
    pub buckling_ratio: f32,
    /// Areal density, g/m².
    pub density_gsm: f32,
    /// Thickness, mm (ticket 15: the collision offset).
    pub thickness_mm: f32,
    /// Coulomb friction coefficient against the avatar (ticket 15).
    pub friction: f32,
    /// The elongation (%) past which the cloth gets much stiffer (v2 ticket 37: a knit); 0: never.
    pub stretch_limit: f32,
}

impl Fabric {
    /// A mid-weight woven cotton (shirting, about 140 g/m²): the first solver default (ticket 13),
    /// not from a measurement; the lab tests of ticket 25 keep it as their test fabric. The
    /// default is now the default preset of the library ([`Fabric::default`]).
    ///
    /// Stretch: a 1 m wide strip stretches about 0.1 % under 1 N (woven cotton is 10³–10⁴ N/m;
    /// the warp is stiffer than the weft). Shear is much softer than stretch, as in every woven
    /// fabric. Bending lengths (cantilever, (B / w)^(1/3) with w = 140 g/m² × g) are about
    /// 2.4 cm along the warp and 2 cm along the weft.
    pub const COTTON: Fabric = Fabric {
        stretch_weft: 1000.0,
        stretch_warp: 1500.0,
        shear: 40.0,
        bend_weft: 1.1e-5,
        bend_warp: 1.9e-5,
        buckling_ratio: 0.5,
        density_gsm: 140.0,
        thickness_mm: 0.3,
        friction: 0.3,
        stretch_limit: 0.0,
    };

    /// How much of the bending stiffness stays after a fold: not measured by the library's
    /// sources and not used by the solver yet (ticket 27).
    pub const BUCKLING_RATIO: f32 = 0.5;

    /// Kilograms per square metre.
    pub fn density(&self) -> f32 {
        self.density_gsm * 1.0e-3
    }

    /// The preset of the fabric library with this key (`toile_engine::PRESETS`).
    pub fn preset(key: &str) -> Option<Fabric> {
        preset(key).map(|preset| Fabric::from(&preset.properties()))
    }
}

/// The library's units are the solver's, except bending: µN·m there, N·m here.
impl From<&FabricProperties> for Fabric {
    fn from(properties: &FabricProperties) -> Self {
        Fabric {
            stretch_weft: properties.stretch_weft as f32,
            stretch_warp: properties.stretch_warp as f32,
            shear: properties.shear as f32,
            bend_weft: (properties.bend_weft * 1.0e-6) as f32,
            bend_warp: (properties.bend_warp * 1.0e-6) as f32,
            buckling_ratio: Self::BUCKLING_RATIO,
            density_gsm: properties.density as f32,
            thickness_mm: properties.thickness as f32,
            friction: properties.friction as f32,
            stretch_limit: properties.stretch_limit as f32,
        }
    }
}

/// The fabric of a piece that has none: the default preset of the library.
impl Default for Fabric {
    fn default() -> Self {
        Fabric::preset(DEFAULT_PRESET).expect("the default preset is in the library")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_converts_to_solver_units() {
        let properties = toile_engine::preset("denim").unwrap().properties();
        let fabric = Fabric::from(&properties);
        assert_eq!(fabric.bend_warp, (properties.bend_warp * 1.0e-6) as f32);
        assert_eq!(fabric.density_gsm, 340.0);
        assert_eq!(Fabric::default(), Fabric::preset(DEFAULT_PRESET).unwrap());
        assert!(Fabric::preset("tweed").is_none());
    }
}
