//! The person (v2 ticket 22): a human body, head, hair and shoes that are drawn in place of the
//! mannequin. The cloth does not see it: it collides with [`Shape`] as before. The person is a
//! triangle mesh that is fitted to a shape.
//!
//! - **The asset** (`assets/person/<kind>.person`, made by `scripts/make-person.py` and the
//!   binary `make-person` from MakeHuman's CC0 data) holds the person laid on the kind's default
//!   mannequin, and for each body vertex what the fit does with it. The hair is a file of its
//!   own for each style (`<kind>-<style>.hair`, [`Person::set_hair`]).
//! - **The frame** ([`Frame`]) is what moves from one body to another: the heights of the
//!   landmarks, the torso's sections, and the joints of the arm and the leg.
//! - **The fit** ([`Person::fit`]) moves the person from the default's frame to the shape's frame.
//!   The person keeps its **own form**: the covered skin (from the base of the neck to the wrists
//!   and the ankles) is only pushed in where it would come out of the shape. Only where cloth lies
//!   close (bust, under-bust, waist, hip, the upper back, the tops of the shoulders near the neck:
//!   [`Body::close`]) is it also pulled out, to a few millimetres under the surface. Arms,
//!   shoulders, legs and the crotch can lie deeper: a garment that hangs loose does not show it.
//!   The head, the hands, the feet, the hair and the shoes move with their joint. The head and
//!   what is on it keep their share of the height, also where the mannequin's head is smaller.
//! - **The base layer** is painted in the skin texture (`scripts/make-person.py`).
//!
//! The pose and the frame of the left side serve both sides: the fit is symmetric.

use std::fmt;

use glam::{DVec3, Vec3};

use crate::body::{BodyKind, Measurement};
use crate::mannequin::Shape;

/// The bytes of a `.person` file start with this.
const MAGIC: &[u8; 4] = b"TPSN";
/// The bytes of a `.hair` file start with this.
const HAIR_MAGIC: &[u8; 4] = b"TPSH";
const VERSION: u32 = 5;
const HAIR_VERSION: u32 = 2;

/// The number of numbers of a [`Frame`] in a file.
const FRAME_FLOATS: usize = 53;

/// How far under the shape's surface skin that keeps its own form stays at least, metres.
const MARGIN: f64 = 0.001;

/// The torso's sections of a frame are at these levels (indices into [`Frame::levels`]): crotch,
/// hip, waist, bust, shoulder, base of the neck.
pub const SECTION_LEVELS: [usize; 6] = [3, 4, 5, 6, 7, 8];

/// What moves a person from one body to another, metres of the unit body (before `scale`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// The heights of: the floor, ankle, knee, crotch, hip line, waist line, bust line, shoulder
    /// joint, base of the neck, joint of the head, top of the head.
    pub levels: [f64; 11],
    /// The left arm's joints.
    pub shoulder: DVec3,
    pub elbow: DVec3,
    pub wrist: DVec3,
    /// The left leg's joints.
    pub hip: DVec3,
    pub knee: DVec3,
    pub ankle: DVec3,
    /// How far forward the joint of the head is.
    pub head_z: f64,
    /// Half width, half depth and forward offset of the torso at [`SECTION_LEVELS`].
    pub sections: [[f64; 3]; 6],
    /// The radius of the upper arm at the shoulder, and of the thigh at its top.
    pub arm_radius: f64,
    pub thigh_radius: f64,
    /// The factor of the leg from the knee down.
    pub lower_leg: f64,
    /// How far out from the line of the joints the thigh's middle is, above the knee.
    pub thigh_out: f64,
    /// The body is the unit body times this.
    pub scale: f64,
}

impl Frame {
    /// The frame of `shape`. `own` is the frame of the person: its head is as long as before,
    /// and hangs from the top of the shape.
    pub fn of(shape: &Shape, own: &Frame) -> Frame {
        let marks = shape.landmarks();
        let head = own.levels[10] - own.levels[9];
        let [floor, ankle, knee, hip, waist, bust, neck_base, top] = marks.levels;
        // The crotch is the person's own (the mannequin's legs join lower): at the same place
        // between the knee and the hip line.
        let crotch =
            knee + (hip - knee) * (own.levels[3] - own.levels[2]) / (own.levels[4] - own.levels[2]);
        Frame {
            levels: [
                floor,
                ankle,
                knee,
                crotch,
                hip,
                waist,
                bust,
                marks.shoulder.y,
                neck_base,
                top - head,
                top,
            ],
            shoulder: marks.shoulder,
            elbow: marks.elbow,
            wrist: marks.wrist,
            hip: marks.hip_joint,
            knee: marks.knee,
            ankle: marks.ankle,
            head_z: own.head_z,
            sections: marks.sections,
            arm_radius: marks.arm_radius,
            thigh_radius: marks.thigh_radius,
            lower_leg: marks.lower_leg,
            thigh_out: marks.thigh_out,
            scale: shape.scale(),
        }
    }

    fn to_array(self) -> [f64; FRAME_FLOATS] {
        let mut out = [0.0; FRAME_FLOATS];
        let joints = [
            self.shoulder,
            self.elbow,
            self.wrist,
            self.hip,
            self.knee,
            self.ankle,
        ];
        let values = self
            .levels
            .into_iter()
            .chain(joints.iter().flat_map(|j| j.to_array()))
            .chain([self.head_z])
            .chain(self.sections.into_iter().flatten())
            .chain([
                self.arm_radius,
                self.thigh_radius,
                self.scale,
                self.lower_leg,
                self.thigh_out,
            ]);
        for (slot, value) in out.iter_mut().zip(values) {
            *slot = value;
        }
        out
    }

    fn from_array(a: [f64; FRAME_FLOATS]) -> Frame {
        let joint = |i: usize| DVec3::new(a[11 + 3 * i], a[12 + 3 * i], a[13 + 3 * i]);
        Frame {
            levels: std::array::from_fn(|i| a[i]),
            shoulder: joint(0),
            elbow: joint(1),
            wrist: joint(2),
            hip: joint(3),
            knee: joint(4),
            ankle: joint(5),
            head_z: a[29],
            sections: std::array::from_fn(|i| std::array::from_fn(|k| a[30 + 3 * i + k])),
            arm_radius: a[48],
            thigh_radius: a[49],
            scale: a[50],
            lower_leg: a[51],
            thigh_out: a[52],
        }
    }

    /// The point of the body of frame `to` that the point `p` of the body of this frame becomes.
    /// `arm` and `head`: how much the point is of the arm and of the head (0 to 1).
    pub fn warp(&self, to: &Frame, p: DVec3, arm: f64, head: f64) -> DVec3 {
        let p = p / self.scale;
        let mut out = self.warp_trunk(to, p);
        // A point on the center line is of neither arm.
        let arm = arm * (p.x.abs() / 0.05).min(1.0);
        if arm > 0.0 {
            out = out.lerp(self.warp_arm(to, p), arm);
        }
        if head > 0.0 {
            // The head keeps its share of the height. A body with long legs or a long back is
            // the unit body stretched and then made smaller, its head with it.
            let joint = |f: &Frame| DVec3::new(0.0, f.levels[9], f.head_z);
            let size = to.levels[10] / self.levels[10];
            out = out.lerp((p - joint(self)) * size + joint(to), head);
        }
        out * to.scale
    }

