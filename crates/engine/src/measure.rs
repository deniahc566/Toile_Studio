//! Measure your own fabric (ticket 26): a fabric from what a person measures with a kitchen scale,
//! a ruler and a weight, in place of a lab instrument.
//!
//! - **Weight:** a 10 × 10 cm square weighs `m` g, so the areal density is `W = 100 m` g/m².
//! - **Bending** (the principle of ASTM D1388): a strip 2.5 cm wide slides over a table edge until
//!   its tip touches a line 41.5° below the edge. The overhang `l` is twice the bending length:
//!   `c = l / 2`, and `B = W g c³` ([`Bending::Length`], the conversion of the presets).
//! - **Stretch** (the principle of FAST-3): a strip 5 cm wide hangs from a clip, with two marks
//!   100 mm apart; a mass `M` on a clip at its bottom pulls with `T = M g / 5 cm` (500 g is
//!   100 gf/cm). The marks move to `L` mm: the strain is `ε = (L − 100) / 100` and the stiffness
//!   `k = 2T / (λ (λ² − 1))`, `λ = 1 + ε` ([`stretch_stiffness`], the solver's law).
//! - **Shear:** the same with a strip cut at 45° (the bias) and a light mass (25 g is 5 gf/cm):
//!   `G = T / (4 ε)` ([`Shear::Bias`]); at 5 gf/cm this is FAST's `G = 123 / EB5`.
//! - Thickness and friction are not measured: the fabric type ([`FABRIC_TYPES`]) gives the
//!   typical values of a library preset, and the person can change them.
//!
//! The fabric keeps what the person typed and the date ([`FabricMeasurements`], `Fabric::
//! measurements`, file version 9): the inspector shows them under the fabric's values.
//! [`Command::AddMeasuredFabric`](crate::Command::AddMeasuredFabric) adds the fabric; the engine
//! refuses a measurement that is missing, not valid, or that gives a value out of the range of
//! [`FabricProperties`].

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::fabric::{
    Direction, FabricProperties, FabricValue, gf_per_cm, preset, stretch_stiffness,
};
use crate::message::Message;
use crate::presets::{Bending, FabricPreset, Shear};

/// The size of the square for the weight, cm (a side).
pub const SQUARE_SIDE: f64 = 10.0;
/// The width of a bending strip, mm. The bending length does not change with the width.
pub const BENDING_STRIP_WIDTH: f64 = 25.0;
/// The angle of the line that the tip of a bending strip touches, degrees below the horizontal.
pub const BENDING_ANGLE: f64 = 41.5;
/// The width of a stretch strip, mm.
pub const STRETCH_STRIP_WIDTH: f64 = 50.0;
/// The distance between the two marks of a stretch strip without the mass, mm.
pub const MARK_DISTANCE: f64 = 100.0;
/// The mass for the warp and weft strips, g: 100 gf/cm on a 5 cm strip (FAST-3 E100).
pub const STRETCH_MASS: f64 = 500.0;
/// The mass for the bias strip, g: 5 gf/cm on a 5 cm strip (FAST-3 EB5).
pub const BIAS_MASS: f64 = 25.0;

/// A type of fabric: the typical thickness, friction and color of a measured fabric come from
/// the library preset of that type, and the library shows its presets under their type (ticket
/// 45: `fabricTypeHeading.<key>` in the app's catalogs is the short heading).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FabricType {
    /// A stable key (saved in the measurements). The app's catalogs have its name
    /// (`fabricType.<key>`: "Medium woven: shirting, poplin").
    pub key: &'static str,
    /// The key of the library preset with the typical values.
    pub preset: &'static str,
}

impl FabricType {
    /// The preset with the typical values.
    pub fn preset(&self) -> &'static FabricPreset {
        preset(self.preset).expect("a fabric type refers to a preset")
    }
}

/// The light wovens: silk, voile, lawn.
pub const LIGHT_WOVEN: FabricType = FabricType {
    key: "light-woven",
    preset: "silk-satin",
};
/// The medium wovens: shirting, poplin.
pub const MEDIUM_WOVEN: FabricType = FabricType {
    key: "medium-woven",
    preset: "cotton-poplin",
};
/// The knits: jersey, interlock.
pub const KNIT: FabricType = FabricType {
    key: "knit",
    preset: "cotton-jersey",
};
/// Suiting: wool, worsted.
pub const SUITING: FabricType = FabricType {
    key: "suiting",
    preset: "wool-suiting",
};
/// The heavy wovens: denim, canvas, twill.
pub const HEAVY_WOVEN: FabricType = FabricType {
    key: "heavy-woven",
    preset: "denim",
};

