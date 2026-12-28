//! The cloth collides with itself and with the other pieces (ticket 46), in both solvers: the CPU
//! reference here and in `cpu.rs`, the GPU in `solver.wgsl` (`patch_bounds`, `patch_pairs`,
//! `find_contacts`, `snapshot` and the contact part of `solve`), the same operations in the same
//! order.
//!
//! **Contacts.** A contact is one of the two kinds of the VBD paper (Chen et al. 2024):
//! vertex–triangle (a vertex and the nearest point of a triangle: its face, an edge or a corner)
//! and edge–edge (two edges whose nearest points are inside both). Each is four slots with
//! weights, so that the gap `g = Σ wⱼ xⱼ` is the vector between the two nearest points (VF: `1`
//! and the triangle's barycentric weights with a minus; EE: `1 − s, s, −(1 − t), −t`), and a unit
//! normal `n`. The weights and the normal are taken when the contact is found, at the start of
//! the frame, and stay for its steps: the distance `d = n · g` is then linear in the positions,
//! and the energy `½ k (r − d)²` for `d < r` (the paper's quadratic penalty) has the exact block
//! `k wᵢ² n nᵀ`, positive semi-definite, as a seam spring has. The paper measures the distance
//! again at each iteration, `|x − p(x)|`: in a frame of 16.7 ms the nearest points and the normal
//! of a contact move little (its slots are within twice the contact distance), and a fixed side
//! cannot flip when a vertex passes through the plane (the unsigned distance would push it on
//! through, the paper needs its CCD pass to stop that). `r`
//! is the contact distance: [`CLOTH_GAP`] and half of each fabric's thickness. Friction is the
//! body's (IPC's lagged Coulomb friction) on the gap's motion along the surface over the step.
//! Like the body's contact, the energy check of ticket 42 does not count it: the cloth does not
//! bounce.
//!
//! **Sides.** A face contact takes the side the vertex is on when it is found (a fold stays on
//! the side it is on). Between pieces of two layers (ticket 46, [`crate::PieceSlots::layer`]) the
//! side is the layer's: the higher piece stays outside the lower one, on the side away from the
//! body (the body's normal at the vertex says which side that is), so a piece of a higher layer
//! that is found inside a lower one within the contact's reach is pushed out through it. An edge
//! or corner contact and an edge–edge contact take the side the slots are on.
//!
//! **Which pairs.** Not two places that are near in the cloth itself: the two nearest points of
//! a contact are neighbours if they are of one piece and their rest distance (in the pattern) is
//! at most the contact's reach plus the rest slack, [`REST_SLACK`] of the piece's mean edge (about
//! 15 mm at 20 mm: a sheet bends over its triangles, it does not fold onto them), or if they are
//! near the same place of the same seam: for a seam near both, their rest distances to it and the
//! distance between their places along it add up to at most the reach plus the seam slack,
//! [`SEAM_SLACK`] of the two pieces' mean edge (the cloth across a seam, which has no bending,
//! also while the seam is open). The slacks follow the mesh, from 5 to 100 mm. Each slot
//! has its [`NEAR_SEAMS`] nearest seams ([`Collision::seams`]); a point inside a triangle or on an
//! edge has the weighted distances and places of its corners, for a seam near each of them. A
//! contact counts no pair of neighbours. So a fold of a piece onto itself collides once its two
//! sides are farther apart than that in the pattern, the edges of a seam do not push apart, a
//! facing sewn to a neckline lies on the front from about 12 mm below the seam, and two pieces
//! that lie on each other near two other seams (two trouser legs at their inseams, a sleeve's
//! underarm on a side seam) collide.
//!
//! **Broad phase** (the same on the GPU and the CPU, without atomics, so that both find the same
//! contacts in the same order): the slots of each piece are cut into patches by a grid in the
//! pattern (about [`PATCH_SLOTS`] slots each, at most [`MAX_PATCHES`]); a triangle belongs to the
//! patch of its first corner. Once a frame, before its steps, each patch gets the box and the
//! cone of the normals of its region (the triangles with a corner in it), the mean velocity of
//! its slots and their spread about it, and each triangle its box (`patch_bounds`); then the
//! patches it may touch (`patch_pairs`): their boxes are within the reach plus the most the two
//! can close on each other in the frame ([`PatchBounds::closing`]), and, for itself and its
//! neighbours in the pattern (not across a seam), the normals of the two turn by more than
//! `acos(reach / (reach + slack))` (after Volino and Magnenat-Thalmann 1994: a surface whose
//! normals turn less cannot fold onto itself; two of its points farther apart than the reach plus
//! the rest slack in the pattern stay farther apart than the reach: [`smooth`]).
//! Then each slot finds its own contacts (`find_contacts`, gather: one thread writes one list;
//! the GPU takes the slots in patch order, so that the threads of a group look at the same
//! patches): its triangles and edges (its ring, at most [`RING`]) against the slots, triangles and
//! edges of its patch's candidates, as the vertex of a vertex–triangle contact, as a corner of
//! the triangle of one, and as an end of an edge–edge contact, the [`MAX_CONTACTS`] nearest within
//! the reach plus the closing. The same contact is found by each of its slots, with the same
//! numbers. The distance of each list's first contact is measured again at the end of each step:
//! the next step's start uses it.
//!
//! **In the solve** each slot adds its list after its elements and before the body. The other
//! slots of a contact are read as the iteration has them, except those of the slot's own colour
//! (they move in the same dispatch): those come from the snapshot of the positions at the start of
//! the iteration (`snapshot`), which is what they were before the dispatch. So the GPU reads no
//! position that another thread of the dispatch writes.

// `!(a < b)` is meant: a NaN fails the test, as in the shader (`solver.wgsl` writes the same).
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use crate::body::FAR;
use crate::setup::{ClothSetup, Contact, KIND_TRIANGLE, SeamSide, Triangle, split_entry};

/// The gap between two layers of a fabric of no thickness, metres: 1 mm on each side. A slot's
/// [`Contact::radius`] is half of it and half of its fabric's thickness, and a contact's distance
/// is the sum of the radii of its two sides. Less, and the flat triangles of two layers on a
/// curved body (a 20 mm edge on an arm of 26 mm bulges 1.9 mm) show through each other.
pub const CLOTH_GAP: f32 = 0.002;
/// A contact is found when its gap is less than this many times its contact distance (where a
/// frame starts), plus the most its two sides can close on each other in the frame.
pub const REACH: f32 = 2.0;
/// Two points of one piece are neighbours (no contact) while their rest distance is at most
/// their contact's reach plus this share of the piece's mean edge (the rest slack: 10 mm at
/// 20 mm; see the module docs).
pub const REST_SLACK: f32 = 0.5;
/// Two points near the same place of a seam are neighbours while their rest distances to it and
/// the distance between their places along it add up to at most their contact's reach plus this
/// share of the mean edge of their two pieces (the seam slack: 20 mm at 20 mm, about 12 mm on
/// each side of the seam line, where the two layers are joined).
pub const SEAM_SLACK: f32 = 1.0;
/// The contacts of one slot (the nearest). Where two layers lie on each other a slot has many
/// more edge–edge contacts than it keeps: with 8, its list was full, another slot of the same
/// contact kept it and this one did not, the force was one-sided and the cloth jumped (v2 ticket
/// 41).
pub const MAX_CONTACTS: usize = 16;
/// The share of the fabric's stiffness that an edge–edge contact pushes with (v2 ticket 41): where
/// layers lie flat, their edge crossings hold the same gap that the vertex–triangle contacts hold,
/// many times over. Each counted whole, they pushed a seam open.
pub const EDGE_SHARE: f32 = 0.25;
/// The patches that one patch may touch.
pub const MAX_CANDIDATES: usize = 28;
/// The most patches of a cloth: a patch looks at every other one in each frame.
pub const MAX_PATCHES: usize = 256;
/// The slots of a patch (about).
pub const PATCH_SLOTS: usize = 20;
/// The seams of a slot that its contacts look at ([`Collision::seams`]): where seams meet, a slot
/// is near more than one.
pub const NEAR_SEAMS: usize = 4;
/// No seam (an empty place in [`Collision::seams`]).
pub const NO_SEAM: u32 = u32::MAX;
/// A contact's surface lies on the body where its normal is within 60° (cos 60°) of the body's
/// (the side of two layers, [`Scene::layer_side`]).
pub const ON_BODY: f32 = 0.5;
/// Two edges at less than about 6° (sin² 0.01) are left to the vertex–triangle contacts.
pub const PARALLEL: f32 = 0.01;
/// An edge–edge contact's nearest points are at least this share of their edges from the ends:
/// nearer an end, it is the vertex–triangle contact of that end (with the edge's triangles), and
/// two edges that meet near their ends (a vertex over a vertex) would count it twice.
pub const EDGE_END: f32 = 0.05;
/// A contact's vertex nearer than this to the edge or corner of the triangle (metres, squared):
/// no direction.
pub const TINY: f32 = 1.0e-12;
/// The parts of [`Collision::words`].
pub const SHAPE_PARTS: usize = 10;
/// The `vec4`s of a slot's list in the GPU buffer: the count, then 3 per contact.
pub const LIST: usize = 1 + 3 * MAX_CONTACTS;
/// The `vec4`s of a patch's candidates: the count, then 4 per `vec4`.
pub const CANDIDATES: usize = 1 + MAX_CANDIDATES / 4;
/// The `vec4`s of a patch's bounds: the box's corners (with the spread), the cone, the velocity.
pub const BOUNDS: usize = 4;
/// The triangles (and the edges) of a slot that its search takes: a mesher's vertex has at most
/// about 8.
pub const RING: usize = 12;

/// A slot's place in its triangle's ownership bits ([`Collision::flags`]): bit k says that the
/// triangle owns its edge k (from corner k to corner k + 1), bit 3 + k its corner k. The owner of
/// an edge or a corner is the first triangle that has it, so that a vertex near an edge or a
/// corner counts it once.
pub const CORNER_BITS: u32 = 3;