    /// The height in `to` of the height `y`: straight between two landmarks.
    fn warp_level(&self, to: &Frame, y: f64) -> f64 {
        let from = &self.levels;
        if y >= from[10] {
            return to.levels[10] + (y - from[10]);
        }
        let i = (0..9).find(|&i| y < from[i + 1]).unwrap_or(9);
        let t = (y - from[i]) / (from[i + 1] - from[i]);
        to.levels[i] + (to.levels[i + 1] - to.levels[i]) * t
    }

    /// The trunk and the legs.
    fn warp_trunk(&self, to: &Frame, p: DVec3) -> DVec3 {
        let y = self.warp_level(to, p.y);
        let crotch = self.levels[3];
        let torso = smoothstep(crotch - 0.05, crotch + 0.12, p.y);
        let mut out = DVec3::new(p.x, y, p.z);
        if torso < 1.0 {
            // Around the leg's axis: it moves to the other leg's axis, and the thigh is as much
            // thicker or thinner.
            let (from_axis, to_axis) = (self.leg_axis(p.y), to.leg_axis(y));
            let side = if p.x < 0.0 { -1.0 } else { 1.0 };
            let thigh = smoothstep(self.knee.y, self.hip.y, p.y);
            // Below the knee the leg has its own factor; the feet stay.
            let ankle = smoothstep(self.ankle.y, self.ankle.y + 0.08, p.y);
            let lower = 1.0 + (to.lower_leg / self.lower_leg - 1.0) * ankle;
            let girth = lower + (to.thigh_radius / self.thigh_radius - lower) * thigh;
            let mirrored = p.x.abs();
            // A thigh that the mannequin moved out goes out with it, from the knee on.
            let out_by = (to.thigh_out - self.thigh_out)
                * smoothstep(self.knee.y - 0.05, self.knee.y + 0.12, p.y);
            let moved = to_axis.x + out_by + (mirrored - from_axis.x) * girth;
            out.x = p.x + side * (moved - mirrored) * smoothstep(0.0, 0.04, mirrored);
            out.z = to_axis.z + (p.z - from_axis.z) * girth;
        }
        if torso > 0.0 {
            let (a, b) = (self.section(p.y), to.section(y));
            let body = DVec3::new(p.x * b[0] / a[0], y, b[2] + (p.z - a[2]) * b[1] / a[1]);
            // Above the base of the neck the sections end: the neck goes over to the head.
            let neck = smoothstep(self.levels[8], self.levels[9], p.y);
            let free = DVec3::new(p.x, y, p.z + (to.head_z - self.head_z));
            out = out.lerp(body.lerp(free, neck), torso);
        }
        out
    }

    /// The torso's half width, half depth and offset at the height `y` of this frame.
    fn section(&self, y: f64) -> [f64; 3] {
        let at = |i: usize| self.levels[SECTION_LEVELS[i]];
        let i = (0..4).find(|&i| y < at(i + 1)).unwrap_or(4);
        let t = ((y - at(i)) / (at(i + 1) - at(i))).clamp(0.0, 1.0);
        std::array::from_fn(|k| {
            self.sections[i][k] + (self.sections[i + 1][k] - self.sections[i][k]) * t
        })
    }

    /// The axis of the left leg at the height `y` of this frame.
    fn leg_axis(&self, y: f64) -> DVec3 {
        let (top, bottom) = if y > self.knee.y {
            (self.hip, self.knee)
        } else {
            (self.knee, self.ankle)
        };
        let t = ((y - bottom.y) / (top.y - bottom.y)).clamp(0.0, 1.0);
        bottom.lerp(top, t)
    }

    /// The arm: along its two bones and around them.
    fn warp_arm(&self, to: &Frame, p: DVec3) -> DVec3 {
        let side = DVec3::new(if p.x < 0.0 { -1.0 } else { 1.0 }, 1.0, 1.0);
        let m = p * side;
        let upper = self.elbow - self.shoulder;
        let fore = self.wrist - self.elbow;
        let (len1, len2) = (upper.length(), fore.length());
        let (dir1, dir2) = (upper / len1, fore / len2);
        let (to_upper, to_fore) = (to.elbow - to.shoulder, to.wrist - to.elbow);
        let u = (m - self.shoulder).dot(dir1);
        let v = (m - self.elbow).dot(dir2);
        let girth = to.arm_radius / self.arm_radius;
        let upper_point = || {
            let radial = m - self.shoulder - dir1 * u;
            let t = (u / len1).clamp(0.0, 1.0);
            to.shoulder + to_upper * (u / len1) + radial * (girth + (1.0 - girth) * t * t)
        };
        let fore_point = || {
            let radial = m - self.elbow - dir2 * v;
            if v <= len2 {
                to.elbow + to_fore * (v / len2) + radial
            } else {
                // The hand moves with the wrist.
                to.wrist + (m - self.wrist)
            }
        };
        // A short blend at the elbow.
        let blend = smoothstep(len1 - 0.03, len1 + 0.03, u);
        let out = if blend <= 0.0 {
            upper_point()
        } else if blend >= 1.0 {
            fore_point()
        } else {
            upper_point().lerp(fore_point(), blend)
        };
        out * side
    }
}

fn fraction_bytes(values: &[f32]) -> impl Iterator<Item = u8> {
    values
        .iter()
        .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// The vertex at the same place with the lowest index, for each vertex.
fn welded(positions: &[Vec3]) -> Vec<u32> {
    let mut first = std::collections::HashMap::new();
    positions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            *first
                .entry(p.to_array().map(f32::to_bits))
                .or_insert(i as u32)
        })
        .collect()
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What a surface of the person is made of: the renderer's material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    /// The skin, with the base layer painted over a part of it (texture: the skin atlas).
    Skin,
    /// Texture: the detail atlas, opaque.
    Eyes,
    /// Texture: the detail atlas, blended.
    Brows,
    /// Texture: the detail atlas, blended.
    Lashes,
    /// Texture: the detail atlas, cut out, both sides.
    Hair,
    /// One color.
    Shoes,
}

impl Material {
    pub const ALL: [Material; 6] = [
        Material::Skin,
        Material::Eyes,
        Material::Brows,
        Material::Lashes,
        Material::Hair,
        Material::Shoes,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Material::Skin => "skin",
            Material::Eyes => "eyes",
            Material::Brows => "brows",
            Material::Lashes => "lashes",
            Material::Hair => "hair",
            Material::Shoes => "shoes",
        }
    }
}

/// What does not change with the shape, of one surface of the person.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    pub material: Material,
    /// sRGB (white for a textured surface).
    pub color: [u8; 3],
    /// One per vertex, origin at the bottom left of the texture.
    pub uvs: Vec<[f32; 2]>,
    /// Three per triangle, counter-clockwise seen from outside.
    pub indices: Vec<u32>,
    /// The same surface with fewer triangles over the same vertices, for the live view
    /// ([`Person::lighten`]); empty: `indices` is light enough.
    pub live: Vec<u32>,
    /// For hair, the way of the strand at each vertex (the direction in which `v` grows), unit
    /// length; empty for other surfaces. It does not change with the shape.
    pub tangents: Vec<[f32; 3]>,
    /// How open the vertex is to the light from around it (1: in the open, 0: in a crease),
    /// found on the default body.
    pub occlusion: Vec<f32>,
}

