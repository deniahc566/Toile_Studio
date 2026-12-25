//! The triangulation of one piece, from points along its outline and its internal lines.
//!
//! 1. Checks: the outline is a simple polygon with an area; the piece is not too large for the
//!    edge length; the internal lines stay inside it (their ends near the outline join the
//!    nearest outline vertex).
//! 2. Interior points: a hexagonal lattice with spacing `h` (the edge length), anchored at the
//!    pattern origin, each point moved a little by a hash of its lattice position (so the mesh has
//!    no long straight lines that folds would follow). Points nearer than `MARGIN · h` to the
//!    outline or an internal line are left out. A lattice gives near-equilateral triangles of
//!    edge `h` inside the piece, and an edit changes the mesh only near the edit (ticket 19: most
//!    vertices keep their position).
//! 3. A constrained Delaunay triangulation (spade) of the outline points, the internal line points
//!    and the lattice, with the outline and the internal lines as constraint edges.
//! 4. Delaunay refinement (spade, Ruppert/Chew) of the band between the outline and the lattice:
//!    triangles with an angle below [`ANGLE_LIMIT`] or larger than the area limit get a new vertex
//!    at their circumcenter. Constraint edges are kept (never split), so the outline vertices are
//!    exactly the given points; the refinement has a vertex budget, so it always ends.
//! 5. The triangles inside the outline (a flood fill from the convex hull that stops only at
//!    outline edges: internal lines, open or closed, are cloth on both sides) become the mesh.

use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};

use spade::handles::FixedVertexHandle;
use spade::{
    AngleLimit, ConstrainedDelaunayTriangulation, Point2, RefinementParameters, Triangulation,
};
use toile_engine::geometry::Point;

use crate::MeshError;
use crate::check::{EdgeGrid, LoopProblem, check_simple_loop, orient, polygon_area};
use crate::mesh::Mesh;

type Cdt = ConstrainedDelaunayTriangulation<Point2<f64>>;

/// The refinement adds vertices until every triangle has its smallest angle above this, except
/// next to small angles of the outline and where a new vertex would be on the outline.
pub const ANGLE_LIMIT: f64 = 28.0;
/// No lattice point is nearer than this × h to the outline or an internal line.
const MARGIN: f64 = 0.55;
/// How far a lattice point moves from its place, × h (in x and in y).
const JITTER: f64 = 0.12;
/// The refinement splits a triangle larger than an equilateral triangle of this × h.
const MAX_AREA_EDGE: f64 = 1.3;
/// The refinement does not split a triangle smaller than an equilateral triangle of this × h.
const MIN_AREA_EDGE: f64 = 0.15;
/// An end of an internal line nearer than this × h to the outline joins the nearest outline
/// vertex; other internal line points that near are left out.
const SNAP: f64 = 0.25;
/// A point this near to a segment (mm) is on it.
const ON_LINE: f64 = 1e-6;
/// After refinement, edges inside the piece longer than this × h are split at their middle...
const LONG_EDGE: f64 = 1.4;
/// ...at most this many times (each followed by a refinement).
const SPLIT_PASSES: usize = 3;
/// The most vertices in the mesh of one piece (about twice as many triangles).
pub const MAX_VERTICES: usize = 250_000;

/// The area of an equilateral triangle with edge `e`.
fn equilateral_area(e: f64) -> f64 {
    3f64.sqrt() / 4.0 * e * e
}

/// The triangulation input after sampling: the outline as a closed polygon (`segment_starts`:
/// where each outline segment starts in it), the internal lines as polylines, the edge length.
pub(crate) struct Polygons<'a> {
    pub boundary: &'a [Point],
    pub segment_starts: Vec<u32>,
    pub constraints: &'a [Vec<Point>],
    /// Pressed fold lines, each as its two ends (see [`columns`]).
    pub folds: &'a [[Point; 2]],
    pub h: f64,
}