/// The data of the broad phase that does not change while the cloth runs, made from the setup
/// where its solver starts (`CpuSolver::new`, `GpuCloth::new`) if [`ClothSetup::collide`]. On the
/// GPU it is one `u32` buffer ([`Collision::words`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Collision {
    /// Per slot: where it lies ([`ClothSetup::lies`], mm, f32 bits); its piece (bits 0–11), layer (12–15),
    /// whether it is pinned (16) and its patch (17–31); its piece's mean edge (m, f32 bits: the
    /// mean length of its triangles' edges in the pattern).
    pub slots: Vec<[u32; 4]>,
    /// Per slot, its [`NEAR_SEAMS`] nearest seams (with a side on its piece), the nearest first:
    /// the seam ([`NO_SEAM`] for none), the rest distance to the nearest point of its side (m,
    /// f32 bits) and that point's position along the seam ([`SeamSide::along`], m, f32 bits).
    pub seams: Vec<[[u32; 3]; NEAR_SEAMS]>,
    /// Per triangle: the edges and corners it owns (see [`CORNER_BITS`]).
    pub flags: Vec<u32>,
    /// Per patch: its slots, its triangles (those whose first corner is its) and its region (the
    /// triangles with a corner among its slots: its box and its cone), ranges in
    /// [`Collision::patch_slots`], [`Collision::patch_triangles`] and [`Collision::patch_regions`].
    pub patches: Vec<[u32; 6]>,
    pub patch_slots: Vec<u32>,
    pub patch_triangles: Vec<u32>,
    pub patch_regions: Vec<u32>,
    /// The patches that are neighbours in the pattern (of one piece): a bit per pair, a row
    /// of [`Collision::row`] words per patch.
    pub links: Vec<u32>,
    /// The largest reach of a contact, metres ([`REACH`] times the largest contact distance).
    pub reach: f32,
    /// The pairs of the staged drape (v2 ticket 47, [`crate::stage`]): the lower piece in the
    /// upper 16 bits, the upper one in the lower 16.
    pub stage_pairs: Vec<u32>,
    /// Its points: the slot, the three slots of the lower triangle, the weights of the second and
    /// third corner, the lift along its normal (m), all f32 as bits, and 0.
    pub stage_points: Vec<[u32; 8]>,
}

