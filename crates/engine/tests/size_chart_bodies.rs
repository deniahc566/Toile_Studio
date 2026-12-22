//! v2 ticket 02: each size of each built-in size chart gives a body that measures the chart. The
//! girths on the generated mesh within 1 cm; every measurement on the body's field within 2 mm
//! (the shoulders may be wider: the arms keep their room).

use glam::{DVec2, DVec3, Vec3};
use toile_avatar::mannequin::hull_perimeter;
use toile_avatar::{Measurement, Mesh, Shape};
use toile_engine::template::size_charts;

/// The girth of the trunk on the mesh at height `y`: the perimeter of the convex hull of the
/// mesh's section, without the arms (a point nearer to an arm than to the trunk).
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
fn each_size_gives_a_body_that_measures_the_chart() {
    for chart in size_charts() {
        for size in &chart.sizes {
            let body = chart.measurements(size).unwrap();
            assert_eq!(body.kind, chart.kind);
            let shape = Shape::new(body);
            let mesh = shape.generate();
            let height = f64::from(mesh.bounds().unwrap().max.y) * 100.0;
            assert!(
                (height - body.height).abs() < 0.5,
                "{size}: height {height}"
            );
            for m in [
                Measurement::Bust,
                Measurement::Waist,
                Measurement::Hip,
                Measurement::UnderBust,
            ]
            .into_iter()
            .filter(|m| m.applies_to(body.kind))
            {
                let on_mesh = mesh_girth(&shape, &mesh, shape.line_y(m) as f32) * 100.0;
                assert!(
                    (on_mesh - body.get(m)).abs() < 1.0,
                    "{} {size}: {m:?} {on_mesh} cm on the mesh, not {}",
                    chart.id,
                    body.get(m)
                );
            }
            let measured = shape.measure();
            for m in body.kind.measurements() {
                let (set, got) = (body.get(m), measured.get(m));
                let wider = m == Measurement::Shoulder && got > set;
                assert!(
                    (got - set).abs() < 0.2 || wider,
                    "{} {size}: {m:?} {got} cm on the body, not {set}",
                    chart.id
                );
            }
        }
    }
}
