//! The person on the body (v2 ticket 22): the drawn skin fits the shape that the cloth collides
//! with. For the sizes S to XL of both kinds, the default and the ends of the measurement ranges:
//! no covered skin outside the shape, a few millimetres inside it where cloth lies close, the
//! person's own form elsewhere, no triangle folded over, the left and the right side alike.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use glam::{DVec3, Vec3};
use toile_avatar::person::{Frame, Material, Person};
use toile_avatar::person_mesh::{PersonMesh, VERTEX_FLOATS, bleed};
use toile_avatar::refine::refine;
use toile_avatar::{Avatar, BodyKind, Measurement, Measurements, Shape, json, mannequin::Factors};

fn person(kind: BodyKind) -> &'static Person {
    static FEMALE: OnceLock<Person> = OnceLock::new();
    static MALE: OnceLock<Person> = OnceLock::new();
    let cell = match kind {
        BodyKind::Female => &FEMALE,
        BodyKind::Male => &MALE,
    };
    cell.get_or_init(|| {
        let (bytes, hair) = files(kind);
        let mut person = Person::from_bytes(bytes).expect("the asset is a person");
        person.set_hair(hair[0]).expect("the asset's hair");
        person
    })
}

/// The `.person` file of a kind and its `.hair` files, the default first.
fn files(kind: BodyKind) -> (&'static [u8], &'static [&'static [u8]]) {
    match kind {
        BodyKind::Female => (
            include_bytes!("../assets/person/female.person"),
            &[
                include_bytes!("../assets/person/female-bun.hair"),
                include_bytes!("../assets/person/female-ponytail.hair"),
            ],
        ),
        BodyKind::Male => (
            include_bytes!("../assets/person/male.person"),
            &[include_bytes!("../assets/person/male-short.hair")],
        ),
    }
}

/// The measurements of a size of the kind's chart (the engine's file).
fn sized(kind: BodyKind, size: &str) -> Measurements {
    let chart = match kind {
        BodyKind::Female => include_str!("../../engine/templates/size-chart-vn-women.json"),
        BodyKind::Male => include_str!("../../engine/templates/size-chart-vn-men.json"),
    };
    let chart = json::parse(chart).expect("the chart is JSON");
    let mut m = kind.default_body();
    for measurement in Measurement::ALL {
        if let Some(value) = chart
            .get("values")
            .and_then(|v| v.get(measurement.name()))
            .and_then(|v| v.get(size))
            .and_then(|v| v.get("value"))
            .and_then(json::Value::as_f64)
        {
            m.set_value(measurement, value);
        }
    }
    m
}

/// `body` with each detail at each end of its plausible range, one at a time.
fn detail_ends(name: &str, body: Measurements) -> Vec<(String, Measurements)> {
    let mut list = Vec::new();
    for detail in body.kind.details() {
        for end in body.plausible(detail) {
            let mut m = body;
            m.set_value(detail, end);
            list.push((format!("{name} {} {end}", detail.name()), m));
        }
    }
    list
}

/// The bodies of `tests/measurements.rs` and the chart sizes, for both kinds: the default, S to
/// XL, the corners of the main ranges, each detail at each end of its range on the default and on
/// two corners, and the tightest arms.
fn bodies() -> Vec<(String, Measurements)> {
    let mut list = Vec::new();
    for kind in BodyKind::ALL {
        list.push((format!("{} default", kind.name()), kind.default_body()));
        for size in ["S", "M", "L", "XL"] {
            list.push((format!("{} {size}", kind.name()), sized(kind, size)));
        }
        let [bust, waist, hip] =
            [Measurement::Bust, Measurement::Waist, Measurement::Hip].map(|m| m.range());
        for height in Measurement::Height.range() {
            for corner in 0..8 {
                let pick = |range: [f64; 2], bit: usize| range[(corner >> bit) & 1];
                let m = Measurements::proportional_of(
                    kind,
                    height,
                    pick(bust, 0),
                    pick(waist, 1),
                    pick(hip, 2),
                );
                list.push((
                    format!("{} {height} {} {} {}", kind.name(), m.bust, m.waist, m.hip),
                    m,
                ));
            }
        }
        list.extend(detail_ends(
            &format!("{} default", kind.name()),
            kind.default_body(),
        ));
        for (height, bust, waist, hip) in [(150.0, 124.0, 56.0, 128.0), (195.0, 76.0, 112.0, 82.0)]
        {
            let body = Measurements::proportional_of(kind, height, bust, waist, hip);
            list.extend(detail_ends(&format!("{} {height}", kind.name()), body));
        }
    }
    // The tightest arms: the narrowest shoulders and the thickest upper arms at the largest bust.
    let tight: Vec<_> = list
        .iter()
        .filter(|(name, m)| m.bust == 124.0 && name.split(' ').count() == 5)
        .map(|(name, body)| {
            let mut m = *body;
            m.shoulder = body.plausible(Measurement::Shoulder)[0];
            m.upper_arm = body.plausible(Measurement::UpperArm)[1];
            (format!("{name} tight arms"), m)
        })
        .collect();
    assert!(!tight.is_empty());
    list.extend(tight);
    list
}

/// Whether the vertex at `p` of the body of `shape` lies where cloth lies close: the trunk from
/// the hip line to just over the bust line, the upper back, and the tops of the shoulders near
/// the neck. `arm`: how much the vertex is of an arm (the arms and the armpits are not in it).
fn cloth_lies_close(shape: &Shape, p: DVec3, arm: f32) -> bool {
    let s = shape.scale();
    let [hip, bust, neck] =
        [Measurement::Hip, Measurement::Bust, Measurement::Neck].map(|m| shape.line_y(m));
    let joint = shape.shoulder_joint();
    let x = p.x.abs();
    if arm > 0.05 || p.y > neck - 0.02 * s {
        return false;
    }
    let trunk = p.y >= hip && p.y <= bust + 0.02 * s && x < joint.x - 0.03 * s;
    let back = p.y > bust && p.z < shape.torso_center_z(p.y) - 0.04 * s && x < joint.x - 0.07 * s;
    let tops = p.y > joint.y + 0.01 * s && x < 0.11 * s;
    trunk || back || tops
}

/// What one fitted body measures.
#[derive(Debug, Default)]
struct Report {
    /// The farthest a sample of the covered skin is outside the shape, metres (negative: all
    /// inside).
    outside: f64,
    /// How deep the skin lies where cloth lies close ([`cloth_lies_close`]): the middle vertex,
    /// 99 of 100 and the deepest.
    median: f64,
    close99: f64,
    close: f64,
    /// The deepest covered vertex elsewhere (arms, shoulders' corners, legs), not counting the
    /// inner sides of the thighs, where the mannequin's two legs are one body.
    loose: f64,
    /// The farthest a sample of the live view's covered triangles is outside the shape, metres.
    outside_live: f64,
    /// Covered triangles that are folded over: they face the other way than before the fit.
    flipped: usize,
    triangles: usize,
    /// The triangles of the split head; those of covered skin; those folded over.
    split: usize,
    split_covered: usize,
    split_flipped: usize,
    /// The largest difference between a vertex and the mirror of its twin, metres.
    lopsided: f64,
}

fn measure(person: &Person, shape: &Shape) -> Report {
    let body = &person.body;
    let positions = person.fit_body(shape);
    let (warped, _) = person.warp(&Frame::of(shape, &person.frame));
    let distance = |p: Vec3| shape.distance(p.as_dvec3());
    let mut report = Report {
        outside: f64::MIN,
        outside_live: f64::MIN,
        ..Report::default()
    };

    let mut close = Vec::new();
    let s = shape.scale();
    let hip = shape.line_y(Measurement::Hip);
    for (i, &p) in positions.iter().enumerate() {
        if body.covered[i] {
            let d = distance(p);
            report.outside = report.outside.max(d);
            let at = p.as_dvec3();
            if cloth_lies_close(shape, at, body.arm[i]) {
                close.push(-d);
            } else if !(at.x.abs() < 0.08 * s && at.y < hip && at.y > 0.45 * s) {
                report.loose = report.loose.max(-d);
            }
        }
    }
    close.sort_by(f64::total_cmp);
    report.median = close[close.len() / 2];
    report.close99 = close[close.len() * 99 / 100];
    report.close = close[close.len() - 1];

    // The live view's lighter triangles over the same vertices.
    let render = body.render_vertices();
    let skin = &person.surfaces()[0];
    assert!(!skin.live.is_empty());
    for t in skin.live.chunks_exact(3) {
        let t = [0, 1, 2].map(|k| render[t[k] as usize] as usize);
        if !t.iter().all(|&i| body.covered[i]) {
            continue;
        }
        let [a, b, c] = t.map(|i| positions[i]);
        for (u, v) in [
            (1.0, 0.0),
            (2.0, 0.0),
            (0.0, 1.0),
            (0.0, 2.0),
            (2.0, 1.0),
            (1.0, 2.0),
            (1.0, 1.0),
            (1.5, 1.5),
        ] {
            let p = a + (b - a) * (u / 3.0) + (c - a) * (v / 3.0);
            report.outside_live = report.outside_live.max(distance(p));
        }
    }

    for t in &body.triangles {
        if !t.iter().all(|&i| body.covered[i as usize]) {
            continue;
        }
        report.triangles += 1;
        let [a, b, c] = t.map(|i| positions[i as usize]);
        // Points of the triangle: the edges' thirds and middles, and the middle.
        for (u, v) in [
            (1.0, 0.0),
            (2.0, 0.0),
            (0.0, 1.0),
            (0.0, 2.0),
            (2.0, 1.0),
            (1.0, 2.0),
            (1.0, 1.0),
            (1.5, 1.5),
        ] {
            let p = a + (b - a) * (u / 3.0) + (c - a) * (v / 3.0);
            report.outside = report.outside.max(distance(p));
        }
        let [x, y, z] = t.map(|i| warped[i as usize]);
        if (b - a).cross(c - a).dot((y - x).cross(z - x)) <= 0.0 {
            report.flipped += 1;
        }
    }

    split_head(person, &positions, &warped, &mut report);

    // Each vertex and the vertex at the mirrored place of the asset.
    let key = |p: Vec3| [p.x, p.y, p.z].map(|v| (v * 1e4).round() as i32);
    let at: HashMap<[i32; 3], usize> = body
        .positions
        .iter()
        .enumerate()
        .map(|(i, &p)| (key(p), i))
        .collect();
    let flip = Vec3::new(-1.0, 1.0, 1.0);
    for (i, &p) in body.positions.iter().enumerate() {
        if let Some(&j) = at.get(&key(p * flip)) {
            let off = f64::from((positions[j] * flip).distance(positions[i]));
            report.lopsided = report.lopsided.max(off);
        }
    }
    report
}

/// The head as it is drawn, split finer ([`refine`]): no new triangle is folded over against the
/// triangle it was cut from, and none is of covered skin (so the rule that covered skin stays in
/// the shape has nothing new to hold).
fn split_head(person: &Person, positions: &[Vec3], warped: &[Vec3], report: &mut Report) {
    let body = &person.body;
    let skin = &person.surfaces()[0];
    let point = person.render_points();
    let fine = person.head_points();
    let mut vertices = vec![0.0; point.len() * VERTEX_FLOATS];
    for (i, &p) in point.iter().enumerate() {
        positions[p as usize].write_to_slice(&mut vertices[i * VERTEX_FLOATS..][..3]);
    }
    let (full, _) = refine(&mut vertices, point, &fine, &skin.indices, &[]);
    let at = |i: u32| Vec3::from_slice(&vertices[i as usize * VERTEX_FLOATS..][..3]);
    let mut children = full.chunks_exact(3);
    for parent in skin.indices.chunks_exact(3) {
        let points = [0, 1, 2].map(|k| point[parent[k] as usize] as usize);
        // One child more for each edge of the head.
        let split = (0..3)
            .filter(|&k| fine[points[k]] && fine[points[(k + 1) % 3]])
            .count();
        let cut: Vec<&[u32]> = children.by_ref().take(split + 1).collect();
        if split == 0 {
            continue;
        }
        let [x, y, z] = points.map(|i| warped[i]);
        let [a, b, c] = points.map(|i| positions[i]);
        // As the parent faces after the fit; the parent itself against the unfitted one.
        let face = (b - a).cross(c - a);
        let folded_parent = face.dot((y - x).cross(z - x)) <= 0.0;
        let covered = points.iter().all(|&i| body.covered[i]);
        for child in cut {
            let [a, b, c] = [0, 1, 2].map(|k| at(child[k]));
            let new = (b - a).cross(c - a);
            report.split += 1;
            if !folded_parent && new.length() > 1e-9 && new.dot(face) <= 0.0 {
                report.split_flipped += 1;
            }
            report.split_covered += usize::from(covered);
        }
    }
    assert!(children.next().is_none(), "the children are not in order");
}

#[test]
fn the_person_fits_the_body() {
    let bodies = bodies();
    let reports: Vec<(String, Report)> = std::thread::scope(|scope| {
        let jobs: Vec<_> = bodies
            .chunks(bodies.len().div_ceil(4))
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .iter()
                        .map(|(name, m)| (name.clone(), measure(person(m.kind), &Shape::new(*m))))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter()
            .flat_map(|job| job.join().unwrap())
            .collect()
    });
    for (name, r) in &reports {
        println!(
            "{name}: outside {:.2} mm (live {:.2}), close {:.1} mm (99 %: {:.1}, most: {:.1}), loose {:.1}, flipped {}/{}, lopsided {:.2} mm",
            r.outside * 1e3,
            r.outside_live * 1e3,
            r.median * 1e3,
            r.close99 * 1e3,
            r.close * 1e3,
            r.loose * 1e3,
            r.flipped,
            r.triangles,
            r.lopsided * 1e3,
        );
        println!(
            "  split head: {} triangles, {} of covered skin, {} folded",
            r.split, r.split_covered, r.split_flipped
        );
    }
    for (name, r) in &reports {
        assert!(r.outside <= 0.0, "{name}: skin outside, {r:?}");
        // The lighter triangles span more of the curve between their corners: their skin may
        // come out by less than a millimetre.
        assert!(r.outside_live < 0.001, "{name}: live skin outside, {r:?}");
        assert_eq!(r.flipped, 0, "{name}: folded skin, {r:?}");
        assert!(r.split > 25_000, "{name}: the head is not split, {r:?}");
        assert_eq!(r.split_flipped, 0, "{name}: folded split head, {r:?}");
        assert_eq!(
            r.split_covered, 0,
            "{name}: covered skin on the head, {r:?}"
        );
        assert!(r.lopsided < 5e-4, "{name}: the sides differ, {r:?}");
        // Where cloth lies close the skin is a few millimetres under the surface; elsewhere
        // it keeps the person's form and may lie deeper. The default bodies and the sizes of
        // the charts first, then the ends of the ranges.
        let sized = name.ends_with("default") || name.split(' ').count() == 2;
        let [close, loose] = if sized { [0.007, 0.035] } else { [0.011, 0.05] };
        assert!(r.median < 0.002, "{name}: skin far inside, {r:?}");
        assert!(
            r.close < close,
            "{name}: skin far inside where cloth lies, {r:?}"
        );
        assert!(r.loose < loose, "{name}: a hole, {r:?}");
    }
}

/// How far the chest's skin is from a smooth surface, at its worst: over each place of the front
/// of the chest, the vertices within 15 mm against the quadratic surface nearest to them (root of
/// the mean square, mm).
fn chest_relief(person: &Person, shape: &Shape) -> f64 {
    let body = &person.body;
    let positions = person.fit_body(shape);
    let normals = body.normals(&positions);
    let bust = shape.line_y(Measurement::Bust);
    let places: Vec<(DVec3, DVec3)> = positions
        .iter()
        .zip(&normals)
        .map(|(p, n)| (p.as_dvec3(), n.as_dvec3()))
        .collect();
    let chest = places.iter().filter(|&&(p, n)| {
        (0.04..0.14).contains(&p.x.abs()) && (bust - 0.08..bust + 0.02).contains(&p.y) && n.z > 0.6
    });
    let mut worst: f64 = 0.0;
    for &(middle, _) in chest {
        let near: Vec<(DVec3, DVec3)> = places
            .iter()
            .copied()
            .filter(|&(p, n)| p.distance_squared(middle) < 0.015 * 0.015 && n.z > 0.0)
            .collect();
        if near.len() < 12 {
            continue;
        }
        let way = near.iter().map(|&(_, n)| n).sum::<DVec3>().normalize();
        let right = DVec3::Y.cross(way).normalize();
        let up = way.cross(right);
        let rows: Vec<([f64; 6], f64)> = near
            .iter()
            .map(|&(p, _)| {
                let q = p - middle;
                // In units of 1 cm, so that the powers are of one size.
                let (x, y) = (q.dot(right) * 100.0, q.dot(up) * 100.0);
                ([1.0, x, y, x * x, x * y, y * y], q.dot(way) * 1000.0)
            })
            .collect();
        // Least squares by elimination: the matrix is symmetric and positive.
        let mut m = [[0.0f64; 7]; 6];
        for (terms, value) in &rows {
            for i in 0..6 {
                for j in 0..6 {
                    m[i][j] += terms[i] * terms[j];
                }
                m[i][6] += terms[i] * value;
            }
        }
        for k in 0..6 {
            let row = m[k];
            for (i, other) in m.iter_mut().enumerate() {
                if i != k {
                    let f = other[k] / row[k];
                    for (o, r) in other.iter_mut().zip(row) {
                        *o -= f * r;
                    }
                }
            }
        }
        let c: [f64; 6] = std::array::from_fn(|k| m[k][6] / m[k][k]);
        let squares: f64 = rows
            .iter()
            .map(|(terms, value)| {
                let on: f64 = terms.iter().zip(c).map(|(t, c)| t * c).sum();
                (value - on).powi(2)
            })
            .sum();
        worst = worst.max((squares / rows.len() as f64).sqrt());
    }
    worst
}

/// No detail of the chest shows through the base layer: on the default bodies and S to XL the form
/// there is smooth. (A nipple of half a millimetre gives 0.12 to 0.2 here.) The extreme bodies are
/// left out: there the mannequin's own form has sharper turns at the bust line, and the skin lies
/// on it.
#[test]
fn the_chest_is_smooth_under_the_base_layer() {
    let charted = |name: &str| {
        let size = name.split_once(' ').map_or("", |(_, size)| size);
        ["default", "S", "M", "L", "XL"].contains(&size)
    };
    let mut worst: Vec<(f64, String)> = bodies()
        .into_iter()
        .filter(|(name, _)| charted(name))
        .map(|(name, m)| (chest_relief(person(m.kind), &Shape::new(m)), name))
        .collect();
    worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    assert_eq!(worst.len(), 10);
    assert!(worst[0].0 < 0.09, "relief on the chest: {:?}", &worst[..5]);
}

#[test]
fn the_head_keeps_its_share_of_the_height() {
    // How far the eyes are under the top of the head, over the height of that top. The head
    // does not shrink with a body whose legs or back are stretched.
    let share = |m: Measurements| {
        let person = person(m.kind);
        let fitted = person.fit(&Shape::new(m));
        let of = |material| {
            let i = person
                .surfaces()
                .iter()
                .position(|s| s.material == material);
            fitted[i.expect("the surface")].positions.iter()
        };
        let top = of(Material::Skin).map(|p| p[1]).fold(0.0, f32::max);
        let eyes = of(Material::Eyes).map(|p| p[1]);
        let eye = eyes.clone().sum::<f32>() / eyes.count() as f32;
        (top - eye) / top
    };
    let defaults = BodyKind::ALL.map(|kind| (kind, share(kind.default_body())));
    for (name, m) in bodies() {
        let (_, of_default) = defaults[usize::from(m.kind == BodyKind::ALL[1])];
        let here = share(m);
        assert!(
            (here - of_default).abs() < 0.004,
            "{name}: {here} against {of_default}"
        );
    }
}

#[test]
fn damaged_bytes_give_an_error() {
    let (bytes, hair) = files(BodyKind::Female);
    assert!(Person::from_bytes(bytes).is_ok());
    for n in (0..bytes.len()).step_by(bytes.len() / 97) {
        assert!(Person::from_bytes(&bytes[..n]).is_err(), "cut at {n}");
    }
    let mut changed = bytes.to_vec();
    for n in (0..bytes.len()).step_by(997) {
        changed[n] ^= 0xff;
        let _ = Person::from_bytes(&changed); // no panic
        changed[n] ^= 0xff;
    }

    let mut person = person(BodyKind::Female).clone();
    let before = person.clone();
    for n in (0..hair[1].len()).step_by(hair[1].len() / 97) {
        assert!(person.set_hair(&hair[1][..n]).is_err(), "cut at {n}");
    }
    let other = files(BodyKind::Male).1[0];
    assert!(person.set_hair(other).is_err(), "a man's hair");
    assert!(person == before, "a refused hair changes nothing");
}

#[test]
fn a_person_reads_back_and_takes_other_hair() {
    for kind in BodyKind::ALL {
        let person = person(kind);
        assert_eq!(person.kind(), kind);
        let (_, styles) = files(kind);
        let mut again = Person::from_bytes(&person.to_bytes()).expect("it reads back");
        again
            .set_hair(&person.hair_to_bytes().expect("hair is on"))
            .expect("the hair reads back");
        assert!(&again == person);
        // Another style takes the place of the first.
        for &style in styles {
            again.set_hair(style).expect("a style of the kind");
            assert_eq!(again.surfaces().len(), person.surfaces().len());
        }
    }
}

#[test]
fn one_person_is_compact() {
    // One body with its textures and its default hair: at most 1.5 MB. The app loads it after
    // the first picture, and a face that reads well needs a 2048 px skin and full hair (the
    // limit was 700 KB before). Each other style is a small file of its own.
    let hair_texture: &[u8] = include_bytes!("../assets/person/hair.webp");
    let textures: [[&[u8]; 3]; 2] = [
        [
            include_bytes!("../assets/person/female-skin.webp"),
            include_bytes!("../assets/person/female-detail.webp"),
            hair_texture,
        ],
        [
            include_bytes!("../assets/person/male-skin.webp"),
            include_bytes!("../assets/person/male-detail.webp"),
            hair_texture,
        ],
    ];
    for (kind, textures) in BodyKind::ALL.into_iter().zip(textures) {
        let (body, hair) = files(kind);
        let sizes: usize = textures.iter().map(|t| t.len()).sum();
        let total = body.len() + hair[0].len() + sizes;
        assert!(total <= 1536 * 1024, "{}: {total} bytes", kind.name());
        assert!(hair.iter().all(|h| h.len() <= 160 * 1024));
    }
}

/// The skin texture's pixels, RGBA.
fn skin_texture(kind: BodyKind) -> (usize, usize, Vec<u8>) {
    let bytes: &[u8] = match kind {
        BodyKind::Female => include_bytes!("../assets/person/female-skin.webp"),
        BodyKind::Male => include_bytes!("../assets/person/male-skin.webp"),
    };
    let mut decoder =
        image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).expect("the skin is a WebP");
    let (width, height) = decoder.dimensions();
    assert!(decoder.has_alpha());
    let mut pixels = vec![0; decoder.output_buffer_size().expect("it fits")];
    decoder.read_image(&mut pixels).expect("it decodes");
    (width as usize, height as usize, pixels)
}