/// The smooth normals of the triangles (area-weighted), in `count` places: vertex `i` of a
/// triangle adds to place `at(i)`. A place without a triangle looks up.
pub fn vertex_normals(
    positions: &[Vec3],
    triangles: impl IntoIterator<Item = [u32; 3]>,
    at: impl Fn(u32) -> u32,
) -> Vec<Vec3> {
    let mut sums = vec![Vec3::ZERO; positions.len()];
    for t in triangles {
        let [a, b, c] = t.map(|i| positions[i as usize]);
        let normal = (b - a).cross(c - a);
        for i in t {
            sums[at(i) as usize] += normal;
        }
    }
    sums.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect()
}

/// The direction in which the texture's `v` grows at each vertex (area-weighted over its
/// triangles, shared between the vertices at one place).
fn strand_tangents(positions: &[Vec3], uvs: &[[f32; 2]], indices: &[u32]) -> Vec<[f32; 3]> {
    let weld = welded(positions);
    let mut sums = vec![Vec3::ZERO; positions.len()];
    for t in indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| t[k] as usize);
        let (e1, e2) = (positions[b] - positions[a], positions[c] - positions[a]);
        let (du1, dv1) = (uvs[b][0] - uvs[a][0], uvs[b][1] - uvs[a][1]);
        let (du2, dv2) = (uvs[c][0] - uvs[a][0], uvs[c][1] - uvs[a][1]);
        let det = du1 * dv2 - du2 * dv1;
        if det.abs() < 1e-9 {
            continue;
        }
        let along = (e2 * du1 - e1 * du2) * det.signum();
        let area = e1.cross(e2).length();
        let way = along.normalize_or_zero() * area;
        for &i in t {
            sums[weld[i as usize] as usize] += way;
        }
    }
    weld.iter()
        .map(|&i| sums[i as usize].normalize_or(Vec3::NEG_Y).to_array())
        .collect()
}

/// The vertices of one surface fitted to a shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Fitted {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
}

/// For each vertex, the triangles that it is a corner of: `list[starts[i]..starts[i + 1]]`.
#[derive(Debug, Clone, PartialEq)]
struct Corners {
    starts: Vec<u32>,
    list: Vec<u32>,
}

impl Corners {
    fn of(triangles: &[[u32; 3]], vertices: usize) -> Corners {
        let mut starts = vec![0u32; vertices + 1];
        for &i in triangles.iter().flatten() {
            starts[i as usize + 1] += 1;
        }
        for i in 0..vertices {
            starts[i + 1] += starts[i];
        }
        let mut next = starts.clone();
        let mut list = vec![0u32; 3 * triangles.len()];
        for (t, triangle) in triangles.iter().enumerate() {
            for &i in triangle {
                list[next[i as usize] as usize] = t as u32;
                next[i as usize] += 1;
            }
        }
        Corners { starts, list }
    }

    fn at(&self, i: usize) -> &[u32] {
        &self.list[self.starts[i] as usize..self.starts[i + 1] as usize]
    }
}

/// The body's vertices (before the seams of the texture split them), and what the fit does.
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    pub positions: Vec<Vec3>,
    /// Where cloth lies close (1): the skin lies just under the shape's surface. 0: it keeps the
    /// person's own form, pushed in only where it would come out.
    pub close: Vec<f32>,
    /// How much the vertex is of the arm and of the head.
    pub arm: Vec<f32>,
    pub head: Vec<f32>,
    /// Between the base of the neck, the wrists and the ankles: never outside the shape.
    pub covered: Vec<bool>,
    /// How deep under the shape's surface the vertex lies where cloth lies close, metres.
    pub inset: Vec<f32>,
    /// Triangles over these vertices.
    pub triangles: Vec<[u32; 3]>,
    /// The vertex of each render vertex (the surface splits a vertex at a texture seam).
    render: Vec<u32>,
    /// The neighbours of vertex i: `neighbours[starts[i]..starts[i + 1]]`.
    starts: Vec<u32>,
    neighbours: Vec<u32>,
    /// The triangles at each vertex.
    corners: Corners,
    /// The live view's lighter triangles ([`Person::lighten`]) over these vertices, and the
    /// triangles at each of their vertices: the fit keeps their skin inside the shape too.
    live: Vec<[u32; 3]>,
    live_corners: Corners,
    /// The vertex at the mirrored place of each vertex (itself on the center line).
    twin: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
struct Part {
    /// 0: moves with the head; 1: with the feet.
    attach: u32,
    positions: Vec<Vec3>,
    /// The vertex at the same place with the lowest index: normals are smooth over seams.
    weld: Vec<u32>,
}

/// A person: see the module's text.
#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    kind: BodyKind,
    pub frame: Frame,
    pub body: Body,
    parts: Vec<Part>,
    /// The body's surface first, then the parts'.
    surfaces: Vec<Surface>,
}

/// Why bytes are not a person.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonError(pub &'static str);

impl fmt::Display for PersonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "The person's data is damaged: {}", self.0)
    }
}

impl std::error::Error for PersonError {}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], PersonError> {
        if n > self.bytes.len() {
            return Err(PersonError("it is too short"));
        }
        let (part, rest) = self.bytes.split_at(n);
        self.bytes = rest;
        Ok(part)
    }

    fn u32(&mut self) -> Result<u32, PersonError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("4 bytes"),
        ))
    }

    /// A count of things of which the file has at least one byte each.
    fn count(&mut self) -> Result<usize, PersonError> {
        let n = self.u32()? as usize;
        if n > self.bytes.len() {
            return Err(PersonError("a count is too large"));
        }
        Ok(n)
    }

    fn u8s(&mut self, n: usize) -> Result<Vec<u8>, PersonError> {
        Ok(self.take(n)?.to_vec())
    }

    fn u16s(&mut self, n: usize) -> Result<Vec<u16>, PersonError> {
        Ok(self
            .take(2 * n)?
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect())
    }

    fn positions(&mut self, n: usize) -> Result<Vec<Vec3>, PersonError> {
        let raw = self.u16s(3 * n)?;
        Ok(raw
            .chunks_exact(3)
            .map(|c| Vec3::from_array([0, 1, 2].map(|k| f32::from(c[k] as i16) * 1e-4)))
            .collect())
    }

    fn uvs(&mut self, n: usize) -> Result<Vec<[f32; 2]>, PersonError> {
        let raw = self.u16s(2 * n)?;
        Ok(raw
            .chunks_exact(2)
            .map(|c| [0, 1].map(|k| f32::from(c[k]) / 65535.0))
            .collect())
    }

    /// One byte per number, 0 to 1.
    fn fractions(&mut self, n: usize) -> Result<Vec<f32>, PersonError> {
        Ok(self
            .take(n)?
            .iter()
            .map(|&v| f32::from(v) / 255.0)
            .collect())
    }

    fn indices(&mut self, n: usize, vertices: usize) -> Result<Vec<u32>, PersonError> {
        if !n.is_multiple_of(3) {
            return Err(PersonError("triangles are not whole"));
        }
        let out: Vec<u32> = self.u16s(n)?.into_iter().map(u32::from).collect();
        if out.iter().any(|&i| i as usize >= vertices) {
            return Err(PersonError("an index is out of range"));
        }
        Ok(out)
    }
}

