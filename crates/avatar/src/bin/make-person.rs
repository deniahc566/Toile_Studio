//! Lays the person that `scripts/make-person.py` prepared on the default mannequin of its kind,
//! and writes `crates/avatar/assets/person/<kind>.person` (v2 ticket 22).
//!
//! `cargo run -p toile-avatar --release --bin make-person -- <folder of the unfitted files>
//! [<folder for the fitted ones>]` (the script runs it, then paints the base layer on the skin)
//!
//! `make-person shots <folder> [<size>...]` writes the fitted people as plain files for a review
//! renderer instead (see `shots`).

use std::path::{Path, PathBuf};

use glam::{DVec3, Vec3};
use toile_avatar::mannequin::Factors;
use toile_avatar::person::{Body, Frame, Material, Person};
use toile_avatar::{BodyKind, Measurement, Shape};

/// The person's own form at the vertex, metres: how far it stands out of the person's smoothed
/// surface along its normal (negative: a hollow).
fn relief(body: &Body) -> Vec<f32> {
    let mut smooth = body.positions.clone();
    body.smooth(&mut smooth, 12, 0.6);
    body.normals(&body.positions)
        .iter()
        .zip(&body.positions)
        .zip(&smooth)
        .map(|((n, p), s)| n.dot(*p - *s))
        .collect()
}

/// The half width, half depth and forward offset of the person's trunk at height `y`.
fn section(body: &Body, y: f64) -> [f64; 3] {
    let (mut width, mut front, mut back) = (0.0f32, f32::MIN, f32::MAX);
    for t in &body.triangles {
        if t.iter().any(|&i| body.arm[i as usize] > 0.4) {
            continue;
        }
        let p = t.map(|i| body.positions[i as usize]);
        for k in 0..3 {
            let (a, b) = (p[k], p[(k + 1) % 3]);
            if (f64::from(a.y) < y) != (f64::from(b.y) < y) {
                let q = a.lerp(b, (y as f32 - a.y) / (b.y - a.y));
                width = width.max(q.x.abs());
                front = front.max(q.z);
                back = back.min(q.z);
            }
        }
    }
    [
        f64::from(width),
        f64::from(front - back) / 2.0,
        f64::from(front + back) / 2.0,
    ]
}

/// The default shape of a kind: the body of its bundled or default mannequin.
fn default_shape(kind: BodyKind) -> Shape {
    Shape::with_factors(kind.default_body(), Factors::ONE)
}

