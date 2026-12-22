//! Editing the pattern while the cloth simulates (ticket 19): the state of the cloth moves to the
//! new meshes, so the simulation goes on from where the cloth is instead of from its first
//! position.
//!
//! - **State** ([`ClothState`]): the positions and velocities of the slots and the seam springs'
//!   stiffness now and last gap; the rest of a step's data (start point, inertia target) is made
//!   again by the next step. The app reads it from the GPU once (`GpuCloth::read_state`), builds
//!   the new [`ClothSetup`] from the new meshes and starts the new cloth from [`carry_state`].
//! - **Pieces whose mesh did not change** (same generation, same vertex count) keep the state of
//!   each vertex as it is: other pieces are not affected.
//! - **A re-meshed piece**: each new vertex is found in the old mesh by its pattern position (mm):
//!   in the old triangle that holds it, the barycentric weights of its corners; the new vertex
//!   gets the same weights of the old 3D positions and velocities. So the cloth keeps its 3D shape
//!   where the pattern did not change: the mesher's lattice is anchored at the pattern origin, so a
//!   small edit changes the mesh only near it, and an unchanged vertex lands on its old self. A new
//!   vertex outside the old outline (the edit moved the outline out) takes the nearest old
//!   triangle: its velocity is the nearest point's, its position the nearest triangle's map
//!   extended in the plane of that triangle (barycentric weights outside 0–1). Taking the nearest
//!   point alone would fold the new strip of cloth flat onto the old edge, and the membrane would
//!   throw it out again. A piece moved as a whole in 2D is found where it was, and a piece made at
//!   another size is found through its outline ([`Moved`]).
//! - **Body**: a mapped position nearer to the body than its contact distance (a triangle's
//!   corners are outside a convex body, its middle can be in) is pushed out
//!   ([`Body::push_out`](crate::Body::push_out)), as the first positions are. On another body
//!   (v2 ticket 04: a design's size sets the avatar's measurements) the kept vertices are pushed
//!   out of it too.
//! - **Seams** ([`crate::ClothSetup::sewn`] builds the springs again from the new meshes): a new
//!   spring whose gap did not open (at most [`SEAM_CLOSED`], or the gap of the old spring on the
//!   same vertex of an unchanged piece) takes that old spring's stiffness (or the full stiffness if
//!   there is none): the garment does not sag while seams ramp up again. A spring that the edit
//!   opened (a seam side made longer or shorter) starts soft and ramps up as in ticket 16 (see
//!   [`crate::sew`]): the seam closes again at about [`crate::sew::SEAM_SPEED`], without a jerk.
//! - A piece that is new in the cloth starts at its first position, still.

use std::collections::HashMap;

use glam::{DVec2, Vec3};
use toile_engine::PieceId;

use crate::energy::spring_gap;
use crate::setup::{ClothSetup, PieceSlots, Spring};
use crate::sew::SEAM_CLOSED;

/// The moving state of a cloth (slot order of its [`ClothSetup`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ClothState {
    /// Metres.
    pub positions: Vec<Vec3>,
    /// m/s.
    pub velocities: Vec<Vec3>,
    /// The seam springs with their stiffness now (`stiffness[0]`) and their gap after the last
    /// step (`stiffness[2]`).
    pub springs: Vec<Spring>,
}

impl ClothState {
    /// The state at the first positions of `setup`: still, the seams at their first stiffness.
    pub fn first(setup: &ClothSetup) -> Self {
        Self {
            positions: setup.positions.clone(),
            velocities: vec![Vec3::ZERO; setup.vertex_count()],
            springs: setup.springs.clone(),
        }
    }

    /// True if it is a state of `setup` (as many slots and springs).
    pub fn fits(&self, setup: &ClothSetup) -> bool {
        self.positions.len() == setup.vertex_count()
            && self.velocities.len() == setup.vertex_count()
            && self.springs.len() == setup.springs.len()
    }

    /// True if every number is finite.
    pub fn is_finite(&self) -> bool {
        self.positions.iter().all(|p| p.is_finite())
            && self.velocities.iter().all(|v| v.is_finite())
    }
}