impl Collision {
    /// The broad phase's data of `setup` (its pieces, their layers, the seams). `None` for a
    /// setup without pieces.
    pub fn new(setup: &ClothSetup) -> Option<Collision> {
        let count = setup.vertex_count();
        if setup.pieces.is_empty() || count == 0 {
            return None;
        }
        if setup.pieces.len() > MAX_PIECES {
            return None;
        }
        let piece_of = piece_of_slots(setup);
        let seams = near_seams(setup, &piece_of);
        let edges = mean_edges(setup);
        let mut slots = vec![[0u32; 4]; count];
        for (index, piece) in setup.pieces.iter().enumerate() {
            let info = index as u32 | (piece.layer.min(toile_engine::MAX_LAYER) << 12);
            let edge = edges[index].to_bits();
            for &slot in &piece.slots {
                let [x, y] = setup.lies[slot as usize];
                let pinned = if setup.pinned[slot as usize] {
                    1 << 16
                } else {
                    0
                };
                slots[slot as usize] = [x.to_bits(), y.to_bits(), info | pinned, edge];
            }
        }
        let flags = ownership(&setup.triangles, count);
        // Patches: a grid in the pattern of each piece, larger cells until there are few enough.
        let mut target = PATCH_SLOTS.max(count.div_ceil(MAX_PATCHES)) as f64;
        let mut lists = patches(setup, target);
        while lists.len() > MAX_PATCHES {
            target *= 1.25;
            lists = patches(setup, target);
        }
        let mut patches = Vec::with_capacity(lists.len());
        let mut patch_slots = Vec::with_capacity(count);
        let mut patch_triangles = Vec::with_capacity(setup.triangles.len());
        for (p, (list, _)) in lists.iter().enumerate() {
            for &slot in list {
                slots[slot as usize][2] |= (p as u32) << 17;
            }
        }
        let mut regions: Vec<Vec<u32>> = vec![Vec::new(); lists.len()];
        for (t, triangle) in setup.triangles.iter().enumerate() {
            for k in 0..3 {
                let p = (slots[triangle.v[k] as usize][2] >> 17) as usize;
                if regions[p].last() != Some(&(t as u32)) {
                    regions[p].push(t as u32);
                }
            }
        }
        let mut patch_regions = Vec::with_capacity(setup.triangles.len() * 2);
        for (p, (list, triangles)) in lists.iter().enumerate() {
            let start = patch_slots.len() as u32;
            patch_slots.extend_from_slice(list);
            let first = patch_triangles.len() as u32;
            patch_triangles.extend_from_slice(triangles);
            let region = patch_regions.len() as u32;
            patch_regions.extend_from_slice(&regions[p]);
            patches.push([
                start,
                patch_slots.len() as u32,
                first,
                patch_triangles.len() as u32,
                region,
                patch_regions.len() as u32,
            ]);
        }
        let row = lists.len().div_ceil(32);
        let mut links = vec![0u32; row * lists.len()];
        let mut link = |p: usize, q: usize| {
            links[p * row + q / 32] |= 1 << (q % 32);
            links[q * row + p / 32] |= 1 << (p % 32);
        };
        // Neighbours in the pattern: patches of one piece whose boxes are within its rest slack.
        let boxes: Vec<[f32; 4]> = lists
            .iter()
            .map(|(list, _)| {
                list.iter().fold(
                    [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
                    |[x0, y0, x1, y1], &s| {
                        let [x, y] = setup.pattern[s as usize];
                        [x0.min(x), y0.min(y), x1.max(x), y1.max(y)]
                    },
                )
            })
            .collect();
        let piece = |p: usize| piece_of[lists[p].0[0] as usize];
        for p in 0..lists.len() {
            for q in p + 1..lists.len() {
                let [a, b] = [boxes[p], boxes[q]];
                let dx = (b[0] - a[2]).max(a[0] - b[2]);
                let dy = (b[1] - a[3]).max(a[1] - b[3]);
                let slack = REST_SLACK * edges[piece(p) as usize] * 1000.0;
                if piece(p) == piece(q) && dx <= slack && dy <= slack {
                    link(p, q);
                }
            }
        }
        // Not across a seam: two pieces sewn at an edge and lying on each other have parallel
        // normals, and must collide (the seam rule of `neighbours` keeps the pairs at the seam
        // out).
        let radius = setup.contacts.iter().map(|c| c.radius).fold(0.0, f32::max);
        Some(Collision {
            slots,
            seams,
            flags,
            patches,
            patch_slots,
            patch_triangles,
            patch_regions,
            links,
            reach: REACH * (radius + radius),
            stage_pairs: stage_pairs(setup),
            stage_points: stage_points(setup),
        })
    }

    pub fn patch_count(&self) -> usize {
        self.patches.len()
    }

    /// The words of a row of [`Collision::links`].
    pub fn row(&self) -> usize {
        self.patches.len().div_ceil(32)
    }

    /// The passes of the lay of the staged drape (v2 ticket 47): the most pieces that lie on one
    /// another by its pairs, above the lowest.
    pub fn lays(&self) -> u32 {
        let mut level = [0u32; 1 << 8];
        let mut most = 0;
        // As many rounds as there are pairs reach the top of the longest chain.
        for _ in 0..self.stage_pairs.len() {
            for &pair in &self.stage_pairs {
                let (upper, lower) = ((pair & 0xffff) as usize, (pair >> 16) as usize);
                let above = level[lower % level.len()] + 1;
                let slot = &mut level[upper % level.len()];
                *slot = (*slot).max(above);
                most = most.max(*slot);
            }
        }
        most
    }

    /// The parts of the GPU buffer ([`Collision::words`]), in order: per slot its 4 words, per
    /// slot its seams, per triangle its flags, per patch its 6 words, the patches' slots, their
    /// triangles, the links of the patches, the patches' regions.
    fn parts(&self) -> [&[u32]; SHAPE_PARTS] {
        [
            bytemuck::cast_slice(&self.slots),
            bytemuck::cast_slice(&self.seams),
            &self.flags,
            bytemuck::cast_slice(&self.patches),
            &self.patch_slots,
            &self.patch_triangles,
            &self.links,
            &self.patch_regions,
            &self.stage_pairs,
            bytemuck::cast_slice(&self.stage_points),
        ]
    }

    /// The GPU buffer (`shape` in `solver.wgsl`): its parts ([`Collision::parts`]) one after
    /// the other.
    pub fn words(&self) -> Vec<u32> {
        self.parts().concat()
    }

    /// Where each part of [`Collision::words`] starts, words (the shader reads them in its
    /// `Params`).
    pub fn starts(&self) -> [u32; SHAPE_PARTS] {
        let mut at = 0;
        self.parts().map(|part| {
            let start = at;
            at += part.len() as u32;
            start
        })
    }

    fn piece(&self, slot: u32) -> u32 {
        self.slots[slot as usize][2] & 0xfff
    }

    /// True if `a` and `b` are of the two pieces of a pair of the staged drape (`staged` in
    /// `solver.wgsl`).
    fn staged(&self, a: u32, b: u32) -> bool {
        if self.stage_pairs.is_empty() {
            return false;
        }
        let (pa, pb) = (self.piece(a), self.piece(b));
        let (one, other) = (pa | (pb << 16), pb | (pa << 16));
        self.stage_pairs.iter().any(|&p| p == one || p == other)
    }

    fn layer(&self, slot: u32) -> u32 {
        (self.slots[slot as usize][2] >> 12) & 0xf
    }

    fn pinned(&self, slot: u32) -> bool {
        (self.slots[slot as usize][2] >> 16) & 1 != 0
    }

    fn patch(&self, slot: u32) -> usize {
        (self.slots[slot as usize][2] >> 17) as usize
    }

    /// The mean edge of the slot's piece, m.
    fn edge(&self, slot: u32) -> f32 {
        f32::from_bits(self.slots[slot as usize][3])
    }

    /// The slot's rest distance to its nearest seam, m (`f32::MAX` without a seam).
    pub fn seam_distance(&self, slot: u32) -> f32 {
        match self.seams[slot as usize][0] {
            [NO_SEAM, _, _] => f32::MAX,
            [_, distance, _] => f32::from_bits(distance),
        }
    }

    /// The rest distance to seam `k` (m) and the position along it (m) of `point`: the weighted
    /// sums of its corners' with a weight, if `k` is near each of them. `seam_point` in
    /// `solver.wgsl`.
    fn seam_point(&self, point: &RestPoint, k: u32) -> Option<[f32; 2]> {
        let mut out = [0.0f32; 2];
        for c in 0..3 {
            let w = point.weights[c];
            if w == 0.0 {
                continue;
            }
            let near = &self.seams[point.corners[c] as usize];
            let [_, distance, along] = near.iter().find(|e| e[0] == k)?;
            out[0] += w * f32::from_bits(*distance);
            out[1] += w * f32::from_bits(*along);
        }
        Some(out)
    }

    fn linked(&self, p: usize, q: usize) -> bool {
        (self.links[p * self.row() + q / 32] >> (q % 32)) & 1 != 0
    }
}

/// The most pieces of a cloth that collides with itself (12 bits of a slot's word). A layer has
/// 4 bits: the engine's highest fits.
const MAX_PIECES: usize = 4096;
const _: () = assert!(
    toile_engine::MAX_LAYER < 16,
    "a layer has 4 bits of a slot's word"
);

/// The pairs of the setup's stage whose upper piece is not held.
fn stage_pairs(setup: &ClothSetup) -> Vec<u32> {
    setup
        .staged_pairs()
        .map(|[upper, lower]| upper | (lower << 16))
        .collect()
}

/// The points of the setup's stage that are not held, their lift from the contact distance of
/// their two sides.
fn stage_points(setup: &ClothSetup) -> Vec<[u32; 8]> {
    let held = setup.held_slots();
    (setup.stage.points.iter())
        .filter(|p| !held[p.slot as usize])
        .map(|p| {
            let [a, b, c] = p.triangle;
            let radius = |s: u32| setup.contacts[s as usize].radius;
            let lift = crate::stage::LIFT * (radius(p.slot) + radius(a)) * p.blend;
            let [wb, wc] = p.weights.map(f32::to_bits);
            [p.slot, a, b, c, wb, wc, lift.to_bits(), 0]
        })
        .collect()
}

/// The piece (its index in `setup.pieces`) of each slot.
fn piece_of_slots(setup: &ClothSetup) -> Vec<u32> {
    let mut piece = vec![0u32; setup.vertex_count()];
    for (index, p) in setup.pieces.iter().enumerate() {
        for &slot in &p.slots {
            piece[slot as usize] = index as u32;
        }
    }
    piece
}

/// The seams near each slot ([`Collision::seams`]): for each seam with a side on the slot's
/// piece, the nearest point of the side (its line through the side's slots in the pattern), its
/// distance and its position along the seam; the [`NEAR_SEAMS`] nearest, by the distance and then
/// the seam.
fn near_seams(setup: &ClothSetup, piece_of: &[u32]) -> Vec<[[u32; 3]; NEAR_SEAMS]> {
    let mut sides: Vec<Vec<&SeamSide>> = vec![Vec::new(); setup.pieces.len()];
    for side in &setup.seam_sides {
        if let Some(&s) = side.slots.first() {
            sides[piece_of[s as usize] as usize].push(side);
        }
    }
    // The sides where they are in the pattern, the slot where it lies: what a turned part lies
    // on and the turned part find the same place of a seam. (The part of a side that runs on
    // past the turn, moved with it, would give that place a second position along the seam.)
    let at = |s: u32| setup.pattern[s as usize].map(f64::from);
    (0..setup.vertex_count())
        .map(|slot| {
            let p = setup.lies[slot].map(f64::from);
            // The nearest point of each seam (both sides of a seam can be on one piece): its
            // distance (mm), the seam, its position along the seam (m).
            let mut found: Vec<(f64, u32, f64)> = Vec::new();
            for side in &sides[piece_of[slot] as usize] {
                let mut best = (f64::MAX, 0.0);
                for k in 0..side.slots.len().saturating_sub(1) {
                    // A side that jumps over a dart or a pleat (ticket 47) has no length there.
                    if side.along[k + 1] == side.along[k] {
                        continue;
                    }
                    let (a, b) = (at(side.slots[k]), at(side.slots[k + 1]));
                    let ab = [b[0] - a[0], b[1] - a[1]];
                    let ap = [p[0] - a[0], p[1] - a[1]];
                    let ll = ab[0] * ab[0] + ab[1] * ab[1];
                    let t = if ll > 0.0 {
                        ((ap[0] * ab[0] + ap[1] * ab[1]) / ll).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let d = (ap[0] - ab[0] * t).hypot(ap[1] - ab[1] * t);
                    if d < best.0 {
                        let [ua, ub] = [side.along[k], side.along[k + 1]].map(f64::from);
                        best = (d, ua + (ub - ua) * t);
                    }
                }
                match found.iter_mut().find(|f| f.1 == side.seam) {
                    Some(f) if best.0 < f.0 => *f = (best.0, side.seam, best.1),
                    Some(_) => {}
                    None if best.0 < f64::MAX => found.push((best.0, side.seam, best.1)),
                    None => {}
                }
            }
            found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let mut near = [[NO_SEAM, 0, 0]; NEAR_SEAMS];
            for (to, &(d, seam, along)) in near.iter_mut().zip(&found) {
                *to = [
                    seam,
                    ((d * 1.0e-3) as f32).to_bits(),
                    (along as f32).to_bits(),
                ];
            }
            near
        })
        .collect()
}

/// The mean edge of each piece, m: the mean length of its triangles' edges in the pattern.
fn mean_edges(setup: &ClothSetup) -> Vec<f32> {
    setup
        .pieces
        .iter()
        .map(|piece| {
            let at = |s: u32| setup.pattern[s as usize].map(f64::from);
            let triangles =
                &setup.triangles[piece.triangles.start as usize..piece.triangles.end as usize];
            let sum: f64 = triangles
                .iter()
                .flat_map(|t| [[t.v[0], t.v[1]], [t.v[1], t.v[2]], [t.v[2], t.v[0]]])
                .map(|[a, b]| {
                    let ([xa, ya], [xb, yb]) = (at(a), at(b));
                    (xb - xa).hypot(yb - ya)
                })
                .sum();
            (sum * 1.0e-3 / (3 * triangles.len()).max(1) as f64) as f32
        })
        .collect()
}

/// The edges and corners each triangle owns: the first triangle that has it.
fn ownership(triangles: &[Triangle], count: usize) -> Vec<u32> {
    let mut edges = std::collections::HashSet::new();
    let mut corners = vec![false; count];
    triangles
        .iter()
        .map(|t| {
            let mut flags = 0;
            for k in 0..3 {
                let [a, b] = [t.v[k], t.v[(k + 1) % 3]];
                if edges.insert((a.min(b), a.max(b))) {
                    flags |= 1 << k;
                }
                if !std::mem::replace(&mut corners[t.v[k] as usize], true) {
                    flags |= 1 << (CORNER_BITS + k as u32);
                }
            }
            flags
        })
        .collect()
}

/// The patches of `setup` for about `target` slots each: per piece, a square grid in its pattern
/// (cells of `target` times its rest area per slot), the cells with slots in row order. Each
/// patch's slots in slot order, its triangles (those whose first corner is its) in order.
fn patches(setup: &ClothSetup, target: f64) -> Vec<(Vec<u32>, Vec<u32>)> {
    let mut all = Vec::new();
    for piece in &setup.pieces {
        if piece.slots.is_empty() {
            continue;
        }
        let at = |s: u32| setup.pattern[s as usize].map(f64::from);
        let area: f64 = setup.triangles
            [piece.triangles.start as usize..piece.triangles.end as usize]
            .iter()
            .map(|t| {
                let [a, b, c] = [at(t.v[0]), at(t.v[1]), at(t.v[2])];
                0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs()
            })
            .sum();
        let cell = (target * area / piece.slots.len() as f64)
            .sqrt()
            .max(1.0e-3);
        let [x0, y0] = piece.slots.iter().fold([f64::MAX; 2], |[x, y], &s| {
            let [px, py] = at(s);
            [x.min(px), y.min(py)]
        });
        let mut cells: std::collections::BTreeMap<(i64, i64), (Vec<u32>, Vec<u32>)> =
            Default::default();
        let key = |s: u32| {
            let [x, y] = at(s);
            (
                ((y - y0) / cell).floor() as i64,
                ((x - x0) / cell).floor() as i64,
            )
        };
        let mut sorted = piece.slots.clone();
        sorted.sort_unstable();
        for &s in &sorted {
            cells.entry(key(s)).or_default().0.push(s);
        }
        for t in piece.triangles.clone() {
            let first = setup.triangles[t as usize].v[0];
            if let Some(cell) = cells.get_mut(&key(first)) {
                cell.1.push(t);
            }
        }
        all.extend(cells.into_values());
    }
    all
}

/// One contact as a slot's list has it (48 bytes, the GPU layout: `v`, `w`, then `n` and the
/// slot's corner).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ClothContact {
    /// The four slots: the vertex and the triangle's corners, or the two edges' ends.
    pub v: [u32; 4],
    /// Their weights in the gap `Σ wⱼ xⱼ`.
    pub w: [f32; 4],
    /// The unit normal: the side the gap must stay on.
    pub n: [f32; 3],
    /// The corner (0–3) of the slot whose list holds it.
    pub corner: u32,
}

/// A slot's contacts, the nearest first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactList {
    pub count: u32,
    /// The distance `n · g` of the first (nearest) contact where the step starts, m (measured
    /// where the frame starts and at the end of each step).
    pub first: f32,
    pub contacts: [ClothContact; MAX_CONTACTS],
}

impl Default for ContactList {
    fn default() -> Self {
        Self {
            count: 0,
            first: 0.0,
            contacts: [ClothContact::zeroed(); MAX_CONTACTS],
        }
    }
}

