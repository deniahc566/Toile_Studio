//! The body's measurements (tickets 44, v2 01 and v2 02): what a tape measure gives, cm, and the
//! kind of body. The mannequin ([`crate::Shape`]) is made from all of them.
//!
//! - **Main measurements**: height, bust, waist and hip.
//! - **Details**: neck, shoulder width, back length, arm length, under-bust, upper arm, thigh and
//!   crotch height.
//!
//! **Plausible** ([`Measurements::plausible`]): each main measurement is in its range; each detail
//! is in its range and in a band set by one main measurement ([`Measurement::band`]: about the
//! proportions of adult women, and wide enough for the base body): the body made from it keeps
//! its arms free of the trunk and its surface smooth (`tests/measurements.rs` checks the ends).
//!
//! How the details follow the main measurements (linked, the Model tab) is the engine's: it comes
//! from the size chart of the body's kind (`toile_engine::body`).

use std::fmt;

/// The kind of body. v2 ticket 02 has the female body; ticket 16 adds the male body (and its size
/// chart) without a change of the file format: the field is in the file and the wire already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum BodyKind {
    #[default]
    Female,
    Male,
}

impl BodyKind {
    pub const ALL: [BodyKind; 2] = [BodyKind::Female, BodyKind::Male];

    /// Its name in the file and the wire.
    pub fn name(self) -> &'static str {
        match self {
            BodyKind::Female => "female",
            BodyKind::Male => "male",
        }
    }

    /// The kind with this name ([`Self::name`]).
    pub fn from_name(name: &str) -> Option<BodyKind> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }

    /// Its number in the avatar's bytes.
    pub fn code(self) -> u32 {
        match self {
            BodyKind::Female => 0,
            BodyKind::Male => 1,
        }
    }

    pub fn from_code(code: u32) -> Option<BodyKind> {
        match code {
            0 => Some(BodyKind::Female),
            1 => Some(BodyKind::Male),
            _ => None,
        }
    }

    /// The default body of the kind ([`Measurements::DEFAULT`], [`Measurements::DEFAULT_MALE`]).
    pub fn default_body(self) -> Measurements {
        match self {
            BodyKind::Female => Measurements::DEFAULT,
            BodyKind::Male => Measurements::DEFAULT_MALE,
        }
    }

    /// The measurements that a body of this kind has: the male body has no under-bust (its
    /// value is the default's, not part of the body: `Measurements::check`, `same_body`).
    pub fn measurements(self) -> impl Iterator<Item = Measurement> {
        Measurement::ALL
            .into_iter()
            .filter(move |m| m.applies_to(self))
    }

    /// The details of the kind, in the order of the Model tab.
    pub fn details(self) -> impl Iterator<Item = Measurement> {
        Measurement::DETAILS
            .into_iter()
            .filter(move |m| m.applies_to(self))
    }
}

/// The body measurements of the mannequin, cm, and its kind. With the feature `serde` (the
/// engine), the project file's and the wire's `{ "kind": "female", "height", "bust", "waist",
/// "hip", "neck", "shoulder", "backLength", "armLength", "underBust", "upperArm", "thigh",
/// "crotchHeight", "set": ["neck"] }` (`set` only when a detail is set).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct Measurements {
    /// The kind of body (a file of version 15 or older: female).
    #[cfg_attr(feature = "serde", serde(default))]
    pub kind: BodyKind,
    /// From the floor to the top of the head.
    pub height: f64,
    /// Around the chest at the bust line, under the arms.
    pub bust: f64,
    /// Around the trunk at the waist line, its narrowest place.
    pub waist: f64,
    /// Around the hips and the seat at the hip line, their fullest place.
    pub hip: f64,
    /// Around the base of the neck (vòng cổ).
    #[cfg_attr(feature = "serde", serde(default = "defaults::neck"))]
    pub neck: f64,
    /// Straight across the back from one shoulder point to the other (rộng vai).
    #[cfg_attr(feature = "serde", serde(default = "defaults::shoulder"))]
    pub shoulder: f64,
    /// Down the back's center from the base of the neck to the waist line (dài eo sau).
    #[cfg_attr(feature = "serde", serde(default = "defaults::back_length"))]
    pub back_length: f64,
    /// From the shoulder point over the elbow to the wrist (dài tay).
    #[cfg_attr(feature = "serde", serde(default = "defaults::arm_length"))]
    pub arm_length: f64,
    /// Around the chest just under the bust (vòng chân ngực).
    #[cfg_attr(feature = "serde", serde(default = "defaults::under_bust"))]
    pub under_bust: f64,
    /// Around the upper arm, half way from the shoulder to the elbow (vòng bắp tay).
    #[cfg_attr(feature = "serde", serde(default = "defaults::upper_arm"))]
    pub upper_arm: f64,
    /// Around one thigh, just under the crotch (vòng đùi).
    #[cfg_attr(feature = "serde", serde(default = "defaults::thigh"))]
    pub thigh: f64,
    /// From the crotch straight down to the floor (chiều cao đáy).
    #[cfg_attr(feature = "serde", serde(default = "defaults::crotch_height"))]
    pub crotch_height: f64,
    /// The details that the user set: they stay when a main measurement changes.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "MeasurementSet::is_empty")
    )]
    pub set: MeasurementSet,
}