/// How [`carry_state`] moved each piece.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Carried {
    /// Pieces whose mesh did not change: their state is kept vertex by vertex.
    pub kept: usize,
    /// Pieces whose mesh changed: their state is mapped through the pattern.
    pub mapped: usize,
    /// New vertices of mapped pieces outside the old outline.
    pub outside: usize,
    /// Pieces that were not in the old cloth: at their first position.
    pub fresh: usize,
}

/// Where the pattern of a piece went since the old cloth was built (mm, y down).
#[derive(Debug, Clone, PartialEq)]
pub enum Moved {
    /// The whole piece moved by this step.
    Step(DVec2),
    /// The piece was made at another size (v2 ticket 04): its outline points before and now, one
    /// for one. A point between them goes with the outline (mean value coordinates), so an edge is
    /// found on the same edge before: the drape grows or shrinks as a whole and its seams stay
    /// closed.
    Outline { old: Vec<DVec2>, new: Vec<DVec2> },
}

/// Two outline points moved by the same step if the steps differ by less than this (mm).
const SAME_STEP: f64 = 0.5;
/// [`Moved::Outline`] at most stretches or shortens an edge of the outline by this factor: a
/// drape squeezed or pulled more would burst.
const MOST_STRETCH: f64 = 1.3;

impl Moved {
    /// How a piece made again moved, from its outline points before and now in the same order (a
    /// design's remake: the same piece, new points). `None` if there are not as many.
    ///
    /// - The median of the points' steps (x and y apart) if half of the points or more made it (an
    ///   option changed one side: a longer sleeve keeps its cap where it was), or if an edge
    ///   changed its length too much for the outline.
    /// - Else (another size: each point moved by its own step) the outline.
    pub fn remade(old: &[DVec2], new: &[DVec2]) -> Option<Self> {
        if old.len() != new.len() || old.is_empty() {
            return None;
        }
        let median = |mut values: Vec<f64>| {
            values.sort_by(f64::total_cmp);
            let n = values.len();
            if n % 2 == 1 {
                values[n / 2]
            } else {
                (values[n / 2 - 1] + values[n / 2]) / 2.0
            }
        };
        let steps: Vec<DVec2> = old.iter().zip(new).map(|(a, b)| *b - *a).collect();
        let step = DVec2::new(
            median(steps.iter().map(|s| s.x).collect()),
            median(steps.iter().map(|s| s.y).collect()),
        );
        let same = steps
            .iter()
            .filter(|s| s.distance(step) < SAME_STEP)
            .count();
        let edge = |points: &[DVec2], i: usize| points[i].distance(points[(i + 1) % points.len()]);
        let stretched = (0..old.len()).any(|i| {
            let (a, b) = (edge(old, i), edge(new, i));
            a.max(b) > MOST_STRETCH * a.min(b)
        });
        Some(if same * 2 >= old.len() || stretched || old.len() < 3 {
            Self::Step(step)
        } else {
            Self::Outline {
                old: old.to_vec(),
                new: new.to_vec(),
            }
        })
    }

    /// Where the pattern point `at` of the new piece was in the old pattern.
    pub fn before(&self, at: DVec2) -> DVec2 {
        match self {
            Self::Step(step) => at - *step,
            Self::Outline { old, new } => with_outline(new, old, at),
        }
    }
}