impl Person {
    /// Reads a `.person` file. Damaged bytes give an error, never a panic.
    pub fn from_bytes(bytes: &[u8]) -> Result<Person, PersonError> {
        let mut r = Reader { bytes };
        if r.take(4)? != MAGIC {
            return Err(PersonError("it is not a person"));
        }
        if r.u32()? != VERSION {
            return Err(PersonError("another version"));
        }
        let kind = BodyKind::from_code(r.u32()?).ok_or(PersonError("the kind is not known"))?;
        if r.u32()? as usize != FRAME_FLOATS {
            return Err(PersonError("the frame"));
        }
        let mut numbers = [0.0; FRAME_FLOATS];
        for number in &mut numbers {
            let value = f32::from_le_bytes(r.take(4)?.try_into().expect("4 bytes"));
            if !value.is_finite() {
                return Err(PersonError("a number is not finite"));
            }
            *number = f64::from(value);
        }
        let frame = Frame::from_array(numbers);

        let (nv, nr, ni) = (r.count()?, r.count()?, r.count()?);
        let positions = r.positions(nv)?;
        let mut unit = |scale: f32| {
            Ok(r.u8s(nv)?
                .into_iter()
                .map(|v| f32::from(v) * scale)
                .collect())
        };
        let close: Vec<f32> = unit(1.0 / 255.0)?;
        let arm = unit(1.0 / 255.0)?;
        let head = unit(1.0 / 255.0)?;
        let covered: Vec<f32> = unit(1.0 / 255.0)?;
        let covered = covered.into_iter().map(|v| v > 0.5).collect();
        let inset = unit(1e-4)?;
        let occlusion: Vec<f32> = unit(1.0 / 255.0)?;
        let render: Vec<u32> = r.u16s(nr)?.into_iter().map(u32::from).collect();
        if render.iter().any(|&i| i as usize >= nv) {
            return Err(PersonError("a vertex is out of range"));
        }
        let uvs = r.uvs(nr)?;
        let indices = r.indices(ni, nr)?;
        let n = r.count()?;
        let live = r.indices(n, nr)?;
        let triangles: Vec<[u32; 3]> = indices
            .chunks_exact(3)
            .map(|t| [0, 1, 2].map(|k| render[t[k] as usize]))
            .collect();

        // Neighbours, each once.
        let mut edges: Vec<(u32, u32)> = triangles
            .iter()
            .flat_map(|t| {
                (0..3).flat_map(move |k| {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    [(a, b), (b, a)]
                })
            })
            .collect();
        edges.sort_unstable();
        edges.dedup();
        let mut starts = vec![0u32; nv + 1];
        for &(a, _) in &edges {
            starts[a as usize + 1] += 1;
        }
        for i in 0..nv {
            starts[i + 1] += starts[i];
        }
        let neighbours = edges.into_iter().map(|(_, b)| b).collect();
        let corners = Corners::of(&triangles, nv);
        let light: Vec<[u32; 3]> = live
            .chunks_exact(3)
            .map(|t| [0, 1, 2].map(|k| render[t[k] as usize]))
            .collect();
        let live_corners = Corners::of(&light, nv);

        let place = |p: Vec3| [p.x, p.y, p.z].map(|v| (v * 1e4).round() as i32);
        let at: std::collections::HashMap<[i32; 3], u32> = positions
            .iter()
            .enumerate()
            .map(|(i, &p)| (place(p), i as u32))
            .collect();
        let twin = positions
            .iter()
            .enumerate()
            .map(|(i, &p)| {
                let mirrored = place(p * Vec3::new(-1.0, 1.0, 1.0));
                at.get(&mirrored).copied().unwrap_or(i as u32)
            })
            .collect();

        let mut surfaces = vec![Surface {
            material: Material::Skin,
            color: [255; 3],
            uvs,
            indices,
            live,
            tangents: Vec::new(),
            occlusion: render.iter().map(|&i| occlusion[i as usize]).collect(),
        }];
        let mut parts = Vec::new();
        for _ in 0..r.count()? {
            let material = *Material::ALL
                .get(r.u32()? as usize)
                .ok_or(PersonError("a material is not known"))?;
            let attach = r.u32()?;
            let color: [u8; 4] = r.take(4)?.try_into().expect("4 bytes");
            let (nv, ni) = (r.count()?, r.count()?);
            let positions = r.positions(nv)?;
            let uvs = r.uvs(nv)?;
            let indices = r.indices(ni, nv)?;
            let n = r.count()?;
            let live = r.indices(n, nv)?;
            let occlusion = r.fractions(nv)?;
            let weld = welded(&positions);
            surfaces.push(Surface {
                material,
                color: [color[0], color[1], color[2]],
                uvs,
                indices,
                live,
                tangents: Vec::new(),
                occlusion,
            });
            parts.push(Part {
                attach,
                positions,
                weld,
            });
        }

        Ok(Person {
            kind,
            frame,
            body: Body {
                positions,
                close,
                arm,
                head,
                covered,
                inset,
                triangles,
                render,
                starts,
                neighbours,
                corners,
                live: light,
                live_corners,
                twin,
            },
            parts,
            surfaces,
        })
    }

    /// Puts on the hair of a `.hair` file, in place of the hair of before. Damaged bytes, or the
    /// hair of the other kind, give an error and leave the person as it was.
    pub fn set_hair(&mut self, bytes: &[u8]) -> Result<(), PersonError> {
        let mut r = Reader { bytes };
        if r.take(4)? != HAIR_MAGIC {
            return Err(PersonError("it is not hair"));
        }
        if r.u32()? != HAIR_VERSION {
            return Err(PersonError("another version"));
        }
        if BodyKind::from_code(r.u32()?) != Some(self.kind) {
            return Err(PersonError("hair of the other kind"));
        }
        let (nv, ni) = (r.count()?, r.count()?);
        let positions = r.positions(nv)?;
        let uvs = r.uvs(nv)?;
        let indices = r.indices(ni, nv)?;
        let occlusion = r.fractions(nv)?;
        if let Some(i) = self.hair() {
            self.surfaces.remove(i + 1);
            self.parts.remove(i);
        }
        self.surfaces.push(Surface {
            material: Material::Hair,
            color: [255; 3],
            live: Vec::new(),
            tangents: strand_tangents(&positions, &uvs, &indices),
            occlusion,
            uvs,
            indices,
        });
        self.parts.push(Part {
            attach: 0,
            weld: welded(&positions),
            positions,
        });
        Ok(())
    }

    /// Which part is the hair.
    fn hair(&self) -> Option<usize> {
        self.surfaces[1..]
            .iter()
            .position(|s| s.material == Material::Hair)
    }

