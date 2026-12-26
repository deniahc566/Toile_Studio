//! Arrangement points (ticket 14): where pieces go on the avatar before the drape. The UI says
//! "placement point".
//!
//! Each point belongs to a body part (the torso, the hips, an upper arm, a thigh) and has a
//! position on the body surface, the outward normal there, and a **wrap cylinder**: an axis along
//! the body part and a radius that encloses the part. A placed piece is bent on that cylinder, at
//! `radius + offset` from the axis, so it is never inside the body (ticket 15 must not start
//! with cloth inside the avatar; ticket 16 pulls the placed pieces together).
//!
//! Nothing here is typed by hand: [`derive_points`] derives every point from a mannequin's signed
//! distance function (`mannequin.rs`, a [`Shape`]: the project's measurements, ticket 44) and its
//! proportions (bust, waist and hip lines, shoulder, elbow, hip joint and knee). For each part it
//! samples the outer surface around the part's bone line, finds the most prominent place on the
//! point's side (the bust, the shoulder blades …) and makes the smallest cylinder that touches
//! the body there (with [`MARGIN`]) and holds all of the part. A point on the avatar's right side
//! is the mirror image of its left twin. It takes about 40 ms natively; the app makes the points
//! of a new shape in a worker, with its mesh (`crate::Avatar`). [`points`] are the points of the
//! default mannequin, made at the first call.
//!
//! The piece frame. Seen from outside the body, looking at the point: a piece's pattern x (right)
//! goes around the cylinder to the right ([`ArrangementPoint::across`]), its pattern y (down)
//! goes down the axis, and the right side of the fabric faces out. This is the same as the mesh
//! convention (pattern (x, y) → 3D (x, −y) seen from +z): the triangles stay counterclockwise
//! seen from outside. [`ArrangementPoint::wrap`] maps pattern points to 3D; the engine's
//! `placed_positions` calls it with a piece's mesh and its saved placement.
//!
//! Left and right are the avatar's: its left side is +x.

use std::f64::consts::TAU;

use glam::{DVec2, DVec3, Vec3};

use crate::mannequin::{self, Measurement, Shape, outer_surface};

/// The distance of a placed piece from its wrap cylinder when it is placed, mm.
pub const DEFAULT_OFFSET_MM: f64 = 30.0;
/// The smallest and largest offsets, mm.
pub const MIN_OFFSET_MM: f64 = 0.0;
pub const MAX_OFFSET_MM: f64 = 500.0;
/// The room between the body and a wrap cylinder where they touch, metres.
pub const MARGIN: f64 = 0.002;

/// A wrap cylinder: an axis along a body part and a radius that encloses the part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cylinder {
    /// The point of the axis at the height of the arrangement point, metres.
    pub origin: Vec3,
    /// Unit vector along the axis, up the body part (toward the head, or toward the shoulder or
    /// the hip): a piece's pattern y (down) goes the other way.
    pub axis: Vec3,
    /// Metres. The body part is inside the cylinder over the length that the point covers.
    pub radius: f32,
}

/// One arrangement point of the avatar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrangementPoint {
    /// The key that a placement saves ("torso-front"). It never changes. The app's catalogs have
    /// its name (ticket 39: `placementPoint.<key>`, "Front torso").
    pub key: &'static str,
    /// On the body surface, metres.
    pub position: Vec3,
    /// The outward unit normal of the body at `position`.
    pub normal: Vec3,
    pub cylinder: Cylinder,
    /// Unit vector, perpendicular to the axis, from the axis toward the point: the center of a
    /// placed piece (without shift) is at `cylinder.origin + facing × (radius + offset)`.
    pub facing: Vec3,
}

/// How a piece lies at its arrangement point (the engine's `Placement` without the point key).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wrap {
    /// The distance from the wrap cylinder, mm.
    pub offset_mm: f64,
    /// Moves the piece on the cylinder, mm: x around it (to the right, seen from outside), y up
    /// along the axis.
    pub shift_mm: DVec2,
    /// Turns the piece about its center, degrees, counterclockwise seen from outside.
    pub rotation_deg: f64,
    /// Mirrors the piece (left and right change): its other side faces out.
    pub flip: bool,
}

