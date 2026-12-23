//! Buttons and zippers on the cloth (v2 ticket 17).
//!
//! A trim is not part of the cloth's mesh and the solver does not see it. Each thing that shows
//! (a button, a slider, one end of a segment of zipper tape) sits on an [`Anchor`]: one triangle
//! of the mesh of its piece, a barycentric point in it, and the directions along and across the
//! trim as barycentric changes. So it follows the triangle when the cloth moves.
//!
//! For each frame the GPU copies the three corner positions of each anchor from the cloth's (or
//! the piece's) position buffer into a small vertex buffer (`copy_buffer_to_buffer`), and the
//! vertex shader (`trim_vs`, viewport.wgsl) makes the frame from them. So nothing is read back
//! from the GPU, and it works the same on WebGPU and on WebGL2 (which has no storage buffers in
//! a vertex shader). [`Anchor::frame`] and [`Shape::vertex`] are the same math on the CPU, for
//! the glTF export.
//!
//! This module is pure: the shapes, the anchors and the data of the buffers.

use glam::Vec3;

/// How far above the cloth a trim sits, metres: the tape of a zipper, a button, a slider.
pub const TAPE_LIFT: f32 = 0.0012;
pub const BUTTON_LIFT: f32 = 0.0008;
pub const SLIDER_LIFT: f32 = 0.002;
/// The number of sides of a button.
const SIDES: u32 = 20;

/// Where a point of a trim is on a mesh: a triangle (vertex indices), the barycentric weights of
/// the point, and the change of the weights for 1 mm of the pattern along and across the trim.
/// `sign` turns the triangle's normal (in the order of its vertices) to the outer side of the
/// cloth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    pub vertices: [u32; 3],
    pub weights: [f32; 3],
    pub along: [f32; 3],
    pub across: [f32; 3],
    pub sign: f32,
}

/// The frame of an anchor in 3D: the point (m), unit vectors along the trim, across it and out of
/// the cloth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub point: Vec3,
    pub along: Vec3,
    pub across: Vec3,
    pub normal: Vec3,
}

fn cross2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn sub2(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

impl Anchor {
    /// The anchor of the pattern point `at` (mm) in a mesh: `pattern[v]` is the pattern position
    /// of vertex `v`, `triangles` the triangles of one piece. `along` and `across` are unit
    /// vectors in the pattern. `flip`: the piece's placement turns its other side out. A point
    /// just off the mesh (the edge is a curve, the mesh a polygon) takes the nearest triangle.
    /// `None` for a mesh without a triangle with an area.
    #[allow(clippy::type_complexity)] // the best triangle so far, kept in a local
    pub fn find(
        pattern: &[[f32; 2]],
        triangles: impl Iterator<Item = [u32; 3]>,
        at: [f64; 2],
        along: [f64; 2],
        across: [f64; 2],
        flip: bool,
    ) -> Option<Self> {
        let corner = |v: u32| pattern.get(v as usize).map(|p| p.map(f64::from));
        let mut best: Option<(f64, [u32; 3], [f64; 3], [[f64; 2]; 3])> = None;
        for t in triangles {
            let (Some(a), Some(b), Some(c)) = (corner(t[0]), corner(t[1]), corner(t[2])) else {
                continue;
            };
            let area = cross2(sub2(b, a), sub2(c, a));
            if area.abs() < 1e-9 {
                continue;
            }
            let u = cross2(sub2(at, a), sub2(c, a)) / area;
            let v = cross2(sub2(b, a), sub2(at, a)) / area;
            let w = [1.0 - u - v, u, v];
            // How far outside: 0 inside.
            let outside = w.iter().fold(0.0f64, |m, &x| m.max(-x)) * area.abs().sqrt();
            if best.is_none_or(|(d, ..)| outside < d) {
                best = Some((outside, t, w, [a, b, c]));
                if outside <= 1e-6 {
                    break;
                }
            }
        }
        let (_, vertices, weights, [a, b, c]) = best?;
        // On the mesh: outside weights to 0.
        let mut w = weights.map(|x| x.max(0.0));
        let sum: f64 = w.iter().sum();
        w = w.map(|x| x / sum);
        let area = cross2(sub2(b, a), sub2(c, a));
        let change = |d: [f64; 2]| {
            let u = cross2(d, sub2(c, a)) / area;
            let v = cross2(sub2(b, a), d) / area;
            [(-u - v) as f32, u as f32, v as f32]
        };
        // Pattern y is down and 3D y is up: seen from outside, a triangle whose pattern area is
        // negative goes counterclockwise.
        let sign = if (area < 0.0) != flip { 1.0 } else { -1.0 };
        Some(Self {
            vertices,
            weights: w.map(|x| x as f32),
            along: change(along),
            across: change(across),
            sign,
        })
    }

    /// The frame at these positions of the mesh (the same math as `trim_vs`).
    pub fn frame(&self, position: impl Fn(u32) -> Vec3) -> Frame {
        let p = self.vertices.map(position);
        let mix = |w: [f32; 3]| p[0] * w[0] + p[1] * w[1] + p[2] * w[2];
        let normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero() * self.sign;
        let flat = |v: Vec3| v - normal * v.dot(normal);
        let along = flat(mix(self.along)).normalize_or_zero();
        let across = flat(mix(self.across));
        let across = (across - along * across.dot(along)).normalize_or_zero();
        Frame {
            point: mix(self.weights),
            along,
            across,
            normal,
        }
    }
}

/// What the shader draws a trim vertex as (`kind` in `trim_vs` and `trim_fs`).
pub mod kind {
    pub const BUTTON: u32 = 0;
    pub const METAL: u32 = 1;
    pub const TAPE: u32 = 2;
    pub const INVISIBLE: u32 = 3;
}

/// A shape of a trim. Its vertices are in local coordinates: see [`Shape::vertex`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A round button: x, y in diameters (radius 0.5), z out of the cloth. One anchor.
    Button,
    /// The slider of a zipper with its pull, mm. One anchor.
    Slider,
    /// The small pull of an invisible zipper, mm. One anchor.
    Tab,
    /// A segment of zipper tape: x from the zipper's line (0) to the outer edge of the tape (1),
    /// y from the first anchor (0) to the second (1).
    Tape,
}