/// The point that is to the polygon `to` as `at` is to the polygon `from` (as many corners): mean
/// value coordinates (Hormann and Floater 2006), linear along each edge.
fn with_outline(from: &[DVec2], to: &[DVec2], at: DVec2) -> DVec2 {
    let n = from.len();
    let to_corner: Vec<DVec2> = from.iter().map(|p| *p - at).collect();
    let far: Vec<f64> = to_corner.iter().map(|s| s.length()).collect();
    const ON: f64 = 1.0e-6;
    if let Some(i) = far.iter().position(|&r| r < ON) {
        return to[i];
    }
    // The tangent of half the angle that each edge has from `at`.
    let mut half = Vec::with_capacity(n);
    for i in 0..n {
        let j = (i + 1) % n;
        let cross = to_corner[i].perp_dot(to_corner[j]);
        let dot = to_corner[i].dot(to_corner[j]);
        if cross.abs() < ON * from[i].distance(from[j]) {
            if dot < 0.0 {
                // On the edge.
                return to[i].lerp(to[j], far[i] / (far[i] + far[j]));
            }
            half.push(0.0);
        } else {
            half.push((far[i] * far[j] - dot) / cross);
        }
    }
    let mut sum = DVec2::ZERO;
    let mut total = 0.0;
    for i in 0..n {
        let w = (half[(i + n - 1) % n] + half[i]) / far[i];
        // The displacement of the corner, not its place: exact for a piece that only moved.
        sum += (to[i] - from[i]) * w;
        total += w;
    }
    if total.abs() < 1.0e-12 {
        return at;
    }
    at + sum / total
}

/// The state of `new` that continues `state` (the state of `old`; see the module docs). `moved`:
/// where the pieces' patterns went since `old` was built (a piece not in the list stayed). If
/// `state` does not fit `old`, `new` starts at its first state.
pub fn carry_state(
    old: &ClothSetup,
    state: &ClothState,
    new: &ClothSetup,
    moved: &[(PieceId, Moved)],
) -> (ClothState, Carried) {
    let mut out = ClothState::first(new);
    let mut carried = Carried::default();
    if !state.fits(old) {
        carried.fresh = new.pieces.len();
        return (out, carried);
    }
    // Another body (v2 ticket 04: a design's size sets the avatar): the vertices of the pieces that
    // kept their mesh are pushed out of it too.
    let new_body = match (&old.body, &new.body) {
        (Some(a), Some(b)) => !std::sync::Arc::ptr_eq(a, b),
        (None, Some(_)) => true,
        _ => false,
    };
    // For the seams: which pieces kept their mesh, and where their vertices were.
    let mut kept_pieces: HashMap<PieceId, (usize, usize)> = HashMap::new();
    for (index, piece) in new.pieces.iter().enumerate() {
        let Some(old_index) = old.pieces.iter().position(|p| p.piece == piece.piece) else {
            carried.fresh += 1;
            continue;
        };
        let before = &old.pieces[old_index];
        if before.generation == piece.generation && before.slots.len() == piece.slots.len() {
            for (&to, &from) in piece.slots.iter().zip(&before.slots) {
                let mut position = state.positions[from as usize];
                if let (Some(body), true) = (&new.body, new_body) {
                    position = body.push_out(position, new.contacts[to as usize].distance);
                }
                out.positions[to as usize] = position;
                out.velocities[to as usize] = state.velocities[from as usize];
            }
            kept_pieces.insert(piece.piece, (old_index, index));
            carried.kept += 1;
            continue;
        }
        let went = moved
            .iter()
            .find(|(id, _)| *id == piece.piece)
            .map_or(&Moved::Step(DVec2::ZERO), |(_, m)| m);
        let Some(locator) = Locator::new(old, before) else {
            carried.fresh += 1;
            continue;
        };
        // The new piece's own triangles, for its vertices far outside the old outline.
        let mut new_locator: Option<Option<Locator<'_>>> = None;
        carried.mapped += 1;
        for &slot in &piece.slots {
            let [x, y] = new.pattern[slot as usize];
            let q = went.before(DVec2::new(f64::from(x), f64::from(y)));
            let Some(found) = locator.locate(q) else {
                continue;
            };
            if found.outside {
                carried.outside += 1;
            }
            let mix_old = |values: &[Vec3], weights: [f64; 3]| mix(values, found.corners, weights);
            let slot = slot as usize;
            let mut position = mix_old(&state.positions, found.extended);
            if let (true, Moved::Step(step)) = (found.outside, went) {
                // Far outside the old outline the old triangle's plane goes astray (a sleeve made
                // 40 cm longer would go on as a cone from its hem): the new cloth there follows
                // the shape of its first position from the nearest old point instead.
                let edge = locator.at(found);
                let far = (q - edge).length();
                if far > FOLLOW_FROM {
                    let shape = new_locator
                        .get_or_insert_with(|| Locator::new(new, piece))
                        .as_ref()
                        .and_then(|at| {
                            let there = at.locate(edge + *step)?;
                            let first = mix(&new.positions, there.corners, there.extended);
                            Some(new.positions[slot] - first)
                        });
                    if let Some(shape) = shape {
                        let follow = mix_old(&state.positions, found.nearest) + shape;
                        let w = ((far - FOLLOW_FROM) / (FOLLOW_FULL - FOLLOW_FROM)).min(1.0) as f32;
                        position = position.lerp(follow, w);
                    }
                }
            }
            if let Some(body) = &new.body {
                position = body.push_out(position, new.contacts[slot].distance);
            }
            out.positions[slot] = position;
            out.velocities[slot] = mix_old(&state.velocities, found.nearest);
        }
    }
    for (slot, &pinned) in new.pinned.iter().enumerate() {
        if pinned {
            out.velocities[slot] = Vec3::ZERO;
        }
    }
    out.springs = carry_springs(old, state, new, &out.positions, &kept_pieces);
    (out, carried)
}