    /// The `.hair` bytes of the hair that is on: what `make-person` writes.
    pub fn hair_to_bytes(&self) -> Option<Vec<u8>> {
        let i = self.hair()?;
        let (part, surface) = (&self.parts[i], &self.surfaces[i + 1]);
        let mut out = Vec::new();
        out.extend_from_slice(HAIR_MAGIC);
        for v in [
            HAIR_VERSION as usize,
            self.kind.code() as usize,
            part.positions.len(),
            surface.indices.len(),
        ] {
            out.extend_from_slice(&(v as u32).to_le_bytes());
        }
        for v in part.positions.iter().flat_map(|p| p.to_array()) {
            out.extend_from_slice(&((v * 1e4).round() as i16).to_le_bytes());
        }
        for v in surface.uvs.iter().flatten() {
            out.extend_from_slice(&((v * 65535.0).round() as u16).to_le_bytes());
        }
        for &v in &surface.indices {
            out.extend_from_slice(&(v as u16).to_le_bytes());
        }
        out.extend(fraction_bytes(&surface.occlusion));
        Some(out)
    }

    /// The `.person` bytes, without the hair: what `make-person` writes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let u32s = |out: &mut Vec<u8>, values: &[usize]| {
            for &v in values {
                out.extend_from_slice(&(v as u32).to_le_bytes());
            }
        };
        let positions = |out: &mut Vec<u8>, values: &[Vec3]| {
            for p in values {
                for v in p.to_array() {
                    out.extend_from_slice(&((v * 1e4).round() as i16).to_le_bytes());
                }
            }
        };
        let uvs = |out: &mut Vec<u8>, values: &[[f32; 2]]| {
            for v in values.iter().flatten() {
                out.extend_from_slice(&((v * 65535.0).round() as u16).to_le_bytes());
            }
        };
        let u16s = |out: &mut Vec<u8>, values: &[u32]| {
            for &v in values {
                out.extend_from_slice(&(v as u16).to_le_bytes());
            }
        };
        out.extend_from_slice(MAGIC);
        u32s(
            &mut out,
            &[VERSION as usize, self.kind.code() as usize, FRAME_FLOATS],
        );
        for v in self.frame.to_array() {
            out.extend_from_slice(&(v as f32).to_le_bytes());
        }
        let b = &self.body;
        let skin = &self.surfaces[0];
        u32s(
            &mut out,
            &[b.positions.len(), b.render.len(), skin.indices.len()],
        );
        positions(&mut out, &b.positions);
        let covered: Vec<f32> = b.covered.iter().map(|&c| f32::from(u8::from(c))).collect();
        for values in [&b.close, &b.arm, &b.head, &covered] {
            out.extend(values.iter().map(|v| (v * 255.0).round() as u8));
        }
        out.extend(b.inset.iter().map(|v| (v * 1e4).round() as u8));
        // The body's vertices, before the split at the texture's seams.
        let mut occlusion = vec![0.0; b.positions.len()];
        for (&i, &v) in b.render.iter().zip(&skin.occlusion) {
            occlusion[i as usize] = v;
        }
        out.extend(fraction_bytes(&occlusion));
        u16s(&mut out, &b.render);
        uvs(&mut out, &skin.uvs);
        u16s(&mut out, &skin.indices);
        u32s(&mut out, &[skin.live.len()]);
        u16s(&mut out, &skin.live);
        let kept: Vec<_> = self
            .parts
            .iter()
            .zip(&self.surfaces[1..])
            .filter(|(_, surface)| surface.material != Material::Hair)
            .collect();
        u32s(&mut out, &[kept.len()]);
        for (part, surface) in kept {
            let material = Material::ALL
                .iter()
                .position(|&m| m == surface.material)
                .expect("every material is in the list");
            u32s(&mut out, &[material, part.attach as usize]);
            let [r, g, bl] = surface.color;
            out.extend_from_slice(&[r, g, bl, 0]);
            u32s(&mut out, &[part.positions.len(), surface.indices.len()]);
            positions(&mut out, &part.positions);
            uvs(&mut out, &surface.uvs);
            u16s(&mut out, &surface.indices);
            u32s(&mut out, &[surface.live.len()]);
            u16s(&mut out, &surface.live);
            out.extend(fraction_bytes(&surface.occlusion));
        }
        out
    }

    /// How much the form of the skin matters at each render vertex, for [`Person::lighten`]: the
    /// eyes, nose and mouth the most, then the rest of the face, the lines where the base layer
    /// ends (they are painted: a large triangle bends them), the ears, the hands, what lies close
    /// under cloth. The scalp is mostly under the hair.
    fn importance(&self) -> Vec<f32> {
        let body = &self.body;
        // Where the eyes are (they give the face its place), and the levels of the unit body.
        let eyes: Vec<Vec3> = self
            .surfaces
            .iter()
            .skip(1)
            .zip(&self.parts)
            .filter(|(surface, _)| surface.material == Material::Eyes)
            .flat_map(|(_, part)| part.positions.iter().copied())
            .collect();
        let eye_height = eyes.iter().map(|p| p.y).sum::<f32>() / eyes.len().max(1) as f32;
        let eye_front = eyes.iter().fold(f32::MIN, |z, p| z.max(p.z));
        let levels = self.frame.levels.map(|v| v as f32);
        // The hem of the shorts and the neck of the top (scripts/make-person.py paints them).
        let hem = levels[3] - 0.46 * (levels[3] - levels[2]);
        let neck = levels[8];
        let shoulder = Vec3::new(self.frame.shoulder.x as f32, levels[7], 0.0);
        body.render
            .iter()
            .map(|&i| {
                let i = i as usize;
                let p = body.positions[i];
                if body.head[i] > 0.5 {
                    let below = eye_height - p.y;
                    let nose = p.x.abs() < 0.022
                        && (0.022..0.05).contains(&below)
                        && p.z > eye_front - 0.01;
                    let lips = p.x.abs() < 0.032
                        && (0.05..0.09).contains(&below)
                        && p.z > eye_front - 0.02;
                    let lids = (p.x.abs() - 0.032).hypot(p.y - eye_height) < 0.022
                        && p.z > eye_front - 0.03;
                    if nose || lips {
                        // The nostrils and the lips: small forms that a lighter mesh tears.
                        1000.0
                    } else if lids {
                        // The lids' edges: a lighter mesh cuts the eyes with straight lines.
                        400.0
                    } else if p.x.abs() < 0.06 && (0.008..0.03).contains(&(p.y - eye_height)) {
                        // Under the brows: a lighter mesh bulges through their hairs.
                        200.0
                    } else if p.x.abs() < 0.047
                        && (-0.02..0.09).contains(&below)
                        && p.z > eye_front - 0.03
                    {
                        60.0
                    } else if (-0.05..0.13).contains(&below) && p.z > eye_front - 0.05 {
                        30.0
                    } else if p.x.abs() > 0.062 && (-0.03..0.08).contains(&below) {
                        // The ears: their thin rim and folds turn jagged when lightened.
                        60.0
                    } else {
                        3.0
                    }
                } else {
                    let torso = body.arm[i] < 0.5;
                    let oval = ((p.x.abs() - (shoulder.x + 0.014)) / 0.056)
                        .hypot((p.y - (shoulder.y - 0.022)) / 0.098);
                    let edge = torso && (p.y - hem).abs() < 0.012
                        || (neck - 0.05..neck + 0.004).contains(&p.y) && p.x.abs() < 0.095
                        || (oval - 1.0).abs() < 0.14;
                    // The front of the pelvis curves in two ways: lighter triangles leave the
                    // skin more than a millimetre outside the shape there on a short-legged body.
                    let fold = torso
                        && p.z > 0.0
                        && p.x.abs() < 0.035
                        && (levels[3] - 0.02..levels[3] + 0.045).contains(&p.y);
                    if edge {
                        40.0
                    } else if fold {
                        8.0
                    } else if !torso && !body.covered[i] {
                        // The hands: nails and finger joints.
                        10.0
                    } else {
                        2.0 + 2.0 * body.close[i]
                    }
                }
            })
            .collect()
    }

    /// Makes the lighter triangles of the live view: the skin with about `skin` triangles, the
    /// shoes with about `shoes` (the other surfaces are light already).
    pub fn lighten(&mut self, skin: usize, shoes: usize) {
        let body = &self.body;
        let positions: Vec<Vec3> = body
            .render
            .iter()
            .map(|&i| body.positions[i as usize])
            .collect();
        let mut first = vec![u32::MAX; body.positions.len()];
        let weld: Vec<u32> = body
            .render
            .iter()
            .enumerate()
            .map(|(k, &i)| {
                if first[i as usize] == u32::MAX {
                    first[i as usize] = k as u32;
                }
                first[i as usize]
            })
            .collect();
        let mut importance = self.importance();
        // The head stays whole, to be split finer (refine.rs): a triangle with an edge of the
        // head is kept, and the rest is lightened around it.
        let head = self.head_points();
        let of_head = |t: &[u32]| {
            t.iter()
                .filter(|&&v| head[body.render[v as usize] as usize])
                .count()
                >= 2
        };
        let surface = &mut self.surfaces[0];
        let (kept, rest): (Vec<&[u32]>, Vec<&[u32]>) =
            surface.indices.chunks_exact(3).partition(|t| of_head(t));
        let (kept, rest) = (kept.concat(), rest.concat());
        let light = |indices: &[u32], importance: &[f32], target: usize| {
            crate::lod::decimate(
                &positions,
                &surface.uvs,
                &weld,
                importance,
                indices,
                target,
                // Unit body metres.
                0.04,
            )
        };
        // `skin` sets how dense the body below the head is: as in a list of that many
        // triangles over all of it.
        let whole = light(&surface.indices, &importance, skin);
        let below = whole.chunks_exact(3).filter(|t| !of_head(t)).count();
        // The rim the rest shares with the head stays where it is.
        for &v in &kept {
            importance[weld[v as usize] as usize] = 1e30;
        }
        let mut live = light(&rest, &importance, below);
        live.extend(&kept);
        surface.live = live;
        self.body.live = surface
            .live
            .chunks_exact(3)
            .map(|t| [0, 1, 2].map(|k| self.body.render[t[k] as usize]))
            .collect();
        self.body.live_corners = Corners::of(&self.body.live, self.body.positions.len());
        for (part, surface) in self.parts.iter().zip(&mut self.surfaces[1..]) {
            if surface.material == Material::Shoes && surface.indices.len() > 3 * shoes {
                let importance = vec![1.0; part.positions.len()];
                surface.live = crate::lod::decimate(
                    &part.positions,
                    &[],
                    &part.weld,
                    &importance,
                    &surface.indices,
                    shoes,
                    f32::INFINITY,
                );
            }
        }
    }

    /// Takes the occlusion of the body's vertices and of each surface after the first: what
    /// `make-person` finds on the default mannequin.
    pub fn set_occlusion(&mut self, body: &[f32], parts: Vec<Vec<f32>>) {
        let render = self.body.render.iter();
        self.surfaces[0].occlusion = render.map(|&i| body[i as usize]).collect();
        for (surface, occlusion) in self.surfaces[1..].iter_mut().zip(parts) {
            surface.occlusion = occlusion;
        }
    }

    /// The vertices of the surface after the first at `i`, as the asset has them.
    pub fn part(&self, i: usize) -> &[Vec3] {
        &self.parts[i].positions
    }

    /// Takes new vertices and their frame: what `make-person` keeps after it laid the person on
    /// the default mannequin.
    pub fn set_positions(&mut self, body: Vec<Vec3>, parts: Vec<Vec<Vec3>>, frame: Frame) {
        self.body.positions = body;
        for (part, positions) in self.parts.iter_mut().zip(parts) {
            part.positions = positions;
        }
        self.frame = frame;
    }

    pub fn kind(&self) -> BodyKind {
        self.kind
    }

    /// The surfaces, in the order of [`Self::fit`]'s vertices: the body first.
    pub fn surfaces(&self) -> &[Surface] {
        &self.surfaces
    }

    /// Moves every vertex of the person with the frame from its own to `to`: the form before the
    /// body's skin is laid on the shape. The body's vertices, then each part's.
    pub fn warp(&self, to: &Frame) -> (Vec<Vec3>, Vec<Vec<Vec3>>) {
        let from = &self.frame;
        let b = &self.body;
        let body = (0..b.positions.len())
            .map(|i| {
                let p = b.positions[i].as_dvec3();
                from.warp(to, p, f64::from(b.arm[i]), f64::from(b.head[i]))
                    .as_vec3()
            })
            .collect();
        let parts = self
            .parts
            .iter()
            .map(|part| {
                let head = if part.attach == 0 { 1.0 } else { 0.0 };
                part.positions
                    .iter()
                    .map(|p| from.warp(to, p.as_dvec3(), 0.0, head).as_vec3())
                    .collect()
            })
            .collect();
        (body, parts)
    }

    /// The person on the body of `shape` (of the person's kind): the vertices of each surface
    /// of [`Self::surfaces`].
    pub fn fit(&self, shape: &Shape) -> Vec<Fitted> {
        debug_assert_eq!(shape.measurements().kind, self.kind);
        let (body, parts) = self.over_body(shape);
        let normals = self.body.normals(&body);
        let mut out = vec![Fitted {
            positions: self
                .body
                .render
                .iter()
                .map(|&i| body[i as usize].to_array())
                .collect(),
            normals: self
                .body
                .render
                .iter()
                .map(|&i| normals[i as usize].to_array())
                .collect(),
        }];
        for ((part, surface), mut positions) in
            self.parts.iter().zip(&self.surfaces[1..]).zip(parts)
        {
            if surface.material == Material::Hair {
                keep_outside(shape, &mut positions);
            }
            let triangles = surface.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]);
            let normals = vertex_normals(&positions, triangles, |i| part.weld[i as usize]);
            out.push(Fitted {
                normals: part
                    .weld
                    .iter()
                    .map(|&i| normals[i as usize].to_array())
                    .collect(),
                positions: positions.iter().map(|p| p.to_array()).collect(),
            });
        }
        out
    }

    /// The body's point of each vertex of the first surface.
    pub fn render_points(&self) -> &[u32] {
        &self.body.render
    }

    /// Which points of the body are of the head itself, above the neck: they are drawn finer
    /// ([`crate::refine`]).
    pub fn head_points(&self) -> Vec<bool> {
        let neck = self.frame.levels[8] as f32 + 0.035;
        let body = &self.body;
        (body.head.iter().zip(&body.positions))
            .map(|(&head, p)| head > 0.5 && p.y > neck)
            .collect()
    }

    /// The body's vertices of [`Self::fit`] without the split at the texture's seams.
    pub fn fit_body(&self, shape: &Shape) -> Vec<Vec3> {
        self.over_body(shape).0
    }

    /// The person moved onto `shape`: the body's vertices, laid on it, and those of each part.
    fn over_body(&self, shape: &Shape) -> (Vec<Vec3>, Vec<Vec<Vec3>>) {
        let to = Frame::of(shape, &self.frame);
        let (mut body, parts) = self.warp(&to);
        self.body.lay(shape, &mut body);
        (body, parts)
    }
}