/// Leather, faux leather and padded cloth (v2 ticket 36).
pub const LEATHER: FabricType = FabricType {
    key: "leather",
    preset: "leather",
};

/// The fabric types, in UI order (lightest first). The library groups its presets by these too
/// (ticket 45, [`FabricPreset::family`]).
pub const FABRIC_TYPES: &[FabricType] = &[
    LIGHT_WOVEN,
    MEDIUM_WOVEN,
    KNIT,
    SUITING,
    HEAVY_WOVEN,
    LEATHER,
];

/// The fabric type with this key.
pub fn fabric_type(key: &str) -> Option<&'static FabricType> {
    FABRIC_TYPES.iter().find(|t| t.key == key)
}

/// One hanging test: a mass on a strip 5 cm wide and the distance between its marks under it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HangingTest {
    /// The mass that hangs from the strip, with its clip, g.
    pub mass: f64,
    /// The distance between the two marks with the mass on the strip, mm (100 without it).
    pub length: f64,
}

/// What a person measured, as typed (ticket 26). Wire and file format (camelCase): `{ "date":
/// "2026-12-16", "fabricType": "medium-woven", "square": 1.85, "overhangWarp": 50.0,
/// "overhangWeft": 44.0, "stretchWarp": { "mass": 500.0, "length": 102.5 }, "stretchWeft": {…},
/// "bias": {…} }`. A value of 0 is "not typed".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FabricMeasurements {
    /// The day of the measurement, `YYYY-MM-DD`.
    pub date: String,
    /// The key of the fabric type ([`FABRIC_TYPES`]).
    pub fabric_type: String,
    /// The weight of a 10 × 10 cm square, g.
    pub square: f64,
    /// The overhang of a 2.5 cm strip when its tip touches the 41.5° line, mm: a strip along the
    /// warp and a strip along the weft.
    pub overhang_warp: f64,
    pub overhang_weft: f64,
    /// The hanging tests of 5 cm strips along the warp, along the weft and on the 45° bias.
    pub stretch_warp: HangingTest,
    pub stretch_weft: HangingTest,
    pub bias: HangingTest,
}

/// One value that a person types (for an error message and the field that shows it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MeasurementField {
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
}

impl MeasurementField {
    /// The key of its name in a sentence for the user (ticket 39: the app has the text).
    pub fn key(self) -> &'static str {
        match self {
            Self::Date => "measure.field.date",
            Self::FabricType => "measure.field.fabricType",
            Self::Square => "measure.field.square",
            Self::OverhangWarp => "measure.field.overhangWarp",
            Self::OverhangWeft => "measure.field.overhangWeft",
            Self::StretchWarpMass => "measure.field.stretchWarpMass",
            Self::StretchWarpLength => "measure.field.stretchWarpLength",
            Self::StretchWeftMass => "measure.field.stretchWeftMass",
            Self::StretchWeftLength => "measure.field.stretchWeftLength",
            Self::BiasMass => "measure.field.biasMass",
            Self::BiasLength => "measure.field.biasLength",
        }
    }

    fn unit(self) -> &'static str {
        match self {
            Self::Square | Self::StretchWarpMass | Self::StretchWeftMass | Self::BiasMass => "g",
            Self::Date | Self::FabricType => "",
            _ => "mm",
        }
    }
}

/// The keys of the measurement messages and of the field names in them.
pub const KEYS: &[&str] = &[
    "measure.missing",
    "measure.notPositive",
    "measure.noStretch",
    "measure.dateNotValid",
    "measure.typeNotFound",
    "measure.outOfRange",
    "measure.field.date",
    "measure.field.fabricType",
    "measure.field.square",
    "measure.field.overhangWarp",
    "measure.field.overhangWeft",
    "measure.field.stretchWarpMass",
    "measure.field.stretchWarpLength",
    "measure.field.stretchWeftMass",
    "measure.field.stretchWeftLength",
    "measure.field.biasMass",
    "measure.field.biasLength",
];

/// What is wrong with one measurement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Problem {
    /// Not typed (0).
    Missing,
    /// Not a number more than 0.
    NotPositive,
    /// The distance between the marks is not more than 100 mm: the strip did not stretch.
    NoStretch,
    /// Not a date `YYYY-MM-DD`.
    DateNotValid,
    /// Not a key of [`FABRIC_TYPES`].
    TypeNotFound,
    /// The physical value that the measurement gives is out of its range (the value and what
    /// the engine found).
    OutOfRange {
        value: FabricValue,
        direction: Option<Direction>,
        found: f64,
    },
}