impl Default for Wrap {
    fn default() -> Self {
        Self {
            offset_mm: DEFAULT_OFFSET_MM,
            shift_mm: DVec2::ZERO,
            rotation_deg: 0.0,
            flip: false,
        }
    }
}

/// The keys of the arrangement points, in UI order (left side before right side). The engine
/// checks saved placements against them without making the geometry.
pub const KEYS: [&str; 10] = [
    "torso-front",
    "torso-back",
    "hips-front",
    "hips-back",
    "arm-left",
    "arm-right",
    "thigh-left-front",
    "thigh-left-back",
    "thigh-right-front",
    "thigh-right-back",
];

/// True if `key` is the key of an arrangement point (no geometry is made).
pub fn is_key(key: &str) -> bool {
    KEYS.contains(&key)
}

/// The points on the avatar's right side, each the mirror image of its left twin (right, left).
pub const TWINS: [(&str, &str); 3] = [
    ("arm-right", "arm-left"),
    ("thigh-right-front", "thigh-left-front"),
    ("thigh-right-back", "thigh-left-back"),
];

/// The arrangement points of `shape`, in the order of [`KEYS`].
pub fn derive_points(shape: &Shape) -> Vec<ArrangementPoint> {
    let mut made: Vec<ArrangementPoint> = bands(shape)
        .iter()
        .flat_map(|band| derive(shape, band))
        .collect();
    for (right, left) in TWINS {
        let left = made
            .iter()
            .find(|p| p.key == left)
            .expect("the left twin is derived");
        made.push(mirrored(left, right));
    }
    KEYS.map(|key| {
        *made
            .iter()
            .find(|p| p.key == key)
            .expect("every key is made")
    })
    .to_vec()
}

/// `point` mirrored to the other side of the avatar (x → −x), with the key `key`.
fn mirrored(point: &ArrangementPoint, key: &'static str) -> ArrangementPoint {
    let mirror = |v: Vec3| Vec3::new(-v.x, v.y, v.z);
    ArrangementPoint {
        key,
        position: mirror(point.position),
        normal: mirror(point.normal),
        cylinder: Cylinder {
            origin: mirror(point.cylinder.origin),
            axis: mirror(point.cylinder.axis),
            radius: point.cylinder.radius,
        },
        facing: mirror(point.facing),
    }
}

/// The center of the bounding box of `points`, `None` without points.
fn center(points: &[DVec2]) -> Option<DVec2> {
    let &first = points.first()?;
    let (min, max) = points
        .iter()
        .fold((first, first), |(min, max), &p| (min.min(p), max.max(p)));
    Some((min + max) * 0.5)
}

/// The point for a piece that is placed without a choice ("Place on avatar"), from its name:
/// "Back" goes to the back, "Sleeve" to an arm, "Skirt" to the hips, "Trousers" to a thigh;
/// "right" chooses the avatar's right side. Else the front torso.
pub fn suggested_point(piece_name: &str) -> &'static str {
    let name = piece_name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    let back = has(&["back"]);
    let right = has(&["right"]);
    if has(&["sleeve", "arm"]) {
        if right { "arm-right" } else { "arm-left" }
    } else if has(&["trouser", "pant", "short", "leg"]) {
        match (right, back) {
            (false, false) => "thigh-left-front",
            (false, true) => "thigh-left-back",
            (true, false) => "thigh-right-front",
            (true, true) => "thigh-right-back",
        }
    } else if has(&["skirt", "hip"]) {
        if back { "hips-back" } else { "hips-front" }
    } else if back {
        "torso-back"
    } else {
        "torso-front"
    }
}

impl ArrangementPoint {
    /// Unit vector around the cylinder at the point, to the right seen from outside
    /// (`axis × facing`): where a piece's pattern x goes.
    pub fn across(&self) -> Vec3 {
        self.cylinder.axis.cross(self.facing)
    }

    /// The radius at which a piece with this offset lies, metres.
    pub fn wrap_radius(&self, offset_mm: f64) -> f64 {
        f64::from(self.cylinder.radius) + offset_mm.max(0.0) / 1000.0
    }