pub const SHAPES: [Shape; 4] = [Shape::Button, Shape::Slider, Shape::Tab, Shape::Tape];

/// The vertices of a shape (position and part, normal) and its indices.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShapeMesh {
    /// xyz: local position; w: the part (1: the face of a button, where the holes are).
    pub positions: Vec<[f32; 4]>,
    pub normals: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

impl ShapeMesh {
    /// A box from `lo` to `hi` with flat faces.
    fn add_box(&mut self, lo: [f32; 3], hi: [f32; 3]) {
        for axis in 0..3 {
            for (side, value) in [(-1.0f32, lo[axis]), (1.0, hi[axis])] {
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let first = self.positions.len() as u32;
                for (a, b) in [
                    (lo[u], lo[v]),
                    (hi[u], lo[v]),
                    (hi[u], hi[v]),
                    (lo[u], hi[v]),
                ] {
                    let mut p = [0.0; 4];
                    (p[axis], p[u], p[v]) = (value, a, b);
                    let mut n = [0.0; 4];
                    n[axis] = side;
                    self.positions.push(p);
                    self.normals.push(n);
                }
                self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
            }
        }
    }

    /// A button: rings of a profile (radius, height, the normal's outward and up parts, part)
    /// turned around the axis.
    fn button() -> Self {
        // The dish of the face, the raised rim, the side, the back.
        const PROFILE: [(f32, f32, f32, f32, f32); 8] = [
            (0.0, 0.15, 0.0, 1.0, 1.0),
            (0.34, 0.15, 0.0, 1.0, 1.0),
            (0.34, 0.15, -0.7, 0.7, 0.0),
            (0.4, 0.21, -0.3, 0.95, 0.0),
            (0.46, 0.21, 0.4, 0.9, 0.0),
            (0.5, 0.15, 1.0, 0.3, 0.0),
            (0.5, 0.04, 1.0, -0.1, 0.0),
            (0.44, 0.0, 0.5, -0.8, 0.0),
        ];
        let mut mesh = Self::default();
        for &(radius, z, out, up, part) in &PROFILE {
            for side in 0..SIDES {
                let angle = side as f32 / SIDES as f32 * std::f32::consts::TAU;
                let (s, c) = angle.sin_cos();
                let n = Vec3::new(out * c, out * s, up).normalize();
                mesh.positions.push([radius * c, radius * s, z, part]);
                mesh.normals.push([n.x, n.y, n.z, 0.0]);
            }
        }
        for ring in 0..PROFILE.len() as u32 - 1 {
            for side in 0..SIDES {
                let (a, b) = (ring * SIDES + side, ring * SIDES + (side + 1) % SIDES);
                mesh.indices
                    .extend([a, a + SIDES, b + SIDES, a, b + SIDES, b]);
            }
        }
        mesh
    }
}