pub(crate) fn triangulate(input: Polygons<'_>) -> Result<Mesh, MeshError> {
    let Polygons {
        boundary,
        segment_starts,
        constraints,
        folds,
        h,
    } = input;
    let n = boundary.len();
    if !(h.is_finite() && h > 0.0) {
        return Err(MeshError::EdgeLengthNotValid);
    }
    if n < 3 {
        return Err(MeshError::NoArea);
    }
    if boundary.iter().any(|p| !p.is_finite()) {
        return Err(MeshError::Input("an outline point is not a number".into()));
    }
    let area = polygon_area(boundary).abs();
    let estimate = area / (3f64.sqrt() / 2.0 * h * h) + n as f64;
    if estimate > MAX_VERTICES as f64 || n > MAX_VERTICES {
        return Err(MeshError::TooLarge);
    }

    let longest = (0..n)
        .map(|i| boundary[i].distance(boundary[(i + 1) % n]))
        .fold(0.0, f64::max);
    let cell = h.max(longest / 8.0);
    if let Err(LoopProblem::RepeatedPoint | LoopProblem::Crossing) =
        check_simple_loop(boundary, cell)
    {
        // A flat outline (all its points on one line) goes back over itself: it has no area.
        return Err(if is_flat(boundary) {
            MeshError::NoArea
        } else {
            MeshError::OutlineCrosses
        });
    }
    if area <= 0.0 || area < 1e-6 * h * h {
        return Err(MeshError::NoArea);
    }

    // Outline and internal line edges, for distance tests.
    let mut lines = EdgeGrid::new(cell);
    for i in 0..n {
        lines.add(boundary[i], boundary[(i + 1) % n], MARGIN * h);
    }
    let lines_inside = InternalLines::new(boundary, constraints, &lines, h)?;
    let position = |v: u32| {
        let v = v as usize;
        if v < n {
            boundary[v]
        } else {
            lines_inside.points[v - n]
        }
    };
    for &[a, b] in &lines_inside.edges {
        lines.add(position(a), position(b), MARGIN * h);
    }
    let mut lattice = lattice(boundary, &lines, h);
    columns(boundary, &lines, folds, h, &mut lattice);
    if n + lines_inside.points.len() + lattice.len() > MAX_VERTICES {
        return Err(MeshError::TooLarge);
    }

    // The triangulation: outline points first (vertex handle i = outline point i), then the
    // internal line points, then the lattice.
    let mut vertices: Vec<Point2<f64>> = Vec::with_capacity(n + lattice.len());
    vertices.extend(boundary.iter().map(|&p| point2(p)));
    vertices.extend(lines_inside.points.iter().map(|&p| point2(p)));
    vertices.extend(lattice.iter().map(|&p| point2(p)));
    let total = vertices.len();
    let mut edges: Vec<[usize; 2]> = (0..n).map(|i| [i, (i + 1) % n]).collect();
    edges.extend(
        lines_inside
            .edges
            .iter()
            .map(|&[a, b]| [a as usize, b as usize]),
    );
    let mut conflicts = 0;
    let mut cdt = Cdt::try_bulk_load_cdt(vertices, edges, |_| conflicts += 1)
        .map_err(|error| MeshError::Input(format!("triangulation: {error:?}")))?;
    if conflicts > 0 {
        return Err(MeshError::InternalLineCrosses);
    }
    if cdt.num_vertices() != total {
        return Err(MeshError::InternalLineCrosses);
    }
    check_outline_edges(&cdt, n)?;

    check_line_edges(&cdt, &lines_inside.edges)?;

    // Refine, then split the edges that are still long (in the band between the outline and the
    // lattice, refinement keeps triangles with good angles and a small area but an edge up to
    // 1.7 h) and refine again. Each pass has a vertex budget, so this always ends.
    let budget = cdt.num_vertices() / 2 + 1000;
    for pass in 0..=SPLIT_PASSES {
        let parameters = RefinementParameters::<f64>::new()
            .with_angle_limit(AngleLimit::from_deg(ANGLE_LIMIT))
            .with_max_allowed_area(equilateral_area(MAX_AREA_EDGE * h))
            .with_min_required_area(equilateral_area(MIN_AREA_EDGE * h))
            .with_max_additional_vertices(budget)
            .keep_constraint_edges()
            .exclude_outer_faces(true);
        cdt.refine(parameters);
        if pass == SPLIT_PASSES || split_long_edges(&mut cdt, n, LONG_EDGE * h) == 0 {
            break;
        }
    }
    check_outline_edges(&cdt, n)?;
    check_line_edges(&cdt, &lines_inside.edges)?;
    if cdt.num_vertices() > MAX_VERTICES {
        return Err(MeshError::TooLarge);
    }

    Ok(assemble(&cdt, n, segment_starts, &lines_inside))
}

