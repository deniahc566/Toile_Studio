//! The avatar of a project (ticket 44): the mannequin's [`Shape`] for the project's measurements
//! and its arrangement points. The default one ([`Avatar::sample`]) is the bundled
//! `mannequin.glb`; the app makes another one in a worker (calibrating the shape and deriving
//! its points take tens of milliseconds, the mesh more) and sends it to the page as bytes
//! ([`Avatar::to_bytes`]): the page uses its points and its distance without making them again.

use std::fmt;
use std::sync::{Arc, OnceLock};

use glam::Vec3;

use crate::arrange::{self, ArrangementPoint, Cylinder, KEYS};
use crate::mannequin::{Factors, Measurements, Shape};

/// The bytes of [`Avatar::to_bytes`] start with this.
const MAGIC: &[u8; 4] = b"TAVT";
/// The format of the bytes.
const FORMAT: u32 = 1;
/// Floats per point: position, normal, cylinder origin, axis, radius, facing.
const POINT_FLOATS: usize = 16;

/// A mannequin and its arrangement points.
#[derive(Debug)]
pub struct Avatar {
    shape: Shape,
    points: OnceLock<Vec<ArrangementPoint>>,
}

/// Why bytes are not an avatar.
#[derive(Debug, Clone, PartialEq)]
pub struct AvatarError(pub String);

impl fmt::Display for AvatarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "The avatar's data is damaged: {}", self.0)
    }
}

impl std::error::Error for AvatarError {}

impl Avatar {
    /// The avatar for `measurements` (in their ranges). The points are made at the first call
    /// of [`Self::points`].
    pub fn new(measurements: Measurements) -> Avatar {
        Avatar::of(Shape::new(measurements))
    }

    /// The avatar of `shape`.
    pub fn of(shape: Shape) -> Avatar {
        Avatar {
            shape,
            points: OnceLock::new(),
        }
    }

    /// The default avatar ([`Measurements::DEFAULT`]): the bundled `mannequin.glb`.
    pub fn sample() -> Arc<Avatar> {
        sample().clone()
    }