impl Shape {
    pub fn mesh(self) -> ShapeMesh {
        match self {
            Shape::Button => ShapeMesh::button(),
            Shape::Slider => {
                let mut mesh = ShapeMesh::default();
                // The body, the bridge and the pull that hangs from it.
                mesh.add_box([-4.0, -2.0, 0.0], [4.0, 8.0, 2.6]);
                mesh.add_box([-1.5, 1.0, 2.6], [1.5, 6.0, 3.6]);
                mesh.add_box([-2.2, 5.0, 2.8], [2.2, 20.0, 3.8]);
                mesh
            }
            Shape::Tab => {
                let mut mesh = ShapeMesh::default();
                mesh.add_box([-1.2, -1.0, 0.0], [1.2, 10.0, 1.4]);
                mesh
            }
            Shape::Tape => ShapeMesh {
                positions: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
                    .iter()
                    .map(|&[x, y]| [x, y, 0.0, 0.0])
                    .collect(),
                normals: vec![[0.0, 0.0, 1.0, 0.0]; 4],
                indices: vec![0, 1, 2, 0, 2, 3],
            },
        }
    }

    /// Where a vertex of the shape is in the world (the same math as `trim_vs`): on the frame of
    /// its anchor (a tape: of the first or the second by y), `size` (a button's diameter, the
    /// width of a tape, or 0.001 for the shapes in mm; metres) times its local position.
    pub fn vertex(
        self,
        a: &Frame,
        b: &Frame,
        size: f32,
        local: [f32; 4],
        normal: [f32; 4],
    ) -> (Vec3, Vec3) {
        let [x, y, z, _] = local;
        if self == Shape::Tape {
            let f = if y > 0.5 { b } else { a };
            return (
                f.point + f.normal * TAPE_LIFT + f.across * (x * size),
                f.normal,
            );
        }
        let lift = match self {
            Shape::Button => BUTTON_LIFT,
            _ => SLIDER_LIFT,
        };
        let turn = |v: Vec3| a.across * v.x + a.along * v.y + a.normal * v.z;
        (
            a.point + a.normal * lift + turn(Vec3::new(x, y, z)) * size,
            turn(Vec3::new(normal[0], normal[1], normal[2])).normalize_or_zero(),
        )
    }
}

/// Trims of one shape and one look on one mesh: a run of anchors. A button, a slider or a tab is
/// one item per anchor; a tape is one segment between each anchor and the next.
#[derive(Debug, Clone, PartialEq)]
pub struct TrimRun {
    pub shape: Shape,
    /// [`kind`]
    pub kind: u32,
    pub anchors: Vec<Anchor>,
    /// Metres: see [`Shape::vertex`].
    pub size: f32,
    /// Linear RGB.
    pub color: [f32; 3],
    /// The length along the line at each anchor, mm (tape: its teeth).
    pub arcs: Vec<f32>,
}

impl TrimRun {
    /// How many times its shape is drawn.
    pub fn instances(&self) -> usize {
        match self.shape {
            Shape::Tape => self.anchors.len().saturating_sub(1),
            _ => self.anchors.len(),
        }
    }

    /// The data of the instances (`trim_vs` locations 8 to 13).
    pub fn instance_data(&self) -> Vec<[[f32; 4]; 6]> {
        let v4 = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
        (0..self.instances())
            .map(|i| {
                let a = &self.anchors[i];
                let j = if self.shape == Shape::Tape { i + 1 } else { i };
                let b = &self.anchors[j];
                let arc = |k: usize| self.arcs.get(k).copied().unwrap_or(0.0);
                [
                    v4(a.weights, a.sign),
                    v4(a.along, self.size),
                    v4(a.across, arc(i)),
                    v4(b.weights, b.sign),
                    v4(b.across, arc(j)),
                    v4(self.color, self.kind as f32),
                ]
            })
            .collect()
    }
}