/// True if all the points are on one line.
fn is_flat(points: &[Point]) -> bool {
    let first = points[0];
    let far = points
        .iter()
        .copied()
        .max_by(|a, b| first.distance(*a).total_cmp(&first.distance(*b)))
        .unwrap_or(first);
    let length = first.distance(far);
    length == 0.0
        || points
            .iter()
            .all(|&p| orient(first, far, p).abs() <= 1e-9 * length * length)
}

fn point2(p: Point) -> Point2<f64> {
    // Spade refuses coordinates nearer to 0 than about 1e-142 (but not 0 itself).
    let flush = |v: f64| if v.abs() < 1e-100 { 0.0 } else { v };
    Point2::new(flush(p.x), flush(p.y))
}

/// Every outline edge must be one constraint edge of the triangulation (a vertex on the outline
/// would split it, and the boundary lists would be wrong).
fn check_outline_edges(cdt: &Cdt, n: usize) -> Result<(), MeshError> {
    for i in 0..n {
        let (a, b) = (
            FixedVertexHandle::from_index(i),
            FixedVertexHandle::from_index((i + 1) % n),
        );
        if !cdt.exists_constraint(a, b) {
            return Err(MeshError::InternalLineCrosses);
        }
    }
    Ok(())
}

/// Every internal line edge must be a constraint edge: a line through a vertex of another line
/// is split there by the triangulation, and its vertex list would be wrong.
fn check_line_edges(cdt: &Cdt, edges: &[[u32; 2]]) -> Result<(), MeshError> {
    for &[a, b] in edges {
        let (a, b) = (
            FixedVertexHandle::from_index(a as usize),
            FixedVertexHandle::from_index(b as usize),
        );
        if !cdt.exists_constraint(a, b) {
            return Err(MeshError::InternalLineCrosses);
        }
    }
    Ok(())
}

/// Adds a vertex at the middle of every edge inside the outline that is longer than `limit` and
/// is not a constraint edge. Returns the number of vertices added.
fn split_long_edges(cdt: &mut Cdt, n: usize, limit: f64) -> usize {
    let outside = outside_faces(cdt, n);
    let inside = |face: Option<usize>| face.is_some_and(|f| !outside[f]);
    let middles: Vec<Point2<f64>> = cdt
        .undirected_edges()
        .filter(|edge| !edge.is_constraint_edge())
        .filter_map(|edge| {
            let [a, b] = edge.positions();
            let directed = edge.as_directed();
            let long = (a.x - b.x).hypot(a.y - b.y) > limit;
            (long
                && inside(directed.face().as_inner().map(|f| f.fix().index()))
                && inside(directed.rev().face().as_inner().map(|f| f.fix().index())))
            .then(|| Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y)))
        })
        .collect();
    let mut added = 0;
    for middle in middles {
        if cdt.insert(middle).is_ok() {
            added += 1;
        }
    }
    added
}

/// The internal lines as triangulation input: their points (vertex `n + i`, or an outline vertex
/// where an end joins the outline) and their edges.
struct InternalLines {
    points: Vec<Point>,
    edges: Vec<[u32; 2]>,
    /// The vertices of each line, in order (outline vertex indices for joined ends).
    lists: Vec<Vec<u32>>,
}