impl ContactList {
    pub fn contacts(&self) -> &[ClothContact] {
        &self.contacts[..self.count as usize]
    }

    /// Measures [`ContactList::first`] at `x`.
    pub fn measure_first(&mut self, x: &[Vec3]) {
        if let Some(c) = self.contacts().first() {
            self.first = c.distance(x);
        }
    }
}

/// The numbers of a cloth contact between slots `a` and `b` (the first slot of each side): the
/// contact distance (`radius`: the sum of their radii), the smaller stiffness and the mean
/// friction. `contact_pair` in `solver.wgsl`.
pub fn pair(contacts: &[Contact], a: u32, b: u32) -> Contact {
    let (ca, cb) = (&contacts[a as usize], &contacts[b as usize]);
    Contact {
        distance: 0.0,
        friction: 0.5 * (ca.friction + cb.friction),
        stiffness: ca.stiffness.min(cb.stiffness),
        radius: ca.radius + cb.radius,
    }
}

impl ClothContact {
    /// The numbers of the contact ([`pair`] of its slots 0 and 2).
    pub fn pair(&self, contacts: &[Contact]) -> Contact {
        pair(contacts, self.v[0], self.v[2])
    }

    /// The gap `Σ wⱼ xⱼ` of the contact's slots at `x` (`at(slot)`; `weighted` in
    /// `solver.wgsl`).
    pub fn gap(&self, at: impl Fn(u32) -> Vec3) -> Vec3 {
        at(self.v[0]) * self.w[0]
            + at(self.v[1]) * self.w[1]
            + at(self.v[2]) * self.w[2]
            + at(self.v[3]) * self.w[3]
    }

    /// The distance `n · g` at `x`.
    pub fn distance(&self, x: &[Vec3]) -> f32 {
        Vec3::from_array(self.n).dot(self.gap(|s| x[s as usize]))
    }
}

impl Contacts<'_> {
    /// The start of a step for its slot at `x` (`motion` from `x` to the start point; `gravity`
    /// the step's gravity drop) if its nearest contact touches where the step starts (closer than
    /// its contact distance plus [`crate::body::CONTACT_RANGE`]): the motion without its part
    /// toward the other side and with the friction of the cloth's weight taken from its part along
    /// it, as on the body ([`crate::energy::contact_start`]). The part of `predict` in
    /// `solver.wgsl`.
    pub fn start(&self, motion: Vec3, gravity: Vec3, contacts: &[Contact]) -> Vec3 {
        let Some(c) = self.contacts.first() else {
            return motion;
        };
        let pair = c.pair(contacts);
        if !(self.first < pair.radius + crate::body::CONTACT_RANGE) {
            return motion;
        }
        let n = Vec3::from_array(c.n);
        let n = if c.w[c.corner as usize] < 0.0 { -n } else { n };
        crate::energy::contact_start(motion, gravity, n.extend(0.0), &pair)
    }
}

/// The list being made: the contacts with their keys (the squared gap), kept in order of the key
/// and then of the slots, at most [`MAX_CONTACTS`].
#[derive(Debug, Clone, Default, PartialEq)]
struct Finder {
    list: ContactList,
    keys: [f32; MAX_CONTACTS],
}

impl Finder {
    /// True if contact `a` with key `ka` goes before `b` with `kb`.
    fn before(ka: f32, a: &ClothContact, kb: f32, b: &ClothContact) -> bool {
        if ka != kb {
            return ka < kb;
        }
        a.v < b.v
    }

    fn add(&mut self, contact: ClothContact, key: f32) {
        let count = self.list.count as usize;
        let mut at = count;
        while at > 0
            && Self::before(
                key,
                &contact,
                self.keys[at - 1],
                &self.list.contacts[at - 1],
            )
        {
            at -= 1;
        }
        if at >= MAX_CONTACTS {
            return;
        }
        let last = count.min(MAX_CONTACTS - 1);
        let mut k = last;
        while k > at {
            self.list.contacts[k] = self.list.contacts[k - 1];
            self.keys[k] = self.keys[k - 1];
            k -= 1;
        }
        self.list.contacts[at] = contact;
        self.keys[at] = key;
        self.list.count = (count + 1).min(MAX_CONTACTS) as u32;
    }
}

/// A patch's bounds where a frame starts: the box of its region, the mean velocity of its slots
/// and the most a slot's velocity is from it (m/s: the patch moves as a whole and spreads), and
/// the cone of its region's normals (the axis, and the cosine of the largest angle of a normal
/// from it; −1 if there is no axis).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PatchBounds {
    pub min: Vec3,
    pub max: Vec3,
    pub velocity: Vec3,
    pub spread: f32,
    pub axis: Vec3,
    pub cone: f32,
}

impl PatchBounds {
    /// The most two slots of this patch and `other` can close on each other in `frame` seconds,
    /// metres.
    pub fn closing(&self, other: &PatchBounds, frame: f32) -> f32 {
        let d = self.velocity - other.velocity;
        frame * (d.dot(d).sqrt() + self.spread + other.spread)
    }
}

/// `a × b`, written out as `cross3` in `solver.wgsl`.
pub fn cross3(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// The cloth's contacts in a frame on the CPU (the GPU has them in its `collisions` buffer),
/// with the broad phase's data they are found with.
#[derive(Debug, Clone, PartialEq)]
pub struct ClothContacts {
    pub collision: std::sync::Arc<Collision>,
    pub bounds: Vec<PatchBounds>,
    /// The box of each triangle where the frame starts.
    pub boxes: Vec<[Vec3; 2]>,
    /// Per patch: how many patches it may touch, and they.
    pub candidates: Vec<(u32, [u32; MAX_CANDIDATES])>,
    /// Per slot: the length of its list, the distance of its first contact, and its contacts at
    /// `MAX_CONTACTS × slot` (only the first `count` are its).
    counts: Vec<u32>,
    firsts: Vec<f32>,
    contacts: Vec<ClothContact>,
    /// The slots whose list is not empty, in order.
    active: Vec<u32>,
    /// The positions at the start of the iteration (see the module docs).
    pub snapshot: Vec<Vec3>,
    /// The staged drape's pairs do not collide yet (v2 ticket 47).
    pub(crate) staging: bool,
    /// The search's buffers, kept from frame to frame.
    search: Search,
}

/// A slot's list as the solver reads it.
#[derive(Debug, Clone, Copy)]
pub struct Contacts<'a> {
    /// The distance `n · g` of the first (nearest) contact where the step starts, m (measured
    /// where the frame starts and at the end of each step).
    pub first: f32,
    pub contacts: &'a [ClothContact],
}

/// What the narrow phase needs of the cloth where a frame starts.
struct Scene<'a> {
    /// The staged drape's pairs do not collide yet (v2 ticket 47).
    staging: bool,
    setup: &'a ClothSetup,
    collision: &'a Collision,
    x: &'a [Vec3],
    boxes: &'a [[Vec3; 2]],
}

impl ClothContacts {
    pub fn new(setup: &ClothSetup, collision: std::sync::Arc<Collision>) -> Self {
        let slots = setup.vertex_count();
        Self {
            bounds: vec![
                PatchBounds {
                    min: Vec3::ZERO,
                    max: Vec3::ZERO,
                    velocity: Vec3::ZERO,
                    spread: 0.0,
                    axis: Vec3::ZERO,
                    cone: -1.0,
                };
                collision.patch_count()
            ],
            boxes: vec![[Vec3::ZERO; 2]; setup.triangles.len()],
            candidates: vec![(0, [0; MAX_CANDIDATES]); collision.patch_count()],
            counts: vec![0; slots],
            firsts: vec![0.0; slots],
            contacts: vec![ClothContact::zeroed(); slots * MAX_CONTACTS],
            active: Vec::new(),
            snapshot: setup.positions.clone(),
            staging: false,
            search: Search::new(setup.triangles.len()),
            collision,
        }
    }

    /// Finds the contacts of the cloth at `x` moving at `v` (where a frame starts; `frame` is its
    /// length, s): `patch_bounds`, `patch_pairs` and `find_contacts` in `solver.wgsl`. A pair is
    /// found within its reach and the distance its patches can close on each other in the frame
    /// at the velocities they have ([`PatchBounds::closing`]).
    ///
    /// The lists are those of `find_contacts`, slot by slot ([`ClothContacts::detect_by_slot`]),
    /// bit for bit, found with less work (a list keeps the nearest in a total order, so it does
    /// not depend on the order its contacts come in): each patch tests the slots and triangles of
    /// a patch it may touch against its own region's box once (each slot's triangles lie in it),
    /// and a vertex–triangle or edge–edge test that several of its slots need is done once for
    /// them.
    pub fn detect(&mut self, setup: &ClothSetup, x: &[Vec3], v: &[Vec3], frame: f32) {
        self.bound(setup, x, v, frame);
        let scene = Scene {
            staging: self.staging,
            setup,
            collision: &self.collision,
            x,
            boxes: &self.boxes,
        };
        self.counts.fill(0);
        self.active.clear();
        for p in 0..self.candidates.len() {
            scene.find_patch(
                p,
                &self.bounds,
                &self.candidates[p],
                frame,
                &mut self.search,
            );
            for ring in &self.search.rings[..self.search.used] {
                let count = ring.finder.list.count as usize;
                if count == 0 {
                    continue;
                }
                let i = ring.slot as usize;
                let list = &ring.finder.list;
                self.counts[i] = count as u32;
                self.contacts[i * MAX_CONTACTS..i * MAX_CONTACTS + count]
                    .copy_from_slice(&list.contacts[..count]);
                self.firsts[i] = list.contacts[0].distance(x);
                self.active.push(ring.slot);
            }
        }
        self.active.sort_unstable();
    }