/// A design made again goes on from its drape only if no seam opens by more than this (m) where the
/// drape goes on ([`opens_seams`]).
pub const MOST_OPEN: f32 = 0.03;

/// True if the state that [`carry_state`] made for `new` has a seam open by [`MOST_OPEN`] more than
/// the widest seam of the old cloth: the garment changed too much, and it settles sooner and
/// better from its first position (long sleeves carried from the drape of short ones never closed
/// their underarms). For a design made again; an edit of the pattern always goes on.
pub fn opens_seams(
    old: &ClothSetup,
    state: &ClothState,
    new: &ClothSetup,
    carried: &ClothState,
) -> bool {
    let widest = |setup: &ClothSetup, state: &ClothState| {
        crate::sew::seam_gaps(setup, &state.positions).fold(0.0, f32::max)
    };
    widest(new, carried) > widest(old, state) + MOST_OPEN
}

/// Beyond this distance (mm in the pattern) from the old outline, a new vertex starts to follow the
/// shape of its first position from the nearest old point instead of the plane of the nearest old
/// triangle; from [`FOLLOW_FULL`] on it follows it alone (v2 ticket 04: a sleeve made longer).
pub const FOLLOW_FROM: f64 = 20.0;
/// See [`FOLLOW_FROM`].
pub const FOLLOW_FULL: f64 = 60.0;

/// The values of the slots `corners`, mixed by `weights`.
fn mix(values: &[Vec3], corners: [u32; 3], weights: [f64; 3]) -> Vec3 {
    let mut sum = glam::DVec3::ZERO;
    for (corner, w) in corners.iter().zip(weights) {
        sum += values[*corner as usize].as_dvec3() * w;
    }
    sum.as_vec3()
}

/// The new springs with the stiffness they start with (see the module docs).
fn carry_springs(
    old: &ClothSetup,
    state: &ClothState,
    new: &ClothSetup,
    positions: &[Vec3],
    kept: &HashMap<PieceId, (usize, usize)>,
) -> Vec<Spring> {
    // A corner of a spring on a piece that kept its mesh: (corner, piece, mesh vertex), the same
    // in the old and the new cloth.
    let owners = |setup: &ClothSetup, side: usize| -> HashMap<u32, (PieceId, u32)> {
        let mut map = HashMap::new();
        for (old_index, new_index) in kept.values() {
            let piece = &setup.pieces[if side == 0 { *old_index } else { *new_index }];
            for (vertex, &slot) in piece.slots.iter().enumerate() {
                map.insert(slot, (piece.piece, vertex as u32));
            }
        }
        map
    };
    let old_owner = owners(old, 0);
    let new_owner = owners(new, 1);
    let mut old_springs: HashMap<(usize, PieceId, u32), usize> = HashMap::new();
    for (index, spring) in state.springs.iter().enumerate() {
        for (corner, slot) in spring.slots().iter().enumerate() {
            if let Some(&(piece, vertex)) = old_owner.get(slot) {
                old_springs.entry((corner, piece, vertex)).or_insert(index);
            }
        }
    }
    new.springs
        .iter()
        .map(|spring| {
            let gap = spring_gap(spring, [0, 1, 2].map(|c| positions[spring.v[c] as usize]));
            let gap = gap.length();
            let before = spring
                .slots()
                .iter()
                .enumerate()
                .find_map(|(corner, slot)| {
                    let &(piece, vertex) = new_owner.get(slot)?;
                    old_springs
                        .get(&(corner, piece, vertex))
                        .map(|&i| state.springs[i])
                });
            let closed = before.map_or(SEAM_CLOSED, |b| b.stiffness[2].max(SEAM_CLOSED));
            let mut out = *spring;
            if gap <= closed * 1.01 {
                out.stiffness[0] = before.map_or(spring.stiffness[1], |b| {
                    b.stiffness[0].clamp(spring.stiffness[0], spring.stiffness[1])
                });
            }
            out.stiffness[2] = gap;
            out
        })
        .collect()
}