impl InternalLines {
    fn new(
        boundary: &[Point],
        lines: &[Vec<Point>],
        outline: &EdgeGrid,
        h: f64,
    ) -> Result<Self, MeshError> {
        let n = boundary.len();
        let mut result = InternalLines {
            points: Vec::new(),
            edges: Vec::new(),
            lists: Vec::new(),
        };
        // Lines that cross get a point in common there.
        let lines = split_crossings(lines);
        // The same position in two lines is one vertex (lines that meet).
        let mut known: HashMap<(u64, u64), u32> = HashMap::new();
        for line in lines.iter() {
            let mut list: Vec<u32> = Vec::with_capacity(line.len());
            for (k, &point) in line.iter().enumerate() {
                if !point.is_finite() {
                    return Err(MeshError::Input(
                        "an internal line point is not a number".into(),
                    ));
                }
                let end = k == 0 || k + 1 == line.len();
                let near = outline.nearest(point).filter(|&(_, d)| d < SNAP * h);
                let vertex = match near {
                    Some((edge, _)) if end => {
                        // Join the nearer end of the nearest outline edge.
                        let (a, b) = outline.edge(edge);
                        let i = edge as usize;
                        if point.distance(a) <= point.distance(b) {
                            i as u32
                        } else {
                            ((i + 1) % n) as u32
                        }
                    }
                    Some(_) => continue,
                    None => {
                        if !contains(boundary, point) {
                            return Err(MeshError::InternalLineCrosses);
                        }
                        let key = (point.x.to_bits(), point.y.to_bits());
                        *known.entry(key).or_insert_with(|| {
                            result.points.push(point);
                            (n + result.points.len() - 1) as u32
                        })
                    }
                };
                if list.last() != Some(&vertex) {
                    list.push(vertex);
                }
            }
            for pair in list.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if (a as usize) < n && (b as usize) < n {
                    // Both ends on the outline: a line across the piece that is one outline
                    // edge, or crosses outside; the triangulation checks the rest.
                    if (a as usize + 1) % n == b as usize || (b as usize + 1) % n == a as usize {
                        continue;
                    }
                }
                result.edges.push([a, b]);
            }
            result.lists.push(list);
        }
        Ok(result)
    }
}

/// The lines with a point added to both where two of their segments cross, and to the one
/// where an end of the other lies on it. Lines that do neither come back as they are.
fn split_crossings(lines: &[Vec<Point>]) -> Cow<'_, [Vec<Point>]> {
    let segments: Vec<(usize, usize, Point, Point)> = (lines.iter().enumerate())
        .flat_map(|(i, line)| {
            line.windows(2)
                .enumerate()
                .map(move |(k, w)| (i, k, w[0], w[1]))
        })
        .collect();
    // (line, segment, place along the segment, point).
    let mut added: Vec<(usize, usize, f64, Point)> = Vec::new();
    for (n, &(i, k, a, b)) in segments.iter().enumerate() {
        for &(j, l, c, d) in &segments[n + 1..] {
            if a.x.max(b.x) < c.x.min(d.x) - ON_LINE
                || c.x.max(d.x) < a.x.min(b.x) - ON_LINE
                || a.y.max(b.y) < c.y.min(d.y) - ON_LINE
                || c.y.max(d.y) < a.y.min(b.y) - ON_LINE
            {
                continue;
            }
            let (s, t) = (orient(c, d, a), orient(c, d, b));
            let (u, v) = (orient(a, b, c), orient(a, b, d));
            if s * t < 0.0 && u * v < 0.0 {
                let (along, other) = (s / (s - t), u / (u - v));
                let point = a.lerp(b, along);
                added.push((i, k, along, point));
                added.push((j, l, other, point));
                continue;
            }
            // An end of one inside the other.
            for (end, line, segment, from, to) in [
                (a, j, l, c, d),
                (b, j, l, c, d),
                (c, i, k, a, b),
                (d, i, k, a, b),
            ] {
                let (x, y) = (to.x - from.x, to.y - from.y);
                let square = x * x + y * y;
                let along = ((end.x - from.x) * x + (end.y - from.y) * y) / square.max(1e-30);
                if along > 0.0
                    && along < 1.0
                    && end.distance(from.lerp(to, along)) <= ON_LINE
                    && end.distance(from) > ON_LINE
                    && end.distance(to) > ON_LINE
                {
                    added.push((line, segment, along, end));
                }
            }
        }
    }
    if added.is_empty() {
        return Cow::Borrowed(lines);
    }
    added.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2)));
    let mut out = lines.to_vec();
    // From the back, so that the earlier places keep their index.
    for &(line, segment, _, point) in added.iter().rev() {
        out[line].insert(segment + 1, point);
    }
    Cow::Owned(out)
}