    /// The same lists as [`ClothContacts::detect`], found slot by slot as `find_contacts` in
    /// `solver.wgsl` does (the reference of the faster search; tests).
    pub fn detect_by_slot(&mut self, setup: &ClothSetup, x: &[Vec3], v: &[Vec3], frame: f32) {
        self.bound(setup, x, v, frame);
        let scene = Scene {
            staging: self.staging,
            setup,
            collision: &self.collision,
            x,
            boxes: &self.boxes,
        };
        self.active.clear();
        for i in 0..self.counts.len() {
            let list = scene.find(i as u32, &self.bounds, &self.candidates, frame);
            let count = list.count as usize;
            self.counts[i] = list.count;
            self.firsts[i] = list.first;
            self.contacts[i * MAX_CONTACTS..i * MAX_CONTACTS + count]
                .copy_from_slice(list.contacts());
            if count > 0 {
                self.active.push(i as u32);
            }
        }
    }

    /// `patch_bounds` and `patch_pairs` of [`ClothContacts::detect`].
    fn bound(&mut self, setup: &ClothSetup, x: &[Vec3], v: &[Vec3], frame: f32) {
        let collision = &*self.collision;
        for (p, bounds) in self.bounds.iter_mut().enumerate() {
            *bounds = patch_bounds(setup, collision, x, v, p, &mut self.boxes);
        }
        for p in 0..self.candidates.len() {
            self.candidates[p] = patch_pairs(collision, &self.bounds, p, frame);
        }
    }

    /// The list of slot `i`.
    pub fn list(&self, i: usize) -> Contacts<'_> {
        let count = self.counts[i] as usize;
        Contacts {
            first: self.firsts[i],
            contacts: &self.contacts[i * MAX_CONTACTS..i * MAX_CONTACTS + count],
        }
    }

    /// The slots whose list is not empty, in order.
    pub fn active(&self) -> &[u32] {
        &self.active
    }

    /// The distance of each list's first contact at `x` (the end of a step, for the next step's
    /// start; `update` in `solver.wgsl`).
    pub fn measure_first(&mut self, x: &[Vec3]) {
        for &i in &self.active {
            let i = i as usize;
            self.firsts[i] = self.contacts[i * MAX_CONTACTS].distance(x);
        }
    }

    /// The number of contacts in all the lists (each contact once per slot that holds it).
    pub fn count(&self) -> usize {
        self.counts.iter().map(|&c| c as usize).sum()
    }

    /// The contacts of the lists closer than their contact distance at `x` (each once per slot
    /// that holds it): those that push.
    pub fn touching(&self, x: &[Vec3], contacts: &[Contact]) -> usize {
        self.active
            .iter()
            .flat_map(|&i| self.list(i as usize).contacts)
            .filter(|c| c.distance(x) < c.pair(contacts).radius)
            .count()
    }
}

/// One slot's part of a patch's search ([`Scene::find_patch`]): its triangles and edges (as
/// [`Scene::find`] takes them), their box, and its list being made.
#[derive(Debug, Clone, Default, PartialEq)]
struct Ring {
    slot: u32,
    /// Triangle, the slot's corner, box.
    triangles: Vec<(u32, u32, Vec3, Vec3)>,
    /// The two ends, box, and an id (3 × the owning triangle + the edge).
    edges: Vec<(u32, u32, Vec3, Vec3, u32)>,
    lo: Vec3,
    hi: Vec3,
    finder: Finder,
}

/// The buffers of [`Scene::find_patch`], kept from frame to frame: the rings of a patch's slots,
/// the slots and triangles of a candidate within its reach, and the results of the tests that
/// more than one of the patch's slots needs (by triangle, and by edge for each of the 3 edges of
/// a candidate triangle), valid while their stamp is the current one.
#[derive(Debug, Clone, Default, PartialEq)]
struct Search {
    rings: Vec<Ring>,
    used: usize,
    near: Vec<usize>,
    slots: Vec<u32>,
    triangles: Vec<u32>,
    by_triangle: Vec<Kept>,
    by_edge: [Vec<Kept>; 3],
    stamp: u32,
}

/// A kept test result: its stamp, and the contact with its key if the test found one.
type Kept = (u32, Option<(ClothContact, f32)>);

/// A new stamp for the kept results (the search holds borrows of its other buffers): those kept
/// before are not valid.
fn search_next(stamp: &mut u32, by_triangle: &mut [Kept], by_edge: &mut [Vec<Kept>; 3]) -> u32 {
    *stamp = stamp.wrapping_add(1);
    if *stamp == 0 {
        by_triangle.fill((0, None));
        for e in by_edge.iter_mut() {
            e.fill((0, None));
        }
        *stamp = 1;
    }
    *stamp
}

impl Search {
    fn new(triangles: usize) -> Self {
        Self {
            by_triangle: vec![(0, None); triangles],
            by_edge: std::array::from_fn(|_| vec![(0, None); 3 * triangles]),
            ..Self::default()
        }
    }
}

/// `patch_bounds` in `solver.wgsl`; also the boxes of the patch's triangles.
fn patch_bounds(
    setup: &ClothSetup,
    collision: &Collision,
    x: &[Vec3],
    v: &[Vec3],
    p: usize,
    boxes: &mut [[Vec3; 2]],
) -> PatchBounds {
    let [s0, s1, t0, t1, r0, r1] = collision.patches[p];
    for &t in &collision.patch_triangles[t0 as usize..t1 as usize] {
        let v = setup.triangles[t as usize].v;
        let [a, b, c] = [v[0], v[1], v[2]].map(|s| x[s as usize]);
        boxes[t as usize] = [a.min(b).min(c), a.max(b).max(c)];
    }
    let slots = &collision.patch_slots[s0 as usize..s1 as usize];
    let mut sum = Vec3::ZERO;
    for &s in slots {
        sum += v[s as usize];
    }
    let velocity = sum / slots.len().max(1) as f32;
    let mut spread = 0.0f32;
    for &s in slots {
        let w = v[s as usize] - velocity;
        spread = spread.max(w.dot(w));
    }
    let spread = spread.sqrt();
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(-f32::MAX);
    let triangles = &collision.patch_regions[r0 as usize..r1 as usize];
    let normal = |t: u32| {
        let v = setup.triangles[t as usize].v;
        let a = x[v[0] as usize];
        cross3(x[v[1] as usize] - a, x[v[2] as usize] - a)
    };
    let mut sum = Vec3::ZERO;
    for &t in triangles {
        let v = setup.triangles[t as usize].v;
        for c in &v[..3] {
            lo = lo.min(x[*c as usize]);
            hi = hi.max(x[*c as usize]);
        }
        sum += normal(t);
    }
    let ss = sum.dot(sum);
    if !(ss > 0.0) {
        return PatchBounds {
            min: lo,
            max: hi,
            velocity,
            spread,
            axis: Vec3::ZERO,
            cone: -1.0,
        };
    }
    let axis = sum / ss.sqrt();
    let mut cone = 1.0f32;
    for &t in triangles {
        let n = normal(t);
        let nn = n.dot(n);
        if nn > 0.0 {
            cone = cone.min(n.dot(axis) / nn.sqrt());
        }
    }
    PatchBounds {
        min: lo,
        max: hi,
        velocity,
        spread,
        axis,
        cone,
    }
}

/// True if a patch and a neighbour (or itself, `a == b`) cannot touch each other: their normals
/// stay within `acos(smooth)` of one direction (the angle between their axes, halved, plus the
/// larger cone). With `smooth` the reach over the reach plus the rest slack: on a surface whose
/// normals turn by at most that angle, two points farther apart than the reach plus the slack in
/// the pattern (not neighbours) are farther apart than the reach.
fn smooth(a: &PatchBounds, b: &PatchBounds, same: bool, smooth: f32) -> bool {
    if same {
        return a.cone > smooth;
    }
    let cone = a.cone.min(b.cone);
    if !(cone > 0.0) {
        return false;
    }
    let c = a.axis.dot(b.axis);
    let half_cos = (0.5 * (1.0 + c)).max(0.0).sqrt();
    let half_sin = (0.5 * (1.0 - c)).max(0.0).sqrt();
    let sin = (1.0 - cone * cone).max(0.0).sqrt();
    half_cos * cone - half_sin * sin > smooth
}

/// `patch_pairs` in `solver.wgsl`: the patches that patch `p` may touch in a frame of `frame`
/// seconds, in order (the first [`MAX_CANDIDATES`]).
fn patch_pairs(
    collision: &Collision,
    bounds: &[PatchBounds],
    p: usize,
    frame: f32,
) -> (u32, [u32; MAX_CANDIDATES]) {
    let mut list = [0u32; MAX_CANDIDATES];
    let mut count = 0usize;
    let a = &bounds[p];
    // The patch's piece: its slack and its pattern neighbours'.
    let reach = collision.reach;
    let first = collision.patch_slots[collision.patches[p][0] as usize];
    let cosine = reach / (reach + REST_SLACK * collision.edge(first));
    for (q, b) in bounds.iter().enumerate() {
        if !overlap(
            a.min,
            a.max,
            b.min,
            b.max,
            collision.reach + a.closing(b, frame),
        ) {
            continue;
        }
        if (q == p || collision.linked(p, q)) && smooth(a, b, q == p, cosine) {
            continue;
        }
        if count < MAX_CANDIDATES {
            list[count] = q as u32;
            count += 1;
        }
    }
    (count as u32, list)
}

/// True if two boxes are within `reach` (a point is the box `x`–`x`).
fn overlap(a0: Vec3, a1: Vec3, b0: Vec3, b1: Vec3, reach: f32) -> bool {
    let gap = (b0 - a1).max(a0 - b1);
    gap.x <= reach && gap.y <= reach && gap.z <= reach
}

/// Two nearest points of a vertex–triangle or an edge–edge contact for [`Scene::tail`]: the
/// contact's slots and weights, the gap and its square, the two sides as [`Scene::rest_point`]
/// takes them, the two vectors whose cross product is the surface's normal, the point where the
/// layers' side is taken, and whether the normal is the gap's direction.
struct Points {
    v: [u32; 4],
    w: [f32; 4],
    g: Vec3,
    gg: f32,
    sides: [([u32; 3], f32, f32); 2],
    span: [Vec3; 2],
    at: Vec3,
    along_gap: bool,
    /// A vertex over the face of a triangle: the one contact that takes the layers' side.
    face: bool,
}