    /// Maps pattern points (mm, x right, y down) to 3D (metres): the center of their bounding
    /// box goes to the point (plus `wrap.shift_mm`), pattern x bends around the cylinder (arc
    /// length kept, at `radius + offset`), pattern y runs down the axis. Rotation is about that
    /// center, after the flip. Same length and order as `points_mm`.
    pub fn wrap(&self, points_mm: &[DVec2], wrap: &Wrap) -> Vec<Vec3> {
        let Some(center) = center(points_mm) else {
            return Vec::new();
        };
        let frame = Frame::new(self, wrap);
        points_mm
            .iter()
            .map(|&p| frame.position(p - center).as_vec3())
            .collect()
    }

    /// As [`Self::wrap`] for points off the pattern plane: each of `lifted` is a pattern point
    /// (mm, as `points_mm`) and a height (mm) over it, toward who looks at the pattern. The
    /// center stays that of `points_mm`. A folded piece's start (v2 ticket 23).
    pub fn wrap_lifted(
        &self,
        points_mm: &[DVec2],
        lifted: &[(DVec2, f64)],
        wrap: &Wrap,
    ) -> Vec<Vec3> {
        let Some(center) = center(points_mm) else {
            return Vec::new();
        };
        let frame = Frame::new(self, wrap);
        // A flipped piece shows its other side: toward who looks at the pattern is inward.
        let out = if wrap.flip { -0.001 } else { 0.001 };
        lifted
            .iter()
            .map(|&(p, height)| frame.lifted(p - center, height * out).as_vec3())
            .collect()
    }

    /// The 3D position of a place on the wrap cylinder at `radius` metres from the axis:
    /// `around` metres of arc to the right of the point (seen from outside) and `along` metres up.
    pub fn on_cylinder(&self, around: f64, along: f64, radius: f64) -> DVec3 {
        let axis = self.cylinder.axis.as_dvec3();
        let facing = self.facing.as_dvec3();
        let angle = around / radius.max(1e-6);
        self.cylinder.origin.as_dvec3()
            + axis * along
            + (facing * angle.cos() + axis.cross(facing) * angle.sin()) * radius
    }

    /// The inverse of [`Self::on_cylinder`] for any 3D position: the arc (at `radius`) and the
    /// height of its place around the axis, metres. The arc is in (−π, π] × radius.
    pub fn cylinder_coordinates(&self, position: DVec3, radius: f64) -> (f64, f64) {
        let axis = self.cylinder.axis.as_dvec3();
        let facing = self.facing.as_dvec3();
        let relative = position - self.cylinder.origin.as_dvec3();
        let along = relative.dot(axis);
        let radial = relative - axis * along;
        let angle = radial.dot(axis.cross(facing)).atan2(radial.dot(facing));
        (angle * radius, along)
    }

    /// Where a ray (origin, unit direction) meets the cylinder of `radius` around the axis, the
    /// near side first; if it misses, the place on the cylinder nearest to the ray. For a drag on
    /// a placed piece.
    pub fn ray_on_cylinder(&self, origin: DVec3, direction: DVec3, radius: f64) -> DVec3 {
        let axis = self.cylinder.axis.as_dvec3();
        let center = self.cylinder.origin.as_dvec3();
        let perpendicular = |v: DVec3| v - axis * v.dot(axis);
        let (o, d) = (perpendicular(origin - center), perpendicular(direction));
        let a = d.length_squared();
        let b = 2.0 * o.dot(d);
        let c = o.length_squared() - radius * radius;
        let discriminant = b * b - 4.0 * a * c;
        let t = if a < 1e-12 {
            0.0
        } else if discriminant >= 0.0 {
            let near = (-b - discriminant.sqrt()) / (2.0 * a);
            if near > 0.0 {
                near
            } else {
                (-b + discriminant.sqrt()) / (2.0 * a)
            }
        } else {
            // The point of the ray nearest to the axis.
            -b / (2.0 * a)
        };
        origin + direction * t.max(0.0)
    }
}

/// The wrap of one piece at one point: pattern offsets (mm from the piece center) to 3D.
struct Frame {
    origin: DVec3,
    axis: DVec3,
    facing: DVec3,
    across: DVec3,
    radius: f64,
    shift: DVec2,
    cos: f64,
    sin: f64,
    flip: bool,
}