/// True if `point` is inside the closed polygon (even-odd rule).
fn contains(polygon: &[Point], point: Point) -> bool {
    let n = polygon.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        if (a.y > point.y) != (b.y > point.y) {
            let x = a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if point.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// A number in [-1, 1) from a lattice position (splitmix64): the same position always moves the
/// same way.
fn jitter(i: i64, j: i64, axis: u64) -> f64 {
    let mut z = (i as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((j as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F))
        .wrapping_add(axis.wrapping_mul(0x1656_67B1_9E37_79F9));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

/// The lattice points inside the outline and at least `MARGIN · h` from every line in `lines`.
fn lattice(boundary: &[Point], lines: &EdgeGrid, h: f64) -> Vec<Point> {
    let n = boundary.len();
    let dy = h * 3f64.sqrt() / 2.0;
    let (min_y, max_y) = boundary
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p.y), hi.max(p.y))
        });
    let first_row = (min_y / dy).floor() as i64;
    let rows = ((max_y / dy).ceil() as i64 - first_row + 1).max(0) as usize;
    // Where each row line crosses the outline (half-open in y, so a vertex counts once).
    let mut crossings: Vec<Vec<f64>> = vec![Vec::new(); rows];
    for i in 0..n {
        let (a, b) = (boundary[i], boundary[(i + 1) % n]);
        if a.y == b.y {
            continue;
        }
        let (low, high) = if a.y < b.y { (a, b) } else { (b, a) };
        let from = (low.y / dy).ceil() as i64;
        let to = (high.y / dy).ceil() as i64 - 1;
        for j in from..=to {
            let y = j as f64 * dy;
            if y < low.y || y >= high.y {
                continue;
            }
            let x = low.x + (y - low.y) / (high.y - low.y) * (high.x - low.x);
            if let Some(row) = crossings.get_mut((j - first_row) as usize) {
                row.push(x);
            }
        }
    }
    let margin = MARGIN * h;
    let mut points = Vec::new();
    for (r, row) in crossings.iter_mut().enumerate() {
        row.sort_by(f64::total_cmp);
        let j = first_row + r as i64;
        let y = j as f64 * dy;
        let offset = if j.rem_euclid(2) == 1 { 0.5 * h } else { 0.0 };
        for span in row.chunks_exact(2) {
            let first = ((span[0] - offset) / h).ceil() as i64;
            let last = ((span[1] - offset) / h).floor() as i64;
            for i in first..=last {
                let point = Point::new(
                    i as f64 * h + offset + JITTER * h * jitter(i, j, 0),
                    y + JITTER * h * jitter(i, j, 1),
                );
                if !lines.any_within(point, margin) {
                    points.push(point);
                }
            }
        }
    }
    points
}

/// How far apart the columns of vertices between two pressed fold lines are, mm.
const COLUMN: f64 = 10.0;
/// Two fold lines farther apart than this have the plain lattice between them, mm.
const WIDEST_BAND: f64 = 150.0;