/// Where a pattern point is in an old mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Found {
    /// The old triangle's slots.
    corners: [u32; 3],
    /// The point's barycentric weights in the triangle (outside 0–1 if the point is outside it).
    extended: [f64; 3],
    /// The weights of the nearest point of the triangle (the same if the point is inside).
    nearest: [f64; 3],
    /// The point is outside the old mesh.
    outside: bool,
}

/// The triangles of one piece of an old cloth in its pattern plane (mm), on a grid.
struct Locator<'a> {
    triangles: Vec<[u32; 3]>,
    pattern: &'a [[f32; 2]],
    origin: DVec2,
    cell: f64,
    size: [i64; 2],
    /// `cells + 1` offsets into `items`, then the triangles of each cell.
    starts: Vec<u32>,
    items: Vec<u32>,
}

impl<'a> Locator<'a> {
    fn new(setup: &'a ClothSetup, piece: &PieceSlots) -> Option<Self> {
        let triangles: Vec<[u32; 3]> = setup
            .triangles
            .get(piece.triangles.start as usize..piece.triangles.end as usize)?
            .iter()
            .map(|t| [t.v[0], t.v[1], t.v[2]])
            .collect();
        if triangles.is_empty() {
            return None;
        }
        let pattern = &setup.pattern[..];
        let point = |slot: u32| {
            let [x, y] = pattern[slot as usize];
            DVec2::new(f64::from(x), f64::from(y))
        };
        let (mut low, mut high) = (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN));
        let mut area = 0.0;
        for t in &triangles {
            let [a, b, c] = t.map(point);
            low = low.min(a).min(b).min(c);
            high = high.max(a).max(b).max(c);
            area += 0.5 * (b - a).perp_dot(c - a).abs();
        }
        let extent = (high - low).max(DVec2::splat(1.0e-6));
        // About one triangle edge per cell, and at most a few cells per triangle.
        let mut cell = (2.0 * area / triangles.len() as f64).sqrt().max(1.0e-6);
        let most = 4.0 * triangles.len() as f64 + 16.0;
        if (extent.x / cell).ceil() * (extent.y / cell).ceil() > most {
            cell = (extent.x * extent.y / most).sqrt();
        }
        let size = [
            ((extent.x / cell).ceil() as i64).max(1),
            ((extent.y / cell).ceil() as i64).max(1),
        ];
        let mut lists: Vec<Vec<u32>> = vec![Vec::new(); (size[0] * size[1]) as usize];
        let cell_of = |p: DVec2| {
            [
                (((p.x - low.x) / cell).floor() as i64).clamp(0, size[0] - 1),
                (((p.y - low.y) / cell).floor() as i64).clamp(0, size[1] - 1),
            ]
        };
        for (index, t) in triangles.iter().enumerate() {
            let [a, b, c] = t.map(point);
            let [x0, y0] = cell_of(a.min(b).min(c));
            let [x1, y1] = cell_of(a.max(b).max(c));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    lists[(y * size[0] + x) as usize].push(index as u32);
                }
            }
        }
        let mut starts = Vec::with_capacity(lists.len() + 1);
        let mut items = Vec::new();
        for list in &lists {
            starts.push(items.len() as u32);
            items.extend_from_slice(list);
        }
        starts.push(items.len() as u32);
        Some(Self {
            triangles,
            pattern,
            origin: low,
            cell,
            size,
            starts,
            items,
        })
    }

    /// The pattern point nearest to the located point in its triangle (`found.nearest`).
    fn at(&self, found: Found) -> DVec2 {
        let mut sum = DVec2::ZERO;
        for (corner, w) in found.corners.iter().zip(found.nearest) {
            sum += self.point(*corner) * w;
        }
        sum
    }

    fn point(&self, slot: u32) -> DVec2 {
        let [x, y] = self.pattern[slot as usize];
        DVec2::new(f64::from(x), f64::from(y))
    }

    fn cell(&self, x: i64, y: i64) -> &[u32] {
        if x < 0 || y < 0 || x >= self.size[0] || y >= self.size[1] {
            return &[];
        }
        let i = (y * self.size[0] + x) as usize;
        &self.items[self.starts[i] as usize..self.starts[i + 1] as usize]
    }

    /// The old triangle at `q` (or the nearest one) and the weights of `q` in it.
    fn locate(&self, q: DVec2) -> Option<Found> {
        let cx = ((q.x - self.origin.x) / self.cell).floor() as i64;
        let cy = ((q.y - self.origin.y) / self.cell).floor() as i64;
        // Inside a triangle of its cell: done (most points).
        let mut best: Option<(f64, Found)> = None;
        for &t in self.cell(cx, cy) {
            let (distance, found) = self.weigh(t, q);
            if distance == 0.0 {
                return Some(found);
            }
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, found));
            }
        }
        // Outside: the nearest triangle, ring by ring of cells around q's cell. A triangle in
        // ring r + 1 or farther is more than r cells from q.
        let far = [cx, self.size[0] - 1 - cx, cy, self.size[1] - 1 - cy]
            .into_iter()
            .map(i64::abs)
            .max()
            .unwrap_or(0)
            + 1;
        for ring in 1..=far {
            if best.is_some_and(|(d, _)| d <= (ring - 1) as f64 * self.cell) {
                break;
            }
            for (x, y) in ring_cells(cx, cy, ring) {
                for &t in self.cell(x, y) {
                    let (distance, found) = self.weigh(t, q);
                    if distance == 0.0 {
                        return Some(found);
                    }
                    if best.is_none_or(|(d, _)| distance < d) {
                        best = Some((distance, found));
                    }
                }
            }
        }
        best.map(|(_, found)| Found {
            outside: true,
            ..found
        })
    }

    /// The distance from `q` to triangle `t` (0 inside), and the weights.
    fn weigh(&self, t: u32, q: DVec2) -> (f64, Found) {
        let corners = self.triangles[t as usize];
        let [a, b, c] = corners.map(|s| self.point(s));
        let (e1, e2) = (b - a, c - a);
        let det = e1.perp_dot(e2);
        let extended = if det.abs() > 1.0e-12 {
            let u = (q - a).perp_dot(e2) / det;
            let v = e1.perp_dot(q - a) / det;
            [1.0 - u - v, u, v]
        } else {
            [f64::NAN; 3]
        };
        // f32 pattern positions: a point on an old edge can be a little outside.
        const INSIDE: f64 = -1.0e-6;
        if extended.iter().all(|&w| w >= INSIDE) {
            let found = Found {
                corners,
                extended,
                nearest: extended,
                outside: false,
            };
            return (0.0, found);
        }
        // The nearest point is on an edge.
        let mut best = (f64::MAX, [0.0; 3]);
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            let (p, r) = ([a, b, c][i], [a, b, c][j]);
            let edge = r - p;
            let length = edge.length_squared();
            let s = if length > 0.0 {
                ((q - p).dot(edge) / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let distance = q.distance(p + edge * s);
            if distance < best.0 {
                let mut weights = [0.0; 3];
                weights[i] = 1.0 - s;
                weights[j] = s;
                best = (distance, weights);
            }
        }
        let (distance, nearest) = best;
        let found = Found {
            corners,
            // A flat triangle has no plane to extend: its nearest point.
            extended: if extended[0].is_finite() {
                extended
            } else {
                nearest
            },
            nearest,
            outside: false,
        };
        (distance.max(f64::MIN_POSITIVE), found)
    }
}