/// True if a gap of square `gg` is within `reach` and `margin` (`within` in `solver.wgsl`).
fn within(gg: f32, reach: f32, margin: f32) -> bool {
    let far = reach + margin;
    gg < far * far
}

/// `n` turned to the side of `g` (`orient` in `solver.wgsl`).
fn orient(n: Vec3, g: Vec3) -> Vec3 {
    if n.dot(g) < 0.0 { -n } else { n }
}

/// The nearest point of the triangle `a`, `b`, `c` to `x` (Ericson 2005, 5.1.5): the region (0
/// the face, 1–3 the edges 0–2, 4–6 the corners 0–2) and the weights `v` of `b` and `w` of `c`
/// (the point is `a + (b − a) v + (c − a) w`). `nearest_on_triangle` in `solver.wgsl`.
pub fn nearest_on_triangle(x: Vec3, a: Vec3, b: Vec3, c: Vec3) -> (u32, f32, f32) {
    let ab = b - a;
    let ac = c - a;
    let ap = x - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return (4, 0.0, 0.0);
    }
    let bp = x - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return (5, 1.0, 0.0);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return (1, d1 / (d1 - d3), 0.0);
    }
    let cp = x - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return (6, 0.0, 1.0);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return (3, 0.0, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (2, 1.0 - w, w);
    }
    let denom = 1.0 / (va + vb + vc);
    (0, vb * denom, vc * denom)
}

/// A point of the cloth in its rest shape (`RestPoint` in `solver.wgsl`): its piece, its pattern
/// position (mm), and its corners and their weights (for its seams).
#[derive(Debug, Clone, Copy)]
struct RestPoint {
    piece: u32,
    /// Where it lies ([`ClothSetup::lies`]), mm.
    pattern: [f32; 2],
    corners: [u32; 3],
    weights: [f32; 3],
}