/// A measurement that is missing or not valid. [`MeasurementError::message`] is for the user.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeasurementError {
    pub field: MeasurementField,
    pub problem: Problem,
}

impl MeasurementError {
    /// The message for the user (ticket 39): what is wrong, then what to do.
    pub fn message(&self) -> Message {
        let field = self.field.key();
        match self.problem {
            Problem::Missing => Message::new("measure.missing").key("field", field),
            Problem::NotPositive => Message::new("measure.notPositive")
                .key("field", field)
                .text("unit", self.field.unit()),
            Problem::NoStretch => Message::new("measure.noStretch")
                .key("field", field)
                .number("distance", MARK_DISTANCE),
            Problem::DateNotValid => Message::new("measure.dateNotValid"),
            Problem::TypeNotFound => Message::new("measure.typeNotFound"),
            Problem::OutOfRange {
                value,
                direction,
                found,
            } => {
                let (min, max) = value.range();
                Message::new("measure.outOfRange")
                    .key("value", value.key_along(direction))
                    .number("found", significant(found))
                    .number("min", min)
                    .number("max", max)
                    .text("unit", value.unit())
                    .key("field", field)
            }
        }
    }
}

/// For logs: the key and the values ([`MeasurementError::message`]).
impl fmt::Display for MeasurementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.message().fmt(f)
    }
}

impl std::error::Error for MeasurementError {}

/// A number rounded to 3 significant digits, for a message.
fn significant(value: f64) -> f64 {
    if !value.is_finite() || value == 0.0 {
        return value;
    }
    let digits = (2 - value.abs().log10().floor() as i32).max(0);
    let scale = 10f64.powi(digits);
    (value * scale).round() / scale
}

/// The physical values that the measurements give, in the units of [`FabricProperties`]. A value
/// is `None` when a measurement that it needs is missing or not valid. `problems` lists each
/// measurement that is missing or not valid, in the order of the fields.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasuredValues {
    /// Areal density, g/m².
    pub density: Option<f64>,
    /// Bending length, mm (half the overhang).
    pub bending_length_warp: Option<f64>,
    pub bending_length_weft: Option<f64>,
    /// Bending rigidity, µN·m.
    pub bend_warp: Option<f64>,
    pub bend_weft: Option<f64>,
    /// The load of each hanging test, N/m, and its strain (0.03 for 3 %).
    pub load_warp: Option<f64>,
    pub load_weft: Option<f64>,
    pub load_bias: Option<f64>,
    pub strain_warp: Option<f64>,
    pub strain_weft: Option<f64>,
    pub strain_bias: Option<f64>,
    /// Stretch stiffness on the Green strain, N/m.
    pub stretch_warp: Option<f64>,
    pub stretch_weft: Option<f64>,
    /// Shear rigidity, N/m.
    pub shear: Option<f64>,
    #[serde(skip)]
    pub problems: Vec<MeasurementError>,
}

/// A typed value: `None` and a problem if it is missing (0) or not a number more than 0.
fn typed(value: f64, field: MeasurementField, problems: &mut Vec<MeasurementError>) -> Option<f64> {
    let problem = if value == 0.0 {
        Problem::Missing
    } else if value.is_finite() && value > 0.0 {
        return Some(value);
    } else {
        Problem::NotPositive
    };
    problems.push(MeasurementError { field, problem });
    None
}

/// A physical value and a problem for `field` if it is out of the range of `value`.
fn in_range(
    found: f64,
    value: FabricValue,
    direction: Option<Direction>,
    field: MeasurementField,
    problems: &mut Vec<MeasurementError>,
) -> f64 {
    let (min, max) = value.range();
    if !(found.is_finite() && min <= found && found <= max) {
        problems.push(MeasurementError {
            field,
            problem: Problem::OutOfRange {
                value,
                direction,
                found,
            },
        });
    }
    found
}

/// True for `YYYY-MM-DD` with a month 1–12 and a day 1–31.
fn is_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let number = |part: &str, len: usize| -> Option<u32> {
        (part.len() == len && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };
    match parts[..] {
        [year, month, day] => {
            number(year, 4).is_some()
                && number(month, 2).is_some_and(|m| (1..=12).contains(&m))
                && number(day, 2).is_some_and(|d| (1..=31).contains(&d))
        }
        _ => false,
    }
}

