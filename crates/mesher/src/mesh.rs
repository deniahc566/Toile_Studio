//! The triangle mesh of a piece, its quality measures, and its bytes (the mesh worker sends a
//! mesh to the main thread as one transferable buffer).

use std::collections::HashMap;

use toile_engine::geometry::Point;

/// The triangle mesh of one piece, in the pattern plane.
///
/// - `positions`: the vertices in mm (x right, y down), the rest shape of the cloth. They are
///   also the fabric coordinates (UV, warp and weft from the grainline, ticket 18).
/// - `triangles`: three vertex indices each. Every triangle goes **counterclockwise on the
///   screen** (y down), so its signed area in the engine's convention is negative. Map a pattern
///   point to 3D as (x, −y) seen from +z (the 2D view shows the right side of the fabric): then
///   the triangles go counterclockwise, `(b − a) × (c − a)` points to the viewer, and wgpu's
///   default `FrontFace::Ccw` shows the right side as the front.
/// - The outline vertices come first: vertex `i < boundary_len()` is the i-th point along the
///   outline, in outline order. Outline segment `k` goes from vertex `segment_starts[k]` to vertex
///   `segment_starts[k + 1]` (the last segment ends at vertex 0); [`Mesh::segment_vertices`]
///   lists them. Seams (ticket 16) match these lists on the two sides.
/// - `constraints`: the vertices along each internal line, in order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mesh {
    pub positions: Vec<Point>,
    pub triangles: Vec<[u32; 3]>,
    pub segment_starts: Vec<u32>,
    pub constraints: Vec<Vec<u32>>,
    boundary_len: u32,
}

/// Measures of a mesh: angles in degrees, lengths in mm, area in mm².
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quality {
    pub min_angle: f64,
    pub max_angle: f64,
    pub min_edge: f64,
    pub max_edge: f64,
    pub mean_edge: f64,
    pub area: f64,
}

impl Mesh {
    /// A mesh whose first `boundary_len` vertices are the outline.
    pub(crate) fn new(
        positions: Vec<Point>,
        triangles: Vec<[u32; 3]>,
        boundary_len: u32,
        segment_starts: Vec<u32>,
        constraints: Vec<Vec<u32>>,
    ) -> Self {
        Self {
            positions,
            triangles,
            segment_starts,
            constraints,
            boundary_len,
        }
    }

    /// Every triangle cut in four at the middles of its sides, but for the sides of the outline
    /// that `keep` picks (a seam's: its vertices stay those of the other side), which cut their
    /// triangle in two or three. For a piece that is laid and not simulated (v2 ticket 35).
    /// Returns the mesh and where each vertex of this one went; the new outline is the old one
    /// with the middles of its cut sides.
    pub fn refined(&self, keep: impl Fn(u32, u32) -> bool) -> (Mesh, Vec<u32>) {
        let n = self.boundary_len;
        let middle = |a: u32, b: u32| {
            let (p, q) = (self.positions[a as usize], self.positions[b as usize]);
            Point::new((p.x + q.x) / 2.0, (p.y + q.y) / 2.0)
        };
        let mut positions = Vec::new();
        let mut map = vec![0; self.positions.len()];
        let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
        let key = |a: u32, b: u32| (a.min(b), a.max(b));
        // The outline first, in order.
        let mut starts = vec![0; self.segment_starts.len()];
        for a in 0..n {
            for (start, &old) in starts.iter_mut().zip(&self.segment_starts) {
                if old == a {
                    *start = positions.len() as u32;
                }
            }
            map[a as usize] = positions.len() as u32;
            positions.push(self.positions[a as usize]);
            let b = (a + 1) % n;
            if !keep(a, b) {
                middles.insert(key(a, b), positions.len() as u32);
                positions.push(middle(a, b));
            }
        }
        let boundary_len = positions.len() as u32;
        for (to, &p) in map.iter_mut().zip(&self.positions).skip(n as usize) {
            *to = positions.len() as u32;
            positions.push(p);
        }
        let outline = |a: u32, b: u32| a < n && b < n && ((a + 1) % n == b || (b + 1) % n == a);
        for &[a, b, c] in &self.triangles {
            for (a, b) in [(a, b), (b, c), (c, a)] {
                if !outline(a, b) {
                    middles.entry(key(a, b)).or_insert_with(|| {
                        positions.push(middle(a, b));
                        positions.len() as u32 - 1
                    });
                }
            }
        }
        let mut triangles = Vec::with_capacity(4 * self.triangles.len());
        for &t in &self.triangles {
            // The corners and the middles round the triangle, the same way round.
            let mid = [0, 1, 2].map(|i| middles.get(&key(t[i], t[(i + 1) % 3])).copied());
            let t = t.map(|v| map[v as usize]);
            match mid {
                [Some(ab), Some(bc), Some(ca)] => {
                    triangles.extend([
                        [t[0], ab, ca],
                        [ab, t[1], bc],
                        [ca, bc, t[2]],
                        [ab, bc, ca],
                    ]);
                }
                _ => {
                    let mut round = Vec::with_capacity(6);
                    for i in 0..3 {
                        round.push(t[i]);
                        round.extend(mid[i]);
                    }
                    // A fan from the middle of a cut side (from a corner if none is cut).
                    let from = mid
                        .iter()
                        .flatten()
                        .next()
                        .and_then(|m| round.iter().position(|v| v == m))
                        .unwrap_or(0);
                    round.rotate_left(from);
                    triangles.extend(round.windows(2).skip(1).map(|w| [round[0], w[0], w[1]]));
                }
            }
        }
        let constraints = self
            .constraints
            .iter()
            .map(|line| {
                let mut out: Vec<u32> = Vec::with_capacity(2 * line.len());
                for (i, &v) in line.iter().enumerate() {
                    if i > 0
                        && let Some(&m) = middles.get(&key(line[i - 1], v))
                    {
                        out.push(m);
                    }
                    out.push(map[v as usize]);
                }
                out
            })
            .collect();
        let mesh = Mesh::new(positions, triangles, boundary_len, starts, constraints);
        (mesh, map)
    }

    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// The number of outline vertices: vertices `0..boundary_len()` are the outline, in order.
    pub fn boundary_len(&self) -> usize {
        self.boundary_len as usize
    }