/// The gradient of the shape's distance (four evaluations), per metre.
fn gradient(shape: &Shape, p: DVec3) -> DVec3 {
    const CORNERS: [DVec3; 4] = [
        DVec3::new(1.0, -1.0, -1.0),
        DVec3::new(-1.0, -1.0, 1.0),
        DVec3::new(-1.0, 1.0, -1.0),
        DVec3::new(1.0, 1.0, 1.0),
    ];
    let e = 0.0008;
    // On the left side, then mirrored: the four places are not their own mirror image, and the
    // right side must get the mirror image of the left one's gradient, bit for bit.
    let side = DVec3::new(if p.x < 0.0 { -1.0 } else { 1.0 }, 1.0, 1.0);
    let left = p * side;
    let mut sum = CORNERS
        .into_iter()
        .map(|c| c * shape.distance(left + c * e))
        .sum::<DVec3>()
        / (4.0 * e);
    // On the center line the gradient has no part to the side.
    sum.x *= (left.x / e).min(1.0);
    sum * side
}

/// Moves what hangs below the neck (long hair) out of the body, so that it lies on a garment's
/// side of the skin.
fn keep_outside(shape: &Shape, positions: &mut [Vec3]) {
    /// How far off the body it stays, metres.
    const OFF: f64 = 0.008;
    let neck = shape.line_y(Measurement::Neck) as f32;
    for p in positions.iter_mut().filter(|p| p.y < neck) {
        let at = p.as_dvec3();
        let d = shape.distance(at);
        if d < OFF {
            let out = gradient(shape, at).normalize_or_zero();
            *p = (at + out * (OFF - d)).as_vec3();
        }
    }
}