/// The base layer (a sleeveless top and shorts) is painted in the skin texture, and every
/// triangle of the trunk and the upper thighs, full and live, shows it: its alpha says "inside
/// the layer" and its color is the layer's. No alpha is under 128, so that a browser keeps the
/// colors.
#[test]
fn the_base_layer_covers_the_trunk() {
    /// The alpha at the layer's edge (scripts/make-person.py, person.wgsl).
    const EDGE: u8 = 224;
    /// The layer's color in the texture (BASE_COLOR of scripts/make-person.py).
    const BASE: [u8; 3] = [193, 186, 179];
    for kind in BodyKind::ALL {
        let person = person(kind);
        let body = &person.body;
        let (width, height, pixels) = skin_texture(kind);
        assert!(pixels.chunks_exact(4).all(|p| p[3] >= 127));
        let levels = person.frame.levels;
        let (knee, crotch, bust) = (levels[2], levels[3], levels[6]);
        // From a hand's width over the shorts' hem to just over the bust line.
        let low = crotch - 0.3 * (crotch - knee);
        let high = bust + 0.04;
        let skin = &person.surfaces()[0];
        let render = body.render_vertices();
        let inside = |i: u32| {
            let v = render[i as usize] as usize;
            let p = body.positions[v];
            body.arm[v] < 0.05 && f64::from(p.y) > low && f64::from(p.y) < high
        };
        for (which, indices) in [("full", &skin.indices), ("live", &skin.live)] {
            let mut samples = 0;
            for t in indices.chunks_exact(3) {
                if !t.iter().all(|&i| inside(i)) {
                    continue;
                }
                let uvs = [0, 1, 2].map(|k| skin.uvs[t[k] as usize]);
                for (u, v) in [(1.0, 0.0), (0.0, 1.0), (0.0, 0.0), (1.0, 1.0), (1.5, 0.0)] {
                    let weights = [u / 3.0, v / 3.0, 1.0 - u / 3.0 - v / 3.0];
                    let at = |k: usize| (0..3).map(|c| uvs[c][k] * weights[c]).sum::<f32>();
                    let x = ((at(0) * width as f32) as usize).min(width - 1);
                    let y = (((1.0 - at(1)) * height as f32) as usize).min(height - 1);
                    let p = &pixels[4 * (y * width + x)..][..4];
                    samples += 1;
                    assert!(
                        p[3] > EDGE,
                        "{}: {which}: skin shows on the trunk (alpha {})",
                        kind.name(),
                        p[3]
                    );
                    let off = |a: u8, b: u8| (i32::from(a) - i32::from(b)).abs();
                    assert!(
                        (0..3).all(|c| off(p[c], BASE[c]) <= 6),
                        "{}: {which}: the layer's color is not there: {p:?}",
                        kind.name()
                    );
                }
            }
            assert!(samples > 1000, "{}: {which}: {samples}", kind.name());
        }
    }
}