/// Between each two neighbouring pressed fold lines the lattice points give way to columns that
/// run with the lines, about [`COLUMN`] apart, a point every `h` down each (v2 ticket 24): a
/// mesh that goes across a fold of a few centimetres gives it teeth.
fn columns(
    boundary: &[Point],
    lines: &EdgeGrid,
    folds: &[[Point; 2]],
    h: f64,
    points: &mut Vec<Point>,
) {
    let Some(first) = folds.first() else {
        return;
    };
    // The frame of the first line: `v` along it, `u` across.
    let [dx, dy] = [first[1].x - first[0].x, first[1].y - first[0].y];
    let length = dx.hypot(dy);
    if length <= 0.0 {
        return;
    }
    let (dx, dy) = (dx / length, dy / length);
    let to_frame = |p: Point| (p.x * dy - p.y * dx, p.x * dx + p.y * dy);
    let from_frame = |u: f64, v: f64| Point::new(u * dy + v * dx, v * dy - u * dx);
    // Each line that runs about the same way: `u` at `v = 0`, its lean, and its ends in `v`.
    let mut across: Vec<(f64, f64, f64, f64)> = folds
        .iter()
        .filter_map(|&[a, b]| {
            let ((ua, va), (ub, vb)) = (to_frame(a), to_frame(b));
            let lean = (ub - ua) / (vb - va);
            (lean.abs() < 0.2).then_some((ua - lean * va, lean, va.min(vb), va.max(vb)))
        })
        .collect();
    let middle = |l: &(f64, f64, f64, f64)| l.0 + l.1 * 0.5 * (l.2 + l.3);
    across.sort_by(|a, b| middle(a).total_cmp(&middle(b)));
    let bands: Vec<_> = across
        .windows(2)
        .filter(|w| middle(&w[1]) - middle(&w[0]) <= WIDEST_BAND)
        .map(|w| (w[0], w[1]))
        .collect();
    points.retain(|&p| {
        let (u, v) = to_frame(p);
        !bands.iter().any(|(l, r)| {
            let (from, to) = (l.2.max(r.2), l.3.min(r.3));
            v >= from && v <= to && u > l.0 + l.1 * v && u < r.0 + r.1 * v
        })
    });
    for (l, r) in &bands {
        let count = ((middle(r) - middle(l)) / COLUMN).round().max(1.0) as u32;
        let (from, to) = (l.2.max(r.2), l.3.min(r.3));
        for k in 1..count {
            let offset = if k % 2 == 1 { 0.5 * h } else { 0.0 };
            let rows = (((from - offset) / h).ceil() as i64)..=(((to - offset) / h).floor() as i64);
            for row in rows {
                let v = row as f64 * h + offset;
                let (left, right) = (l.0 + l.1 * v, r.0 + r.1 * v);
                let point = from_frame(left + (right - left) * f64::from(k) / f64::from(count), v);
                // As far from the outline as a lattice point: nearer ones make slivers in the
                // band along a seam.
                if inside(boundary, point)
                    && distance(boundary, point) >= MARGIN * h
                    && !lines.any_within(point, 0.4 * COLUMN)
                {
                    points.push(point);
                }
            }
        }
    }
}

/// How far `p` is from the closed polygon's edges.
fn distance(polygon: &[Point], p: Point) -> f64 {
    let n = polygon.len();
    (0..n)
        .map(|i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % n]);
            let [ex, ey] = [b.x - a.x, b.y - a.y];
            let t = ((p.x - a.x) * ex + (p.y - a.y) * ey) / (ex * ex + ey * ey);
            let t = t.clamp(0.0, 1.0);
            p.distance(Point::new(a.x + t * ex, a.y + t * ey))
        })
        .fold(f64::INFINITY, f64::min)
}

/// True if `p` is inside the closed polygon (even-odd).
fn inside(polygon: &[Point], p: Point) -> bool {
    let n = polygon.len();
    (0..n)
        .filter(|&i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % n]);
            (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x)
        })
        .count()
        % 2
        == 1
}

