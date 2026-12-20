//! The mannequin's measurements (ticket 44): the mesh made for a set of measurements has them
//! (girths within 1 cm at the bust, waist and hip lines, the height within 0.5 cm), its surface
//! has no kink, the arms stay free of the trunk, and the arrangement points follow the shape.

use std::sync::OnceLock;

use glam::{DVec2, DVec3, Vec3};
use toile_avatar::arrange::{self, Wrap};
use toile_avatar::mannequin::hull_perimeter;
use toile_avatar::{Avatar, Measurement, Measurements, Mesh, Shape};

/// The default, two sizes of the standard range, and the corners of the ranges (each girth at
/// its smallest or largest, at the smallest and the largest height): their shapes and meshes,
/// made once for all the tests of this file.
fn shapes() -> &'static [(Measurements, Shape, Mesh)] {
    static SHAPES: OnceLock<Vec<(Measurements, Shape, Mesh)>> = OnceLock::new();
    SHAPES.get_or_init(|| {
        measurements()
            .into_iter()
            .map(|m| {
                let shape = Shape::new(m);
                let mesh = shape.generate();
                (m, shape, mesh)
            })
            .collect()
    })
}

fn measurements() -> Vec<Measurements> {
    let mut list = vec![
        Measurements::DEFAULT,
        Measurements {
            height: 160.0,
            bust: 96.0,
            waist: 80.0,
            hip: 104.0,
            ..Measurements::DEFAULT
        },
        Measurements {
            height: 158.0,
            bust: 84.0,
            waist: 66.0,
            hip: 90.0,
            ..Measurements::DEFAULT
        },
    ];
    let [bust, waist, hip] =
        [Measurement::Bust, Measurement::Waist, Measurement::Hip].map(|m| m.range());
    for height in Measurement::Height.range() {
        for corner in 0..8 {
            let pick = |range: [f64; 2], bit: usize| range[(corner >> bit) & 1];
            list.push(Measurements {
                height,
                bust: pick(bust, 0),
                waist: pick(waist, 1),
                hip: pick(hip, 2),
                ..Measurements::DEFAULT
            });
        }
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
fn the_default_is_the_table_and_measures_88_70_96() {
    let shape = Shape::sample();
    assert_eq!(shape.factors(), toile_avatar::mannequin::Factors::ONE);
    for (y, girth) in [
        (shape.line_y(Measurement::Bust), 0.88),
        (shape.line_y(Measurement::Waist), 0.70),
        (shape.line_y(Measurement::Hip), 0.96),
    ] {
        assert!(
            (shape.girth(y) - girth).abs() < 5e-4,
            "{y}: {}",
            shape.girth(y)
        );
    }
    assert_eq!(Measurements::DEFAULT.check(), Ok(()));
}

#[test]
fn the_mesh_has_the_measurements() {
    for (measurements, shape, mesh) in shapes() {
        mesh.validate().unwrap();
        let bounds = mesh.bounds().unwrap();
        let height = f64::from(bounds.max.y) * 100.0;
        assert!(
            (height - measurements.height).abs() < 0.5,
            "{measurements:?}: height {height} cm"
        );
        assert!(bounds.min.y.abs() < 0.002, "{measurements:?}: on the floor");
        for (name, y, set) in [
            ("bust", shape.line_y(Measurement::Bust), measurements.bust),
            (
                "waist",
                shape.line_y(Measurement::Waist),
                measurements.waist,
            ),
            ("hip", shape.line_y(Measurement::Hip), measurements.hip),
        ] {
            let field = shape.girth(y) * 100.0;
            let on_mesh = mesh_girth(shape, mesh, y as f32) * 100.0;
            assert!(
                (field - set).abs() < 0.1,
                "{measurements:?}: {name} {field} cm in the field"
            );
            assert!(
                (on_mesh - set).abs() < 1.0,
                "{measurements:?}: {name} {on_mesh} cm on the mesh"
            );
        }
    }
}

#[test]
fn the_surface_has_no_kink() {
    // The largest angle between the normals of two mesh neighbours on the front and back center
    // lines of the trunk (side view), from below the seat to the base of the neck. A kink (a
    // crease where two parts meet without a fillet) gives 90° or more; the default mannequin has
    // at most 21° here, the corners of the ranges up to 43° (a fold under a large seat).
    for (measurements, shape, mesh) in shapes() {
        let s = shape.scale() as f32;
        let mut worst: f32 = 0.0;
        for triangle in mesh.indices.chunks_exact(3) {
            for k in 0..3 {
                let (a, b) = (triangle[k] as usize, triangle[(k + 1) % 3] as usize);
                let p = Vec3::from_array(mesh.positions[a]);
                if p.x.abs() > 0.04 * s || !(0.82 * s..1.44 * s).contains(&p.y) {
                    continue;
                }
                let na = Vec3::from_array(mesh.normals[a]);
                let nb = Vec3::from_array(mesh.normals[b]);
                worst = worst.max(na.dot(nb).clamp(-1.0, 1.0).acos().to_degrees());
            }
        }
        let limit = if *measurements == Measurements::DEFAULT {
            25.0
        } else {
            50.0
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
    let small = Measurements {
        height: 150.0,
        bust: 76.0,
        waist: 56.0,
        hip: 82.0,
        ..Measurements::DEFAULT
    };
    let large = Measurements {
        height: 195.0,
        bust: 124.0,
        waist: 112.0,
        hip: 128.0,
        ..Measurements::DEFAULT
    };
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
    assert_eq!(measurements.check(), Err(Measurement::Waist));
    measurements.waist = f64::NAN;
    assert_eq!(measurements.check(), Err(Measurement::Waist));
    measurements.waist = 70.0;
    measurements.height = 195.1;
    assert_eq!(measurements.check(), Err(Measurement::Height));
    for m in Measurement::ALL {
        let [min, max] = m.range();
        assert!(min < Measurements::DEFAULT.get(m) && Measurements::DEFAULT.get(m) < max);
    }
}
