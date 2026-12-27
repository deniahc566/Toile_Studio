//! Lays the person that `scripts/make-person.py` prepared on the default mannequin of its kind,
//! and writes `crates/avatar/assets/person/<kind>.person` (v2 ticket 22).
//!
//! `cargo run -p toile-avatar --release --bin make-person -- <folder of the unfitted files>
//! [<folder for the fitted ones>]` (the script runs it, then paints the base layer on the skin)

use std::path::{Path, PathBuf};

use glam::{DVec3, Vec3};
use toile_avatar::mannequin::Factors;
use toile_avatar::person::{Body, Frame, Material, Person, vertex_normals};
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

/// The rounds of `round_limbs`.
const ROUNDING_ROUNDS: usize = 80;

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
    own.lower_leg = to.lower_leg;
    own.thigh_out = to.thigh_out;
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
    round_limbs(&person.body, &to, &mut positions);
    close_shorts(&person.body, &to, &mut positions);
    // The unfitted body is symmetric, so its twins are the fitted body's.
    person.body.mirror(&mut positions);

    person.set_positions(positions, parts, to);
}

/// How far under the place where the thighs part the shorts stay closed, and where they hang as
/// the legs do again, m.
const CLOSED_TO: f32 = 0.028;
const OPEN_FROM: f32 = 0.085;
/// How far from the gap's edge the thigh still gives way, and how near to the middle a side
/// comes at most, m.
const GIVE: f32 = 0.06;
const APART: f32 = 0.0004;
/// The groove between the thighs, in front and behind, that the cloth spans: its half width, the
/// share of its depth that the cloth takes up when it is spread flat, how deep the soft fold
/// that stays in its middle is (m), and the rounds that even the cloth out.
const SPAN: f32 = 0.038;
const SPREAD: f32 = 0.4;
const FOLD: f32 = 0.007;
const EVEN_ROUNDS: usize = 40;