/// The mesh: the triangles inside the outline, with the outline vertices first.
fn assemble(cdt: &Cdt, n: usize, segment_starts: Vec<u32>, lines: &InternalLines) -> Mesh {
    let inside = inside_faces(cdt, n);
    // Vertex handle index → mesh index: the outline keeps its indices, then the other vertices
    // that a triangle uses, in handle order.
    let mut used = vec![false; cdt.num_vertices()];
    for face in &inside {
        for v in face {
            used[*v] = true;
        }
    }
    used[..n].iter_mut().for_each(|u| *u = true);
    let mut index = vec![u32::MAX; cdt.num_vertices()];
    let mut positions = Vec::with_capacity(cdt.num_vertices());
    for (handle, vertex) in cdt.vertices().enumerate() {
        if used[handle] {
            index[handle] = positions.len() as u32;
            let p = vertex.position();
            positions.push(Point::new(p.x, p.y));
        }
    }
    // Spade's faces go counterclockwise in a y-up frame (clockwise on the screen): reverse them.
    let triangles = inside
        .iter()
        .map(|&[a, b, c]| [index[a], index[c], index[b]])
        .collect();
    let constraints = lines
        .lists
        .iter()
        .map(|list| list.iter().map(|&v| index[v as usize]).collect())
        .collect();
    Mesh::new(positions, triangles, n as u32, segment_starts, constraints)
}

/// The faces inside the outline, as vertex handle indices.
fn inside_faces(cdt: &Cdt, n: usize) -> Vec<[usize; 3]> {
    let outside = outside_faces(cdt, n);
    cdt.inner_faces()
        .filter(|face| !outside[face.fix().index()])
        .map(|face| face.vertices().map(|v| v.fix().index()))
        .collect()
}

/// For each face (by index), true if it is outside the outline. A flood fill from the faces on
/// the convex hull: it crosses every edge except outline edges, so internal lines (open or
/// closed) have cloth on both sides.
fn outside_faces(cdt: &Cdt, n: usize) -> Vec<bool> {
    let is_outline = |a: usize, b: usize| a < n && b < n && ((a + 1) % n == b || (b + 1) % n == a);
    let mut outside = vec![false; cdt.num_all_faces()];
    let mut queue = VecDeque::new();
    for edge in cdt.convex_hull() {
        let [a, b] = [edge.from().fix().index(), edge.to().fix().index()];
        if is_outline(a, b) {
            continue;
        }
        if let Some(face) = edge.rev().face().as_inner() {
            let i = face.fix().index();
            if !outside[i] {
                outside[i] = true;
                queue.push_back(face.fix());
            }
        }
    }
    while let Some(face) = queue.pop_front() {
        for edge in cdt.face(face).adjacent_edges() {
            let [a, b] = [edge.from().fix().index(), edge.to().fix().index()];
            if is_outline(a, b) {
                continue;
            }
            if let Some(next) = edge.rev().face().as_inner() {
                let i = next.fix().index();
                if !outside[i] {
                    outside[i] = true;
                    queue.push_back(next.fix());
                }
            }
        }
    }
    outside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jitter_is_stable_and_in_range() {
        for i in -50..50 {
            for j in -50..50 {
                let v = jitter(i, j, 0);
                assert!((-1.0..1.0).contains(&v));
                assert_eq!(v, jitter(i, j, 0));
            }
        }
        assert_ne!(jitter(3, 4, 0), jitter(3, 4, 1));
        assert_ne!(jitter(3, 4, 0), jitter(4, 3, 0));
    }

    #[test]
    fn contains_uses_the_even_odd_rule() {
        let square = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(0.0, 10.0),
        ];
        assert!(contains(&square, Point::new(5.0, 5.0)));
        assert!(!contains(&square, Point::new(15.0, 5.0)));
    }
}
