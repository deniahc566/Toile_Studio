//! The strain of the cloth for the fit map (ticket 33): the CPU reference of the GPU kernel in
//! `toile-render` (`fit_map.wgsl`, `slot_strain`). f32, written operation by operation like the
//! kernel, so the two agree to rounding (the browser test compares them).
//!
//! - A triangle's strain is the larger stretch of the cloth along the warp or the weft, in %:
//!   `(max(|F_warp|, |F_weft|) − 1) × 100`, with `F_warp` and `F_weft` the columns of the
//!   deformation gradient in the warp/weft frame ([`Triangle::dm_inv`], the rest shape). A
//!   compressed triangle has a negative strain; a shear without stretch along the threads has 0.
//!   With a stretch limit the value is [`KNIT_OFFSET`] + the share of the limit.
//! - A slot's strain is the mean of its triangles' strains, weighted by their rest area (the
//!   triangles in [`triangle_adjacency`] order: the order of the adjacency, as the GPU reads them).
//!
//! **Ticket 27 (nonlinear stretch).** The solver's positions follow the fabric's stretch law, so
//! with a load–strain curve the stretch from the positions is the strain the curve predicts. If
//! the map must show another measure (for example the strain the curve gives for the stress),
//! change [`map_strain`] here and `map_strain` in `crates/render/src/fit_map.wgsl` the same way;
//! the browser test (`browser-test-fit.mjs`) compares the two.

use glam::Vec3;

use crate::setup::{ClothSetup, KIND_TRIANGLE, Triangle, split_entry};

/// A fabric with a stretch limit (v2 ticket 37: a knit) is judged by how much of that limit it
/// uses: its value is this plus the share in %, so that the view knows which it is. A cloth slot
/// belongs to one piece, so a slot's mean never mixes the two.
pub const KNIT_OFFSET: f32 = 1000.0;

/// The strain the map shows for a triangle whose warp and weft are stretched by these ratios
/// (`|F_warp|`, `|F_weft|`; 1: the rest length), in %. The hook of ticket 27.
pub fn map_strain(stretch_warp: f32, stretch_weft: f32) -> f32 {
    (stretch_warp.max(stretch_weft) - 1.0) * 100.0
}

/// The strain of a triangle at `x` (its corners' positions, metres), in % ([`map_strain`]).
pub fn triangle_strain(t: &Triangle, x: [Vec3; 3]) -> f32 {
    let [a, b, c, d] = t.dm_inv;
    let e1 = x[1] - x[0];
    let e2 = x[2] - x[0];
    let fw = e1 * a + e2 * c;
    let ff = e1 * b + e2 * d;
    let strain = map_strain(fw.dot(fw).sqrt(), ff.dot(ff).sqrt());
    let limit = stretch_limit(t);
    if limit > 0.0 {
        KNIT_OFFSET + strain * 100.0 / limit
    } else {
        strain
    }
}

/// The stretch limit of a triangle's fabric, % (0: none), from the Green strain that the solver
/// has. The kernel gets this number.
pub fn stretch_limit(t: &Triangle) -> f32 {
    let lock = t.stiffness[3];
    if lock > 0.0 {
        ((1.0 + 2.0 * lock).sqrt() - 1.0) * 100.0
    } else {
        0.0
    }
}

/// The weight of a triangle in its slots' mean: its rest area (up to a constant factor), from
/// the inverse rest shape. 0 for a triangle with no area (it has no rest shape).
pub fn triangle_weight(t: &Triangle) -> f32 {
    let [a, b, c, d] = t.dm_inv;
    let det = a * d - b * c;
    if det != 0.0 { 1.0 / det.abs() } else { 0.0 }
}