/// The defaults of the details that a file or a command does not have.
#[cfg(feature = "serde")]
mod defaults {
    use super::Measurements;

    pub(super) fn neck() -> f64 {
        Measurements::DEFAULT.neck
    }
    pub(super) fn shoulder() -> f64 {
        Measurements::DEFAULT.shoulder
    }
    pub(super) fn back_length() -> f64 {
        Measurements::DEFAULT.back_length
    }
    pub(super) fn arm_length() -> f64 {
        Measurements::DEFAULT.arm_length
    }
    pub(super) fn under_bust() -> f64 {
        Measurements::DEFAULT.under_bust
    }
    pub(super) fn upper_arm() -> f64 {
        Measurements::DEFAULT.upper_arm
    }
    pub(super) fn thigh() -> f64 {
        Measurements::DEFAULT.thigh
    }
    pub(super) fn crotch_height() -> f64 {
        Measurements::DEFAULT.crotch_height
    }
}

/// A measurement out of its plausible range ([`Measurements::check`]), and the range, cm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutOfRange {
    /// The kind of the body (a man's bust is called his chest).
    pub kind: BodyKind,
    pub measurement: Measurement,
    pub range: [f64; 2],
}

impl fmt::Display for OutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [min, max] = self.range;
        write!(
            f,
            "the {} is not from {min} to {max} cm",
            self.measurement.name()
        )
    }
}

impl Measurements {
    /// The default mannequin (the one of a project file of version 10 or older): the base body
    /// of `mannequin.rs`, unchanged. Its height and girths are the ones ticket 44 tuned the body
    /// to; its details are what that body measures (v2 ticket 02, `Shape::measure`, to 0.1 cm:
    /// a stylised body, with a thicker neck, a longer back and a lower crotch than the size
    /// chart's women).
    pub const DEFAULT: Self = Self {
        kind: BodyKind::Female,
        height: 175.0,
        bust: 88.0,
        waist: 70.0,
        hip: 96.0,
        neck: 39.4,
        shoulder: 35.6,
        back_length: 44.5,
        arm_length: 59.1,
        under_bust: 75.9,
        upper_arm: 26.1,
        thigh: 50.8,
        crotch_height: 70.6,
        set: MeasurementSet::EMPTY,
    };

    /// The default male body (v2 ticket 16): the male base body of `mannequin.rs`, unchanged. Like
    /// the female default, its main measurements are what the table is tuned to and its details
    /// what that body measures (to 0.1 cm: a stylised body). It has no under-bust: the value
    /// here is not a measurement of the male body.
    pub const DEFAULT_MALE: Self = Self {
        kind: BodyKind::Male,
        height: 175.0,
        bust: 100.0,
        waist: 86.0,
        hip: 100.0,
        neck: 41.0,
        shoulder: 44.5,
        back_length: 44.7,
        arm_length: 59.3,
        under_bust: 90.0,
        upper_arm: 29.9,
        thigh: 52.0,
        crotch_height: 70.6,
        set: MeasurementSet::EMPTY,
    };

    /// The height over the base body's: the body is the base body scaled by about this (its
    /// vertical proportions change it a little: `Shape::scale`).
    pub fn scale(&self) -> f64 {
        self.height / 100.0 / crate::mannequin::BASE_HEIGHT
    }

    /// The value of one measurement, cm.
    pub fn get(&self, measurement: Measurement) -> f64 {
        match measurement {
            Measurement::Height => self.height,
            Measurement::Bust => self.bust,
            Measurement::Waist => self.waist,
            Measurement::Hip => self.hip,
            Measurement::Neck => self.neck,
            Measurement::Shoulder => self.shoulder,
            Measurement::BackLength => self.back_length,
            Measurement::ArmLength => self.arm_length,
            Measurement::UnderBust => self.under_bust,
            Measurement::UpperArm => self.upper_arm,
            Measurement::Thigh => self.thigh,
            Measurement::CrotchHeight => self.crotch_height,
        }
    }

