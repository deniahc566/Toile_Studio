//! The grainline (ticket 08): the warp direction of the fabric on a piece. Each piece has one.
//!
//! The angle convention (for the fabric of ticket 18 and the UVs of ticket 20):
//! - `angle` is in degrees. 0 is the pattern's y axis: the warp is vertical on the pattern (the
//!   default).
//! - The warp direction is the pattern's +y axis turned by `angle` with the usual rotation
//!   matrix of the pattern plane: `warp = (-sin a, cos a)`, and the weft is the +x axis turned the
//!   same way: `weft = (cos a, sin a)`. So (weft, warp) is (x, y) turned by `angle`. The pattern
//!   plane has y down, so a positive angle turns clockwise on the screen: 45° is "/", -45° is "\",
//!   90° is horizontal.
//! - A grainline has no direction (a double arrow), so the engine keeps the angle in (-90, 90]:
//!   135° is the same grainline as -45°.
//!
//! Where the canvas draws it is not fabric data: `placement` (a center and a length in mm), set by
//! the Grainline tool; `None` (the default) draws it at the center of the piece's bounding box,
//! [`AUTOMATIC_LENGTH`] of the piece's length along the grain, and it follows the piece's edits.

use serde::{Deserialize, Serialize};

use super::{MAX_COORDINATE, Piece};
use crate::error::CommandError;
use crate::geometry::Point;
use crate::id::PointId;

/// The length of an automatic grainline: this part of the piece's length along the grain.
pub const AUTOMATIC_LENGTH: f64 = 0.6;
/// The shortest grainline that the Grainline tool draws, in mm.
pub const MIN_GRAIN_LENGTH: f64 = 1.0;

/// The grainline of a piece. File format: `{ "angle": 45.0, "placement": null }` or with
/// `"placement": { "center": { "x": 50.0, "y": 80.0 }, "length": 120.0 }`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Grainline {
    angle: f64,
    #[serde(default)]
    placement: Option<GrainPlacement>,
}

/// Where the canvas draws a grainline: its center and its length, in mm.
/// Wire and file format: `{ "center": { "x": 50.0, "y": 80.0 }, "length": 120.0 }`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GrainPlacement {
    pub center: Point,
    pub length: f64,
}

impl Default for Grainline {
    /// Vertical, drawn at the center of the piece.
    fn default() -> Self {
        Self {
            angle: 0.0,
            placement: None,
        }
    }
}

impl Grainline {
    /// Degrees, in (-90, 90]. See the module documentation for the convention.
    pub fn angle(&self) -> f64 {
        self.angle
    }

    /// Where the user drew it, or `None` for the center of the piece.
    pub fn placement(&self) -> Option<GrainPlacement> {
        self.placement
    }

    /// The warp direction: a unit vector in the pattern plane (x right, y down),
    /// `(-sin angle, cos angle)`.
    pub(super) fn set(&mut self, angle: f64, placement: Option<GrainPlacement>) {
        self.angle = angle;
        self.placement = placement;
    }

    pub fn warp(&self) -> Point {
        let (sin, cos) = self.angle.to_radians().sin_cos();
        Point::new(-sin + 0.0, cos)
    }

    /// The weft direction: the warp turned by -90°, `(cos angle, sin angle)`.
    pub fn weft(&self) -> Point {
        let (sin, cos) = self.angle.to_radians().sin_cos();
        Point::new(cos, sin)
    }
}

/// An angle in degrees as the engine keeps it: in (-90, 90] (a grainline has no direction).
/// `None` if it is not a number.
pub fn normalize_angle(angle: f64) -> Option<f64> {
    if !angle.is_finite() {
        return None;
    }
    let mut a = angle % 180.0;
    if a <= -90.0 {
        a += 180.0;
    } else if a > 90.0 {
        a -= 180.0;
    }
    Some(a + 0.0)
}

impl Piece {
    pub fn grainline(&self) -> &Grainline {
        &self.grainline
    }

    /// The warp direction of the fabric on this piece: a unit vector in the pattern plane.
    /// The weft is `grainline().weft()`.
    pub fn grain_direction(&self) -> Point {
        self.grainline.warp()
    }

    /// Where the canvas draws the grainline: the user's placement, or the center of the bounding
    /// box and [`AUTOMATIC_LENGTH`] of the piece's length along the grain.
    pub fn grainline_placement(&self) -> GrainPlacement {
        if let Some(placement) = self.grainline.placement {
            return placement;
        }
        let path = self.path();
        let warp = self.grainline.warp();
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        path.flatten(0.1, |p| {
            let along = p.x * warp.x + p.y * warp.y;
            low = low.min(along);
            high = high.max(along);
        });
        GrainPlacement {
            center: path.bounds().center(),
            length: AUTOMATIC_LENGTH * (high - low).max(0.0),
        }
    }

    /// Sets the angle (degrees), and keeps the placement. True if it changed.
    pub(crate) fn set_grain_angle(&mut self, angle: f64) -> Result<bool, CommandError> {
        let angle = normalize_angle(angle).ok_or(CommandError::AngleNotValid)?;
        let changed = angle != self.grainline.angle;
        self.grainline.angle = angle;
        Ok(changed)
    }

    /// Sets the angle (degrees) and the placement (`None`: the center of the piece).
    pub(crate) fn set_grainline(
        &mut self,
        angle: f64,
        placement: Option<GrainPlacement>,
    ) -> Result<bool, CommandError> {
        let angle = normalize_angle(angle).ok_or(CommandError::AngleNotValid)?;
        if placement.is_some_and(|p| !valid_placement(p)) {
            return Err(CommandError::GrainlineNotValid);
        }
        let next = Grainline { angle, placement };
        let changed = next != self.grainline;
        self.grainline = next;
        Ok(changed)
    }

    /// A move of every outline point by `delta` moves the piece: a placed grainline moves too.
    pub(crate) fn move_grainline_with(
        &mut self,
        moved: &std::collections::BTreeSet<PointId>,
        delta: Point,
    ) {
        let all = self.outline.iter().all(|s| moved.contains(&s.start));
        if let (true, Some(placement)) = (all, &mut self.grainline.placement) {
            placement.center =
                Point::new(placement.center.x + delta.x, placement.center.y + delta.y);
        }
    }

    /// Checks the grainline of a piece read from a file, and puts its angle in (-90, 90].
    pub(crate) fn check_loaded_grain(&mut self) -> Result<(), String> {
        self.grainline.angle = normalize_angle(self.grainline.angle)
            .ok_or_else(|| "the grainline angle is not a number".to_owned())?;
        if self
            .grainline
            .placement
            .is_some_and(|p| !valid_placement(p))
        {
            return Err("the grainline placement is not valid".to_owned());
        }
        Ok(())
    }
}

fn valid_placement(placement: GrainPlacement) -> bool {
    let GrainPlacement { center, length } = placement;
    center.is_finite()
        && center.x.abs() <= MAX_COORDINATE
        && center.y.abs() <= MAX_COORDINATE
        && length.is_finite()
        && (MIN_GRAIN_LENGTH..=4.0 * MAX_COORDINATE).contains(&length)
}