/// Closes the small arch between the thighs under the crotch, as shorts of cloth do: below the
/// place where the thighs part, their inner sides come to the middle, less and less the lower,
/// and the walls of the groove that they leave in front and behind are spread flat from thigh to
/// thigh. The mannequin's two legs are one body there, so no garment sees it.
fn close_shorts(body: &Body, frame: &Frame, positions: &mut [Vec3]) {
    const STEP: f32 = 0.004;
    const LEVELS: usize = 50;
    let top = frame.levels[3] as f32 + 0.024;
    // The points where the legs and the torso cross a height.
    let cross = |positions: &[Vec3], y: f32| -> Vec<Vec3> {
        let mut points = Vec::new();
        for t in &body.triangles {
            if t.iter().any(|&i| body.arm[i as usize] > 0.4) {
                continue;
            }
            let p = t.map(|i| positions[i as usize]);
            for e in 0..3 {
                let (a, b) = (p[e], p[(e + 1) % 3]);
                if (a.y < y) != (b.y < y) {
                    points.push(a.lerp(b, (y - a.y) / (b.y - a.y)));
                }
            }
        }
        points
    };
    // Half the width of the gap between the legs at each height, from over the crotch down.
    let gaps: Vec<f32> = (0..LEVELS)
        .map(|k| {
            let points = cross(positions, top - k as f32 * STEP);
            points.iter().map(|q| q.x.abs()).fold(0.1, f32::min)
        })
        .collect();
    let parting = gaps.iter().position(|&g| g > 0.0008).unwrap_or(0);
    let parting = top - parting as f32 * STEP;
    let smooth = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    fn at<const N: usize>(values: &[[f32; N]], k: f32) -> [f32; N] {
        let k = k.clamp(0.0, (values.len() - 2) as f32);
        let (a, b) = (values[k as usize], values[k as usize + 1]);
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k.fract())
    }
    let level = |y: f32| (top - y) / STEP;
    let gaps: Vec<[f32; 1]> = gaps.iter().map(|&g| [g]).collect();
    for (i, p) in positions.iter_mut().enumerate() {
        if body.arm[i] > 0.4 || !(top - (LEVELS - 1) as f32 * STEP..top).contains(&p.y) {
            continue;
        }
        let gap = at(&gaps, level(p.y))[0];
        let closed = smooth(parting - OPEN_FROM, parting - CLOSED_TO, p.y);
        let give = 1.0 - smooth(gap + 0.004, gap + GIVE, p.x.abs());
        // The two sides stay a hair apart: they are two surfaces.
        p.x = p.x.signum() * (p.x.abs() - gap * closed * give).max(p.x.abs().min(APART));
    }
    // At each height, how far the thighs come in front beside the groove and how far behind, and
    // where the groove ends from either side: where the two legs meet.
    let mut sides: Vec<[f32; 4]> = Vec::with_capacity(LEVELS);
    for k in 0..LEVELS {
        let points = cross(positions, top - k as f32 * STEP);
        let beside = points
            .iter()
            .filter(|q| (SPAN - 0.01..SPAN + 0.008).contains(&q.x.abs()));
        let (back, front) = beside.fold((0.1f32, -0.1f32), |(a, b), q| (a.min(q.z), b.max(q.z)));
        let middle = points.iter().filter(|q| q.x.abs() < 0.0015);
        let (rear, fore) = middle.fold((0.1f32, -0.1f32), |(a, b), q| (a.min(q.z), b.max(q.z)));
        let (rear, fore) = if rear > fore {
            sides.last().map_or((back, front), |s| (s[2], s[3]))
        } else {
            (rear, fore)
        };
        sides.push([front, back, rear, fore]);
    }
    let crotch = frame.levels[3] as f32;
    // How much each vertex is spread, and toward which side: 1 in front, -1 behind.
    let mut moved = vec![(0.0f32, 0.0f32); positions.len()];
    for (i, p) in positions.iter_mut().enumerate() {
        let across = p.x.abs();
        if body.arm[i] > 0.4 || across >= SPAN || !(parting - 0.05..top).contains(&p.y) {
            continue;
        }
        let [front, back, rear, fore] = at(&sides, level(p.y));
        let height =
            smooth(parting - 0.045, parting - 0.01, p.y) * (1.0 - smooth(crotch - 0.004, top, p.y));
        // In front, then behind: the wall of the groove unrolled into the cloth.
        for (out, face, deep) in [(1.0, front, fore), (-1.0, back, rear)] {
            let (face, deep, z) = (face * out, deep * out, p.z * out);
            let depth = face - deep;
            let weight = height * smooth(deep - 0.012, deep, z);
            // The crease where the two legs part from the torso is evened out as well.
            let junction =
                height * (1.0 - smooth(0.008, 0.02, across)) * smooth(deep - 0.03, deep - 0.012, z);
            if weight.max(junction) <= 0.0 {
                continue;
            }
            moved[i] = (weight.max(junction), out);
            if depth <= 0.004 || weight <= 0.0 {
                continue;
            }
            let along = (across + SPREAD * (z - deep).clamp(0.0, depth)) / (SPAN + SPREAD * depth);
            let onto = face - FOLD * (1.0 - smooth(0.0, 0.7, along));
            p.x = p.x.signum() * (across + (along * SPAN - across) * weight).max(APART);
            p.z = out * (z + (onto - z).max(0.0) * weight);
        }
    }
    // Then the dents that are left fill up, as under a stretched cloth.
    for _ in 0..EVEN_ROUNDS {
        let before = positions.to_vec();
        for (i, p) in positions.iter_mut().enumerate() {
            let around = body.neighbours(i);
            let (weight, out) = moved[i];
            if weight > 0.0 && !around.is_empty() {
                let mean =
                    around.iter().map(|&j| before[j as usize]).sum::<Vec3>() / around.len() as f32;
                let to = (mean - *p) * 0.5 * weight;
                if p.x.abs() > 0.002 {
                    p.x += 0.5 * to.x;
                    p.y += 0.5 * to.y;
                }
                p.z += out * (to.z * out).max(0.0);
            }
        }
    }
}