    /// Sets one value, cm (no linking, no mark: see [`Self::with`]).
    pub fn set_value(&mut self, measurement: Measurement, value: f64) {
        let field = match measurement {
            Measurement::Height => &mut self.height,
            Measurement::Bust => &mut self.bust,
            Measurement::Waist => &mut self.waist,
            Measurement::Hip => &mut self.hip,
            Measurement::Neck => &mut self.neck,
            Measurement::Shoulder => &mut self.shoulder,
            Measurement::BackLength => &mut self.back_length,
            Measurement::ArmLength => &mut self.arm_length,
            Measurement::UnderBust => &mut self.under_bust,
            Measurement::UpperArm => &mut self.upper_arm,
            Measurement::Thigh => &mut self.thigh,
            Measurement::CrotchHeight => &mut self.crotch_height,
        };
        *field = value;
    }

    /// True if `other` makes the same body: the same kind and values (which details the user set
    /// does not change the body).
    pub fn same_body(&self, other: &Measurements) -> bool {
        self.kind == other.kind
            && self
                .kind
                .measurements()
                .all(|m| self.get(m) == other.get(m))
    }

    /// The body with these main measurements and the default's details in proportion (each
    /// detail times its band's main measurement over the default's, to 0.01 cm), in their
    /// plausible ranges: the bodies of the tests. The Model tab links the details by the size chart
    /// (`toile_engine::body`).
    pub fn proportional(height: f64, bust: f64, waist: f64, hip: f64) -> Self {
        Self::proportional_of(BodyKind::Female, height, bust, waist, hip)
    }

    /// [`Self::proportional`] for a kind of body (the details in proportion to its default's).
    pub fn proportional_of(kind: BodyKind, height: f64, bust: f64, waist: f64, hip: f64) -> Self {
        let default = kind.default_body();
        let mut m = Self {
            height,
            bust,
            waist,
            hip,
            ..default
        };
        for detail in kind.details() {
            let main = detail.band(kind).main;
            let value = default.get(detail) * m.get(main) / default.get(main);
            let [low, high] = m.plausible(detail);
            // To 0.01 cm (what a file keeps exactly).
            m.set_value(detail, (value.clamp(low, high) * 100.0).round() / 100.0);
        }
        m
    }

    /// The plausible range of a measurement for this body, cm: a main measurement's range; for a
    /// detail, its range and its band ([`Measurement::band`]), to 0.1 cm inward.
    pub fn plausible(&self, measurement: Measurement) -> [f64; 2] {
        let [min, max] = measurement.range();
        if measurement.is_main() {
            return [min, max];
        }
        let band = measurement.band(self.kind);
        let low = min.max(band.low(self));
        let high = max.min(band.high(self));
        let low = (low * 10.0 - 1e-9).ceil() / 10.0;
        let high = (high * 10.0 + 1e-9).floor() / 10.0;
        [low, high.max(low)]
    }

    /// The first measurement that is not a number in its plausible range: the main measurements
    /// first, then the details.
    pub fn check(&self) -> Result<(), OutOfRange> {
        for measurement in self.kind.measurements() {
            let value = self.get(measurement);
            let [min, max] = measurement.range();
            if !(value.is_finite() && (min..=max).contains(&value)) {
                return Err(OutOfRange {
                    kind: self.kind,
                    measurement,
                    range: if measurement.is_main() {
                        [min, max]
                    } else {
                        self.plausible_or_range(measurement)
                    },
                });
            }
        }
        for measurement in self.kind.details() {
            let range = self.plausible(measurement);
            if !(range[0]..=range[1]).contains(&self.get(measurement)) {
                return Err(OutOfRange {
                    kind: self.kind,
                    measurement,
                    range,
                });
            }
        }
        Ok(())
    }

    /// The plausible range if the main measurements are valid, else the measurement's range.
    fn plausible_or_range(&self, measurement: Measurement) -> [f64; 2] {
        let mains_valid = Measurement::MAIN.iter().all(|&m| {
            let [min, max] = m.range();
            (min..=max).contains(&self.get(m))
        });
        if mains_valid {
            self.plausible(measurement)
        } else {
            measurement.range()
        }
    }