impl Scene<'_> {
    /// The point of slots `v` with the weights `1 − s − t`, `s`, `t` (its pattern position
    /// `v[0] + (v[1] − v[0]) s + (v[2] − v[0]) t`): `rest_point` in `solver.wgsl`.
    fn rest_point(&self, v: [u32; 3], s: f32, t: f32) -> RestPoint {
        let c = self.collision;
        let at = |k: usize| {
            let [x, y, _, _] = c.slots[v[k] as usize];
            [f32::from_bits(x), f32::from_bits(y)]
        };
        let [a, b, d] = [at(0), at(1), at(2)];
        let point = |k: usize| a[k] + (b[k] - a[k]) * s + (d[k] - a[k]) * t;
        RestPoint {
            piece: c.piece(v[0]),
            pattern: [point(0), point(1)],
            corners: v,
            weights: [1.0 - s - t, s, t],
        }
    }

    /// True if two points of the cloth whose contact reaches `reach` metres are neighbours (see
    /// the module docs): `neighbours` in `solver.wgsl`. The bound is the reach and not their
    /// distance now: with the distance, a pair near the bound was a contact while it was close and
    /// none once the contact had pushed it out, every other step.
    fn neighbours(&self, a: &RestPoint, b: &RestPoint, reach: f32) -> bool {
        let c = self.collision;
        if a.piece == b.piece {
            let dx = a.pattern[0] - b.pattern[0];
            let dy = a.pattern[1] - b.pattern[1];
            if (dx * dx + dy * dy).sqrt() * 0.001 <= reach + REST_SLACK * c.edge(a.corners[0]) {
                return true;
            }
        }
        // The pair's seam slack.
        let slack = SEAM_SLACK * (0.5 * (c.edge(a.corners[0]) + c.edge(b.corners[0])));
        // A seam near each corner of `a` with a weight is near the first of them.
        let first = if a.weights[0] != 0.0 {
            0
        } else if a.weights[1] != 0.0 {
            1
        } else {
            2
        };
        for &[k, _, _] in &c.seams[a.corners[first] as usize] {
            if k == NO_SEAM {
                break;
            }
            let Some([sa, ua]) = c.seam_point(a, k) else {
                continue;
            };
            if let Some([sb, ub]) = c.seam_point(b, k)
                && sa + sb + (ua - ub).abs() <= reach + slack
            {
                return true;
            }
        }
        false
    }

    /// The side of a contact between slot `a`'s element and slot `b`'s at `x` with the unit
    /// normal `n` (ticket 46): where they are of two layers and the surface lies on the body (`n`
    /// within 60° of the body's normal at `x`), +1 if `a`'s element must be on the side of `n`,
    /// else −1: the higher layer outside, away from the body. `None`: the side they are on.
    /// `layer_side` in `solver.wgsl`.
    fn layer_side(&self, a: u32, b: u32, x: Vec3, n: Vec3) -> Option<f32> {
        let (la, lb) = (self.collision.layer(a), self.collision.layer(b));
        if la == lb {
            return None;
        }
        let o = self.setup.body.as_deref()?.obstacle(x);
        if !(o.w < 0.5 * FAR) {
            return None;
        }
        let c = n.dot(o.truncate());
        if !(c.abs() >= ON_BODY) {
            return None;
        }
        let out = if c < 0.0 { -1.0 } else { 1.0 };
        Some(if la > lb { out } else { -out })
    }

    /// The vertex–triangle contact of slot `p` and triangle `t` within its reach and `margin`
    /// (m: the frame's closing), with its key: `vertex_triangle` in `solver.wgsl`.
    fn vertex_triangle(&self, p: u32, t: u32, margin: f32) -> Option<(ClothContact, f32)> {
        let v = self.setup.triangles[t as usize].v;
        if p == v[0] || p == v[1] || p == v[2] {
            return None;
        }
        let x = self.x[p as usize];
        let [a, b, c] = [v[0], v[1], v[2]].map(|s| self.x[s as usize]);
        let (region, wb, wc) = nearest_on_triangle(x, a, b, c);
        let ab = b - a;
        let ac = c - a;
        let g = x - (a + ab * wb + ac * wc);
        let flags = self.collision.flags[t as usize];
        let owned = match region {
            0 => true,
            1..=3 => flags & (1 << (region - 1)) != 0,
            _ => flags & (1 << (CORNER_BITS + region - 4)) != 0,
        };
        if !owned {
            return None;
        }
        let wa = 1.0 - wb - wc;
        self.tail(
            Points {
                v: [p, v[0], v[1], v[2]],
                w: [1.0, -wa, -wb, -wc],
                gg: g.dot(g),
                g,
                sides: [([p, p, p], 0.0, 0.0), ([v[0], v[1], v[2]], wb, wc)],
                span: [ab, ac],
                at: x,
                along_gap: region != 0,
                face: region == 0,
            },
            margin,
        )
    }

    /// The edge–edge contact of the edges `e` and `f` (slot pairs) within its reach and `margin`,
    /// with its key, the two in a fixed order whichever slot finds it: `edge_edge` in
    /// `solver.wgsl`.
    fn edge_edge(&self, e: [u32; 2], f: [u32; 2], margin: f32) -> Option<(ClothContact, f32)> {
        let e = [e[0].min(e[1]), e[0].max(e[1])];
        let f = [f[0].min(f[1]), f[0].max(f[1])];
        let [e, f] = if e < f { [e, f] } else { [f, e] };
        if e[0] == f[0] || e[0] == f[1] || e[1] == f[0] || e[1] == f[1] {
            return None;
        }
        let p1 = self.x[e[0] as usize];
        let p2 = self.x[f[0] as usize];
        let d1 = self.x[e[1] as usize] - p1;
        let d2 = self.x[f[1] as usize] - p2;
        let r0 = p1 - p2;
        let a = d1.dot(d1);
        let ee = d2.dot(d2);
        let b = d1.dot(d2);
        let c = d1.dot(r0);
        let ff = d2.dot(r0);
        let denom = a * ee - b * b;
        if !(denom > PARALLEL * a * ee) {
            return None;
        }
        let s = (b * ff - c * ee) / denom;
        if !(s > EDGE_END && s < 1.0 - EDGE_END) {
            return None;
        }
        let t = (b * s + ff) / ee;
        if !(t > EDGE_END && t < 1.0 - EDGE_END) {
            return None;
        }
        let g = (p1 + d1 * s) - (p2 + d2 * t);
        self.tail(
            Points {
                v: [e[0], e[1], f[0], f[1]],
                w: [1.0 - s, s, -(1.0 - t), -t],
                gg: g.dot(g),
                g,
                sides: [([e[0], e[1], e[0]], s, 0.0), ([f[0], f[1], f[0]], t, 0.0)],
                span: [d1, d2],
                at: p1 + d1 * s,
                along_gap: false,
                face: false,
            },
            margin,
        )
    }

    /// The end of [`Scene::vertex_triangle`] and [`Scene::edge_edge`]: the contact of two nearest
    /// points within its reach and `margin` that are not neighbours, its normal the unit
    /// `span[0] × span[1]` on the layers' side ([`Scene::layer_side`]), else on the side of the
    /// gap ([`orient`]), or the gap's own direction for a vertex near an edge or a corner of a
    /// triangle. `contact_tail` in `solver.wgsl`.
    fn tail(&self, c: Points, margin: f32) -> Option<(ClothContact, f32)> {
        let [(va, sa, ta), (vb, sb, tb)] = c.sides;
        let reach = REACH * pair(&self.setup.contacts, va[0], vb[0]).radius;
        if !within(c.gg, reach, margin) {
            return None;
        }
        // The two nearest points must not be neighbours in the cloth.
        let (ra, rb) = (self.rest_point(va, sa, ta), self.rest_point(vb, sb, tb));
        if self.neighbours(&ra, &rb, reach) {
            return None;
        }
        let f = cross3(c.span[0], c.span[1]);
        let ff = f.dot(f);
        if !(ff > 0.0) {
            return None;
        }
        let f = f / ff.sqrt();
        // v2 ticket 47: a staged pair does not collide yet, and after the lay only its face
        // contacts take the layers' side.
        let staged = self.collision.staged(va[0], vb[0]);
        if staged && self.staging {
            return None;
        }
        let side = (c.face || !staged).then(|| self.layer_side(va[0], vb[0], c.at, f));
        let n = match side.flatten() {
            Some(side) => f * side,
            None if !c.along_gap => orient(f, c.g),
            None => {
                if !(c.gg > TINY) {
                    return None;
                }
                c.g / c.gg.sqrt()
            }
        };
        Some((
            ClothContact {
                v: c.v,
                w: c.w,
                n: n.to_array(),
                corner: 0,
            },
            c.gg,
        ))
    }

    /// The contacts of slot `i` where a frame of `frame` seconds starts: `find_contacts` in
    /// `solver.wgsl`. Against each patch that the slot's patch may touch: as the vertex of a
    /// vertex–triangle contact, as a corner of the triangle of one, and as an end of an edge–edge
    /// contact (its triangles and its edges, the first [`RING`], with their boxes).
    fn find(
        &self,
        i: u32,
        bounds: &[PatchBounds],
        candidates: &[(u32, [u32; MAX_CANDIDATES])],
        frame: f32,
    ) -> ContactList {
        let c = self.collision;
        let mut finder = Finder::default();
        let (count, list) = &candidates[c.patch(i)];
        if c.pinned(i) || *count == 0 {
            return finder.list;
        }
        let xi = self.x[i as usize];
        // The slot's triangles (with its corner) and the edges that end at it (each in the
        // triangle that owns it), with their boxes, and the box of them all.
        let mut triangles = [(0u32, 0u32, Vec3::ZERO, Vec3::ZERO); RING];
        let mut edges = [(0u32, 0u32, Vec3::ZERO, Vec3::ZERO); RING];
        let (mut nt, mut ne) = (0, 0);
        let (mut ring_lo, mut ring_hi) = (xi, xi);
        for &e in self.setup.entries(i as usize) {
            let (kind, corner, t) = split_entry(e);
            if kind != KIND_TRIANGLE || nt == RING {
                continue;
            }
            let [lo, hi] = self.boxes[t as usize];
            triangles[nt] = (t, corner, lo, hi);
            nt += 1;
            ring_lo = ring_lo.min(lo);
            ring_hi = ring_hi.max(hi);
            let v = self.setup.triangles[t as usize].v;
            let flags = c.flags[t as usize];
            for k in [corner, (corner + 2) % 3] {
                if flags & (1 << k) == 0 || ne == RING {
                    continue;
                }
                let (a, b) = (v[k as usize], v[((k + 1) % 3) as usize]);
                let (xa, xb) = (self.x[a as usize], self.x[b as usize]);
                edges[ne] = (a, b, xa.min(xb), xa.max(xb));
                ne += 1;
            }
        }
        let own = &bounds[c.patch(i)];
        for &q in &list[..*count as usize] {
            let b = &bounds[q as usize];
            let margin = own.closing(b, frame);
            let reach = c.reach + margin;
            if !overlap(ring_lo, ring_hi, b.min, b.max, reach) {
                continue;
            }
            let [s0, s1, t0, t1, _, _] = c.patches[q as usize];
            // As a corner of a triangle: the patch's slots near the slot's triangles.
            for &p in &c.patch_slots[s0 as usize..s1 as usize] {
                let xp = self.x[p as usize];
                if !overlap(xp, xp, ring_lo, ring_hi, reach) {
                    continue;
                }
                for &(t, corner, lo, hi) in &triangles[..nt] {
                    if !overlap(xp, xp, lo, hi, reach) {
                        continue;
                    }
                    if let Some((mut contact, key)) = self.vertex_triangle(p, t, margin) {
                        // A vertex on an edge or a corner of `t` that is not `i`'s: no part.
                        contact.corner = corner + 1;
                        if contact.w[contact.corner as usize] != 0.0 {
                            finder.add(contact, key);
                        }
                    }
                }
            }
            // The patch's triangles: as the vertex of a vertex–triangle contact, and as an end of
            // an edge–edge contact with their edges.
            for &t2 in &c.patch_triangles[t0 as usize..t1 as usize] {
                let [lo2, hi2] = self.boxes[t2 as usize];
                if !overlap(ring_lo, ring_hi, lo2, hi2, reach) {
                    continue;
                }
                if overlap(xi, xi, lo2, hi2, reach)
                    && let Some((contact, key)) = self.vertex_triangle(i, t2, margin)
                {
                    finder.add(contact, key);
                }
                let v2 = self.setup.triangles[t2 as usize].v;
                let flags2 = c.flags[t2 as usize];
                for &(a, b, elo, ehi) in &edges[..ne] {
                    if !overlap(elo, ehi, lo2, hi2, reach) {
                        continue;
                    }
                    for k2 in 0..3 {
                        if flags2 & (1 << k2) == 0 {
                            continue;
                        }
                        let other = [v2[k2], v2[(k2 + 1) % 3]];
                        let (xc, xd) = (self.x[other[0] as usize], self.x[other[1] as usize]);
                        if !overlap(elo, ehi, xc.min(xd), xc.max(xd), reach) {
                            continue;
                        }
                        if let Some((mut contact, key)) = self.edge_edge([a, b], other, margin) {
                            contact.corner =
                                contact.v.iter().position(|&s| s == i).unwrap_or(0) as u32;
                            finder.add(contact, key);
                        }
                    }
                }
            }
        }
        finder.list.measure_first(self.x);
        finder.list
    }

    /// The lists of the slots of patch `p` with its candidates `candidates` ([`Scene::find`] for
    /// each, bit for bit), into `search.rings[..search.used]`. See [`ClothContacts::detect`].
    fn find_patch(
        &self,
        p: usize,
        bounds: &[PatchBounds],
        (count, list): &(u32, [u32; MAX_CANDIDATES]),
        frame: f32,
        search: &mut Search,
    ) {
        let c = self.collision;
        search.used = 0;
        if *count == 0 {
            return;
        }
        let [s0, s1, _, _, _, _] = c.patches[p];
        for &i in &c.patch_slots[s0 as usize..s1 as usize] {
            if c.pinned(i) {
                continue;
            }
            if search.used == search.rings.len() {
                search.rings.push(Ring::default());
            }
            let ring = &mut search.rings[search.used];
            search.used += 1;
            self.ring(i, ring);
        }
        let own = &bounds[p];
        let Search {
            rings,
            used,
            near,
            slots,
            triangles,
            ..
        } = search;
        let rings = &mut rings[..*used];
        for &q in &list[..*count as usize] {
            let b = &bounds[q as usize];
            let margin = own.closing(b, frame);
            let reach = c.reach + margin;
            near.clear();
            near.extend((0..rings.len()).filter(|&r| {
                let ring = &rings[r];
                overlap(ring.lo, ring.hi, b.min, b.max, reach)
            }));
            if near.is_empty() {
                continue;
            }
            // The candidate's slots and triangles within the reach of the patch's region (each
            // ring lies in it, so a test against a ring fails for the others).
            let [t0, t1] = [c.patches[q as usize][0], c.patches[q as usize][1]];
            slots.clear();
            slots.extend(
                c.patch_slots[t0 as usize..t1 as usize]
                    .iter()
                    .copied()
                    .filter(|&s| {
                        let xs = self.x[s as usize];
                        overlap(xs, xs, own.min, own.max, reach)
                    }),
            );
            let [t0, t1] = [c.patches[q as usize][2], c.patches[q as usize][3]];
            triangles.clear();
            triangles.extend(
                c.patch_triangles[t0 as usize..t1 as usize]
                    .iter()
                    .copied()
                    .filter(|&t| {
                        let [lo, hi] = self.boxes[t as usize];
                        overlap(own.min, own.max, lo, hi, reach)
                    }),
            );
            // As a corner of a triangle: the candidate's slots near the rings' triangles.
            for &s in slots.iter() {
                let xs = self.x[s as usize];
                let stamp = search_next(
                    &mut search.stamp,
                    &mut search.by_triangle,
                    &mut search.by_edge,
                );
                for &r in near.iter() {
                    let ring = &mut rings[r];
                    if !overlap(xs, xs, ring.lo, ring.hi, reach) {
                        continue;
                    }
                    for k in 0..ring.triangles.len() {
                        let (t, corner, lo, hi) = ring.triangles[k];
                        if !overlap(xs, xs, lo, hi, reach) {
                            continue;
                        }
                        let kept = &mut search.by_triangle[t as usize];
                        if kept.0 != stamp {
                            *kept = (stamp, self.vertex_triangle(s, t, margin));
                        }
                        if let Some((mut contact, key)) = kept.1 {
                            // A vertex on an edge or a corner of `t` that is not the slot's: no
                            // part.
                            contact.corner = corner + 1;
                            if contact.w[contact.corner as usize] != 0.0 {
                                ring.finder.add(contact, key);
                            }
                        }
                    }
                }
            }
            // The candidate's triangles: each slot as the vertex of a vertex–triangle contact, and
            // its edges against theirs.
            for &t2 in triangles.iter() {
                let [lo2, hi2] = self.boxes[t2 as usize];
                let v2 = self.setup.triangles[t2 as usize].v;
                let flags2 = c.flags[t2 as usize];
                let mut others = [(0u32, 0u32, Vec3::ZERO, Vec3::ZERO, 0u32); 3];
                let mut owned = 0;
                for k2 in 0..3 {
                    if flags2 & (1 << k2) == 0 {
                        continue;
                    }
                    let (a, b) = (v2[k2], v2[(k2 + 1) % 3]);
                    let (xc, xd) = (self.x[a as usize], self.x[b as usize]);
                    let stamp = search_next(
                        &mut search.stamp,
                        &mut search.by_triangle,
                        &mut search.by_edge,
                    );
                    others[owned] = (a, b, xc.min(xd), xc.max(xd), stamp);
                    owned += 1;
                }
                for &r in near.iter() {
                    let ring = &mut rings[r];
                    if !overlap(ring.lo, ring.hi, lo2, hi2, reach) {
                        continue;
                    }
                    let i = ring.slot;
                    let xi = self.x[i as usize];
                    if overlap(xi, xi, lo2, hi2, reach)
                        && let Some((contact, key)) = self.vertex_triangle(i, t2, margin)
                    {
                        ring.finder.add(contact, key);
                    }
                    // The triangle's edges near the ring (an edge of the ring near one is).
                    let mut close = [0usize; 3];
                    let mut nc = 0;
                    for (f, &(_, _, flo, fhi, _)) in others[..owned].iter().enumerate() {
                        if overlap(ring.lo, ring.hi, flo, fhi, reach) {
                            close[nc] = f;
                            nc += 1;
                        }
                    }
                    if nc == 0 {
                        continue;
                    }
                    for e in 0..ring.edges.len() {
                        let (a, b, elo, ehi, id) = ring.edges[e];
                        if !overlap(elo, ehi, lo2, hi2, reach) {
                            continue;
                        }
                        for &f in &close[..nc] {
                            let (c0, c1, flo, fhi, stamp) = others[f];
                            if !overlap(elo, ehi, flo, fhi, reach) {
                                continue;
                            }
                            let kept = &mut search.by_edge[f][id as usize];
                            if kept.0 != stamp {
                                *kept = (stamp, self.edge_edge([a, b], [c0, c1], margin));
                            }
                            if let Some((mut contact, key)) = kept.1 {
                                contact.corner =
                                    contact.v.iter().position(|&s| s == i).unwrap_or(0) as u32;
                                ring.finder.add(contact, key);
                            }
                        }
                    }
                }
            }
        }
    }

    /// The triangles and edges of slot `i` as [`Scene::find`] takes them, into `ring` (with an
    /// empty list).
    fn ring(&self, i: u32, ring: &mut Ring) {
        let c = self.collision;
        let xi = self.x[i as usize];
        ring.slot = i;
        ring.triangles.clear();
        ring.edges.clear();
        ring.lo = xi;
        ring.hi = xi;
        ring.finder.list.count = 0;
        for &e in self.setup.entries(i as usize) {
            let (kind, corner, t) = split_entry(e);
            if kind != KIND_TRIANGLE || ring.triangles.len() == RING {
                continue;
            }
            let [lo, hi] = self.boxes[t as usize];
            ring.triangles.push((t, corner, lo, hi));
            ring.lo = ring.lo.min(lo);
            ring.hi = ring.hi.max(hi);
            let v = self.setup.triangles[t as usize].v;
            let flags = c.flags[t as usize];
            for k in [corner, (corner + 2) % 3] {
                if flags & (1 << k) == 0 || ring.edges.len() == RING {
                    continue;
                }
                let (a, b) = (v[k as usize], v[((k + 1) % 3) as usize]);
                let (xa, xb) = (self.x[a as usize], self.x[b as usize]);
                ring.edges.push((a, b, xa.min(xb), xa.max(xb), 3 * t + k));
            }
        }
    }
}