impl Frame {
    fn new(point: &ArrangementPoint, wrap: &Wrap) -> Self {
        let axis = point.cylinder.axis.as_dvec3();
        let facing = point.facing.as_dvec3();
        let (sin, cos) = wrap.rotation_deg.to_radians().sin_cos();
        Self {
            origin: point.cylinder.origin.as_dvec3(),
            axis,
            facing,
            across: axis.cross(facing),
            radius: point.wrap_radius(wrap.offset_mm),
            shift: wrap.shift_mm / 1000.0,
            cos,
            sin,
            flip: wrap.flip,
        }
    }

    /// `offset`: mm from the piece center in pattern axes (x right, y down).
    fn position(&self, offset: DVec2) -> DVec3 {
        self.lifted(offset, 0.0)
    }

    /// [`Self::position`], `lift` metres farther from the axis.
    fn lifted(&self, offset: DVec2, lift: f64) -> DVec3 {
        // Metres in the piece frame: u to the right, v up.
        let u = if self.flip { -offset.x } else { offset.x } / 1000.0;
        let v = -offset.y / 1000.0;
        let around = u * self.cos - v * self.sin + self.shift.x;
        let along = u * self.sin + v * self.cos + self.shift.y;
        let angle = around / self.radius;
        self.origin
            + self.axis * along
            + (self.facing * angle.cos() + self.across * angle.sin()) * (self.radius + lift)
    }
}

// ---- Deriving the points from the mannequin ----

/// Which signed distance function a cylinder encloses.
#[derive(Debug, Clone, Copy)]
enum Part {
    /// The body without the arms.
    Trunk,
    /// The left arm.
    Arm,
    /// The left leg.
    Leg,
}

impl Part {
    fn distance(self, shape: &Shape, p: DVec3) -> f64 {
        match self {
            Part::Trunk => shape.trunk_distance(p),
            Part::Arm => shape.arm_distance(p),
            Part::Leg => shape.leg_distance(p),
        }
    }
}