    /// The first main measurement out of its range.
    pub fn check_mains(&self) -> Result<(), Measurement> {
        for m in Measurement::MAIN {
            let [min, max] = m.range();
            if !(self.get(m).is_finite() && (min..=max).contains(&self.get(m))) {
                return Err(m);
            }
        }
        Ok(())
    }
}

impl Default for Measurements {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// One of the measurements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Measurement {
    Height,
    Bust,
    Waist,
    Hip,
    Neck,
    Shoulder,
    BackLength,
    ArmLength,
    UnderBust,
    UpperArm,
    Thigh,
    CrotchHeight,
}

impl Measurement {
    pub const ALL: [Measurement; 12] = [
        Measurement::Height,
        Measurement::Bust,
        Measurement::Waist,
        Measurement::Hip,
        Measurement::Neck,
        Measurement::Shoulder,
        Measurement::BackLength,
        Measurement::ArmLength,
        Measurement::UnderBust,
        Measurement::UpperArm,
        Measurement::Thigh,
        Measurement::CrotchHeight,
    ];

    /// The main measurements (the first level of the Model tab).
    pub const MAIN: [Measurement; 4] = [
        Measurement::Height,
        Measurement::Bust,
        Measurement::Waist,
        Measurement::Hip,
    ];

    /// The details (the "More measurements" fold), in the order of the Model tab.
    pub const DETAILS: [Measurement; 8] = [
        Measurement::Neck,
        Measurement::Shoulder,
        Measurement::BackLength,
        Measurement::ArmLength,
        Measurement::UpperArm,
        Measurement::UnderBust,
        Measurement::Thigh,
        Measurement::CrotchHeight,
    ];

    /// True if a body of this kind has the measurement (the male body has no under-bust).
    pub fn applies_to(self, kind: BodyKind) -> bool {
        !(self == Measurement::UnderBust && kind == BodyKind::Male)
    }

    /// True for height, bust, waist and hip.
    pub fn is_main(self) -> bool {
        Self::MAIN.contains(&self)
    }

    /// The smallest and largest value, cm. Every combination of height, bust, waist and hip in
    /// these ranges, with the details linked or at the ends of their plausible ranges, makes a
    /// body that keeps its arms free of the trunk and measures what was set
    /// (`tests/measurements.rs`). The ranges of the details hold the plausible ranges of every
    /// such body.
    pub fn range(self) -> [f64; 2] {
        match self {
            Measurement::Height => [150.0, 195.0],
            Measurement::Bust => [76.0, 124.0],
            Measurement::Waist => [56.0, 112.0],
            Measurement::Hip => [82.0, 128.0],
            Measurement::Neck => [28.0, 46.0],
            Measurement::Shoulder => [30.0, 50.0],
            Measurement::BackLength => [28.0, 55.0],
            Measurement::ArmLength => [43.0, 74.0],
            Measurement::UnderBust => [57.0, 124.0],
            Measurement::UpperArm => [17.0, 48.0],
            Measurement::Thigh => [36.0, 85.0],
            Measurement::CrotchHeight => [57.0, 98.0],
        }
    }