    /// The vertices along outline segment `k`, from its start point to its end point (both
    /// included), in outline order. Empty if there is no segment `k`.
    pub fn segment_vertices(&self, k: usize) -> Vec<u32> {
        let Some(&start) = self.segment_starts.get(k) else {
            return Vec::new();
        };
        let end = self
            .segment_starts
            .get(k + 1)
            .copied()
            .unwrap_or(self.boundary_len);
        let mut list: Vec<u32> = (start..end).collect();
        list.push(end % self.boundary_len.max(1));
        list
    }

    /// Each edge once, in triangle order, without sorting (for drawing: a large mesh has
    /// hundreds of thousands of edges). The triangles go the same way round, so an edge inside
    /// the mesh is in two triangles, once from its smaller index; an outline edge is in one.
    pub fn each_edge(&self) -> impl Iterator<Item = [u32; 2]> + '_ {
        let n = self.boundary_len;
        let is_outline =
            move |a: u32, b: u32| a < n && b < n && ((a + 1) % n == b || (b + 1) % n == a);
        self.triangles
            .iter()
            .flat_map(|&[a, b, c]| [[a, b], [b, c], [c, a]])
            .filter(move |&[a, b]| a < b || is_outline(a, b))
    }

    /// Each edge once, as (smaller index, larger index), sorted.
    pub fn edges(&self) -> Vec<[u32; 2]> {
        let mut edges: Vec<[u32; 2]> = self
            .triangles
            .iter()
            .flat_map(|&[a, b, c]| [[a, b], [b, c], [c, a]])
            .map(|[a, b]| [a.min(b), a.max(b)])
            .collect();
        edges.sort_unstable();
        edges.dedup();
        edges
    }

    /// The area of the mesh, mm² (positive).
    pub fn area(&self) -> f64 {
        self.triangles
            .iter()
            .map(|&t| -signed_area(self.corners(t)))
            .sum()
    }

    fn corners(&self, [a, b, c]: [u32; 3]) -> [Point; 3] {
        [
            self.positions[a as usize],
            self.positions[b as usize],
            self.positions[c as usize],
        ]
    }

    /// The smallest and largest angle, the edge lengths, the area.
    pub fn quality(&self) -> Quality {
        let mut quality = Quality {
            min_angle: f64::INFINITY,
            max_angle: 0.0,
            min_edge: f64::INFINITY,
            max_edge: 0.0,
            mean_edge: 0.0,
            area: self.area(),
        };
        for &triangle in &self.triangles {
            for angle in angles(self.corners(triangle)) {
                quality.min_angle = quality.min_angle.min(angle);
                quality.max_angle = quality.max_angle.max(angle);
            }
        }
        let edges = self.edges();
        for &[a, b] in &edges {
            let length = self.positions[a as usize].distance(self.positions[b as usize]);
            quality.min_edge = quality.min_edge.min(length);
            quality.max_edge = quality.max_edge.max(length);
            quality.mean_edge += length;
        }
        quality.mean_edge /= edges.len().max(1) as f64;
        quality
    }
}