/// The strain and the load (N/m) of a hanging test, with the problems of its two fields.
fn hanging(
    test: HangingTest,
    fields: (MeasurementField, MeasurementField),
    problems: &mut Vec<MeasurementError>,
) -> (Option<f64>, Option<f64>) {
    // The mass on a 5 cm strip: M g / 5 cm is M / 5 gf/cm.
    let load =
        typed(test.mass, fields.0, problems).map(|m| gf_per_cm(m / (STRETCH_STRIP_WIDTH / 10.0)));
    let length = typed(test.length, fields.1, problems);
    let strain = length.and_then(|length| {
        if length > MARK_DISTANCE {
            Some((length - MARK_DISTANCE) / MARK_DISTANCE)
        } else {
            problems.push(MeasurementError {
                field: fields.1,
                problem: Problem::NoStretch,
            });
            None
        }
    });
    (load, strain)
}

impl FabricMeasurements {
    /// The fabric type, if the key is one.
    pub fn fabric_type(&self) -> Option<&'static FabricType> {
        fabric_type(&self.fabric_type)
    }

    /// The physical values and the problems. The conversions are the presets' ([`Bending`],
    /// [`stretch_stiffness`], [`Shear`]).
    pub fn values(&self) -> MeasuredValues {
        use MeasurementField::*;
        let mut problems = Vec::new();
        if !is_date(&self.date) {
            problems.push(MeasurementError {
                field: Date,
                problem: Problem::DateNotValid,
            });
        }
        if self.fabric_type().is_none() {
            problems.push(MeasurementError {
                field: FabricType,
                problem: Problem::TypeNotFound,
            });
        }

        // Weight: g per cm² × 10⁴ cm²/m² (a 10 cm square: 100 × its grams).
        let square_area = SQUARE_SIDE * SQUARE_SIDE;
        let density = typed(self.square, Square, &mut problems).map(|m| {
            in_range(
                m * 1.0e4 / square_area,
                FabricValue::Weight,
                None,
                Square,
                &mut problems,
            )
        });

        // Bending: c = l / 2, B = W g c³.
        let overhang_warp = typed(self.overhang_warp, OverhangWarp, &mut problems);
        let overhang_weft = typed(self.overhang_weft, OverhangWeft, &mut problems);
        let length = |overhang: Option<f64>| overhang.map(|l| l / 2.0);
        let (bending_length_warp, bending_length_weft) =
            (length(overhang_warp), length(overhang_weft));
        let bend = |c: Option<f64>, direction, field, problems: &mut Vec<MeasurementError>| {
            let (c, weight) = (c?, density?);
            let (b, _) = Bending::Length { warp: c, weft: c }.rigidity(weight);
            Some(in_range(
                b,
                FabricValue::Bending,
                Some(direction),
                field,
                problems,
            ))
        };
        let bend_warp = bend(
            bending_length_warp,
            Direction::Warp,
            OverhangWarp,
            &mut problems,
        );
        let bend_weft = bend(
            bending_length_weft,
            Direction::Weft,
            OverhangWeft,
            &mut problems,
        );

        // Stretch: k = 2T / (λ (λ² − 1)).
        let (load_warp, strain_warp) = hanging(
            self.stretch_warp,
            (StretchWarpMass, StretchWarpLength),
            &mut problems,
        );
        let (load_weft, strain_weft) = hanging(
            self.stretch_weft,
            (StretchWeftMass, StretchWeftLength),
            &mut problems,
        );
        let stiffness = |load: Option<f64>,
                         strain: Option<f64>,
                         direction,
                         field,
                         problems: &mut Vec<MeasurementError>| {
            Some(in_range(
                stretch_stiffness(load?, strain?),
                FabricValue::Stretch,
                Some(direction),
                field,
                problems,
            ))
        };
        let stretch_warp = stiffness(
            load_warp,
            strain_warp,
            Direction::Warp,
            StretchWarpLength,
            &mut problems,
        );
        let stretch_weft = stiffness(
            load_weft,
            strain_weft,
            Direction::Weft,
            StretchWeftLength,
            &mut problems,
        );

        // Shear: G = T / (4 ε).
        let (load_bias, strain_bias) = hanging(self.bias, (BiasMass, BiasLength), &mut problems);
        let shear = match (load_bias, strain_bias) {
            (Some(load), Some(strain)) => {
                let g = Shear::Bias {
                    extension: strain * 100.0,
                    load: load / gf_per_cm(1.0),
                }
                .rigidity();
                Some(in_range(
                    g,
                    FabricValue::Shear,
                    None,
                    BiasLength,
                    &mut problems,
                ))
            }
            _ => None,
        };

        MeasuredValues {
            density,
            bending_length_warp,
            bending_length_weft,
            bend_warp,
            bend_weft,
            load_warp,
            load_weft,
            load_bias,
            strain_warp,
            strain_weft,
            strain_bias,
            stretch_warp,
            stretch_weft,
            shear,
            problems,
        }
    }

    /// The fabric's properties, with the thickness and the friction that the person gives. The
    /// first problem if a measurement is missing or not valid; the thickness and the friction
    /// are checked with [`FabricProperties`].
    pub fn properties(
        &self,
        thickness: f64,
        friction: f64,
    ) -> Result<FabricProperties, MeasurementError> {
        let values = self.values();
        if let Some(&problem) = values.problems.first() {
            return Err(problem);
        }
        let value = |v: Option<f64>| v.expect("a value without a problem");
        Ok(FabricProperties {
            stretch_warp: value(values.stretch_warp),
            stretch_weft: value(values.stretch_weft),
            shear: value(values.shear),
            bend_warp: value(values.bend_warp),
            bend_weft: value(values.bend_weft),
            density: value(values.density),
            thickness,
            friction,
            stretch_limit: 0.0,
        })
    }

    /// The measured points of the stretch tests along the warp and the weft: the strain (0.03 for
    /// 3 %) and its load (N/m), as [`FabricPreset::stretch_points`] gives them. `None` if one is
    /// missing or not valid.
    pub fn stretch_points(&self) -> Option<[(f64, f64); 2]> {
        let values = self.values();
        Some([
            (values.strain_warp?, values.load_warp?),
            (values.strain_weft?, values.load_weft?),
        ])
    }

    /// Checks the measurements of a project file: a date, and numbers that are finite and not
    /// negative. They need not give a valid fabric (they are what the person typed).
    pub(crate) fn check_loaded(&self) -> Result<(), String> {
        if !is_date(&self.date) {
            return Err(format!("the date \"{}\" is not valid", self.date));
        }
        let numbers = [
            self.square,
            self.overhang_warp,
            self.overhang_weft,
            self.stretch_warp.mass,
            self.stretch_warp.length,
            self.stretch_weft.mass,
            self.stretch_weft.length,
            self.bias.mass,
            self.bias.length,
        ];
        if numbers.iter().all(|n| n.is_finite() && *n >= 0.0) {
            Ok(())
        } else {
            Err("a measurement is not a number of 0 or more".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fabric::{FabricSnapshot, STANDARD_GRAVITY};
    use crate::geometry::Point;
    use crate::{Command, CommandError, Engine, FabricId, PieceId, Snapshot};

    /// The worked example (also in `crates/sim/tests/lab.rs`): a medium linen.
    pub(crate) fn linen() -> FabricMeasurements {
        FabricMeasurements {
            date: "2026-12-16".into(),
            fabric_type: "medium-woven".into(),
            square: 1.85,
            overhang_warp: 50.0,
            overhang_weft: 44.0,
            stretch_warp: HangingTest {
                mass: 500.0,
                length: 102.5,
            },
            stretch_weft: HangingTest {
                mass: 500.0,
                length: 104.0,
            },
            bias: HangingTest {
                mass: 25.0,
                length: 102.0,
            },
        }
    }

    fn close(found: f64, expected: f64, tolerance: f64) {
        assert!(
            (found - expected).abs() <= tolerance,
            "{found} instead of {expected} (± {tolerance})"
        );
    }

    #[test]
    fn the_worked_example_gives_the_values_of_a_hand_calculation() {
        let values = linen().values();
        assert_eq!(values.problems, []);
        // Weight: 1.85 g on 0.01 m² = 185 g/m².
        close(values.density.unwrap(), 185.0, 1e-9);
        // Bending: c = 50 / 2 = 25 mm and 44 / 2 = 22 mm. w = 0.185 kg/m² × 9.80665 m/s² =
        // 1.81423 N/m². B = w c³ = 1.81423 × 0.025³ = 2.83473e-5 N·m = 28.347 µN·m, and
        // 1.81423 × 0.022³ = 1.93179e-5 N·m = 19.318 µN·m.
        close(values.bending_length_warp.unwrap(), 25.0, 1e-9);
        close(values.bending_length_weft.unwrap(), 22.0, 1e-9);
        close(values.bend_warp.unwrap(), 28.347, 1e-3);
        close(values.bend_weft.unwrap(), 19.318, 1e-3);
        // Stretch: 500 g on 5 cm = 100 gf/cm = 98.0665 N/m. Warp ε = 2.5 / 100 = 0.025, λ =
        // 1.025: k = 2 × 98.0665 / (1.025 × (1.050625 − 1)) = 196.133 / 0.0518906 = 3779.7 N/m.
        // Weft ε = 0.04, λ = 1.04: k = 196.133 / (1.04 × 0.0816) = 196.133 / 0.084864 =
        // 2311.2 N/m.
        close(values.load_warp.unwrap(), 98.0665, 1e-9);
        close(values.strain_warp.unwrap(), 0.025, 1e-12);
        close(values.strain_weft.unwrap(), 0.04, 1e-12);
        close(values.stretch_warp.unwrap(), 3779.7, 0.1);
        close(values.stretch_weft.unwrap(), 2311.2, 0.1);
        // Shear: 25 g on 5 cm = 5 gf/cm = 4.90333 N/m; EB5 = 2 %: G = 4.90333 / (4 × 0.02) =
        // 61.29 N/m (FAST: 123 / 2 = 61.5 N/m).
        close(values.load_bias.unwrap(), 4.90333, 1e-5);
        close(values.strain_bias.unwrap(), 0.02, 1e-12);
        close(values.shear.unwrap(), 61.29, 0.01);
        close(values.shear.unwrap(), 123.0 / 2.0, 0.3);

        // The fabric: thickness and friction of the type (medium woven: cotton poplin).
        let poplin = fabric_type("medium-woven").unwrap().preset();
        let properties = linen()
            .properties(poplin.thickness, poplin.friction)
            .unwrap();
        assert_eq!(properties.density, 185.0);
        assert_eq!(properties.thickness, 0.25);
        assert_eq!(properties.friction, 0.3);
        properties.check().unwrap();
        // The bending lengths of the properties are half the overhangs (the cantilever test).
        let (c_warp, c_weft) = properties.bending_lengths();
        close(c_warp, 25.0, 1e-9);
        close(c_weft, 22.0, 1e-9);
        // The weight per area from first principles, to check the units: 185 g/m² × g.
        close(
            properties.bend_warp,
            0.185 * STANDARD_GRAVITY * 0.025f64.powi(3) * 1e6,
            1e-9,
        );
    }

    #[test]
    fn missing_and_wrong_measurements_give_clear_errors() {
        let mut empty = linen();
        empty.square = 0.0;
        empty.overhang_weft = -3.0;
        empty.stretch_weft.length = 100.0;
        empty.bias.mass = f64::NAN;
        let values = empty.values();
        assert_eq!(values.density, None);
        assert_eq!(values.bend_warp, None, "the bending needs the weight");
        assert_eq!(values.bending_length_warp, Some(25.0));
        assert_eq!(values.stretch_weft, None);
        assert_eq!(values.shear, None);
        let messages: Vec<String> = values.problems.iter().map(|p| p.to_string()).collect();
        assert_eq!(
            messages,
            [
                "measure.missing { field: measure.field.square }",
                "measure.notPositive { field: measure.field.overhangWeft, unit: \"mm\" }",
                "measure.noStretch { distance: 100, field: measure.field.stretchWeftLength }",
                "measure.notPositive { field: measure.field.biasMass, unit: \"g\" }",
            ]
        );
        assert_eq!(empty.properties(0.25, 0.3), Err(values.problems[0]));

        let mut wrong = linen();
        wrong.date = "16/12/2026".into();
        wrong.fabric_type = "tweed".into();
        let messages: Vec<String> = wrong
            .values()
            .problems
            .iter()
            .map(|p| p.to_string())
            .collect();
        assert_eq!(messages, ["measure.dateNotValid", "measure.typeNotFound",]);
    }

    #[test]
    fn a_value_out_of_the_fabric_range_names_the_measurement() {
        // 25 g on a 10 cm square is 2500 g/m²: more than 2000.
        let mut heavy = linen();
        heavy.square = 25.0;
        let problems = heavy.values().problems;
        assert_eq!(problems[0].field, MeasurementField::Square);
        assert_eq!(
            problems[0].to_string(),
            "measure.outOfRange { field: measure.field.square, found: 2500, max: 2000, min: 10, \
             unit: \"g/m²\", value: fabricValue.weight }"
        );
        // A weft strip that stretches to 3 times its length under 500 g: k = 2 × 98.07 /
        // (3 × 8) = 8.17 N/m, less than 10.
        let mut loose = linen();
        loose.stretch_weft.length = 300.0;
        let problems = loose.values().problems;
        assert_eq!(problems.len(), 1);
        assert_eq!(
            problems[0].to_string(),
            "measure.outOfRange { field: measure.field.stretchWeftLength, found: 8.17, \
             max: 1000000, min: 10, unit: \"N/m\", value: fabricValue.stretch.weft }"
        );
        // A tiny overhang: B far below 0.01 µN·m.
        let mut limp = linen();
        limp.overhang_warp = 1.0;
        let problem = limp.values().problems[0];
        assert_eq!(problem.field, MeasurementField::OverhangWarp);
        assert!(matches!(
            problem.problem,
            Problem::OutOfRange {
                value: FabricValue::Bending,
                direction: Some(Direction::Warp),
                ..
            }
        ));
    }

    #[test]
    fn dates() {
        for good in ["2026-12-16", "1999-01-31"] {
            assert!(is_date(good), "{good}");
        }
        for bad in [
            "",
            "2026-13-01",
            "2026-00-10",
            "2026-1-01",
            "26-12-16",
            "2026-12-16T10",
        ] {
            assert!(!is_date(bad), "{bad}");
        }
    }

    #[test]
    fn every_fabric_type_has_a_preset() {
        let mut keys = std::collections::HashSet::new();
        for t in FABRIC_TYPES {
            assert!(keys.insert(t.key));
            assert_eq!(t.preset().key, t.preset);
        }
    }

    // ---- The command and the file -----------------------------------------------------------

    fn engine_with_a_piece() -> (Engine, PieceId) {
        let mut engine = Engine::new();
        engine
            .apply(Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        engine
            .apply(Command::AddPiece {
                points: vec![
                    Point::new(0.0, 0.0),
                    Point::new(100.0, 0.0),
                    Point::new(100.0, 50.0),
                ],
                name: "Piece".into(),
            })
            .unwrap();
        let id = engine.pieces().next().unwrap().id();
        (engine, id)
    }

    fn fabrics(snapshot: &Snapshot) -> &[FabricSnapshot] {
        &snapshot.project.as_ref().unwrap().fabrics
    }

    fn add(measurements: FabricMeasurements, pieces: Vec<PieceId>) -> Command {
        Command::AddMeasuredFabric {
            name: " Linen ".into(),
            measurements,
            thickness: 0.3,
            friction: 0.35,
            pieces,
        }
    }

    #[test]
    fn add_measured_fabric_keeps_the_measurements_in_one_undo_step() {
        let (mut engine, piece) = engine_with_a_piece();
        let snapshot = engine.apply(add(linen(), vec![piece])).unwrap();
        assert_eq!(snapshot.undo.as_deref(), Some("undo.addMeasuredFabric"));
        let fabric = &fabrics(&snapshot)[0];
        assert_eq!(fabric.name, "Linen");
        assert_eq!(fabric.preset, None);
        // The color of the type's preset.
        assert_eq!(fabric.color, preset("cotton-poplin").unwrap().color);
        assert_eq!(fabric.measurements.as_ref(), Some(&linen()));
        assert_eq!(fabric.properties, linen().properties(0.3, 0.35).unwrap());
        assert_eq!(fabric.pieces, [piece]);
        // A second one gets a free name; undo takes it away.
        let snapshot = engine.apply(add(linen(), vec![])).unwrap();
        assert_eq!(fabrics(&snapshot)[1].name, "Linen 2");
        let undone = engine.apply(Command::Undo).unwrap();
        assert_eq!(fabrics(&undone).len(), 1);
        // An edit of the values keeps the measurements (what the person measured).
        let id = fabrics(&undone)[0].id;
        let snapshot = engine
            .apply(Command::EditFabric {
                fabric: id,
                name: "Linen".into(),
                color: "#112233".into(),
                properties: FabricProperties {
                    density: 190.0,
                    ..fabrics(&undone)[0].properties
                },
            })
            .unwrap();
        assert_eq!(fabrics(&snapshot)[0].measurements.as_ref(), Some(&linen()));
    }

    #[test]
    fn add_measured_fabric_refuses_what_is_not_valid() {
        let (mut engine, piece) = engine_with_a_piece();
        let before = engine.snapshot();
        let mut short = linen();
        short.bias.length = 99.0;
        let error = engine.apply(add(short, vec![piece])).unwrap_err();
        assert_eq!(
            error.to_string(),
            "measure.noStretch { distance: 100, field: measure.field.biasLength }"
        );
        let mut heavy = linen();
        heavy.square = 25.0;
        assert!(matches!(
            engine.apply(add(heavy, vec![piece])),
            Err(CommandError::MeasurementNotValid(_))
        ));
        // The thickness: the engine's range of the fabric values.
        let thick = Command::AddMeasuredFabric {
            name: "Linen".into(),
            measurements: linen(),
            thickness: 50.0,
            friction: 0.3,
            pieces: vec![piece],
        };
        assert_eq!(
            engine.apply(thick).unwrap_err().to_string(),
            "error.fabricValueNotValid { max: 20, min: 0.01, unit: \" mm\", value: fabricValue.thickness }"
        );
        assert_eq!(
            engine.apply(add(linen(), vec![PieceId(99)])),
            Err(CommandError::PieceNotFound(PieceId(99)))
        );
        let empty_name = Command::AddMeasuredFabric {
            name: " ".into(),
            measurements: linen(),
            thickness: 0.3,
            friction: 0.3,
            pieces: vec![],
        };
        assert_eq!(engine.apply(empty_name), Err(CommandError::EmptyName));
        assert_eq!(engine.snapshot(), before);
    }

    /// A version 9 file (ticket 26): a measured fabric on the first piece. Keep this test.
    const VERSION_9: &str = r##"{
  "format": "toile",
  "version": 9,
  "nextId": 6,
  "project": {
    "name": "Linen shirt",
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
        "fabric": 5
      }
    ],
    "fabrics": [
      {
        "id": 5,
        "name": "Linen",
        "preset": null,
        "color": "#f3f1ea",
        "properties": { "stretchWarp": 3779.7, "stretchWeft": 2311.2, "shear": 61.3, "bendWarp": 28.35, "bendWeft": 19.32, "density": 185.0, "thickness": 0.3, "friction": 0.35 },
        "measurements": {
          "date": "2026-12-16",
          "fabricType": "medium-woven",
          "square": 1.85,
          "overhangWarp": 50.0,
          "overhangWeft": 44.0,
          "stretchWarp": { "mass": 500.0, "length": 102.5 },
          "stretchWeft": { "mass": 500.0, "length": 104.0 },
          "bias": { "mass": 25.0, "length": 102.0 }
        }
      }
    ]
  }
}"##;

    #[test]
    fn the_version_9_file_opens_with_its_measurements() {
        let mut engine = Engine::new();
        let snapshot = engine.load(VERSION_9.as_bytes()).unwrap();
        let fabric = &fabrics(&snapshot)[0];
        assert_eq!(fabric.id, FabricId(5));
        assert_eq!(fabric.measurements.as_ref(), Some(&linen()));
        assert_eq!(fabric.pieces, [PieceId(1)]);
        // Saved again: only a measured fabric writes "measurements".
        engine
            .apply(Command::AddFabric {
                preset: "denim".into(),
                name: "Denim".into(),
                pieces: vec![],
            })
            .unwrap();
        let bytes = engine.save().unwrap();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert_eq!(text.matches("\"measurements\":").count(), 1);
        assert!(text.contains(&format!("\"version\": {}", crate::FILE_VERSION)));
        let again = Engine::new().load(&bytes).unwrap();
        assert_eq!(fabrics(&again)[0], fabrics(&engine.snapshot())[0]);
        assert_eq!(fabrics(&again)[1].measurements, None);
    }

    #[test]
    fn a_version_8_fabric_has_no_measurements() {
        let old = VERSION_9.replace("\"version\": 9", "\"version\": 8");
        let start = old.find(",\n        \"measurements\"").unwrap();
        let end = old.rfind("\n      }\n    ]").unwrap();
        let old = format!("{}{}", &old[..start], &old[end..]);
        assert!(!old.contains("measurements"), "{old}");
        let snapshot = Engine::new().load(old.as_bytes()).unwrap();
        assert_eq!(fabrics(&snapshot)[0].measurements, None);
    }

    #[test]
    fn damaged_measurements_give_an_error() {
        for (from, to) in [
            ("\"date\": \"2026-12-16\"", "\"date\": \"yesterday\""),
            ("\"square\": 1.85", "\"square\": -1.85"),
            ("\"square\": 1.85,", ""),
            ("\"length\": 102.0", "\"length\": \"long\""),
        ] {
            let text = VERSION_9.replace(from, to);
            assert_ne!(text, VERSION_9);
            assert!(
                matches!(
                    Engine::new().load(text.as_bytes()),
                    Err(crate::LoadError::Damaged(_))
                ),
                "{text}"
            );
        }
        // A fabric type that this version does not know: the measurements stay as typed.
        let unknown = VERSION_9.replace("\"medium-woven\"", "\"tweed\"");
        let snapshot = Engine::new().load(unknown.as_bytes()).unwrap();
        let measurements = fabrics(&snapshot)[0].measurements.clone().unwrap();
        assert_eq!(measurements.fabric_type, "tweed");
    }
}