/// A band of a body part on the avatar's left side or its middle, and the points on it (a front
/// and a back, or one side): the cylinder of each point holds the band, and the points of a band
/// share its surface samples.
#[derive(Debug, Clone)]
struct Band {
    part: Part,
    /// A point of the part's bone line (inside the body) and the direction up the part.
    origin: DVec3,
    axis: DVec3,
    /// The length of the bone line that the cylinders hold, metres from `origin` along `axis`
    /// (the part of the body that a piece at one of its points covers).
    band: [f64; 2],
    /// Where the points are along the bone line, metres from `origin`.
    at: f64,
    /// Each point's key and the side of the part that it is on (made perpendicular to the axis).
    sides: Vec<(&'static str, DVec3)>,
}

fn bands(shape: &Shape) -> Vec<Band> {
    let s = shape.scale();
    let [bust_y, waist_y, hip_y] =
        [Measurement::Bust, Measurement::Waist, Measurement::Hip].map(|m| shape.line_y(m));
    let (shoulder, upper_arm) = (shape.shoulder_joint(), shape.upper_arm());
    let (hip_joint, knee) = (shape.hip_joint(), shape.knee());
    let torso_center = |y: f64| DVec3::new(0.0, 0.0, shape.torso_center_z(y));
    // The upper arm and the thigh: up the part.
    let arm_up = -mannequin::arm_direction();
    let thigh_up = (hip_joint - knee).normalize();
    let thigh_length = hip_joint.distance(knee);
    let front_back = |front, back| vec![(front, DVec3::Z), (back, -DVec3::Z)];
    vec![
        // The torso from the waist to the shoulders.
        Band {
            part: Part::Trunk,
            origin: torso_center(bust_y),
            axis: DVec3::Y,
            band: [waist_y, shoulder.y + 0.02 * s],
            at: bust_y,
            sides: front_back("torso-front", "torso-back"),
        },
        // The hips from the top of the thighs to the waist.
        Band {
            part: Part::Trunk,
            origin: torso_center(hip_y),
            axis: DVec3::Y,
            band: [hip_y - 0.06 * s, waist_y],
            at: hip_y,
            sides: front_back("hips-front", "hips-back"),
        },
        // The upper arm from above the elbow to below the armpit.
        Band {
            part: Part::Arm,
            origin: shoulder,
            axis: arm_up,
            band: [-upper_arm + 0.02 * s, -0.08 * s],
            at: -upper_arm * 0.5,
            sides: vec![("arm-left", arm_up.cross(DVec3::Z))],
        },
        // The thigh from above the knee to below the crotch.
        Band {
            part: Part::Leg,
            origin: hip_joint,
            axis: thigh_up,
            band: [-thigh_length + 0.03 * s, -0.12 * s],
            // Low enough that a piece there stays clear of where the thighs are near each other.
            at: -thigh_length * 0.6,
            sides: front_back("thigh-left-front", "thigh-left-back"),
        },
    ]
}

/// Heights and directions of the surface samples around a bone line.
const HEIGHTS: usize = 16;
const ANGLES: usize = 64;
/// Rays start this far from the bone line, metres (outside every part), and end with this many
/// halvings of the last step (under 0.01 µm). A nearer start or fewer halvings move the points
/// (of the default mannequin too) by more than an f32 step, so they stay.
const REACH: f64 = 0.5;
const HALVINGS: usize = 16;

/// The points of one band: the outer surface of the part sampled once around its bone line (in
/// the frame of the band's first side), then for each side the cylinder and the point.
fn derive(shape: &Shape, band: &Band) -> Vec<ArrangementPoint> {
    let axis = band.axis.normalize();
    let frame = |side: DVec3| {
        let facing = (side - axis * side.dot(axis)).normalize();
        (facing, axis.cross(facing))
    };
    let bone = |h: f64| band.origin + axis * h;

    // The outer surface of the part around its bone line.
    let (facing, across) = frame(band.sides[0].1);
    let mut samples = Vec::with_capacity((HEIGHTS + 1) * ANGLES);
    for i in 0..=HEIGHTS {
        let h = band.band[0] + (band.band[1] - band.band[0]) * i as f64 / HEIGHTS as f64;
        for j in 0..ANGLES {
            let angle = TAU * j as f64 / ANGLES as f64;
            let direction = facing * angle.cos() + across * angle.sin();
            let reach = outer_surface(
                |p| band.part.distance(shape, p),
                bone(h),
                direction,
                REACH,
                HALVINGS,
            )
            .expect("the bone line is inside its part");
            samples.push(direction * reach);
        }
    }
    band.sides
        .iter()
        .map(|&(key, side)| {
            let (facing, across) = frame(side);
            // The cylinder touches the most prominent place on the point's side (plus the
            // margin) and holds every sample: for a sample `forward` behind that tangent line
            // and `lateral` to the side, a circle of radius r through the tangent place holds it
            // if lateral² + forward² ≤ 2 r |forward|.
            let front = samples
                .iter()
                .map(|s| s.dot(facing))
                .fold(f64::MIN, f64::max)
                + MARGIN;
            let radius = samples
                .iter()
                .map(|s| {
                    let forward = s.dot(facing) - front;
                    let lateral = s.dot(across);
                    (lateral * lateral + forward * forward) / (-2.0 * forward)
                })
                .fold(0.0, f64::max)
                // The samples are some millimetres apart: room for the surface between them.
                + MARGIN;
            let origin = bone(band.at) + facing * (front - radius);
            // The point itself: on the surface of the whole body, on its side of the bone line.
            let reach = outer_surface(
                |p| shape.distance(p),
                bone(band.at),
                facing,
                REACH,
                HALVINGS,
            )
            .expect("the bone line is inside the body");
            let position = bone(band.at) + facing * reach;
            ArrangementPoint {
                key,
                position: position.as_vec3(),
                normal: shape.gradient(position).normalize().as_vec3(),
                cylinder: Cylinder {
                    origin: origin.as_vec3(),
                    axis: axis.as_vec3(),
                    radius: radius as f32,
                },
                facing: facing.as_vec3(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default avatar's points, and its distance.
    fn points() -> &'static [ArrangementPoint] {
        crate::Avatar::sample().points()
    }

    fn sample_point(key: &str) -> Option<&'static ArrangementPoint> {
        crate::Avatar::sample().point(key)
    }

    fn body_distance(p: DVec3) -> f64 {
        Shape::sample().distance(p)
    }

    /// A rectangle of `width` × `height` mm as a grid of points every `step` mm (a mesh's
    /// vertices), with the rectangle's outline in order first.
    fn grid(width: f64, height: f64, step: f64) -> Vec<DVec2> {
        let nx = (width / step).ceil() as usize;
        let ny = (height / step).ceil() as usize;
        let mut points = Vec::new();
        for j in 0..=ny {
            for i in 0..=nx {
                points.push(DVec2::new(
                    width * i as f64 / nx as f64,
                    height * j as f64 / ny as f64,
                ));
            }
        }
        points
    }

    /// The size of a typical piece at each point (around × along, mm): a bodice half, a skirt
    /// panel, the upper part of a sleeve, the thigh part of a trouser leg.
    fn piece_size(key: &str) -> (f64, f64) {
        match key {
            "torso-front" | "torso-back" => (360.0, 360.0),
            "hips-front" | "hips-back" => (380.0, 240.0),
            k if k.starts_with("arm") => (240.0, 160.0),
            _ => (160.0, 200.0),
        }
    }

    #[test]
    fn there_is_one_point_per_key() {
        let points = points();
        assert_eq!(points.len(), KEYS.len());
        for (point, key) in points.iter().zip(KEYS) {
            assert_eq!(point.key, key);
            assert_eq!(sample_point(key), Some(point));
        }
        assert_eq!(sample_point("elbow"), None);
        assert!(!is_key("Torso-front"));
    }

    #[test]
    fn each_point_is_on_the_surface_and_faces_out() {
        for point in points() {
            let position = point.position.as_dvec3();
            let distance = body_distance(position);
            assert!(distance.abs() < 0.002, "{}: {distance} m", point.key);
            assert!((point.normal.length() - 1.0).abs() < 1e-4, "{}", point.key);
            assert!(
                point.normal.dot(point.facing) > 0.5,
                "{}: the normal {} and the side {}",
                point.key,
                point.normal,
                point.facing
            );
            // Outside the body along the normal, inside behind it.
            assert!(body_distance(position + point.normal.as_dvec3() * 0.01) > 0.005);
            assert!(body_distance(position - point.normal.as_dvec3() * 0.01) < 0.0);
            // The axis is a unit vector across the facing.
            assert!((point.cylinder.axis.length() - 1.0).abs() < 1e-5);
            assert!(point.cylinder.axis.dot(point.facing).abs() < 1e-5);
        }
    }

    #[test]
    fn the_points_are_where_their_names_say() {
        let at = |key: &str| sample_point(key).unwrap();
        let (front, back) = (at("torso-front"), at("torso-back"));
        assert!(front.position.z > 0.08 && back.position.z < -0.08);
        assert!((front.position.y - 1.26).abs() < 0.01, "at the bust line");
        assert_eq!(front.cylinder.axis, Vec3::Y);
        assert!(at("hips-front").position.y < at("torso-front").position.y - 0.3);
        // The avatar's left is +x; the right side mirrors it.
        let (left, right) = (at("arm-left"), at("arm-right"));
        assert!(left.position.x > 0.25);
        assert_eq!(right.position, left.position * Vec3::new(-1.0, 1.0, 1.0));
        assert_eq!(right.cylinder.radius, left.cylinder.radius);
        assert!(at("thigh-left-front").position.x > 0.05);
        assert!(at("thigh-right-back").position.x < -0.05);
        assert!(at("thigh-right-back").position.z < 0.0);
        // "Right, seen from outside": +x from the front, −x from the back.
        assert!(front.across().x > 0.99 && back.across().x < -0.99);
        // A sleeve's pattern y goes down the arm, toward the hand.
        assert!(left.cylinder.axis.y > 0.5 && left.cylinder.axis.x < 0.0);
    }

    #[test]
    fn each_cylinder_encloses_its_part() {
        let shape = Shape::sample();
        let point = |key: &str| sample_point(key).unwrap();
        for band in bands(shape) {
            for &(key, side) in &band.sides {
                let point = point(key);
                let axis = point.cylinder.axis.as_dvec3();
                let origin = point.cylinder.origin.as_dvec3();
                let radius = f64::from(point.cylinder.radius);
                assert!(radius > 0.03 && radius < 1.5, "{key}: {radius} m");
                // Sample the part again, finer than the derivation.
                let up = band.axis.normalize();
                let facing = (side - up * side.dot(up)).normalize();
                let across = up.cross(facing);
                for i in 0..=30 {
                    let h = band.band[0] + (band.band[1] - band.band[0]) * i as f64 / 30.0;
                    for j in 0..90 {
                        let angle = TAU * j as f64 / 90.0;
                        let direction = facing * angle.cos() + across * angle.sin();
                        let start = band.origin + up * h;
                        let reach = outer_surface(
                            |p| band.part.distance(shape, p),
                            start,
                            direction,
                            REACH,
                            HALVINGS,
                        )
                        .unwrap();
                        let relative = start + direction * reach - origin;
                        let off_axis = (relative - axis * relative.dot(axis)).length();
                        assert!(
                            off_axis <= radius + 0.001,
                            "{key}: a surface point {off_axis} m from the axis, radius {radius} m"
                        );
                    }
                }
                // The cylinder touches the part where it is most prominent on the point's side.
                let point_reach = (point.position.as_dvec3() - origin).dot(point.facing.as_dvec3());
                assert!(point_reach <= radius, "{key}");
            }
        }
        // The right side is the mirror image of the left: its cylinders hold the right parts.
        for (right, left) in TWINS {
            assert_eq!(*point(right), mirrored(point(left), right));
        }
    }

    #[test]
    fn a_wrapped_piece_keeps_its_lengths() {
        let point = sample_point("arm-left").unwrap();
        let (width, height) = (200.0, 120.0);
        let corners = [
            DVec2::new(0.0, 0.0),
            DVec2::new(width, 0.0),
            DVec2::new(width, height),
            DVec2::new(0.0, height),
        ];
        // Each edge as a polyline of 10 mm steps (a mesh's outline vertices).
        let mut outline = Vec::new();
        for k in 0..4 {
            let (a, b) = (corners[k], corners[(k + 1) % 4]);
            let steps = (a.distance(b) / 10.0).round() as usize;
            for s in 0..steps {
                outline.push(a.lerp(b, s as f64 / steps as f64));
            }
        }
        for wrap in [
            Wrap::default(),
            Wrap {
                offset_mm: 80.0,
                shift_mm: DVec2::new(40.0, -30.0),
                rotation_deg: 30.0,
                flip: true,
            },
        ] {
            let placed = point.wrap(&outline, &wrap);
            let n = outline.len();
            let length_2d: f64 = (0..n)
                .map(|i| outline[i].distance(outline[(i + 1) % n]))
                .sum();
            let length_3d: f64 = (0..n)
                .map(|i| f64::from(placed[i].distance(placed[(i + 1) % n])) * 1000.0)
                .sum();
            assert!(
                (length_3d / length_2d - 1.0).abs() < 0.005,
                "{length_3d} mm in 3D, {length_2d} mm in 2D"
            );
            // Every vertex is on the cylinder of radius + offset.
            let radius = point.wrap_radius(wrap.offset_mm);
            for p in &placed {
                let relative = p.as_dvec3() - point.cylinder.origin.as_dvec3();
                let axis = point.cylinder.axis.as_dvec3();
                let off_axis = (relative - axis * relative.dot(axis)).length();
                assert!((off_axis - radius).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn the_center_goes_to_the_point_and_the_right_side_faces_out() {
        for point in points() {
            let piece = [
                DVec2::new(100.0, 50.0),
                DVec2::new(200.0, 50.0),
                DVec2::new(200.0, 150.0),
                DVec2::new(100.0, 150.0),
            ];
            let wrap = Wrap::default();
            let placed = point.wrap(&[DVec2::new(150.0, 100.0)], &wrap)[0];
            let center =
                point.cylinder.origin + point.facing * point.wrap_radius(wrap.offset_mm) as f32;
            assert!(placed.distance(center) < 1e-5, "{}", point.key);
            // The gap to the body at the point is at least the offset.
            let gap = placed.distance(point.position);
            assert!(gap >= 0.030, "{}: {gap} m", point.key);
            // Pattern x goes "right, seen from outside"; pattern y goes down the axis.
            let corners = point.wrap(&piece, &wrap);
            assert!((corners[1] - corners[0]).dot(point.across()) > 0.08);
            assert!((corners[3] - corners[0]).dot(point.cylinder.axis) < -0.099);
            // A triangle that is counterclockwise on the screen (as the mesher makes them) is
            // counterclockwise seen from outside: its normal faces out.
            let normal = (corners[3] - corners[0]).cross(corners[2] - corners[0]);
            assert!(normal.dot(point.facing) > 0.0, "{}", point.key);
            // A flipped piece shows its other side.
            let flipped = point.wrap(&piece, &Wrap { flip: true, ..wrap });
            let normal = (flipped[3] - flipped[0]).cross(flipped[2] - flipped[0]);
            assert!(normal.dot(point.facing) < 0.0, "{}", point.key);
        }
    }

    #[test]
    fn rotation_and_shift_move_the_piece_on_the_cylinder() {
        let point = sample_point("torso-front").unwrap();
        let piece = [DVec2::new(0.0, 0.0), DVec2::new(100.0, 0.0)];
        // Turned 90° counterclockwise (seen from outside), the top edge goes up the axis.
        let turned = point.wrap(
            &piece,
            &Wrap {
                rotation_deg: 90.0,
                ..Wrap::default()
            },
        );
        let edge = turned[1] - turned[0];
        assert!(edge.dot(point.cylinder.axis) > 0.099, "{edge}");
        // A shift up the axis and around to the right.
        let radius = point.wrap_radius(DEFAULT_OFFSET_MM);
        let shifted = point.wrap(
            &[DVec2::ZERO],
            &Wrap {
                shift_mm: DVec2::new(50.0, 20.0),
                ..Wrap::default()
            },
        )[0];
        let (around, along) = point.cylinder_coordinates(shifted.as_dvec3(), radius);
        assert!((around - 0.05).abs() < 1e-6 && (along - 0.02).abs() < 1e-6);
        let back = point.on_cylinder(around, along, radius);
        assert!(back.distance(shifted.as_dvec3()) < 1e-6);
    }

    #[test]
    fn a_ray_meets_the_cylinder_on_its_near_side() {
        let point = sample_point("torso-front").unwrap();
        let radius = point.wrap_radius(DEFAULT_OFFSET_MM);
        let target = point.on_cylinder(0.03, -0.05, radius);
        let eye = target + point.facing.as_dvec3() * 2.0 + DVec3::new(0.1, 0.2, 0.0);
        let hit = point.ray_on_cylinder(eye, (target - eye).normalize(), radius);
        assert!(hit.distance(target) < 1e-6, "{hit} {target}");
        // A ray that misses goes to the nearest place.
        let miss = point.ray_on_cylinder(eye, DVec3::X, radius);
        assert!(miss.is_finite());
    }

    #[test]
    fn wrapped_pieces_are_outside_the_body() {
        for point in points() {
            let (width, height) = piece_size(point.key);
            let piece = grid(width, height, 10.0);
            // At the default offset, a typical piece is at least 5 mm from the body; turned and
            // flipped, it is still outside.
            for (wrap, least) in [
                (Wrap::default(), 0.005),
                (
                    Wrap {
                        rotation_deg: 90.0,
                        flip: true,
                        ..Wrap::default()
                    },
                    0.0,
                ),
            ] {
                let placed = point.wrap(&piece, &wrap);
                let closest = placed
                    .iter()
                    .map(|p| body_distance(p.as_dvec3()))
                    .fold(f64::MAX, f64::min);
                assert!(
                    closest > least,
                    "{} with {wrap:?}: a vertex {closest} m from the body",
                    point.key
                );
            }
        }
    }

    #[test]
    fn suggested_points_follow_the_piece_name() {
        for (name, key) in [
            ("Piece 1", "torso-front"),
            ("Front bodice", "torso-front"),
            ("Back bodice", "torso-back"),
            ("BACK", "torso-back"),
            ("Sleeve", "arm-left"),
            ("Right sleeve", "arm-right"),
            ("Skirt front", "hips-front"),
            ("Skirt back", "hips-back"),
            ("Trousers front", "thigh-left-front"),
            ("Pants back right", "thigh-right-back"),
        ] {
            assert_eq!(suggested_point(name), key, "{name}");
            assert!(is_key(suggested_point(name)));
        }
    }
}
