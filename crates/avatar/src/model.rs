//! The avatar of a project (ticket 44): the mannequin's [`Shape`] for the project's measurements
//! and its arrangement points. The default one ([`Avatar::sample`]) is the bundled
//! `assets/mannequin.avatar` (its bytes; its mesh is `mannequin.glb`), made by `make-mannequin`:
//! nothing is calibrated or derived for it at run time. The app makes another one in a worker
//! (calibrating the shape and deriving its points take tens of milliseconds, the mesh more) and
//! sends it to the page as bytes ([`Avatar::to_bytes`]): the page uses its points and its
//! distance without making them again.

use std::fmt;
use std::sync::{Arc, OnceLock};

use glam::Vec3;

use crate::arrange::{self, ArrangementPoint, Cylinder, KEYS};
use crate::body::{BodyKind, Measurement, Measurements};
use crate::mannequin::{Factors, Shape};

/// The bytes of [`Avatar::to_bytes`] start with this.
const MAGIC: &[u8; 4] = b"TAVT";
/// The format of the bytes (2: v2 ticket 02, the kind, every measurement, the shape's
/// parameters and what the body measures).
const FORMAT: u32 = 2;
/// Floats per point: position, normal, cylinder origin, axis, radius, facing. The points are in
/// the order of [`KEYS`].
const POINT_FLOATS: usize = 16;

/// The default avatar's bytes (`assets/mannequin.avatar`, made by `make-mannequin`: the shape of
/// [`Measurements::DEFAULT`] with factors of 1 and its points). A test checks that they are what
/// the code makes today.
pub const SAMPLE_AVATAR: &[u8] = include_bytes!("../assets/mannequin.avatar");

/// A mannequin and its arrangement points.
#[derive(Debug)]
pub struct Avatar {
    shape: Shape,
    points: OnceLock<Vec<ArrangementPoint>>,
    measured: OnceLock<Measurements>,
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
            measured: OnceLock::new(),
        }
    }

    /// The default avatar ([`Measurements::DEFAULT`]): [`SAMPLE_AVATAR`], read once; its mesh
    /// is the bundled `mannequin.glb`.
    pub fn sample() -> &'static Arc<Avatar> {
        static SAMPLE: OnceLock<Arc<Avatar>> = OnceLock::new();
        SAMPLE.get_or_init(|| {
            Arc::new(Avatar::from_bytes(SAMPLE_AVATAR).expect("the bundled avatar reads"))
        })
    }

    /// The default avatar as the code makes it (no bundled bytes): the shape of
    /// [`Measurements::DEFAULT`] with factors of 1 (the base body; no calibration), its points
    /// derived. `make-mannequin` writes its bytes.
    pub fn make_sample() -> Avatar {
        Avatar::of(Shape::with_factors(Measurements::DEFAULT, Factors::ONE))
    }

    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    pub fn measurements(&self) -> Measurements {
        self.shape.measurements()
    }

    /// What a tape measure gives on this avatar's body (`Shape::measure`), cm: the Model tab
    /// shows it beside each value that was set. Made at the first call.
    pub fn measured(&self) -> Measurements {
        *self.measured.get_or_init(|| self.shape.measure())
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

    /// The kind, the measurements, the shape's parameters, what the body measures and the
    /// points, little-endian: what a worker sends to the page.
    pub fn to_bytes(&self) -> Vec<u8> {
        let points = self.points();
        let mut bytes = Vec::with_capacity(12 + 35 * 8 + 4 + points.len() * POINT_FLOATS * 4);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&FORMAT.to_le_bytes());
        let m = self.measurements();
        let measured = self.measured();
        bytes.extend_from_slice(&m.kind.code().to_le_bytes());
        let numbers = Measurement::ALL
            .iter()
            .map(|&k| m.get(k))
            .chain(self.shape.factors().to_array())
            .chain(Measurement::ALL.iter().map(|&k| measured.get(k)));
        for value in numbers {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&(points.len() as u32).to_le_bytes());
        for point in points {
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
        let code = u32::from_le_bytes(take(4)?.try_into().expect("4 bytes"));
        let kind = BodyKind::from_code(code).ok_or_else(|| error("the kind is not known"))?;
        let mut numbers = [0.0f64; 35];
        for number in &mut numbers {
            *number = f64::from_le_bytes(take(8)?.try_into().expect("8 bytes"));
        }
        let read = |at: usize| {
            let mut m = Measurements {
                kind,
                ..Measurements::DEFAULT
            };
            for (i, &k) in Measurement::ALL.iter().enumerate() {
                m.set_value(k, numbers[at + i]);
            }
            m
        };
        // The details the user set do not change the body: the bytes do not keep them.
        let measurements = read(0);
        measurements
            .check()
            .map_err(|e| AvatarError(e.to_string()))?;
        let factors = Factors::from_array(numbers[12..23].try_into().expect("11 numbers"))
            .ok_or_else(|| error("a factor is out of range"))?;
        let measured = read(23);
        if !Measurement::ALL
            .iter()
            .all(|&k| measured.get(k).is_finite() && measured.get(k) > 0.0)
        {
            return Err(error("a measured value is not valid"));
        }
        let count = u32::from_le_bytes(take(4)?.try_into().expect("4 bytes")) as usize;
        if count != KEYS.len() {
            return Err(AvatarError(format!("{count} points")));
        }
        let mut points = Vec::with_capacity(count);
        for key in KEYS {
            let mut floats = [0.0f32; POINT_FLOATS];
            for value in &mut floats {
                *value = f32::from_le_bytes(take(4)?.try_into().expect("4 bytes"));
            }
            if !floats.iter().all(|v| v.is_finite()) {
                return Err(error("a point is not a number"));
            }
            let v = |i: usize| Vec3::new(floats[i], floats[i + 1], floats[i + 2]);
            points.push(ArrangementPoint {
                key,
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
        avatar.measured.set(measured).expect("not made yet");
        Ok(avatar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bytes_read_back() {
        let avatar = Avatar::new(Measurements::proportional(160.0, 96.0, 80.0, 104.0));
        let bytes = avatar.to_bytes();
        let copy = Avatar::from_bytes(&bytes).unwrap();
        assert_eq!(copy.shape(), avatar.shape());
        assert_eq!(copy.points(), avatar.points());
        assert_eq!(copy.measured(), avatar.measured());
        // Cut or changed bytes are refused, never a panic.
        for end in 0..bytes.len() {
            assert!(Avatar::from_bytes(&bytes[..end]).is_err(), "{end}");
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(Avatar::from_bytes(&longer).is_err());
        let mut wrong = bytes.clone();
        wrong[12..20].copy_from_slice(&300.0f64.to_le_bytes());
        assert!(Avatar::from_bytes(&wrong).is_err(), "a height of 300 cm");
        for index in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[index] ^= 0xa5;
            let _ = Avatar::from_bytes(&changed);
        }
    }

    #[test]
    fn the_sample_is_the_default_made_today() {
        // If this fails after a change in mannequin.rs or arrange.rs, run:
        //   cargo run -p toile-avatar --release --bin make-mannequin
        let sample = Avatar::sample();
        assert_eq!(sample.measurements(), Measurements::DEFAULT);
        assert_eq!(sample.shape().factors(), Factors::ONE);
        let made = Avatar::make_sample();
        assert_eq!(sample.shape(), made.shape());
        assert_eq!(made.to_bytes(), SAMPLE_AVATAR);
        assert_eq!(sample.points(), made.points());
    }
}