/// The most skin triangles the live view may draw.
const LIVE_MOST: usize = 40_000;

#[test]
fn a_fitted_person_goes_to_bytes_and_back() {
    let shape = toile_avatar::Avatar::sample().to_bytes();
    let (female, female_hair) = files(BodyKind::Female);
    let (male, male_hair) = files(BodyKind::Male);
    let mesh = PersonMesh::fit(female, female_hair[0], &shape).expect("a woman's person");
    let bytes = mesh.to_bytes();
    assert_eq!(PersonMesh::from_bytes(&bytes).as_ref(), Some(&mesh));
    assert_eq!(mesh.kind, BodyKind::Female);
    let skin = &mesh.surfaces[0];
    assert_eq!(skin.material, Material::Skin);
    assert_eq!(skin.vertices.len() % VERTEX_FLOATS, 0);
    let live = skin.live.len() / 3;
    // Raised from 10,000 (ticket 44): the live view draws the head split finer, as the pictures
    // do, so that the jaw, the ears and the nose have no facets; the body is as dense as before.
    // For the same reason the full list is no longer twice the live one; it has the body's
    // triangles that the live list leaves out.
    assert!((8_000..=LIVE_MOST).contains(&live), "{live} triangles");
    assert!(skin.indices.len() > skin.live.len() + 3 * 7_000);
    assert!(mesh.surfaces.iter().any(|s| s.material == Material::Hair));
    assert_eq!(PersonMesh::from_bytes(&bytes[..bytes.len() - 1]), None);
    // Files of the other kind, or damaged ones, are an error, not a panic.
    assert!(PersonMesh::fit(male, male_hair[0], &shape).is_err());
    assert!(PersonMesh::fit(female, male_hair[0], &shape).is_err());
    assert!(PersonMesh::fit(b"nothing", female_hair[0], &shape).is_err());
}