fn fit_to_default(person: &mut Person) {
    let shape = default_shape(person.kind());
    // The person's own sections at the hip, waist and bust lines.
    let mut own = person.frame;
    let [hip, waist, bust] = [4, 5, 6].map(|i| section(&person.body, own.levels[i]));
    own.sections = [hip, hip, waist, bust, bust, bust];
    let mut to = Frame::of(&shape, &own);
    // At the shoulders and the neck the trunk is not the torso's sections: keep the person's
    // widths there and only move forward or back.
    for i in [4, 5] {
        let cz = section(&person.body, own.levels[[7, 8][i - 4]])[2];
        own.sections[i] = [to.sections[i][0], to.sections[i][1], cz];
    }
    // The head stays on the neck: it moves forward or back as the base of the neck does.
    to.head_z = own.head_z + to.sections[5][2] - own.sections[5][2];
    // The arms and legs keep the person's thickness (see `slim_limbs`).
    own.arm_radius = to.arm_radius;
    own.thigh_radius = to.thigh_radius;
    person.frame = own;

    // How deep each vertex lies where cloth lies close: hollows deeper than bumps, so the skin
    // keeps some of its form, and at most 4.5 mm.
    let relief = relief(&person.body);
    person.body.inset = relief
        .iter()
        .map(|&r| (0.002 - r * 0.9).clamp(0.0012, 0.0045))
        .collect();
    // Smoothed over the mesh: a depth that changes from one vertex to the next would print
    // itself into the skin, also where the mesh is finest (on the chest, under the layer).
    for _ in 0..80 {
        let before = person.body.inset.clone();
        for i in 0..before.len() {
            let around = person.body.neighbours(i);
            if !around.is_empty() {
                let mean =
                    around.iter().map(|&j| before[j as usize]).sum::<f32>() / around.len() as f32;
                person.body.inset[i] = 0.5 * before[i] + 0.5 * mean;
            }
        }
    }
    if person.kind() == BodyKind::Male {
        flatten_sides(&mut person.body, [own.levels[4], own.levels[6]]);
    }

    let (mut positions, parts) = person.warp(&to);
    let body = &person.body;
    slim_limbs(body, &shape, &to, &mut positions);
    // Many small rounds: to where the rules want each vertex, the move smoothed over the mesh so
    // that the triangles keep their form and none folds over.
    let start = positions.clone();
    let mut moves = vec![Vec3::ZERO; positions.len()];
    for round in 0..16 {
        let next: Vec<Vec3> = start
            .iter()
            .zip(&moves)
            .enumerate()
            .map(|(i, (&s, &m))| {
                let target = body.target(&shape, i, (s + m).as_dvec3()).as_vec3();
                target - s
            })
            .collect();
        moves = next;
        body.smooth(&mut moves, if round < 12 { 3 } else { 1 }, 0.5);
    }
    for (p, (s, m)) in positions.iter_mut().zip(start.iter().zip(&moves)) {
        *p = *s + *m;
    }
    let mut depth: Vec<f64> = positions
        .iter()
        .map(|p| shape.distance(p.as_dvec3()))
        .collect();
    body.keep_inside(&shape, &mut positions, &mut depth, None, 24);
    round_chest(
        &mut person.body,
        &shape,
        &mut positions,
        shape.line_y(Measurement::Bust) as f32,
    );
    // The unfitted body is symmetric, so its twins are the fitted body's.
    person.body.mirror(&mut positions);

    person.set_positions(positions, parts, to);
}

/// No detail of the chest shows through the base layer. Round each of the two places where the
/// mesh is finest at the bust line (a man's is wider: his finest place lies above the detail), the
/// skin is made as smooth as the skin round it lets it be (its
/// bend evened out, its vertices spread) and then laid where the fit of a size lays skin that is
/// close: on the mannequin's own smooth form.
fn round_chest(body: &mut Body, shape: &Shape, positions: &mut [Vec3], bust: f32) {
    // The radius that is remade, and where the change has faded out, m.
    let (whole, none) = match shape.measurements().kind {
        BodyKind::Female => (0.05, 0.07),
        BodyKind::Male => (0.08, 0.1),
    };
    for side in [1.0f32, -1.0] {
        let normals = body.normals(positions);
        let spacing = |i: usize| {
            let around = body.neighbours(i);
            let sum: f32 = around
                .iter()
                .map(|&j| positions[i].distance(positions[j as usize]))
                .sum();
            sum / around.len().max(1) as f32
        };
        let finest = (0..positions.len())
            .filter(|&i| {
                let p = positions[i];
                !body.neighbours(i).is_empty()
                    && (p.y - bust).abs() < 0.07
                    && (0.04..0.16).contains(&(p.x * side))
                    && normals[i].z > 0.5
            })
            .min_by(|&i, &j| spacing(i).total_cmp(&spacing(j)))
            .expect("skin at the bust line");
        let middle = positions[finest];
        let disc: Vec<(usize, f32)> = (0..positions.len())
            .filter(|&i| !body.neighbours(i).is_empty())
            .filter_map(|i| {
                let d = positions[i].distance(middle);
                let t = ((none - d) / (none - whole)).clamp(0.0, 1.0);
                (t > 0.0).then_some((i, t * t * (3.0 - 2.0 * t)))
            })
            .collect();
        let step = |p: &[Vec3], i: usize| {
            let around = body.neighbours(i);
            let sum: Vec3 = around.iter().map(|&j| p[j as usize]).sum();
            sum / around.len().max(1) as f32 - p[i]
        };
        for _ in 0..8000 {
            let bend: Vec<Vec3> = (0..positions.len())
                .map(|i| {
                    if body.neighbours(i).is_empty() {
                        Vec3::ZERO
                    } else {
                        step(positions, i)
                    }
                })
                .collect();
            for &(i, w) in &disc {
                let around = body.neighbours(i);
                let sum: Vec3 = around.iter().map(|&j| bend[j as usize]).sum();
                positions[i] -= (sum / around.len() as f32 - bend[i]) * (0.4 * w);
            }
        }
        // One depth and one closeness over the disc: the fit of a size lays the skin by them, and
        // would print any difference into it.
        let all: f32 = disc.iter().map(|&(_, w)| w).sum();
        let inset = disc.iter().map(|&(i, w)| body.inset[i] * w).sum::<f32>() / all;
        let close = disc.iter().map(|&(i, w)| body.close[i] * w).sum::<f32>() / all;
        for &(i, w) in &disc {
            body.inset[i] += (inset - body.inset[i]) * w;
            body.close[i] += (close - body.close[i]) * w;
        }
        for &(i, w) in &disc {
            let laid = body.target(shape, i, positions[i].as_dvec3()).as_vec3();
            positions[i] = positions[i].lerp(laid, w);
        }
    }
}