/// The cells at Chebyshev distance `ring` from cell (x, y).
fn ring_cells(x: i64, y: i64, ring: i64) -> impl Iterator<Item = (i64, i64)> {
    (-ring..=ring).flat_map(move |d| {
        let top_bottom = [(x + d, y - ring), (x + d, y + ring)];
        let sides = if d.abs() < ring {
            vec![(x - ring, y + d), (x + ring, y + d)]
        } else {
            Vec::new()
        };
        top_bottom.into_iter().chain(sides)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(list: &[(f64, f64)]) -> Vec<DVec2> {
        list.iter().map(|&(x, y)| DVec2::new(x, y)).collect()
    }

    /// A sleeve: the top, the cap's ends, the hem's ends.
    fn sleeve() -> Vec<DVec2> {
        points(&[
            (0.0, 0.0),
            (180.0, 120.0),
            (160.0, 180.0),
            (-160.0, 180.0),
            (-180.0, 120.0),
        ])
    }

    #[test]
    fn a_longer_sleeve_stays_at_its_cap() {
        let long = points(&[
            (40.0, 5.0),
            (220.0, 125.0),
            (160.0, 585.0),
            (-80.0, 585.0),
            (-140.0, 125.0),
        ]);
        let moved = Moved::remade(&sleeve(), &long).unwrap();
        assert_eq!(moved, Moved::Step(DVec2::new(40.0, 5.0)));
        assert_eq!(moved.before(long[1]), sleeve()[1]);
        // Not as many points: nothing to go by.
        assert_eq!(Moved::remade(&sleeve(), &long[..4]), None);
    }

    #[test]
    fn at_another_size_each_edge_is_found_on_the_same_edge_before() {
        // Wider about a middle that the layout moved 40 mm right.
        let wider = points(&[
            (40.0, 0.0),
            (230.0, 125.0),
            (211.0, 186.0),
            (-131.0, 186.0),
            (-150.0, 125.0),
        ]);
        let moved = Moved::remade(&sleeve(), &wider).unwrap();
        assert!(matches!(moved, Moved::Outline { .. }));
        let old = sleeve();
        for i in 0..5 {
            let j = (i + 1) % 5;
            assert!(moved.before(wider[i]).distance(old[i]) < 1.0e-9);
            for t in [0.1, 0.5, 0.8] {
                let was = moved.before(wider[i].lerp(wider[j], t));
                assert!(was.distance(old[i].lerp(old[j], t)) < 1.0e-6, "{i} {t}");
            }
        }
        // Inside, and near an edge, it goes with the outline without a jump.
        let near = moved.before(wider[2].lerp(wider[3], 0.3) - DVec2::new(0.0, 1.0e-4));
        assert!(near.distance(old[2].lerp(old[3], 0.3)) < 1.0e-2);
        assert!(
            moved
                .before(DVec2::new(40.0, 100.0))
                .distance(DVec2::new(0.0, 97.0))
                < 3.0
        );
    }

    #[test]
    fn a_piece_that_only_moved_is_found_exactly_through_its_outline() {
        let step = DVec2::new(12.0, -7.0);
        let new: Vec<DVec2> = sleeve().iter().map(|p| *p + step).collect();
        let at = DVec2::new(30.0, 90.0);
        assert!(with_outline(&new, &sleeve(), at).distance(at - step) < 1.0e-9);
    }

    #[test]
    fn the_rings_of_cells_have_every_cell_once() {
        for ring in 1..4 {
            let mut cells: Vec<(i64, i64)> = ring_cells(5, 7, ring).collect();
            cells.sort_unstable();
            let before = cells.len();
            cells.dedup();
            assert_eq!(cells.len(), before);
            assert_eq!(cells.len() as i64, 8 * ring);
            assert!(
                cells
                    .iter()
                    .all(|&(x, y)| (x - 5).abs().max((y - 7).abs()) == ring)
            );
        }
    }
}