#[test]
fn a_cut_out_bleeds_its_color_and_keeps_its_alpha() {
    // One red pixel in the middle of a transparent row.
    let mut rgba = vec![0u8; 5 * 4];
    rgba[8..12].copy_from_slice(&[200, 10, 10, 255]);
    let before = rgba.clone();
    bleed(5, &mut rgba);
    for (i, pixel) in rgba.chunks_exact(4).enumerate() {
        assert_eq!(pixel[..3], [200, 10, 10], "pixel {i}");
        assert_eq!(pixel[3], before[4 * i + 3]);
    }
}

/// The head is drawn finer than the files have it, in the live view too: no crack at the border,
/// the eyes' and the mouth's rims where they were, no new triangle turned against the surface, and
/// the same bytes from two fits.
#[test]
fn the_drawn_head_is_split_finer_without_cracks() {
    for kind in [BodyKind::Female, BodyKind::Male] {
        let shape = Shape::with_factors(kind.default_body(), Factors::ONE);
        let avatar = Avatar::of(shape.clone()).to_bytes();
        let (bytes, hair) = files(kind);
        let mesh = PersonMesh::fit(bytes, hair[0], &avatar).expect("a person");
        let again = PersonMesh::fit(bytes, hair[0], &avatar).expect("a person");
        assert!(
            mesh.to_bytes() == again.to_bytes(),
            "{kind:?}: two fits differ"
        );
        split_without_cracks(kind, &shape, &mesh);
    }
}