/// The segments that one draw of the stitch shader takes.
pub const STITCH_SEGMENTS: usize = 64;

/// A segment of a thread line (x0, y0, x1, y1, pattern mm) and the length along its line at its
/// start, mm (the dashes).
pub type Segment = ([f32; 4], f32);

/// `points` without those that are within `tolerance` of the line of their neighbors.
pub fn simplify(points: &[[f32; 2]], tolerance: f32) -> Vec<[f32; 2]> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    // The distance of `p` from the line through `a` and `b`.
    let off = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        if length < 1e-6 {
            return (p[0] - a[0]).hypot(p[1] - a[1]);
        }
        ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / length
    };
    let mut out = vec![points[0]];
    let mut from = 0;
    for i in 2..n {
        // The line from the last kept point to point `i` misses a point between: keep the one
        // before `i`.
        if (from + 1..i).any(|k| off(points[from], points[i], points[k]) > tolerance) {
            from = i - 1;
            out.push(points[from]);
        }
    }
    out.push(points[n - 1]);
    out
}

/// The segments of thread lines, in chunks of at most [`STITCH_SEGMENTS`], each with its
/// bounding box (min x, min y, max x, max y).
pub fn stitch_chunks(lines: &[Vec<[f32; 2]>]) -> Vec<(Vec<Segment>, [f32; 4])> {
    let mut segments = Vec::new();
    for line in lines {
        let mut at = 0.0;
        for pair in simplify(line, 0.15).windows(2) {
            let ([x0, y0], [x1, y1]) = (pair[0], pair[1]);
            segments.push(([x0, y0, x1, y1], at));
            at += (x1 - x0).hypot(y1 - y0);
        }
    }
    segments
        .chunks(STITCH_SEGMENTS)
        .map(|chunk| {
            let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for ([x0, y0, x1, y1], _) in chunk {
                bounds = [
                    bounds[0].min(*x0).min(*x1),
                    bounds[1].min(*y0).min(*y1),
                    bounds[2].max(*x0).max(*x1),
                    bounds[3].max(*y0).max(*y1),
                ];
            }
            (chunk.to_vec(), bounds)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two triangles of a 10 × 10 mm square in the pattern (y down), and its corners in 3D seen
    /// from the front (+z): y up.
    const PATTERN: [[f32; 2]; 4] = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
    const TRIANGLES: [[u32; 3]; 2] = [[0, 1, 2], [0, 2, 3]];

    fn world(v: u32) -> Vec3 {
        let [x, y] = PATTERN[v as usize];
        Vec3::new(x * 0.001, -y * 0.001, 0.0)
    }

    #[test]
    fn an_anchor_follows_its_triangle() {
        let anchor = Anchor::find(
            &PATTERN,
            TRIANGLES.into_iter(),
            [8.0, 2.0],
            [0.0, 1.0],
            [-1.0, 0.0],
            false,
        )
        .unwrap();
        assert_eq!(anchor.vertices, [0, 1, 2]);
        let frame = anchor.frame(world);
        assert!(frame.point.abs_diff_eq(Vec3::new(0.008, -0.002, 0.0), 1e-7));
        assert!(frame.along.abs_diff_eq(Vec3::NEG_Y, 1e-6));
        assert!(frame.across.abs_diff_eq(Vec3::NEG_X, 1e-6));
        assert!(frame.normal.abs_diff_eq(Vec3::Z, 1e-6), "{}", frame.normal);
        // The cloth moves and turns: the point stays at the same place of the triangle.
        let moved = |v: u32| {
            let p = world(v);
            Vec3::new(p.x, 0.1, -p.y)
        };
        let frame = anchor.frame(moved);
        assert!(frame.point.abs_diff_eq(Vec3::new(0.008, 0.1, 0.002), 1e-7));
        // A flipped piece shows its other side.
        let flipped = Anchor::find(
            &PATTERN,
            TRIANGLES.into_iter(),
            [8.0, 2.0],
            [0.0, 1.0],
            [-1.0, 0.0],
            true,
        )
        .unwrap();
        assert!(flipped.frame(world).normal.abs_diff_eq(Vec3::NEG_Z, 1e-6));
        // Just off the mesh: the nearest triangle, on its edge.
        let off = Anchor::find(
            &PATTERN,
            TRIANGLES.into_iter(),
            [10.4, 5.0],
            [0.0, 1.0],
            [-1.0, 0.0],
            false,
        )
        .unwrap();
        assert!(
            off.frame(world)
                .point
                .distance(Vec3::new(0.01, -0.005, 0.0))
                < 5e-4
        );
        assert!(off.weights.iter().all(|w| *w >= 0.0));
    }

    #[test]
    fn a_button_sits_on_the_cloth_and_a_tape_runs_between_its_anchors() {
        let anchor = |at| {
            Anchor::find(
                &PATTERN,
                TRIANGLES.into_iter(),
                at,
                [0.0, 1.0],
                [1.0, 0.0],
                false,
            )
            .unwrap()
        };
        let a = anchor([5.0, 1.0]).frame(world);
        let b = anchor([5.0, 9.0]).frame(world);
        let mesh = Shape::Button.mesh();
        for (p, n) in mesh.positions.iter().zip(&mesh.normals) {
            let (at, normal) = Shape::Button.vertex(&a, &a, 0.012, *p, *n);
            assert!(at.z >= BUTTON_LIFT - 1e-7 && at.z <= BUTTON_LIFT + 0.012 * 0.22);
            assert!((at.truncate() - a.point.truncate()).length() <= 0.006 + 1e-6);
            assert!((normal.length() - 1.0).abs() < 1e-5);
        }
        assert!(
            mesh.indices
                .iter()
                .all(|&i| (i as usize) < mesh.positions.len())
        );
        let tape = Shape::Tape.mesh();
        let at: Vec<Vec3> = tape
            .positions
            .iter()
            .zip(&tape.normals)
            .map(|(p, n)| Shape::Tape.vertex(&a, &b, 0.007, *p, *n).0)
            .collect();
        assert!(at[0].abs_diff_eq(a.point + Vec3::Z * TAPE_LIFT, 1e-6));
        assert!(at[2].abs_diff_eq(b.point + Vec3::Z * TAPE_LIFT + Vec3::X * 0.007, 1e-6));
    }

    #[test]
    fn stitch_lines_are_simplified_and_cut_into_chunks() {
        // A straight line of many points is one segment; a corner stays.
        let line: Vec<[f32; 2]> = (0..=50)
            .map(|i| [i as f32 * 4.0, 0.0])
            .chain((1..=50).map(|i| [200.0, i as f32 * 4.0]))
            .collect();
        assert_eq!(
            simplify(&line, 0.15),
            [[0.0, 0.0], [200.0, 0.0], [200.0, 200.0]]
        );
        let chunks = stitch_chunks(&[line.clone(), line]);
        assert_eq!(chunks.len(), 1);
        let (segments, bounds) = &chunks[0];
        assert_eq!(segments.len(), 4);
        assert_eq!(segments[1], ([200.0, 0.0, 200.0, 200.0], 200.0));
        assert_eq!(segments[2].1, 0.0, "each line from its own start");
        assert_eq!(*bounds, [0.0, 0.0, 200.0, 200.0]);
        // A wavy line of 201 points: more than one chunk.
        let wavy: Vec<[f32; 2]> = (0..=200)
            .map(|i| [i as f32 * 4.0, if i % 2 == 0 { 0.0 } else { 3.0 }])
            .collect();
        let chunks = stitch_chunks(&[wavy]);
        assert_eq!(chunks.len(), 4);
        assert!(chunks.iter().all(|(s, _)| s.len() <= STITCH_SEGMENTS));
    }

    #[test]
    fn a_run_of_tape_has_one_segment_less_than_its_anchors() {
        let anchor = Anchor::find(
            &PATTERN,
            TRIANGLES.into_iter(),
            [5.0, 5.0],
            [0.0, 1.0],
            [1.0, 0.0],
            false,
        )
        .unwrap();
        let mut run = TrimRun {
            shape: Shape::Tape,
            kind: kind::TAPE,
            anchors: vec![anchor; 3],
            size: 0.007,
            color: [0.1; 3],
            arcs: vec![0.0, 10.0, 20.0],
        };
        let data = run.instance_data();
        assert_eq!(data.len(), 2);
        assert_eq!((data[1][2][3], data[1][4][3]), (10.0, 20.0));
        run.shape = Shape::Button;
        assert_eq!(run.instances(), 3);
    }
}