/// The signed area of a triangle, positive if clockwise on the screen (the engine's convention).
pub(crate) fn signed_area([a, b, c]: [Point; 3]) -> f64 {
    0.5 * ((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y))
}

/// The three angles of a triangle, degrees.
pub fn angles([a, b, c]: [Point; 3]) -> [f64; 3] {
    let angle = |p: Point, q: Point, r: Point| {
        let (u, v) = ((q.x - p.x, q.y - p.y), (r.x - p.x, r.y - p.y));
        let cross = u.0 * v.1 - u.1 * v.0;
        let dot = u.0 * v.0 + u.1 * v.1;
        cross.abs().atan2(dot).to_degrees()
    };
    [angle(a, b, c), angle(b, c, a), angle(c, a, b)]
}

// ---- Bytes: the mesh worker sends a mesh to the main thread as one buffer. ----
//
// Little-endian: "TMSH", format version (u32), vertex count, triangle count, boundary length,
// segment count, constraint count (u32 each); then the positions (f64 x, y), the triangles
// (u32 × 3), the segment starts (u32), and each constraint as its length (u32) and its vertices
// (u32). The two sides are the same build of the same code, but the bytes are checked anyway.

const MAGIC: &[u8; 4] = b"TMSH";
const BYTES_VERSION: u32 = 1;

impl Mesh {
    pub fn to_bytes(&self) -> Vec<u8> {
        let constraint_words: usize = self.constraints.iter().map(|c| c.len() + 1).sum();
        let mut out = Vec::with_capacity(
            32 + self.positions.len() * 16
                + self.triangles.len() * 12
                + (self.segment_starts.len() + constraint_words) * 4,
        );
        out.extend_from_slice(MAGIC);
        for value in [
            BYTES_VERSION,
            self.positions.len() as u32,
            self.triangles.len() as u32,
            self.boundary_len,
            self.segment_starts.len() as u32,
            self.constraints.len() as u32,
        ] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for p in &self.positions {
            out.extend_from_slice(&p.x.to_le_bytes());
            out.extend_from_slice(&p.y.to_le_bytes());
        }
        for index in self.triangles.iter().flatten().chain(&self.segment_starts) {
            out.extend_from_slice(&index.to_le_bytes());
        }
        for constraint in &self.constraints {
            out.extend_from_slice(&(constraint.len() as u32).to_le_bytes());
            for index in constraint {
                out.extend_from_slice(&index.to_le_bytes());
            }
        }
        out
    }