    /// The band of a detail (see [`Band`]); a main measurement's is its own range. Assumed:
    /// about the proportions of adult women (the size chart's and the base body's are inside),
    /// and what the body can take (the shoulder's lower line keeps the arms free of a large
    /// bust; `tests/measurements.rs`).
    pub fn band(self, kind: BodyKind) -> Band {
        // Coefficients of the height, bust, waist and hip, and a constant, cm.
        let ratio = |main: Measurement, low: f64, high: f64| {
            let mut band = Band {
                main,
                low: [0.0; 5],
                high: [0.0; 5],
            };
            let i = main as usize;
            band.low[i] = low;
            band.high[i] = high;
            band
        };
        if kind == BodyKind::Male {
            // Assumed: about the proportions of adult men (the size chart's and the base body's
            // are inside); the shoulder's lower line keeps the arms free of the chest.
            match self {
                Measurement::Neck => return ratio(Measurement::Bust, 0.34, 0.46),
                Measurement::Shoulder => {
                    return Band {
                        main: Measurement::Bust,
                        low: [0.0, 0.20, 0.0, 0.0, 20.0],
                        high: [0.0, 0.23, 0.0, 0.0, 26.0],
                    };
                }
                Measurement::BackLength => return ratio(Measurement::Height, 0.23, 0.30),
                Measurement::ArmLength => return ratio(Measurement::Height, 0.31, 0.40),
                Measurement::UpperArm => return ratio(Measurement::Bust, 0.26, 0.40),
                Measurement::Thigh => return ratio(Measurement::Hip, 0.46, 0.68),
                Measurement::CrotchHeight => return ratio(Measurement::Height, 0.40, 0.465),
                _ => {}
            }
        }
        match self {
            Measurement::Height | Measurement::Bust | Measurement::Waist | Measurement::Hip => {
                let [min, max] = self.range();
                Band {
                    main: self,
                    low: [0.0, 0.0, 0.0, 0.0, min],
                    high: [0.0, 0.0, 0.0, 0.0, max],
                }
            }
            Measurement::Neck => ratio(Measurement::Bust, 0.32, 0.48),
            Measurement::Shoulder => Band {
                main: Measurement::Bust,
                low: [0.0, 0.22, 0.0, 0.0, 14.0],
                high: [0.0, 0.25, 0.0, 0.0, 22.0],
            },
            Measurement::BackLength => ratio(Measurement::Height, 0.22, 0.28),
            Measurement::ArmLength => ratio(Measurement::Height, 0.29, 0.38),
            // Between the bust and the waist lines: about their mean.
            Measurement::UnderBust => Band {
                main: Measurement::Bust,
                low: [0.0, 0.425, 0.425, 0.0, 0.0],
                high: [0.0, 0.525, 0.525, 0.0, 0.0],
            },
            Measurement::UpperArm => ratio(Measurement::Bust, 0.22, 0.38),
            Measurement::Thigh => ratio(Measurement::Hip, 0.44, 0.66),
            Measurement::CrotchHeight => ratio(Measurement::Height, 0.38, 0.46),
        }
    }

    /// The name of the measurement in the file, the wire and the messages.
    pub fn name(self) -> &'static str {
        match self {
            Measurement::Height => "height",
            Measurement::Bust => "bust",
            Measurement::Waist => "waist",
            Measurement::Hip => "hip",
            Measurement::Neck => "neck",
            Measurement::Shoulder => "shoulder",
            Measurement::BackLength => "backLength",
            Measurement::ArmLength => "armLength",
            Measurement::UnderBust => "underBust",
            Measurement::UpperArm => "upperArm",
            Measurement::Thigh => "thigh",
            Measurement::CrotchHeight => "crotchHeight",
        }
    }

    /// The measurement with this name ([`Self::name`]).
    pub fn from_name(name: &str) -> Option<Measurement> {
        Self::ALL.into_iter().find(|m| m.name() == name)
    }

    fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

/// The plausible band of a detail, cm: from `low · (height, bust, waist, hip, 1)` to
/// `high · (…)`. `main`: the main measurement it is in proportion to
/// ([`Measurements::proportional`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub main: Measurement,
    pub low: [f64; 5],
    pub high: [f64; 5],
}

impl Band {
    fn at(coefficients: &[f64; 5], m: &Measurements) -> f64 {
        let [h, b, w, hp, c] = *coefficients;
        h * m.height + b * m.bust + w * m.waist + hp * m.hip + c
    }

    pub fn low(&self, m: &Measurements) -> f64 {
        Self::at(&self.low, m)
    }

    pub fn high(&self, m: &Measurements) -> f64 {
        Self::at(&self.high, m)
    }
}

/// A set of measurements (the details the user set). File and wire: a list of names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MeasurementSet(u16);

impl MeasurementSet {
    pub const EMPTY: MeasurementSet = MeasurementSet(0);

    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }

    pub fn contains(&self, measurement: Measurement) -> bool {
        self.0 & measurement.bit() != 0
    }

    pub fn insert(&mut self, measurement: Measurement) {
        self.0 |= measurement.bit();
    }

    pub fn remove(&mut self, measurement: Measurement) {
        self.0 &= !measurement.bit();
    }

    pub fn iter(&self) -> impl Iterator<Item = Measurement> + '_ {
        Measurement::ALL.into_iter().filter(|m| self.contains(*m))
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for MeasurementSet {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter().map(Measurement::name))
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for MeasurementSet {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let names = <Vec<String> as serde::Deserialize>::deserialize(deserializer)?;
        let mut set = MeasurementSet::EMPTY;
        for name in names {
            match Measurement::from_name(&name) {
                Some(m) if !m.is_main() => set.insert(m),
                _ => {
                    return Err(serde::de::Error::custom(format!(
                        "'{name}' is not a detail measurement"
                    )));
                }
            }
        }
        Ok(set)
    }
}
