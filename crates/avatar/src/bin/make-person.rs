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
use toile_avatar::person::{Body, Frame, Person};
use toile_avatar::{BodyKind, Shape};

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
    // The unfitted body is symmetric, so its twins are the fitted body's.
    body.mirror(&mut positions);

    person.set_positions(positions, parts, to);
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
                ring.get(ring.len() / 4).copied().unwrap_or(1.0)
            })
            .collect();
        for _ in 0..6 {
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

/// Writes each fitted person as `<name>.<surface>.bin` (per vertex position, normal and UV as
/// f32, then the indices as u32) and `<name>.shape.bin` (the mannequin, the same way),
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
                         indices: &[u32],
                         color: [u8; 3]| {
            let mut data = Vec::new();
            for i in 0..positions.len() {
                let uv = uvs.get(i).copied().unwrap_or_default();
                for v in positions[i]
                    .into_iter()
                    .chain(normals[i])
                    .chain([uv[0], uv[1]])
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
                &surface.indices,
                surface.color,
            );
        }
        let mannequin = shape.generate();
        write(
            "mannequin",
            &mannequin.positions,
            &mannequin.normals,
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
        // The body's fit is the same with any hair on it.
        for (i, style) in hairstyles(kind).iter().enumerate() {
            let mut person = read(work, kind, style);
            fit_to_default(&mut person);
            if i == 0 {
                println!("{}: {} vertices", kind.name(), person.body.positions.len());
                write(format!("{}.person", kind.name()), &person.to_bytes());
            }
            let hair = person.hair_to_bytes().expect("the hair is on");
            write(format!("{}-{style}.hair", kind.name()), &hair);
        }
    }
}
