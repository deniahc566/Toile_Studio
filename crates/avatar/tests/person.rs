//! The person on the body (v2 ticket 22): the drawn skin fits the shape that the cloth collides
//! with. For the sizes S to XL of both kinds, the default and the ends of the measurement ranges:
//! no covered skin outside the shape, a few millimetres inside it where cloth lies close, the
//! person's own form elsewhere, no triangle folded over, the left and the right side alike.

use std::collections::HashMap;
use std::sync::OnceLock;

use glam::{DVec3, Vec3};
use toile_avatar::person::{Frame, Person};
use toile_avatar::{BodyKind, Measurement, Measurements, Shape, json};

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
    /// Covered triangles that are folded over: they face the other way than before the fit.
    flipped: usize,
    triangles: usize,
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
            "{name}: outside {:.2} mm, close {:.1} mm (99 %: {:.1}, most: {:.1}), loose {:.1}, flipped {}/{}, lopsided {:.2} mm",
            r.outside * 1e3,
            r.median * 1e3,
            r.close99 * 1e3,
            r.close * 1e3,
            r.loose * 1e3,
            r.flipped,
            r.triangles,
            r.lopsided * 1e3,
        );
    }
    for (name, r) in &reports {
        assert!(r.outside <= 0.0, "{name}: skin outside, {r:?}");
        assert_eq!(r.flipped, 0, "{name}: folded skin, {r:?}");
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
    // One body with its textures and its default hair: at most 700 KB. Each other style is a
    // small file of its own.
    let textures: [[&[u8]; 3]; 2] = [
        [
            include_bytes!("../assets/person/female-skin.webp"),
            include_bytes!("../assets/person/female-detail.webp"),
            include_bytes!("../assets/person/female-hair.webp"),
        ],
        [
            include_bytes!("../assets/person/male-skin.webp"),
            include_bytes!("../assets/person/male-detail.webp"),
            include_bytes!("../assets/person/male-hair.webp"),
        ],
    ];
    for (kind, textures) in BodyKind::ALL.into_iter().zip(textures) {
        let (body, hair) = files(kind);
        let sizes: usize = textures.iter().map(|t| t.len()).sum();
        let total = body.len() + hair[0].len() + sizes;
        assert!(total <= 700 * 1024, "{}: {total} bytes", kind.name());
        assert!(hair.iter().all(|h| h.len() <= 120 * 1024));
    }
}
