//! The mannequin's measurements (ticket 44): the mesh made for a set of measurements has them
//! (girths within 1 cm at the bust, waist and hip lines, the height within 0.5 cm), its surface
//! has no kink, the arms stay free of the trunk, and the arrangement points follow the shape.

use std::sync::OnceLock;

use glam::{DVec2, DVec3, Vec3};
use toile_avatar::arrange::{self, Wrap};
use toile_avatar::mannequin::hull_perimeter;
use toile_avatar::{Avatar, BodyKind, Measurement, Measurements, Mesh, Shape};

/// The default, two bodies of the standard range, the corners of the ranges (each girth at its
/// smallest or largest, at the smallest and the largest height; details in proportion), and the
/// default and two corners with each detail at the ends of its plausible range: their shapes and
/// meshes, made once for all the tests of this file.
fn shapes() -> &'static [(Measurements, Shape, Mesh)] {
    static SHAPES: OnceLock<Vec<(Measurements, Shape, Mesh)>> = OnceLock::new();
    SHAPES.get_or_init(|| {
        let list = measurements();
        std::thread::scope(|scope| {
            let jobs: Vec<_> = list
                .chunks(list.len().div_ceil(4))
                .map(|chunk| {
                    scope.spawn(move || {
                        chunk
                            .iter()
                            .map(|&m| {
                                let shape = Shape::new(m);
                                let mesh = shape.generate();
                                (m, shape, mesh)
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            jobs.into_iter()
                .flat_map(|job| job.join().unwrap())
                .collect()
        })
    })
}

/// The corners of the main measurements' ranges, details in proportion (both kinds).
fn corners() -> Vec<Measurements> {
    let mut list = corners_of(BodyKind::Female);
    list.extend(corners_of(BodyKind::Male));
    list
}

fn corners_of(kind: BodyKind) -> Vec<Measurements> {
    let [bust, waist, hip] =
        [Measurement::Bust, Measurement::Waist, Measurement::Hip].map(|m| m.range());
    let mut list = Vec::new();
    for height in Measurement::Height.range() {
        for corner in 0..8 {
            let pick = |range: [f64; 2], bit: usize| range[(corner >> bit) & 1];
            list.push(Measurements::proportional_of(
                kind,
                height,
                pick(bust, 0),
                pick(waist, 1),
                pick(hip, 2),
            ));
        }
    }
    list
}

/// `body` with each detail at each end of its plausible range, one at a time.
fn detail_ends(body: Measurements) -> Vec<Measurements> {
    let mut list = Vec::new();
    for detail in body.kind.details() {
        for end in body.plausible(detail) {
            let mut m = body;
            m.set_value(detail, end);
            list.push(m);
        }
    }
    list
}

fn measurements() -> Vec<Measurements> {
    let mut list = vec![
        Measurements::DEFAULT,
        Measurements::proportional(160.0, 96.0, 80.0, 104.0),
        Measurements::proportional(158.0, 84.0, 66.0, 90.0),
    ];
    list.extend(corners());
    list.extend(detail_ends(Measurements::DEFAULT));
    list.extend(detail_ends(Measurements::proportional(
        150.0, 124.0, 56.0, 128.0,
    )));
    list.extend(detail_ends(Measurements::proportional(
        195.0, 76.0, 112.0, 82.0,
    )));
    // The male body: the default, two bodies, the details at the ends on the default and on two
    // corners.
    list.extend([
        Measurements::DEFAULT_MALE,
        Measurements::proportional_of(BodyKind::Male, 168.0, 94.0, 79.0, 96.0),
        Measurements::proportional_of(BodyKind::Male, 178.0, 104.0, 92.0, 106.0),
    ]);
    list.extend(detail_ends(Measurements::DEFAULT_MALE));
    list.extend(detail_ends(Measurements::proportional_of(
        BodyKind::Male,
        150.0,
        124.0,
        56.0,
        128.0,
    )));
    list.extend(detail_ends(Measurements::proportional_of(
        BodyKind::Male,
        195.0,
        76.0,
        112.0,
        82.0,
    )));
    // The tightest arms: the narrowest shoulders and the thickest upper arms, at the largest
    // bust.
    for body in corners().into_iter().filter(|m| m.bust == 124.0) {
        let mut m = body;
        m.shoulder = body.plausible(Measurement::Shoulder)[0];
        m.upper_arm = body.plausible(Measurement::UpperArm)[1];
        list.push(m);
    }
    list
}

/// The girth of the trunk on the mesh at height `y`: the perimeter of the convex hull of the
/// mesh's section, without the arms (a section point nearer to an arm than to the trunk).
fn mesh_girth(shape: &Shape, mesh: &Mesh, y: f32) -> f64 {
    let mut points = Vec::new();
    for triangle in mesh.indices.chunks_exact(3) {
        let p = [0, 1, 2].map(|i| Vec3::from_array(mesh.positions[triangle[i] as usize]));
        for k in 0..3 {
            let (a, b) = (p[k], p[(k + 1) % 3]);
            if (a.y < y) != (b.y < y) {
                let q = a.lerp(b, (y - a.y) / (b.y - a.y)).as_dvec3();
                let arm = shape.arm_distance(DVec3::new(q.x.abs(), q.y, q.z));
                if shape.trunk_distance(q) < arm {
                    points.push(DVec2::new(q.x, q.z));
                }
            }
        }
    }
    hull_perimeter(points)
}

#[test]
fn the_default_is_the_base_body_and_measures_its_measurements() {
    let shape = Shape::sample();
    assert_eq!(shape.factors(), toile_avatar::mannequin::Factors::ONE);
    let measured = shape.measure();
    for m in Measurement::ALL {
        let (set, got) = (Measurements::DEFAULT.get(m), measured.get(m));
        let limit = if m.is_main() { 0.05 } else { 0.06 };
        assert!((got - set).abs() < limit, "{m:?}: {got} cm, not {set}");
    }
    // The crotch landmark is where the legs part on the base body.
    assert!(
        (shape.crotch_on_surface() * 100.0 - Measurements::DEFAULT.crotch_height).abs() < 0.1,
        "{}",
        shape.crotch_on_surface()
    );
    assert_eq!(Measurements::DEFAULT.check(), Ok(()));
}

#[test]
fn the_male_default_is_the_base_body_and_measures_its_measurements() {
    let default = Measurements::DEFAULT_MALE;
    let shape = Shape::new(default);
    assert_eq!(shape.factors(), toile_avatar::mannequin::Factors::ONE);
    let measured = shape.measure();
    for m in default.kind.measurements() {
        let (set, got) = (default.get(m), measured.get(m));
        let limit = if m.is_main() { 0.05 } else { 0.06 };
        assert!((got - set).abs() < limit, "{m:?}: {got} cm, not {set}");
    }
    // A male body has no under-bust: what it measures is the value it has.
    assert_eq!(measured.under_bust, default.under_bust);
    assert!(!Measurement::UnderBust.applies_to(BodyKind::Male));
    assert_eq!(default.check(), Ok(()));
    // The male body is not the female one: wider shoulders and no bust (the chest rows are the
    // same width in front and behind).
    assert!(measured.shoulder > Measurements::DEFAULT.shoulder + 5.0);
}

#[test]
fn the_mesh_has_the_measurements() {
    for (measurements, shape, mesh) in shapes() {
        assert_eq!(measurements.check(), Ok(()), "{measurements:?}");
        mesh.validate().unwrap();
        let bounds = mesh.bounds().unwrap();
        let height = f64::from(bounds.max.y) * 100.0;
        assert!(
            (height - measurements.height).abs() < 0.5,
            "{measurements:?}: height {height} cm"
        );
        assert!(bounds.min.y.abs() < 0.002, "{measurements:?}: on the floor");
        // Every measurement on the field within 2 mm of what was set (the shoulders may be
        // wider: the arms keep their room).
        let measured = shape.measure();
        for m in measurements.kind.measurements() {
            let (set, got) = (measurements.get(m), measured.get(m));
            let wider = m == Measurement::Shoulder && got > set;
            assert!(
                (got - set).abs() < 0.2 || wider,
                "{measurements:?}: {m:?} {got} cm in the field, not {set}"
            );
        }
        // The girths on the mesh within 1 cm.
        for m in [
            Measurement::Bust,
            Measurement::Waist,
            Measurement::Hip,
            Measurement::UnderBust,
        ]
        .into_iter()
        .filter(|m| m.applies_to(measurements.kind))
        {
            let on_mesh = mesh_girth(shape, mesh, shape.line_y(m) as f32) * 100.0;
            let set = measurements.get(m);
            assert!(
                (on_mesh - set).abs() < 1.0,
                "{measurements:?}: {m:?} {on_mesh} cm on the mesh, not {set}"
            );
        }
    }
}

#[test]
fn the_surface_has_no_kink() {
    // The largest angle between the normals of two mesh neighbours on the front and back center
    // lines of the trunk (side view), from below the seat to the base of the neck. A kink (a
    // crease where two parts meet without a fillet) gives 90° or more; the default mannequin has
    // at most 21° here.
    let corners = corners();
    for (measurements, shape, mesh) in shapes() {
        let s = shape.scale() as f32;
        // From 9 cm under the hip line (above the crotch) to 8 cm under the neck line (on the
        // base body 0.82 to 1.44 m).
        let low = shape.line_y(Measurement::Hip) as f32 - 0.09 * s;
        let high = shape.line_y(Measurement::Neck) as f32 - 0.08 * s;
        let mut worst: f32 = 0.0;
        for triangle in mesh.indices.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (triangle[k] as usize, triangle[(k + 1) % 3] as usize);
                let p = Vec3::from_array(mesh.positions[a]);
                if p.x.abs() > 0.04 * s || !(low..high).contains(&p.y) {
                    continue;
                }
                let na = Vec3::from_array(mesh.normals[a]);
                let nb = Vec3::from_array(mesh.normals[b]);
                worst = worst.max(na.dot(nb).clamp(-1.0, 1.0).acos().to_degrees());
            }
        }
        // The default: 21°. A corner of the ranges, or a detail at an end on the default: up to
        // 50° (a fold under a large seat). A detail at an end on a corner (the most extreme
        // bodies): up to 65°.
        let default = measurements.kind.default_body();
        let limit = if *measurements == default {
            25.0
        } else if corners.contains(measurements)
            || Measurement::MAIN
                .iter()
                .all(|&m| measurements.get(m) == default.get(m))
        {
            50.0
        } else {
            65.0
        };
        assert!(worst < limit, "{measurements:?}: {worst}°");
    }
}

#[test]
fn the_arms_stay_free_of_the_trunk() {
    // At the bust, waist and hip lines, between the trunk and the arm (the elbow or the hand at
    // the side) there is air: the tape goes round the trunk alone.
    for (measurements, shape, _) in shapes() {
        for y in [Measurement::Bust, Measurement::Waist, Measurement::Hip].map(|m| shape.line_y(m))
        {
            let z = shape.torso_center_z(y);
            // From the trunk's side outward: first out of the trunk, then out of the whole body
            // before the arm begins (if the arm is at this height).
            let at = |x: f64| DVec3::new(x, y, z);
            let edge = (0..2000)
                .map(|i| i as f64 * 0.0005)
                .find(|&x| shape.trunk_distance(at(x)) > 0.0)
                .expect("the trunk ends");
            let free = (0..2000)
                .map(|i| edge + i as f64 * 0.0005)
                .take_while(|&x| shape.arm_distance(at(x)) > 0.0)
                .filter(|&x| shape.distance(at(x)) > 0.0)
                .count();
            assert!(free >= 10, "{measurements:?} at {y} m: {free} free steps");
        }
    }
}

#[test]
fn the_points_follow_the_shape() {
    let small = Measurements::proportional(150.0, 76.0, 56.0, 82.0);
    let large = Measurements::proportional(195.0, 124.0, 112.0, 128.0);
    let default = Avatar::sample();
    for measurements in [small, large] {
        let avatar = Avatar::new(measurements);
        let shape = avatar.shape();
        assert_eq!(avatar.points().len(), arrange::KEYS.len());
        for (point, old) in avatar.points().iter().zip(default.points()) {
            assert_eq!(point.key, old.key);
            // On the surface of this shape, facing out, and not where the default's point is.
            let position = point.position.as_dvec3();
            assert!(shape.distance(position).abs() < 0.002, "{}", point.key);
            assert!(point.normal.dot(point.facing) > 0.5, "{}", point.key);
            assert!(
                point.position.distance(old.position) > 0.02,
                "{} did not move",
                point.key
            );
            // A typical piece wrapped at the default offset is outside the body.
            let piece: Vec<DVec2> = (0..=12)
                .flat_map(|i| (0..=12).map(move |j| DVec2::new(i as f64 * 15.0, j as f64 * 15.0)))
                .collect();
            let closest = point
                .wrap(&piece, &Wrap::default())
                .iter()
                .map(|p| shape.distance(p.as_dvec3()))
                .fold(f64::MAX, f64::min);
            assert!(closest > 0.005, "{}: {closest} m", point.key);
        }
        // The front torso point is at this shape's bust line.
        let front = avatar.point("torso-front").unwrap();
        assert!((f64::from(front.position.y) - shape.line_y(Measurement::Bust)).abs() < 0.01);
        // The right side mirrors the left.
        let (left, right) = (
            avatar.point("arm-left").unwrap(),
            avatar.point("arm-right").unwrap(),
        );
        assert_eq!(right.position, left.position * Vec3::new(-1.0, 1.0, 1.0));
    }
}

#[test]
fn measurements_out_of_range_are_found() {
    let mut measurements = Measurements::DEFAULT;
    measurements.waist = 55.9;
    assert_eq!(
        measurements.check().unwrap_err().measurement,
        Measurement::Waist
    );
    measurements.waist = f64::NAN;
    assert_eq!(
        measurements.check().unwrap_err().measurement,
        Measurement::Waist
    );
    measurements.waist = 70.0;
    measurements.height = 195.1;
    let error = measurements.check().unwrap_err();
    assert_eq!(error.measurement, Measurement::Height);
    assert_eq!(error.range, [150.0, 195.0]);
    // A detail far from the body's proportions: its plausible range for this body.
    let mut narrow = Measurements::proportional(170.0, 120.0, 100.0, 120.0);
    narrow.shoulder = 34.0;
    let error = narrow.check().unwrap_err();
    assert_eq!(error.measurement, Measurement::Shoulder);
    assert_eq!(error.range, narrow.plausible(Measurement::Shoulder));
    assert!(error.range[0] > 34.0 && error.range[1] <= 50.0, "{error:?}");
    for m in Measurement::ALL {
        let [min, max] = m.range();
        assert!(min < Measurements::DEFAULT.get(m) && Measurements::DEFAULT.get(m) < max);
    }
    // Every body of the main ranges has room for each detail, and its proportional body is
    // plausible.
    for body in corners() {
        assert_eq!(body.check(), Ok(()), "{body:?}");
        for detail in body.kind.details() {
            let [low, high] = body.plausible(detail);
            assert!(high - low >= 2.0, "{body:?}: {detail:?} {low}–{high}");
        }
    }
}
