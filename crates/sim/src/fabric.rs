//! A fabric in physical units (research notes 5.3), not a 0–99 scale: the fabric library
//! (ticket 18) fills [`Fabric`] from its presets and the inspector, and the solver reads it
//! through [`crate::ClothSetup`].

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
}

impl Fabric {
    /// A mid-weight woven cotton (shirting, about 140 g/m²): the default until ticket 18.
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
    };

    /// Kilograms per square metre.
    pub fn density(&self) -> f32 {
        self.density_gsm * 1.0e-3
    }
}

impl Default for Fabric {
    fn default() -> Self {
        Self::COTTON
    }
}