/// Where the mannequin's limb is thinner than the person's, the laid skin follows it flat and
/// then turns: a corner in the outline of an arm or a leg (the mannequin's own outline has soft
/// ones at the thigh, the calf and the elbow too). Rounds such edges. A vertex only moves in, so
/// the skin stays inside the shape.
fn round_limbs(body: &Body, frame: &Frame, positions: &mut [Vec3]) {
    let weight: Vec<f32> = positions
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if !body.covered[i] {
                0.0
            } else if body.arm[i] < 0.1 {
                // The legs, from over the ankle to under the base layer.
                let low = frame.ankle.y as f32 + 0.04;
                let high = frame.levels[3] as f32 - 0.08;
                ((p.y - low) / 0.05)
                    .min((high - p.y) / 0.08)
                    .clamp(0.0, 1.0)
            } else {
                // The arms, from under the shoulder to over the wrist.
                let down = (frame.wrist - frame.shoulder).normalize().as_vec3();
                let left = Vec3::new(p.x.abs(), p.y, p.z);
                let along = (left - frame.shoulder.as_vec3()).dot(down);
                let length = frame.shoulder.distance(frame.wrist) as f32;
                ((along - 0.01) / 0.05)
                    .min((length - 0.03 - along) / 0.04)
                    .clamp(0.0, 1.0)
                    * ((body.arm[i] - 0.4) / 0.4).clamp(0.0, 1.0)
            }
        })
        .collect();
    for _ in 0..ROUNDING_ROUNDS {
        let normals = body.normals(positions);
        // Each vertex's bend: the step to its neighbours' middle. Evening it out keeps the
        // limb's roundness and takes its sharp turns.
        let mean = |values: &[Vec3], i: usize| {
            let around = body.neighbours(i);
            around.iter().map(|&j| values[j as usize]).sum::<Vec3>() / around.len().max(1) as f32
        };
        let bend: Vec<Vec3> = (0..positions.len())
            .map(|i| mean(positions, i) - positions[i])
            .collect();
        for (i, p) in positions.iter_mut().enumerate() {
            if weight[i] <= 0.0 || body.neighbours(i).is_empty() {
                continue;
            }
            let out = (bend[i] - mean(&bend, i)).dot(normals[i]).min(0.0);
            *p += normals[i] * out * 0.4 * weight[i];
        }
    }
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
            // A leg is laid round the middle of the mannequin's section at its height, not round
            // the bone: the calf lies behind the line of the joints (the mannequin here is the
            // default, whose unit body is the body).
            let axis = if kind == 0 {
                near[pick].0
            } else {
                shape.leg_middle(near[pick].0.y * frame.scale) / frame.scale
            };
            found.push((i, near[pick].1, axis * side, weight));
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
            let triangles = surface.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]);
            let normals = vertex_normals(positions, triangles, |i| i);
            // The eyes keep a part of the lids' shade only: in the app's light they went dull.
            let keep = if surface.material == Material::Eyes {
                0.6
            } else {
                1.0
            };
            positions
                .iter()
                .zip(normals)
                .map(|(&p, n)| 1.0 - keep * (1.0 - tree.open(p, n)))
                .collect()
        })
        .collect();
    person.set_occlusion(&found, of_parts);
}

/// Softens the body's occlusion where the app's own light already shades: almost none in
/// the eye sockets (with both, the eyes looked angry and tired), and less on the neck under the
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
    let crotch = person.frame.levels[3] as f32;
    let eye = centers[0].y;
    for (out, p) in found.iter_mut().zip(&person.body.positions) {
        let socket = centers
            .iter()
            .map(|c| 1.0 - step(0.024, 0.042, p.distance(*c)))
            .fold(0.0, f32::max);
        let under_chin = step(neck - 0.05, neck, p.y) * (1.0 - step(eye - 0.1, eye - 0.06, p.y));
        // Where the shorts close between the thighs, the fold is soft, not a black line.
        let between = (1.0 - step(0.008, 0.035, p.x.abs()))
            * step(crotch - 0.17, crotch - 0.12, p.y)
            * (1.0 - step(crotch, crotch + 0.03, p.y));
        *out = 1.0
            - (1.0 - *out)
                * (1.0 - 0.82 * socket)
                * (1.0 - 0.4 * under_chin)
                * (1.0 - 0.85 * between);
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

/// The triangles of the skin and of the shoes that the live view draws (the pictures draw all).
const LIVE_SKIN: usize = 9800;
const LIVE_SHOES: usize = 2000;

/// The hairstyles of a kind, the default first.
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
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