/// The point near `start` that lies `inset` under the surface of `shape`. `distance`: the
/// shape's distance at `start`. Newton steps with one gradient; a new one only where the steps
/// stop closing in.
pub fn project(shape: &Shape, start: DVec3, inset: f64, distance: f64) -> DVec3 {
    let (mut p, mut d) = (start, distance);
    let mut g = None;
    for _ in 0..6 {
        let error = d + inset;
        if error.abs() < 2e-4 {
            break;
        }
        let way = *g.get_or_insert_with(|| gradient(shape, p));
        let step = way * (error / way.length_squared().max(0.2));
        p -= step.clamp_length_max(0.03);
        d = shape.distance(p);
        if (d + inset).abs() > 0.3 * error.abs() {
            g = None;
        }
    }
    p
}

impl Body {
    /// The vertex of each vertex of the skin's surface.
    pub fn render_vertices(&self) -> &[u32] {
        &self.render
    }

    /// The vertices next to vertex `i`.
    pub fn neighbours(&self, i: usize) -> &[u32] {
        &self.neighbours[self.starts[i] as usize..self.starts[i + 1] as usize]
    }

    /// Smooth normals (area-weighted).
    pub fn normals(&self, positions: &[Vec3]) -> Vec<Vec3> {
        vertex_normals(positions, self.triangles.iter().copied(), |i| i)
    }

    /// Where the fit wants vertex `i`, which is at `p`: inside the shape if it is covered, and
    /// just under the surface where cloth lies close.
    pub fn target(&self, shape: &Shape, i: usize, p: DVec3) -> DVec3 {
        let close = f64::from(self.close[i]);
        if !self.covered[i] && close <= 0.0 {
            return p;
        }
        let inset = f64::from(self.inset[i]);
        let least = MARGIN + (inset - MARGIN) * close;
        let d = shape.distance(p);
        if d > -least {
            project(shape, p, least, d)
        } else if close > 0.0 && d < -inset {
            p.lerp(project(shape, p, inset, d), close)
        } else {
            p
        }
    }

    /// Smooths a move of each vertex over the mesh, `times` times.
    pub fn smooth(&self, moves: &mut Vec<Vec3>, times: usize, amount: f32) {
        let mut next = moves.clone();
        for _ in 0..times {
            for (i, out) in next.iter_mut().enumerate() {
                let around = self.neighbours(i);
                if around.is_empty() {
                    continue;
                }
                let mean =
                    around.iter().map(|&j| moves[j as usize]).sum::<Vec3>() / around.len() as f32;
                *out = moves[i].lerp(mean, amount);
            }
            std::mem::swap(moves, &mut next);
        }
    }

    /// Lays the warped vertices on the shape.
    fn lay(&self, shape: &Shape, positions: &mut [Vec3]) {
        let warped = positions.to_vec();
        // Each vertex where the rules want it, the moves smoothed so that the triangles keep
        // their form; twice.
        for (times, amount) in [(3, 0.5), (1, 0.3)] {
            let mut moves: Vec<Vec3> = positions
                .iter()
                .enumerate()
                .map(|(i, &p)| (self.target(shape, i, p.as_dvec3()) - p.as_dvec3()).as_vec3())
                .collect();
            self.smooth(&mut moves, times, amount);
            for (p, m) in positions.iter_mut().zip(&moves) {
                *p += *m;
            }
        }
        let mut depth: Vec<f64> = positions
            .iter()
            .map(|p| shape.distance(p.as_dvec3()))
            .collect();
        self.keep_inside(shape, positions, &mut depth, None, 24);
        // The lighter triangles of the live view reach farther over the surface between their
        // corners: their skin stays inside too.
        let live = (&self.live[..], &self.live_corners);
        self.keep_triangles_inside(shape, positions, &mut depth, live, None, 24, 0.0001);
        self.unfold(shape, &warped, positions, &mut depth);
        // What the unfolding moved out again.
        self.keep_triangles_inside(shape, positions, &mut depth, live, None, 4, 0.0001);
        self.mirror(positions);
    }

    /// Makes the two sides alike: the rounds of the fit can push a vertex and its mirror image a
    /// little differently.
    pub fn mirror(&self, positions: &mut [Vec3]) {
        for (i, &j) in self.twin.iter().enumerate() {
            let j = j as usize;
            if j >= i {
                let flip = Vec3::new(-1.0, 1.0, 1.0);
                let p = (positions[i] + positions[j] * flip) * 0.5;
                positions[i] = p;
                positions[j] = p * flip;
            }
        }
    }