fn split_without_cracks(kind: BodyKind, shape: &Shape, mesh: &PersonMesh) {
    let person = person(kind);
    let skin = &mesh.surfaces[0];
    let coarse = &person.surfaces()[0];
    assert!(skin.indices.len() > coarse.indices.len() + 3 * 15_000);

    // The live list draws the head as the full one does: every piece of a head triangle is in it.
    let (point, head) = (person.render_points(), person.head_points());
    let live: HashSet<&[u32]> = skin.live.chunks_exact(3).collect();
    let mut children = skin.indices.chunks_exact(3);
    for parent in coarse.indices.chunks_exact(3) {
        let of = [0, 1, 2].map(|k| head[point[parent[k] as usize] as usize]);
        let split = (0..3).filter(|&k| of[k] && of[(k + 1) % 3]).count();
        for child in children.by_ref().take(split + 1) {
            assert!(
                split == 0 || live.contains(child),
                "{kind:?}: the live view lacks a piece of the head"
            );
        }
    }

    let at = |i: u32| Vec3::from_slice(&skin.vertices[i as usize * VERTEX_FLOATS..][..3]);
    // The edges that belong to one triangle only, by place: the holes of the eyes and the mouth.
    let open = |indices: &[u32]| {
        let key = |i: u32| at(i).to_array().map(|v| (v * 1e5).round() as i32);
        let mut edges: HashMap<_, i32> = HashMap::new();
        for t in indices.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (key(t[k]), key(t[(k + 1) % 3]));
                if a != b {
                    *edges.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
        }
        let mut length = 0.0;
        for ((a, b), count) in edges {
            if count == 1 {
                let p = |v: [i32; 3]| Vec3::from_array(v.map(|x| x as f32 * 1e-5));
                length += p(a).distance(p(b));
            }
        }
        length
    };
    // The rims stay where they were; a crack would add to them.
    for (list, before, after) in [
        ("full", &coarse.indices, &skin.indices),
        ("live", &coarse.live, &skin.live),
    ] {
        let (before, after) = (open(before), open(after));
        assert!(
            (after - before).abs() < 0.002,
            "{kind:?} {list}: open edges {before} m, {after} m"
        );
    }

    // The fitted vertices before the split.
    let fitted = &person.fit(shape)[0];
    let unsplit: Vec<f32> = fitted
        .positions
        .iter()
        .zip(&fitted.normals)
        .flat_map(|(p, n)| {
            let mut v = [0.0; VERTEX_FLOATS];
            v[..3].copy_from_slice(p);
            v[3..6].copy_from_slice(n);
            v
        })
        .collect();
    let (before, after) = (
        turned_against(&unsplit, &coarse.indices),
        turned_against(&skin.vertices, &skin.indices),
    );
    assert!(
        after <= before + 2,
        "{kind:?}: {after} turned, {before} before"
    );
}

/// The triangles of `indices` that face against their corners' normals.
fn turned_against(vertices: &[f32], indices: &[u32]) -> usize {
    let at = |i: u32| Vec3::from_slice(&vertices[i as usize * VERTEX_FLOATS..][..3]);
    let normal = |i: u32| Vec3::from_slice(&vertices[i as usize * VERTEX_FLOATS + 3..][..3]);
    indices
        .chunks_exact(3)
        .filter(|t| {
            let face = (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0]));
            face.length() > 1e-7 && face.dot(normal(t[0]) + normal(t[1]) + normal(t[2])) < 0.0
        })
        .count()
}