/// The triangles of each slot, as the GPU kernel reads them: `slot_count + 1` offsets into this
/// array, then the triangle indices (each slot's triangles in its adjacency order). A held slot
/// (v2 ticket 21: a collar, laid by geometry) has none, so its strain is 0: its cloth is not
/// stretched by anything that the map could say.
pub fn triangle_adjacency(setup: &ClothSetup) -> Vec<u32> {
    let held = setup.held_slots();
    let count = setup.vertex_count();
    let mut lists: Vec<u32> = Vec::new();
    let mut offsets = Vec::with_capacity(count + 1);
    for (slot, &held) in held.iter().enumerate() {
        offsets.push(lists.len() as u32);
        if held {
            continue;
        }
        lists.extend(setup.entries(slot).iter().filter_map(|&entry| {
            let (kind, _, element) = split_entry(entry);
            (kind == KIND_TRIANGLE).then_some(element)
        }));
    }
    offsets.push(lists.len() as u32);
    let base = offsets.len() as u32;
    offsets
        .into_iter()
        .map(|offset| offset + base)
        .chain(lists)
        .collect()
}

/// The strain of each slot at `x` (one position per slot, metres), in %: the rest-area-weighted
/// mean of its triangles' strains (0 for a slot without a triangle). The same operations as the
/// GPU kernel `slot_strain`.
pub fn slot_strains(setup: &ClothSetup, x: &[Vec3]) -> Vec<f32> {
    let adjacency = triangle_adjacency(setup);
    let count = setup.vertex_count().min(x.len());
    (0..count)
        .map(|slot| {
            let (first, last) = (adjacency[slot], adjacency[slot + 1]);
            let mut sum = 0.0f32;
            let mut weight = 0.0f32;
            for e in first..last {
                let t = &setup.triangles[adjacency[e as usize] as usize];
                let w = triangle_weight(t);
                if w > 0.0 {
                    let corners = [0, 1, 2].map(|i| x[t.v[i] as usize]);
                    sum += w * triangle_strain(t, corners);
                    weight += w;
                }
            }
            if weight > 0.0 { sum / weight } else { 0.0 }
        })
        .collect()
}

/// The strains of one cloth again and again (the fit map without the kernel, on the page: ticket
/// 41): [`slot_strains`]'s numbers bit for bit, with what does not change made once (each slot's
/// triangles that have a rest area, and each triangle's weight). For new positions each triangle's
/// strain is made once, then each slot sums its own in [`slot_strains`]'s order.
#[derive(Debug, Clone)]
pub struct SlotStrains {
    /// `slot_count + 1` offsets into `entries`.
    offsets: Vec<u32>,
    /// Each slot's triangles with a rest area, in its adjacency order.
    entries: Vec<u32>,
    /// Each triangle's weight ([`triangle_weight`]).
    weights: Vec<f32>,
    /// Each triangle's strain at the last positions (0 without a rest area), and each slot's.
    triangles: Vec<f32>,
    slots: Vec<f32>,
}

impl SlotStrains {
    pub fn new(setup: &ClothSetup) -> Self {
        let adjacency = triangle_adjacency(setup);
        let weights: Vec<f32> = setup.triangles.iter().map(triangle_weight).collect();
        let count = setup.vertex_count();
        let mut offsets = Vec::with_capacity(count + 1);
        let mut entries = Vec::new();
        for slot in 0..count {
            offsets.push(entries.len() as u32);
            let (first, last) = (adjacency[slot], adjacency[slot + 1]);
            entries.extend(
                adjacency[first as usize..last as usize]
                    .iter()
                    .filter(|&&t| weights[t as usize] > 0.0),
            );
        }
        offsets.push(entries.len() as u32);
        Self {
            offsets,
            entries,
            weights,
            triangles: Vec::new(),
            slots: Vec::new(),
        }
    }

    /// The strain of each slot at `x` (one position per slot of the setup this was made for), %.
    pub fn of(&mut self, setup: &ClothSetup, x: &[Vec3]) -> &[f32] {
        self.triangles.clear();
        self.triangles
            .extend(setup.triangles.iter().zip(&self.weights).map(|(t, &w)| {
                if w > 0.0 {
                    triangle_strain(t, [0, 1, 2].map(|i| x[t.v[i] as usize]))
                } else {
                    0.0
                }
            }));
        self.slots.clear();
        for slot in self.offsets.windows(2) {
            let mut sum = 0.0f32;
            let mut weight = 0.0f32;
            for &t in &self.entries[slot[0] as usize..slot[1] as usize] {
                let w = self.weights[t as usize];
                sum += w * self.triangles[t as usize];
                weight += w;
            }
            self.slots
                .push(if weight > 0.0 { sum / weight } else { 0.0 });
        }
        &self.slots
    }