    /// Where a triangle of the covered skin still faces the other way than in the warped form
    /// (which has no folds), its corners move so that it turns back, and the skin is kept inside.
    fn unfold(&self, shape: &Shape, warped: &[Vec3], positions: &mut [Vec3], depth: &mut [f64]) {
        /// The least cosine between a triangle's normal and its normal in the warped form.
        const FACING: f32 = 0.1;
        let ways: Vec<(&[u32; 3], Vec3)> = self
            .triangles
            .iter()
            .filter(|t| t.iter().all(|&i| self.covered[i as usize]))
            .map(|t| {
                let [a, b, c] = t.map(|i| warped[i as usize]);
                (t, (b - a).cross(c - a).normalize_or_zero())
            })
            .collect();
        let mut push = vec![(Vec3::ZERO, 0.0f32); positions.len()];
        for _ in 0..8 {
            let mut moved = Vec::new();
            for _ in 0..12 {
                let mut folded: Vec<u32> = Vec::new();
                for &(t, way) in &ways {
                    let [a, b, c] = t.map(|i| positions[i as usize]);
                    let normal = (b - a).cross(c - a);
                    let short = FACING * normal.length() - normal.dot(way);
                    if short <= 0.0 {
                        continue;
                    }
                    // How the triangle's part along the way grows with each corner.
                    let grow = [(b - c).cross(way), (c - a).cross(way), (a - b).cross(way)];
                    let total: f32 = grow.iter().map(|g| g.length_squared()).sum();
                    if total < 1e-14 {
                        continue;
                    }
                    let edge = (b - a).length().max((c - a).length());
                    let want = short + 0.05 * edge * edge;
                    for (&i, g) in t.iter().zip(grow) {
                        let p = &mut push[i as usize];
                        p.0 += g * (want / total);
                        p.1 += 1.0;
                    }
                    folded.extend(t);
                }
                if folded.is_empty() {
                    break;
                }
                folded.sort_unstable();
                folded.dedup();
                for &i in &folded {
                    let (sum, count) = push[i as usize];
                    let step = (sum / count).clamp_length_max(0.004);
                    let p = &mut positions[i as usize];
                    // A vertex on the center line stays on it.
                    let side = if p.x.abs() < 2e-4 { 0.0 } else { 1.0 };
                    *p += step * Vec3::new(side, 1.0, 1.0);
                    push[i as usize] = (Vec3::ZERO, 0.0);
                }
                moved.extend(folded);
            }
            if moved.is_empty() {
                break;
            }
            moved.sort_unstable();
            moved.dedup();
            for &i in &moved {
                depth[i as usize] = shape.distance(positions[i as usize].as_dvec3());
            }
            self.keep_inside(shape, positions, depth, Some(&moved), 16);
        }
    }

    /// Moves the covered vertices in until no vertex, edge point or triangle middle of the
    /// covered skin is outside the shape. `depth`: the shape's distance at each vertex (kept up
    /// to date). `changed`: look only at the triangles of these vertices (all: `None`); after a
    /// round, only at the triangles of the vertices that moved.
    pub fn keep_inside(
        &self,
        shape: &Shape,
        positions: &mut [Vec3],
        depth: &mut [f64],
        changed: Option<&[u32]>,
        rounds: usize,
    ) {
        let full = (&self.triangles[..], &self.corners);
        self.keep_triangles_inside(shape, positions, depth, full, changed, rounds, 0.0005);
    }

    /// [`Body::keep_inside`] for the triangles of `of` and the triangles at each vertex.
    #[allow(clippy::too_many_arguments)]
    fn keep_triangles_inside(
        &self,
        shape: &Shape,
        positions: &mut [Vec3],
        depth: &mut [f64],
        of: (&[[u32; 3]], &Corners),
        changed: Option<&[u32]>,
        rounds: usize,
        // How far under the surface every sample must be.
        margin: f64,
    ) {
        let (triangles, corners) = of;
        let distance = |p: Vec3| shape.distance(p.as_dvec3());
        let around = |vertices: &[u32]| -> Vec<u32> {
            let mut out: Vec<u32> = vertices
                .iter()
                .flat_map(|&i| corners.at(i as usize))
                .copied()
                .collect();
            out.sort_unstable();
            out.dedup();
            out
        };
        let mut look = match changed {
            Some(vertices) => around(vertices),
            None => (0..triangles.len() as u32).collect(),
        };
        let mut push = vec![DVec3::ZERO; positions.len()];
        for _ in 0..rounds {
            // The move of each vertex: the largest that one of its triangles asks for. A triangle
            // moves in against the surface's way at its sample that is farthest out, which also
            // works for one that spans a crease (its corners are on two sides of it).
            let mut moved = Vec::new();
            // A covered vertex itself, also one whose triangles are not all covered.
            for (i, &d) in depth.iter().enumerate() {
                if self.covered[i] && d + margin > 0.0 {
                    let out = gradient(shape, positions[i].as_dvec3()).normalize_or_zero();
                    push[i] = -out * (d + margin).min(0.01);
                    moved.push(i as u32);
                }
            }
            for &t in &look {
                let t = triangles[t as usize];
                if !t.iter().all(|&i| self.covered[i as usize]) {
                    continue;
                }
                let [a, b, c] = t.map(|i| positions[i as usize]);
                // A triangle deep enough at its corners cannot reach out: over a surface this
                // smooth, it bulges less than a crease of 8 mm radius would make it.
                let edge = (b - a)
                    .length_squared()
                    .max((c - b).length_squared())
                    .max((a - c).length_squared());
                let mut worst = (f64::MIN, a);
                for i in t {
                    if depth[i as usize] > worst.0 {
                        worst = (depth[i as usize], positions[i as usize]);
                    }
                }
                if worst.0 < -(f64::from(edge) * 16.0).clamp(0.003, 0.03) {
                    continue;
                }
                let mut sample = |p: Vec3| {
                    let d = distance(p);
                    if d > worst.0 {
                        worst = (d, p);
                    }
                    d
                };
                // The middles of the edges and of the triangle first; the thirds of the edges
                // only where one of those comes near the surface.
                let near = [
                    (a + b) * 0.5,
                    (b + c) * 0.5,
                    (c + a) * 0.5,
                    (a + b + c) / 3.0,
                ]
                .into_iter()
                .map(&mut sample)
                .fold(f64::MIN, f64::max);
                if near > -(f64::from(edge) * 2.5).max(0.0012) {
                    let (ab, bc, ca) = ((b - a) / 3.0, (c - b) / 3.0, (a - c) / 3.0);
                    for p in [
                        a + ab,
                        a + ab * 2.0,
                        b + bc,
                        b + bc * 2.0,
                        c + ca,
                        c + ca * 2.0,
                    ] {
                        sample(p);
                    }
                }
                if worst.0 + margin > 0.0 {
                    let out = gradient(shape, worst.1.as_dvec3()).normalize_or_zero();
                    let step = -out * (worst.0 + margin).min(0.01);
                    for i in t {
                        let p = &mut push[i as usize];
                        if *p == DVec3::ZERO {
                            moved.push(i);
                        }
                        if step.length_squared() > p.length_squared() {
                            *p = step;
                        }
                    }
                }
            }
            if moved.is_empty() {
                break;
            }
            for &i in &moved {
                let i = i as usize;
                // A vertex on the center line is pushed by a triangle and by its mirror image:
                // it stays on the line.
                if positions[i].x.abs() < 2e-4 {
                    push[i].x = 0.0;
                }
                positions[i] = (positions[i].as_dvec3() + push[i]).as_vec3();
                depth[i] = distance(positions[i]);
                push[i] = DVec3::ZERO;
            }
            look = around(&moved);
        }
    }
}