/// Adds the cloth contacts of a slot at `xi` to its block (ticket 46): the force (minus the
/// gradient) and the Hessian in, the same with the contacts out. `x` are the positions now,
/// `snapshot` at the start of the iteration (for the slots of `colour`, the slot's own colour),
/// `previous` at the start of the step, `free` the Newton step of the block without the contacts,
/// `epsilon` the step's static friction range. The contact part of `solve` in `solver.wgsl`.
///
/// A contact acts while its distance `d = n · g` is below `r` or the step without it would take
/// it below (as the body's contact, ticket 31): `½ k (r − d)²` along `n`, the block `k wᵢ² n nᵀ`.
/// Friction is the body's, on the gap's motion along the surface since the start of the step,
/// with the normal force `k (r − d)` (at most `k r`). Where other slots of the contact are of the
/// slot's colour (they move in the same dispatch), the slot closes its share of the gap: the
/// force over the number of them with itself, the block as it is. Without that, two layers whose
/// slots have the same colours (two meshes of one lattice) closed the gap twice in each
/// iteration and never came to rest (RMS 6 mm/s, ten times the rest rule's, on a sheet on a
/// drum).
#[allow(clippy::too_many_arguments)]
pub fn add_cloth_contacts(
    force: glam::Vec3,
    hessian: glam::Mat3,
    xi: Vec3,
    list: &[ClothContact],
    x: &[Vec3],
    snapshot: &[Vec3],
    previous: &[Vec3],
    contacts: &[Contact],
    colour: std::ops::Range<u32>,
    epsilon: f32,
) -> (glam::Vec3, glam::Mat3) {
    let (mut force, mut hessian) = (force, hessian);
    let free = crate::energy::solve3(hessian, force);
    for contact in list {
        let corner = contact.corner as usize;
        let wi = contact.w[corner];
        let n = Vec3::from_array(contact.n);
        // The slot itself, the others of its colour from the snapshot (the slots of a contact
        // are four different ones).
        let own = contact.v[corner];
        let gap = contact.gap(|s| {
            if s == own {
                xi
            } else if colour.contains(&s) {
                snapshot[s as usize]
            } else {
                x[s as usize]
            }
        });
        let d = n.dot(gap);
        let pair = contact.pair(contacts);
        let r = pair.radius;
        let ahead = match free {
            Some(step) => d + n.dot(step) * wi,
            None => d,
        };
        if !(d < r || ahead < r) {
            continue;
        }
        // The slots of the contact that move in this dispatch (the slot's own colour) each close
        // their share of the gap: each closing all of it, they would overshoot together and swing
        // (a damped Jacobi step; across colours the contact is Gauss–Seidel, as the elements).
        let mut moving = 0u32;
        for k in 0..4 {
            if contact.w[k] != 0.0 && colour.contains(&contact.v[k]) {
                moving += 1;
            }
        }
        let share = 1.0 / moving.max(1) as f32;
        // An edge–edge contact: its first weight is a share of an edge, not 1.
        let k = if contact.w[0] == 1.0 {
            pair.stiffness
        } else {
            pair.stiffness * EDGE_SHARE
        };
        let depth = r - d;
        force += n * (k * depth * wi * share);
        hessian += crate::energy::outer(n, n * (k * wi * wi));
        let lambda = k * depth.max(0.0).min(r);
        let mu = pair.friction;
        if !(lambda > 0.0 && mu > 0.0) {
            continue;
        }
        let before = contact.gap(|s| previous[s as usize]);
        let (u, c) = crate::energy::friction(gap - before, n, mu, lambda, epsilon);
        force -= u * (c * wi * share);
        hessian += crate::energy::tangent_block(n, c * wi * wi);
    }
    (force, hessian)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_point_of_a_triangle_is_in_the_right_region() {
        let a = Vec3::ZERO;
        let b = Vec3::new(1.0, 0.0, 0.0);
        let c = Vec3::new(0.0, 1.0, 0.0);
        let near = |x: Vec3| nearest_on_triangle(x, a, b, c);
        assert_eq!(near(Vec3::new(0.25, 0.25, 0.3)), (0, 0.25, 0.25));
        assert_eq!(near(Vec3::new(-1.0, -1.0, 0.1)), (4, 0.0, 0.0));
        assert_eq!(near(Vec3::new(2.0, -0.1, 0.0)), (5, 1.0, 0.0));
        assert_eq!(near(Vec3::new(-0.1, 2.0, 0.0)), (6, 0.0, 1.0));
        assert_eq!(near(Vec3::new(0.5, -1.0, 0.0)), (1, 0.5, 0.0));
        assert_eq!(near(Vec3::new(-1.0, 0.5, 0.0)), (3, 0.0, 0.5));
        let (region, v, w) = near(Vec3::new(1.0, 1.0, 0.0));
        assert_eq!(region, 2);
        assert!((v - 0.5).abs() < 1e-6 && (w - 0.5).abs() < 1e-6);
    }

    /// An edge-edge contact pushes with [`EDGE_SHARE`] of a vertex's stiffness (v2 ticket 41).
    #[test]
    fn an_edge_contact_pushes_with_its_share() {
        let slot = Contact {
            distance: 0.0,
            friction: 0.0,
            stiffness: 100.0,
            radius: 0.001,
        };
        let contacts = [slot; 4];
        // All four at one point: the depth is the whole contact distance.
        let x = [Vec3::ZERO; 4];
        let push = |w: [f32; 4]| {
            let contact = ClothContact {
                v: [0, 1, 2, 3],
                w,
                n: [0.0, 0.0, 1.0],
                corner: 0,
            };
            let (force, _) = add_cloth_contacts(
                glam::Vec3::ZERO,
                glam::Mat3::ZERO,
                Vec3::ZERO,
                &[contact],
                &x,
                &x,
                &x,
                &contacts,
                0..1,
                1.0e-4,
            );
            force.z / w[0]
        };
        let vertex = push([1.0, -0.2, -0.3, -0.5]);
        let edge = push([0.5, 0.5, -0.5, -0.5]);
        assert!(vertex > 0.0);
        assert!((edge - vertex * EDGE_SHARE).abs() < 1e-6 * vertex);
    }

    #[test]
    fn a_list_keeps_the_nearest_contacts_in_order() {
        let mut finder = Finder::default();
        let contact = |s: u32| ClothContact {
            v: [s, 0, 0, 0],
            ..ClothContact::zeroed()
        };
        for (s, key) in [(1, 5.0), (2, 1.0), (3, 3.0), (4, 9.0), (5, 3.0)] {
            finder.add(contact(s), key);
        }
        let firsts: Vec<u32> = finder.list.contacts().iter().map(|c| c.v[0]).collect();
        assert_eq!(firsts, [2, 3, 5, 1, 4]);
        for s in 10..30 {
            finder.add(contact(s), 2.0);
        }
        assert_eq!(finder.list.count as usize, MAX_CONTACTS);
        let firsts: Vec<u32> = finder.list.contacts().iter().map(|c| c.v[0]).collect();
        assert_eq!(firsts.len(), MAX_CONTACTS);
        assert_eq!(firsts[0], 2);
        assert!(
            firsts[1..]
                .iter()
                .copied()
                .eq(10..10 + MAX_CONTACTS as u32 - 1)
        );
    }
}