    pub(crate) fn sample_ref() -> &'static Avatar {
        sample()
    }

    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    pub fn measurements(&self) -> Measurements {
        self.shape.measurements()
    }

    /// The arrangement points, in the order of [`KEYS`].
    pub fn points(&self) -> &[ArrangementPoint] {
        self.points
            .get_or_init(|| arrange::derive_points(&self.shape))
    }

    /// The arrangement point with this key.
    pub fn point(&self, key: &str) -> Option<&ArrangementPoint> {
        if !arrange::is_key(key) {
            return None;
        }
        self.points().iter().find(|p| p.key == key)
    }

    /// The measurements, the shape's factors and the points, little-endian: what a worker sends
    /// to the page.
    pub fn to_bytes(&self) -> Vec<u8> {
        let points = self.points();
        let mut bytes = Vec::with_capacity(8 + 7 * 8 + 4 + points.len() * (1 + POINT_FLOATS * 4));
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&FORMAT.to_le_bytes());
        let m = self.measurements();
        let f = self.shape.factors();
        for value in [m.height, m.bust, m.waist, m.hip, f.bust, f.waist, f.hip] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&(points.len() as u32).to_le_bytes());
        for point in points {
            let key = KEYS.iter().position(|k| *k == point.key).expect("a key") as u8;
            bytes.push(key);
            let c = &point.cylinder;
            let floats = [
                point.position.to_array(),
                point.normal.to_array(),
                c.origin.to_array(),
                c.axis.to_array(),
            ]
            .into_iter()
            .flatten()
            .chain([c.radius])
            .chain(point.facing.to_array());
            for value in floats {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        bytes
    }

    /// Reads [`Self::to_bytes`]. Damaged bytes give an error, never a panic.
    pub fn from_bytes(bytes: &[u8]) -> Result<Avatar, AvatarError> {
        let error = |text: &str| AvatarError(text.to_owned());
        let mut at = 0;
        let mut take = |n: usize| -> Result<&[u8], AvatarError> {
            let part = bytes
                .get(at..at + n)
                .ok_or_else(|| error("it is too short"))?;
            at += n;
            Ok(part)
        };
        if take(4)? != MAGIC {
            return Err(error("it is not an avatar"));
        }
        let format = u32::from_le_bytes(take(4)?.try_into().expect("4 bytes"));
        if format != FORMAT {
            return Err(AvatarError(format!("format {format}")));
        }
        let mut numbers = [0.0f64; 7];
        for number in &mut numbers {
            *number = f64::from_le_bytes(take(8)?.try_into().expect("8 bytes"));
        }
        let [
            height,
            bust,
            waist,
            hip,
            factor_bust,
            factor_waist,
            factor_hip,
        ] = numbers;
        let measurements = Measurements {
            height,
            bust,
            waist,
            hip,
        };
        measurements
            .check()
            .map_err(|m| AvatarError(format!("the {} is out of range", m.name())))?;
        let factors = Factors {
            bust: factor_bust,
            waist: factor_waist,
            hip: factor_hip,
        };
        if ![factor_bust, factor_waist, factor_hip]
            .iter()
            .all(|f| f.is_finite() && (0.2..=5.0).contains(f))
        {
            return Err(error("a factor is out of range"));
        }
        let count = u32::from_le_bytes(take(4)?.try_into().expect("4 bytes")) as usize;
        if count != KEYS.len() {
            return Err(AvatarError(format!("{count} points")));
        }
        let mut points = Vec::with_capacity(count);
        for (index, expected) in KEYS.iter().enumerate() {
            let key = take(1)?[0] as usize;
            if key != index {
                return Err(AvatarError(format!("point {index} has the key {key}")));
            }
            let mut floats = [0.0f32; POINT_FLOATS];
            for value in &mut floats {
                *value = f32::from_le_bytes(take(4)?.try_into().expect("4 bytes"));
            }
            if !floats.iter().all(|v| v.is_finite()) {
                return Err(error("a point is not a number"));
            }
            let v = |i: usize| Vec3::new(floats[i], floats[i + 1], floats[i + 2]);
            points.push(ArrangementPoint {
                key: expected,
                position: v(0),
                normal: v(3),
                cylinder: Cylinder {
                    origin: v(6),
                    axis: v(9),
                    radius: floats[12],
                },
                facing: v(13),
            });
        }
        if at != bytes.len() {
            return Err(error("it is too long"));
        }
        let avatar = Avatar::of(Shape::with_factors(measurements, factors));
        avatar.points.set(points).expect("not made yet");
        Ok(avatar)
    }
}

fn sample() -> &'static Arc<Avatar> {
    static SAMPLE: OnceLock<Arc<Avatar>> = OnceLock::new();
    SAMPLE.get_or_init(|| Arc::new(Avatar::of(Shape::sample().clone())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bytes_read_back() {
        let avatar = Avatar::new(Measurements {
            height: 160.0,
            bust: 96.0,
            waist: 80.0,
            hip: 104.0,
        });
        let bytes = avatar.to_bytes();
        let copy = Avatar::from_bytes(&bytes).unwrap();
        assert_eq!(copy.shape(), avatar.shape());
        assert_eq!(copy.points(), avatar.points());
        // Cut or changed bytes are refused, never a panic.
        for end in 0..bytes.len() {
            assert!(Avatar::from_bytes(&bytes[..end]).is_err(), "{end}");
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(Avatar::from_bytes(&longer).is_err());
        let mut wrong = bytes.clone();
        wrong[8..16].copy_from_slice(&300.0f64.to_le_bytes());
        assert!(Avatar::from_bytes(&wrong).is_err(), "a height of 300 cm");
        for index in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[index] ^= 0xa5;
            let _ = Avatar::from_bytes(&changed);
        }
    }

    #[test]
    fn the_sample_is_the_default() {
        let sample = Avatar::sample();
        assert_eq!(sample.measurements(), Measurements::DEFAULT);
        assert_eq!(sample.shape().factors(), Factors::ONE);
        assert_eq!(sample.points(), arrange::points());
    }
}