/// A man's sides are flatter than the mannequin's at the chest and the hips: there the skin
/// lies deeper, as far as the rule for cloth that lies close lets it (6 mm).
fn flatten_sides(body: &mut Body, levels: [f64; 2]) {
    /// How deep the sides lie, metres.
    const DEEP: f32 = 0.0058;
    let normals = body.normals(&body.positions);
    for ((inset, p), n) in body.inset.iter_mut().zip(&body.positions).zip(normals) {
        let side = ((n.x.abs() - 0.5) / 0.4).clamp(0.0, 1.0);
        let band = levels
            .iter()
            .map(|&level| {
                (1.0 - ((f64::from(p.y) - level).abs() as f32 - 0.05) / 0.07).clamp(0.0, 1.0)
            })
            .fold(0.0, f32::max);
        *inset += side * band * (DEEP - *inset).max(0.0);
    }
}

/// Makes an arm or a leg that is thicker than the mannequin's as much thinner as needed, ring by
/// ring around its bone, so that it keeps its form: pushing only the places that stick out would
/// give it the mannequin's form.
fn slim_limbs(body: &Body, shape: &Shape, frame: &Frame, positions: &mut [Vec3]) {
    /// The length of a ring along the bone, metres.
    const RING: f64 = 0.02;
    let limbs = [
        [frame.shoulder, frame.elbow, frame.wrist],
        [frame.hip, frame.knee, frame.ankle],
    ];
    for (kind, joints) in limbs.into_iter().enumerate() {
        let first = joints[0].distance(joints[1]);
        let length = first + joints[1].distance(joints[2]);
        let rings = (length / RING).ceil() as usize + 1;
        // For each vertex of the limb: its place along the bone, the point of the bone next to it
        // and how much of the change it takes.
        let mut found: Vec<(usize, f64, DVec3, f64)> = Vec::new();
        for (i, p) in positions.iter().enumerate() {
            let p = p.as_dvec3();
            let left = DVec3::new(p.x.abs(), p.y, p.z);
            let weight = if kind == 0 {
                f64::from(((body.arm[i] - 0.6) / 0.35).clamp(0.0, 1.0))
            } else if body.arm[i] < 0.1 {
                ((frame.levels[3] - 0.01 - left.y) / 0.05).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if weight <= 0.0 || !body.covered[i] {
                continue;
            }
            // The nearer of the two bones.
            let near = [0, 1].map(|b| {
                let (from, to) = (joints[b], joints[b + 1]);
                let t = ((left - from).dot(to - from) / from.distance_squared(to)).clamp(0.0, 1.0);
                let along = if b == 0 { 0.0 } else { first } + t * from.distance(to);
                (from.lerp(to, t), along)
            });
            let pick = usize::from(left.distance(near[1].0) < left.distance(near[0].0));
            let side = DVec3::new(if p.x < 0.0 { -1.0 } else { 1.0 }, 1.0, 1.0);
            found.push((i, near[pick].1, near[pick].0 * side, weight));
        }
        // The person's limb is not centred on its bone, the mannequin's is: move each ring's
        // middle onto the bone first, so that one side does not make the whole ring thin.
        let mut low: Vec<[DVec3; 2]> = vec![[DVec3::MAX, DVec3::MIN]; rings];
        for &(i, along, axis, _) in &found {
            let p = positions[i].as_dvec3();
            let side = DVec3::new(if p.x < 0.0 { -1.0 } else { 1.0 }, 1.0, 1.0);
            let off = (p - axis) * side;
            let [min, max] = &mut low[(along / RING) as usize];
            *min = min.min(off);
            *max = max.max(off);
        }
        let mut middle: Vec<DVec3> = low
            .into_iter()
            .map(|[min, max]| {
                if min.x > max.x {
                    DVec3::ZERO
                } else {
                    (min + max) * 0.5
                }
            })
            .collect();
        for _ in 0..6 {
            let before = middle.clone();
            for k in 1..rings - 1 {
                middle[k] = 0.25 * before[k - 1] + 0.5 * before[k] + 0.25 * before[k + 1];
            }
        }
        for &(i, along, _, weight) in &found {
            let at = (along / RING - 0.5).max(0.0);
            let k = (at as usize).min(rings - 2);
            let shift = middle[k].lerp(middle[k + 1], (at - k as f64).clamp(0.0, 1.0));
            let p = positions[i].as_dvec3();
            let side = DVec3::new(if p.x < 0.0 { -1.0 } else { 1.0 }, 1.0, 1.0);
            positions[i] = (p - shift * side * weight).as_vec3();
        }
        // The most that each vertex may stay away from the bone, and the factor of each ring: all
        // but the widest quarter fit; those are pushed in.
        let mut factors: Vec<Vec<f64>> = vec![Vec::new(); rings];
        for &(i, along, axis, _) in &found {
            let p = positions[i].as_dvec3();
            let inside = |s: f64| shape.distance(axis.lerp(p, s)) <= -0.0012;
            let mut s = 1.0;
            if !inside(1.0) {
                let (mut low, mut high) = (0.6, 1.0);
                for _ in 0..10 {
                    let middle = 0.5 * (low + high);
                    if inside(middle) {
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
                s = low;
            }
            factors[(along / RING) as usize].push(s);
        }
        let mut factor: Vec<f64> = factors
            .into_iter()
            .map(|mut ring| {
                ring.sort_by(f64::total_cmp);
                // A leg is seen below a hem: its ring takes the factor that fits nearly all of
                // it, so that no part is pressed flat against the mannequin's form.
                let part = if kind == 0 {
                    ring.len() / 4
                } else {
                    ring.len() / 25
                };
                ring.get(part).copied().unwrap_or(1.0)
            })
            .collect();
        for _ in 0..if kind == 0 { 6 } else { 14 } {
            let before = factor.clone();
            for k in 1..rings - 1 {
                factor[k] = 0.25 * before[k - 1] + 0.5 * before[k] + 0.25 * before[k + 1];
            }
        }
        for (i, along, axis, weight) in found {
            let at = along / RING - 0.5;
            let k = (at.max(0.0) as usize).min(rings - 2);
            let t = (at - k as f64).clamp(0.0, 1.0);
            let s = factor[k] + (factor[k + 1] - factor[k]) * t;
            let p = positions[i].as_dvec3();
            positions[i] = axis.lerp(p, 1.0 + (s - 1.0) * weight).as_vec3();
        }
    }
}

/// Finds how open each vertex of the person is: the light from around that the person's own
/// form keeps away (the eyelids, the nose, under the chin and the hair). `skin`: the body's,
/// found before with the default hair (kept).
fn occlusion(person: &mut Person, skin: Option<&[f32]>) {
    let surfaces = person.surfaces().to_vec();
    let body = &person.body;
    let materials: Vec<Material> = surfaces[1..].iter().map(|s| s.material).collect();
    let parts: Vec<&[Vec3]> = (0..materials.len()).map(|i| person.part(i)).collect();
    let triangles = |m: Material| -> Vec<[Vec3; 3]> {
        let Some(i) = materials.iter().position(|&own| own == m) else {
            return Vec::new();
        };
        surfaces[i + 1]
            .indices
            .chunks_exact(3)
            .map(|t| [0, 1, 2].map(|k| parts[i][t[k] as usize]))
            .collect()
    };
    let flesh: Vec<[Vec3; 3]> = body
        .triangles
        .iter()
        .map(|t| t.map(|i| body.positions[i as usize]))
        .collect();
    let with = |more: Vec<[Vec3; 3]>| Tree::new([flesh.clone(), more].concat());
    let (hair, lashes, shoes) = (
        // The hair is not shaded by itself: its strands let the light through.
        Tree::new(flesh.clone()),
        with(triangles(Material::Lashes)),
        with(triangles(Material::Shoes)),
    );
    let normals = body.normals(&body.positions);
    let found: Vec<f32> = match skin {
        Some(skin) => {
            let mut found = vec![1.0; body.positions.len()];
            for (&v, &i) in skin.iter().zip(body.render_vertices()) {
                found[i as usize] = v;
            }
            found
        }
        None => {
            let shaded = with(triangles(Material::Hair));
            let open = |i: usize| shaded.open(body.positions[i], normals[i]);
            let mut found = vec![0.0; body.positions.len()];
            std::thread::scope(|scope| {
                for (k, chunk) in found.chunks_mut(2000).enumerate() {
                    let open = &open;
                    scope.spawn(move || {
                        for (i, out) in chunk.iter_mut().enumerate() {
                            *out = open(k * 2000 + i);
                        }
                    });
                }
            });
            // Smoothed once: the rays' noise.
            let before = found.clone();
            for (i, out) in found.iter_mut().enumerate() {
                let around = body.neighbours(i);
                if !around.is_empty() {
                    let mean = around.iter().map(|&j| before[j as usize]).sum::<f32>()
                        / around.len() as f32;
                    *out = 0.5 * before[i] + 0.5 * mean;
                }
            }
            soften(person, &mut found);
            found
        }
    };
    let of_parts = surfaces[1..]
        .iter()
        .zip(&parts)
        .map(|(surface, positions)| {
            let tree = match surface.material {
                Material::Eyes => &lashes,
                Material::Hair => &hair,
                Material::Shoes => &shoes,
                _ => return vec![1.0; positions.len()],
            };
            let mut sums = vec![Vec3::ZERO; positions.len()];
            for t in surface.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|k| positions[t[k] as usize]);
                for &i in t {
                    sums[i as usize] += (b - a).cross(c - a);
                }
            }
            // The eyes keep a part of the lids' shade only: in the app's light they went dull.
            let keep = if surface.material == Material::Eyes {
                0.6
            } else {
                1.0
            };
            positions
                .iter()
                .zip(sums)
                .map(|(&p, n)| 1.0 - keep * (1.0 - tree.open(p, n.normalize_or(Vec3::Y))))
                .collect()
        })
        .collect();
    person.set_occlusion(&found, of_parts);
}

/// Softens the body's occlusion where the app's own light already shades: half as deep in the
/// eye sockets (with both, the eyes looked angry and tired), and less on the neck under the
/// chin (it had another color than the face).
fn soften(person: &Person, found: &mut [f32]) {
    let eyes: Vec<Vec3> = person
        .surfaces()
        .iter()
        .skip(1)
        .enumerate()
        .filter(|(_, surface)| surface.material == Material::Eyes)
        .flat_map(|(i, _)| person.part(i).iter().copied())
        .collect();
    let centers = [1.0f32, -1.0].map(|side| {
        let own = eyes.iter().filter(|p| p.x * side > 0.0);
        let (low, high) = own.fold((Vec3::MAX, Vec3::MIN), |(low, high), p| {
            (low.min(*p), high.max(*p))
        });
        (low + high) / 2.0
    });
    let step = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let neck = person.frame.levels[8] as f32;
    let eye = centers[0].y;
    for (out, p) in found.iter_mut().zip(&person.body.positions) {
        let socket = centers
            .iter()
            .map(|c| 1.0 - step(0.024, 0.042, p.distance(*c)))
            .fold(0.0, f32::max);
        let under_chin = step(neck - 0.05, neck, p.y) * (1.0 - step(eye - 0.1, eye - 0.06, p.y));
        *out = 1.0 - (1.0 - *out) * (1.0 - 0.6 * socket) * (1.0 - 0.4 * under_chin);
    }
}

/// Triangles in boxes, to find whether a ray meets one.
struct Tree {
    triangles: Vec<[Vec3; 3]>,
    /// The box of each node, its first triangle and how many (0: an inner node, whose first
    /// child follows it and whose second is at `first`).
    nodes: Vec<(Vec3, Vec3, usize, usize)>,
}

impl Tree {
    fn new(mut triangles: Vec<[Vec3; 3]>) -> Tree {
        let mut nodes = Vec::new();
        let count = triangles.len();
        Tree::split(&mut nodes, &mut triangles, 0, count);
        Tree { triangles, nodes }
    }

    fn split(
        nodes: &mut Vec<(Vec3, Vec3, usize, usize)>,
        all: &mut [[Vec3; 3]],
        first: usize,
        count: usize,
    ) {
        let own = &mut all[first..first + count];
        let (low, high) = own
            .iter()
            .flatten()
            .fold((Vec3::MAX, Vec3::MIN), |(low, high), &p| {
                (low.min(p), high.max(p))
            });
        let node = nodes.len();
        nodes.push((low, high, first, count));
        if count <= 4 {
            return;
        }
        let size = high - low;
        let axis = if size.x >= size.y && size.x >= size.z {
            0
        } else if size.y >= size.z {
            1
        } else {
            2
        };
        let middle = |t: &[Vec3; 3]| t[0][axis] + t[1][axis] + t[2][axis];
        own.sort_by(|a, b| middle(a).total_cmp(&middle(b)));
        let half = count / 2;
        Tree::split(nodes, all, first, half);
        let second = nodes.len();
        Tree::split(nodes, all, first + half, count - half);
        nodes[node].2 = second;
        nodes[node].3 = 0;
    }

    /// How far along the ray from `from` the nearest triangle is, up to `reach`.
    fn meets(&self, from: Vec3, way: Vec3, reach: f32) -> Option<f32> {
        let inverse = way.recip();
        let mut nearest = reach;
        let mut stack = vec![0usize];
        while let Some(i) = stack.pop() {
            let (low, high, first, count) = self.nodes[i];
            let a = (low - from) * inverse;
            let b = (high - from) * inverse;
            let enter = a.min(b).max_element().max(0.0);
            let leave = a.max(b).min_element();
            if enter > leave || enter >= nearest {
                continue;
            }
            if count == 0 {
                stack.push(i + 1);
                stack.push(first);
                continue;
            }
            for [p, q, r] in &self.triangles[first..first + count] {
                let (e1, e2) = (*q - *p, *r - *p);
                let h = way.cross(e2);
                let det = e1.dot(h);
                if det.abs() < 1e-12 {
                    continue;
                }
                let s = from - *p;
                let u = s.dot(h) / det;
                let c = s.cross(e1);
                let v = way.dot(c) / det;
                let t = e2.dot(c) / det;
                if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0 && t < nearest {
                    nearest = t;
                }
            }
        }
        (nearest < reach).then_some(nearest)
    }

    /// The part of the light from around that reaches the point `p` of a surface with the
    /// normal `n`: rays over the half sphere, the upper ones counting more (the sky), a near
    /// hit taking more than a far one. Then the soft shadow of the light from above and in
    /// front: under the brows, the nose, the lips and the chin.
    fn open(&self, p: Vec3, n: Vec3) -> f32 {
        const RAYS: usize = 96;
        const REACH: f32 = 0.09;
        let side = n.any_orthonormal_vector();
        let other = n.cross(side);
        let from = p + n * 0.0012;
        let (mut hidden, mut total) = (0.0, 0.0);
        for k in 0..RAYS {
            // A spiral over the half sphere, more rays near the normal (cosine weighted).
            let r = ((k as f32 + 0.5) / RAYS as f32).sqrt();
            let turn = k as f32 * 2.399_963;
            let up = (1.0 - r * r).sqrt();
            let way = n * up + side * (r * turn.cos()) + other * (r * turn.sin());
            let weight = 0.7 + 0.3 * way.y;
            total += weight;
            if let Some(t) = self.meets(from, way, REACH) {
                hidden += weight * (1.0 - t / REACH).sqrt();
            }
        }
        (1.0 - hidden / total) * self.lit_from_above(from, n)
    }

    /// 1 where nothing stands between `from` and a wide light above and in front; less under
    /// an overhang.
    fn lit_from_above(&self, from: Vec3, n: Vec3) -> f32 {
        const RAYS: usize = 32;
        const REACH: f32 = 0.14;
        /// The half angle of the light, as the radius of its disc at a distance of 1.
        const WIDTH: f32 = 0.6;
        /// How much of the light the shadow takes.
        const DEPTH: f32 = 0.45;
        let middle = Vec3::new(0.0, 0.83, 0.56).normalize();
        // A side that looks away from the light is dark from its normal alone.
        let toward = n.dot(middle);
        if toward <= 0.0 {
            return 1.0;
        }
        let side = middle.any_orthonormal_vector();
        let other = middle.cross(side);
        let hidden = (0..RAYS)
            .filter(|&k| {
                let r = WIDTH * ((k as f32 + 0.5) / RAYS as f32).sqrt();
                let turn = k as f32 * 2.399_963;
                let way = (middle + side * (r * turn.cos()) + other * (r * turn.sin())).normalize();
                way.dot(n) > 0.0 && self.meets(from, way, REACH).is_some()
            })
            .count();
        1.0 - DEPTH * toward.min(0.5) * 2.0 * hidden as f32 / RAYS as f32
    }
}

/// The hairstyles of a kind, the default first.
/// The triangles of the skin and of the shoes that the live view draws (the pictures draw all).
const LIVE_SKIN: usize = 9800;
const LIVE_SHOES: usize = 2000;

fn hairstyles(kind: BodyKind) -> &'static [&'static str] {
    match kind {
        BodyKind::Female => &["bun", "ponytail"],
        BodyKind::Male => &["short"],
    }
}