    /// Reads [`Mesh::to_bytes`]. Checks the sizes and that every index is a vertex; the error
    /// says what is wrong (for the console).
    pub fn from_bytes(bytes: &[u8]) -> Result<Mesh, String> {
        let mut reader = Reader { bytes, at: 0 };
        if reader.take(4)? != MAGIC {
            return Err("not mesh bytes".into());
        }
        let version = reader.u32()?;
        if version != BYTES_VERSION {
            return Err(format!("mesh bytes version {version}"));
        }
        let [vertices, triangles, boundary_len, segments, constraints] = [
            reader.u32()?,
            reader.u32()?,
            reader.u32()?,
            reader.u32()?,
            reader.u32()?,
        ];
        // Each count must fit in the bytes that are left before anything is allocated.
        let left = |reader: &Reader, size: usize, count: u32| {
            if (count as usize).saturating_mul(size) > reader.bytes.len() - reader.at {
                Err("the mesh bytes are cut".to_owned())
            } else {
                Ok(())
            }
        };
        left(&reader, 16, vertices)?;
        let mut positions = Vec::with_capacity(vertices as usize);
        for _ in 0..vertices {
            let (x, y) = (reader.f64()?, reader.f64()?);
            if !(x.is_finite() && y.is_finite()) {
                return Err("a mesh position is not a number".into());
            }
            positions.push(Point::new(x, y));
        }
        let index = |reader: &mut Reader| -> Result<u32, String> {
            let i = reader.u32()?;
            if i < vertices {
                Ok(i)
            } else {
                Err(format!("vertex index {i} of {vertices}"))
            }
        };
        left(&reader, 12, triangles)?;
        let mut list = Vec::with_capacity(triangles as usize);
        for _ in 0..triangles {
            list.push([
                index(&mut reader)?,
                index(&mut reader)?,
                index(&mut reader)?,
            ]);
        }
        if boundary_len > vertices {
            return Err("the boundary is longer than the vertex list".into());
        }
        left(&reader, 4, segments)?;
        let mut segment_starts = Vec::with_capacity(segments as usize);
        for _ in 0..segments {
            let start = reader.u32()?;
            if start >= boundary_len.max(1) || segment_starts.last().is_some_and(|&s| start <= s) {
                return Err("the segment starts are not in order on the boundary".into());
            }
            segment_starts.push(start);
        }
        left(&reader, 4, constraints)?;
        let mut constraint_lists = Vec::with_capacity(constraints as usize);
        for _ in 0..constraints {
            let len = reader.u32()?;
            left(&reader, 4, len)?;
            let mut constraint = Vec::with_capacity(len as usize);
            for _ in 0..len {
                constraint.push(index(&mut reader)?);
            }
            constraint_lists.push(constraint);
        }
        if reader.at != bytes.len() {
            return Err("bytes after the mesh".into());
        }
        Ok(Mesh::new(
            positions,
            list,
            boundary_len,
            segment_starts,
            constraint_lists,
        ))
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.bytes.len());
        let end = end.ok_or_else(|| "the mesh bytes are cut".to_owned())?;
        let slice = &self.bytes[self.at..end];
        self.at = end;
        Ok(slice)
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("4 bytes"),
        ))
    }

    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_le_bytes(
            self.take(8)?.try_into().expect("8 bytes"),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    /// A 10 × 10 square in two triangles (counterclockwise on the screen), and a constraint.
    fn square() -> Mesh {
        Mesh::new(
            vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)],
            vec![[0, 2, 1], [0, 3, 2]],
            4,
            vec![0, 2],
            vec![vec![0, 2]],
        )
    }

    #[test]
    fn segment_vertices_go_from_start_to_end() {
        let mesh = square();
        assert_eq!(mesh.segment_vertices(0), [0, 1, 2]);
        assert_eq!(
            mesh.segment_vertices(1),
            [2, 3, 0],
            "the last one ends at 0"
        );
        assert!(mesh.segment_vertices(2).is_empty());
        assert_eq!(mesh.edges(), [[0, 1], [0, 2], [0, 3], [1, 2], [2, 3]]);
    }

    #[test]
    fn quality_of_a_square() {
        let quality = square().quality();
        assert!((quality.min_angle - 45.0).abs() < 1e-9);
        assert!((quality.max_angle - 90.0).abs() < 1e-9);
        assert_eq!(quality.area, 100.0);
        assert_eq!(quality.min_edge, 10.0);
        assert!((quality.max_edge - 200f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn bytes_go_and_come_back() {
        let mesh = square();
        let bytes = mesh.to_bytes();
        assert_eq!(Mesh::from_bytes(&bytes), Ok(mesh));
    }

    #[test]
    fn damaged_bytes_give_an_error_never_a_panic() {
        let bytes = square().to_bytes();
        for end in 0..bytes.len() {
            assert!(Mesh::from_bytes(&bytes[..end]).is_err(), "cut at {end}");
        }
        for i in 0..bytes.len() {
            for value in [0u8, 1, 0x7f, 0xff] {
                let mut changed = bytes.clone();
                changed[i] = value;
                if let Ok(mesh) = Mesh::from_bytes(&changed) {
                    let n = mesh.vertex_count() as u32;
                    assert!(mesh.triangles.iter().flatten().all(|&v| v < n));
                    assert!(mesh.boundary_len() <= mesh.vertex_count());
                }
            }
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(Mesh::from_bytes(&longer).is_err());
    }
}

#[cfg(test)]
mod refined_tests {
    use super::*;

    #[test]
    fn a_refined_mesh_keeps_its_area_and_its_kept_side() {
        let p = |x: f64, y: f64| Point::new(x, y);
        let square = Mesh::new(
            vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)],
            vec![[0, 2, 1], [0, 3, 2]],
            4,
            vec![0, 1, 2, 3],
            vec![],
        );
        let (fine, map) = square.refined(|a, b| (a, b) == (0, 1));
        assert_eq!(fine.boundary_len(), 7);
        assert_eq!(fine.vertex_count(), 8);
        assert!((fine.area() - square.area()).abs() < 1.0e-9);
        assert_eq!(fine.segment_vertices(0), vec![map[0], map[1]]);
        assert_eq!(fine.segment_vertices(1).len(), 3);
    }
}