    /// The strains that [`SlotStrains::of`] made last.
    pub fn last(&self) -> &[f32] {
        &self.slots
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::{grain, piece, strip};
    use crate::{ClothSetup, Fabric};
    use glam::DVec2;

    /// A 120 × 40 mm strip along the pattern's x axis, 10 mm edges, its warp at `degrees`.
    fn setup(degrees: f64) -> ClothSetup {
        let mesh = strip(DVec2::X, 0.0, 120.0, 40.0, &[], 10.0);
        let (warp, weft) = grain(degrees);
        let positions = mesh
            .positions
            .iter()
            .map(|p| Vec3::new(p.x as f32, -p.y as f32, 0.0) * 1.0e-3)
            .collect();
        ClothSetup::build(&[piece(
            &mesh,
            Fabric::COTTON,
            (warp, weft),
            positions,
            Vec::new(),
        )])
    }

    #[test]
    fn a_knit_shows_its_share_of_the_stretch_limit() {
        // v2 ticket 37: 20 % of a limit of 50 % is 40 % of it, marked by KNIT_OFFSET.
        let mesh = strip(DVec2::X, 0.0, 120.0, 40.0, &[], 10.0);
        let (warp, weft) = grain(0.0);
        let positions = mesh
            .positions
            .iter()
            .map(|p| Vec3::new(p.x as f32, -p.y as f32, 0.0) * 1.0e-3)
            .collect();
        let knit = Fabric {
            stretch_limit: 50.0,
            ..Fabric::COTTON
        };
        let setup = ClothSetup::build(&[piece(&mesh, knit, (warp, weft), positions, Vec::new())]);
        for s in slot_strains(&setup, &stretched(&setup, 0.0, 0.2, 0.0)) {
            assert!((s - (KNIT_OFFSET + 40.0)).abs() < 0.01, "{s}");
        }
    }

    /// Each slot's position with the pattern stretched by `warp` and `weft` (ratios − 1) along
    /// the grain of `degrees`, then turned in 3D.
    fn stretched(setup: &ClothSetup, degrees: f64, warp: f64, weft: f64) -> Vec<Vec3> {
        let (w, f) = grain(degrees);
        let turn = glam::DQuat::from_euler(glam::EulerRot::YXZ, 0.7, -0.4, 0.2);
        setup
            .pattern
            .iter()
            .map(|&[x, y]| {
                let p = DVec2::new(x as f64, y as f64) * 1.0e-3;
                let q = w * p.dot(w) * (1.0 + warp) + f * p.dot(f) * (1.0 + weft);
                (turn * glam::DVec3::new(q.x, -q.y, 0.0) + glam::DVec3::new(0.1, 1.2, 0.3))
                    .as_vec3()
            })
            .collect()
    }

    /// The page's cache gives the reference's strains bit for bit, also after the positions change.
    #[test]
    fn slot_strains_of_the_cache_are_the_reference_bit_for_bit() {
        let setup = setup(30.0);
        let mut cache = SlotStrains::new(&setup);
        for (k, (warp, weft)) in [(0.08, 0.02), (-0.03, 0.05), (0.0, 0.0)]
            .into_iter()
            .enumerate()
        {
            // Each slot moved its own way too, so no two triangles have the same strain.
            let x: Vec<Vec3> = stretched(&setup, 30.0, warp, weft)
                .iter()
                .enumerate()
                .map(|(i, p)| *p + Vec3::splat(((i * 7 + k) % 5) as f32 * 1.0e-4))
                .collect();
            let reference = slot_strains(&setup, &x);
            let cached = cache.of(&setup, &x).to_vec();
            assert_eq!(
                cached.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
                reference.iter().map(|s| s.to_bits()).collect::<Vec<_>>()
            );
            assert_eq!(cache.last(), &reference[..]);
        }
    }

    #[test]
    fn a_strip_stretched_along_the_threads_has_the_larger_stretch() {
        for degrees in [0.0, 30.0, 90.0] {
            let setup = setup(degrees);
            for (warp, weft, expected) in [
                (0.08, 0.02, 8.0),
                (0.02, 0.05, 5.0),
                (0.0, 0.0, 0.0),
                (-0.03, -0.01, -1.0),
            ] {
                let x = stretched(&setup, degrees, warp, weft);
                let strains = slot_strains(&setup, &x);
                assert_eq!(strains.len(), setup.vertex_count());
                for s in strains {
                    assert!(
                        (s - expected).abs() < 2.0e-3,
                        "{degrees}°, warp {warp}, weft {weft}: {s} %"
                    );
                }
            }
        }
    }

    #[test]
    fn a_shear_along_the_threads_is_not_a_stretch() {
        // The weft turns toward the warp; the threads keep their length.
        let setup = setup(0.0);
        let (w, f) = grain(0.0);
        let angle = 0.3f64;
        let x: Vec<Vec3> = setup
            .pattern
            .iter()
            .map(|&[x, y]| {
                let p = DVec2::new(x as f64, y as f64) * 1.0e-3;
                let (u, v) = (p.dot(w), p.dot(f));
                let q = w * (u + v * angle.sin()) + f * v * angle.cos();
                Vec3::new(q.x as f32, -q.y as f32, 0.0)
            })
            .collect();
        for s in slot_strains(&setup, &x) {
            assert!(s.abs() < 2.0e-3, "{s} %");
        }
    }

    #[test]
    fn a_slot_has_the_area_weighted_mean_of_its_triangles() {
        // Stretch only the right half of the strip by 10 % along the warp (grainline along x).
        let setup = setup(90.0);
        let x: Vec<Vec3> = setup
            .pattern
            .iter()
            .map(|&[x, y]| {
                let x = x as f64;
                let stretched = if x > 60.0 { 60.0 + (x - 60.0) * 1.1 } else { x };
                Vec3::new(stretched as f32, -y, 0.0) * 1.0e-3
            })
            .collect();
        let strains = slot_strains(&setup, &x);
        let at = |slot: usize| setup.pattern[slot][0];
        for (slot, &s) in strains.iter().enumerate() {
            if at(slot) < 50.0 {
                assert!(s.abs() < 2.0e-3, "left: {s} %");
            } else if at(slot) > 70.0 {
                assert!((s - 10.0).abs() < 2.0e-3, "right: {s} %");
            } else {
                assert!((-1.0e-3..10.001).contains(&s), "middle: {s} %");
            }
        }
        // The kernel's own loop: the weights are the rest areas.
        let triangles = &setup.triangles;
        let areas: f32 = triangles.iter().map(triangle_weight).sum::<f32>() * 0.5;
        assert!((areas - 120.0e-3 * 40.0e-3).abs() < 1.0e-6, "{areas} m²");
    }

    #[test]
    fn the_adjacency_lists_each_slots_triangles() {
        let setup = setup(0.0);
        let adjacency = triangle_adjacency(&setup);
        let count = setup.vertex_count();
        assert_eq!(adjacency[0] as usize, count + 1);
        assert_eq!(
            adjacency[count] as usize,
            adjacency.len(),
            "the last offset ends the array"
        );
        for slot in 0..count {
            let list = &adjacency[adjacency[slot] as usize..adjacency[slot + 1] as usize];
            let mut expected: Vec<u32> = setup
                .triangles
                .iter()
                .enumerate()
                .filter(|(_, t)| t.v[..3].contains(&(slot as u32)))
                .map(|(i, _)| i as u32)
                .collect();
            let mut got = list.to_vec();
            got.sort_unstable();
            expected.sort_unstable();
            assert_eq!(got, expected, "slot {slot}");
        }
    }
}