/// The person of `<kind>.person` of `folder`, with the hair of `<kind>-<style>.hair`.
fn read(folder: &Path, kind: BodyKind, style: &str) -> Person {
    let file = |name: String| std::fs::read(folder.join(name)).expect("the file reads");
    let mut person =
        Person::from_bytes(&file(format!("{}.person", kind.name()))).expect("a person");
    person
        .set_hair(&file(format!("{}-{style}.hair", kind.name())))
        .expect("its hair");
    person
}

fn assets_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/person")
}

/// The sizes of the review pictures.
fn sized(name: &str) -> (BodyKind, Shape) {
    let (kind, size) = name.split_once('-').expect("<kind>-<size>");
    let kind = BodyKind::from_name(kind).expect("female or male");
    let measurements = if size == "default" {
        kind.default_body()
    } else {
        chart(kind, size)
    };
    (kind, Shape::new(measurements))
}

/// The measurements of a size of the kind's chart.
fn chart(kind: BodyKind, size: &str) -> toile_avatar::Measurements {
    use toile_avatar::{Measurement, json};
    let file = match kind {
        BodyKind::Female => "size-chart-vn-women.json",
        BodyKind::Male => "size-chart-vn-men.json",
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../engine/templates")
        .join(file);
    let chart = json::parse(&std::fs::read_to_string(path).expect("the chart reads"))
        .expect("the chart is JSON");
    let mut m = kind.default_body();
    for measurement in Measurement::ALL {
        let value = chart
            .get("values")
            .and_then(|v| v.get(measurement.name()))
            .and_then(|v| v.get(size))
            .and_then(|v| v.get("value"))
            .and_then(|v| v.as_f64());
        if let Some(value) = value {
            m.set_value(measurement, value);
        }
    }
    m
}

/// Writes each fitted person as `<name>.<surface>.bin` (per vertex position, normal, UV,
/// occlusion and strand direction as f32, then the indices as u32) and `<name>.shape.bin` (the mannequin, the same way),
/// with a list `meshes.txt`.
fn shots(out: &Path, names: &[String]) {
    // `PERSON` names another folder of assets (a hairstyle to look at).
    let assets = std::env::var_os("PERSON").map_or_else(assets_folder, PathBuf::from);
    std::fs::create_dir_all(out).expect("can make the folder");
    let mut list = String::new();
    for name in names {
        let (kind, shape) = sized(name);
        // `HAIR` names another of the kind's hairstyles.
        let hair = std::env::var("HAIR").ok();
        let style = hair
            .as_deref()
            .filter(|style| hairstyles(kind).contains(style))
            .unwrap_or(hairstyles(kind)[0]);
        let person = read(&assets, kind, style);
        let start = std::time::Instant::now();
        let fitted = person.fit(&shape);
        println!(
            "{name}: fit in {:.1} ms",
            start.elapsed().as_secs_f64() * 1e3
        );
        let mut write = |part: &str,
                         positions: &[[f32; 3]],
                         normals: &[[f32; 3]],
                         uvs: &[[f32; 2]],
                         tangents: &[[f32; 3]],
                         occlusion: &[f32],
                         indices: &[u32],
                         color: [u8; 3]| {
            let mut data = Vec::new();
            for i in 0..positions.len() {
                let uv = uvs.get(i).copied().unwrap_or_default();
                for v in positions[i]
                    .into_iter()
                    .chain(normals[i])
                    .chain([uv[0], uv[1], occlusion.get(i).copied().unwrap_or(1.0)])
                    .chain(tangents.get(i).copied().unwrap_or_default())
                {
                    data.extend_from_slice(&v.to_le_bytes());
                }
            }
            for index in indices {
                data.extend_from_slice(&index.to_le_bytes());
            }
            let file = format!("{name}.{part}.bin");
            std::fs::write(out.join(&file), data).expect("can write a mesh");
            list += &format!(
                "{name} {part} {} {} {} {} {} {file}\n",
                positions.len(),
                indices.len(),
                color[0],
                color[1],
                color[2]
            );
        };
        for (surface, mesh) in person.surfaces().iter().zip(&fitted) {
            write(
                surface.material.name(),
                &mesh.positions,
                &mesh.normals,
                &surface.uvs,
                &surface.tangents,
                &surface.occlusion,
                // `LIVE=1`: the lighter triangles of the live view.
                match std::env::var_os("LIVE") {
                    Some(_) if !surface.live.is_empty() => &surface.live,
                    _ => &surface.indices,
                },
                surface.color,
            );
        }
        let mannequin = shape.generate();
        write(
            "mannequin",
            &mannequin.positions,
            &mannequin.normals,
            &[],
            &[],
            &[],
            &mannequin.indices,
            [190; 3],
        );
    }
    std::fs::write(out.join("meshes.txt"), list).expect("can write the list");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "shots") {
        shots(Path::new(&args[1]), &args[2..]);
        return;
    }
    let work = Path::new(args.first().expect("the folder of the unfitted files"));
    let assets = args.get(1).map_or_else(assets_folder, PathBuf::from);
    for kind in BodyKind::ALL {
        let write = |name: String, bytes: &[u8]| {
            std::fs::write(assets.join(&name), bytes).expect("can write the asset");
            println!("{name}: {:.1} KB", bytes.len() as f64 / 1024.0);
        };
        // The body's fit is the same with any hair on it; its occlusion is the default's.
        let mut skin = None;
        for (i, style) in hairstyles(kind).iter().enumerate() {
            let mut person = read(work, kind, style);
            fit_to_default(&mut person);
            occlusion(&mut person, skin.as_deref());
            if i == 0 {
                person.lighten(LIVE_SKIN, LIVE_SHOES);
                for surface in person.surfaces() {
                    if !surface.live.is_empty() {
                        println!(
                            "{}: {} of {} triangles live",
                            surface.material.name(),
                            surface.live.len() / 3,
                            surface.indices.len() / 3
                        );
                    }
                }
                skin = Some(person.surfaces()[0].occlusion.clone());
                println!("{}: {} vertices", kind.name(), person.body.positions.len());
                write(format!("{}.person", kind.name()), &person.to_bytes());
            }
            let hair = person.hair_to_bytes().expect("the hair is on");
            write(format!("{}-{style}.hair", kind.name()), &hair);
        }
    }
}
