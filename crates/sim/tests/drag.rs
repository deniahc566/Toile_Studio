//! Dragging the cloth (ticket 17): the pick finds the vertex under a ray, a dragged vertex follows
//! its target, the cloth falls back after the release, nothing becomes NaN with a far target or a
//! stiff spring, and the body (ticket 15) keeps a dragged vertex out.

use std::sync::Arc;

use glam::{DVec2, DVec3, Vec3};
use toile_engine::PieceId;
use toile_engine::geometry::{Point, Segment};
use toile_mesher::{Mesh, MeshInput, mesh};
use toile_sim::drag::pick;
use toile_sim::place::{initial_positions, top_corners};
use toile_sim::{Body, ClothPiece, ClothSetup, CpuSolver, Drag, Fabric, SimParams, is_calm};

/// A rectangle mesh, x from `x0`, y from 0 (mm, y down).
fn rectangle(x0: f64, width: f64, height: f64, h: f64) -> Mesh {
    let corners = [
        Point::new(x0, 0.0),
        Point::new(x0 + width, 0.0),
        Point::new(x0 + width, height),
        Point::new(x0, height),
    ];
    let outline = corners
        .iter()
        .enumerate()
        .map(|(i, &from)| {
            (
                from,
                Segment::Line {
                    to: corners[(i + 1) % 4],
                },
            )
        })
        .collect();
    mesh(&MeshInput::new(outline, h)).unwrap()
}

/// A piece hanging from its top corners in front of the avatar (warp vertical).
fn hanging(mesh: &Mesh) -> ClothSetup {
    let positions = initial_positions(mesh);
    let pins = top_corners(mesh, &positions);
    ClothSetup::build(&[ClothPiece {
        piece: PieceId(1),
        mesh,
        generation: 1,
        warp: DVec2::new(0.0, 1.0),
        weft: DVec2::new(1.0, 0.0),
        mirror: None,
        fabric: Fabric::COTTON,
        positions,
        pins,
        gravity_start: None,
    }])
}

/// The cloth slot under a ray from the front (+z, looking along −z) through (x, y).
fn pick_from_front(solver: &CpuSolver, x: f64, y: f64) -> Option<u32> {
    pick(
        solver.setup(),
        &solver.x,
        DVec3::new(x, y, 3.0),
        DVec3::new(0.0, 0.0, -1.0),
    )
    .map(|p| p.slot)
}

/// The largest relative stretch of a triangle edge.
fn max_stretch(solver: &CpuSolver) -> f32 {
    solver
        .setup()
        .rest_edges()
        .iter()
        .map(|&([a, b], rest)| solver.x[a as usize].distance(solver.x[b as usize]) / rest - 1.0)
        .fold(f32::MIN, f32::max)
}

/// A 200 × 300 mm piece hanging at rest (coarse, so that the debug build is quick).
fn settled() -> CpuSolver {
    let mesh = rectangle(-100.0, 200.0, 300.0, 25.0);
    let mut solver = CpuSolver::new(hanging(&mesh), SimParams::default());
    for _ in 0..240 {
        solver.frame();
    }
    assert!(is_calm(solver.rms_speed(), solver.max_speed()));
    solver
}

/// The slot at the middle of the bottom edge, picked from the front.
fn bottom_middle(solver: &CpuSolver) -> u32 {
    let bottom = solver.x.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    pick_from_front(solver, 0.0, bottom as f64 + 0.01).expect("the cloth is there")
}

#[test]
fn the_pick_takes_the_vertex_under_the_ray_and_never_a_pin() {
    let solver = settled();
    let setup = solver.setup();
    // A ray 1 mm from a vertex (toward the middle of the piece, so that it is on the cloth)
    // takes that vertex.
    let middle = solver.x.iter().copied().sum::<Vec3>() / solver.x.len() as f32;
    for slot in (0..solver.x.len()).step_by(7) {
        if setup.pinned[slot] {
            continue;
        }
        let p = solver.x[slot];
        let toward = ((middle - p) * Vec3::new(1.0, 1.0, 0.0)).normalize_or_zero() * 0.001;
        let hit = pick_from_front(&solver, (p.x + toward.x) as f64, (p.y + toward.y) as f64)
            .unwrap_or_else(|| panic!("no hit at slot {slot}"));
        assert_eq!(hit as usize, slot);
    }
    let p = solver.x[bottom_middle(&solver) as usize];
    let hit = pick(
        setup,
        &solver.x,
        DVec3::new(p.x as f64, p.y as f64 + 0.001, 3.0),
        DVec3::NEG_Z,
    )
    .expect("a hit");
    assert!((hit.distance - (3.0 - p.z as f64)).abs() < 0.01, "{hit:?}");
    assert!(
        (hit.point - DVec3::new(p.x as f64, p.y as f64 + 0.001, 3.0 - hit.distance)).length()
            < 1.0e-9
    );
    // Beside the cloth, or away from it: no hit.
    assert_eq!(pick_from_front(&solver, 0.5, 1.4), None);
    assert_eq!(
        pick(setup, &solver.x, DVec3::new(0.0, 1.4, 3.0), DVec3::Z),
        None
    );
    // At a pin, the nearest corner that is not pinned.
    let pin = setup.pinned.iter().position(|&p| p).unwrap();
    let p = solver.x[pin];
    let hit = pick_from_front(&solver, p.x as f64 * 0.98, p.y as f64 - 0.002).expect("a hit");
    assert!(!setup.pinned[hit as usize]);
    assert!(solver.x[hit as usize].distance(p) < 0.05);
}

#[test]
fn a_dragged_vertex_follows_its_target_and_the_cloth_falls_back_after_the_release() {
    let mut solver = settled();
    let rest = solver.x.clone();
    let slot = bottom_middle(&solver);
    let start = solver.x[slot as usize];
    // Pull it 10 cm forward and 5 cm up in half a second (0.2 m/s), then hold it there.
    let goal = start + Vec3::new(0.0, 0.05, 0.10);
    for frame in 0..60 {
        let target = start.lerp(goal, ((frame + 1) as f32 / 30.0).min(1.0));
        let drag = solver.set_drag(Some(Drag::new(slot, target)));
        assert_eq!(drag, Some(Drag::new(slot, target)));
        solver.frame();
        let lag = solver.x[slot as usize].distance(target);
        assert!(lag < 0.005, "frame {frame}: {:.2} mm behind", lag * 1000.0);
    }
    assert!(solver.x[slot as usize].distance(goal) < 1.0e-3);
    assert!(max_stretch(&solver) < 0.05, "{}", max_stretch(&solver));
    // The cloth came with it: the vertices near the dragged one moved forward too.
    let near = (0..rest.len())
        .filter(|&i| i != slot as usize && rest[i].distance(start) < 0.05)
        .collect::<Vec<_>>();
    assert!(!near.is_empty());
    for &i in &near {
        assert!(solver.x[i].z - rest[i].z > 0.03, "vertex {i}");
    }

    // Let go: it falls back down at once, and comes to rest about where it hung before.
    solver.set_drag(None);
    for _ in 0..30 {
        solver.frame();
    }
    let fallen = solver.x[slot as usize];
    assert!(
        fallen.y < goal.y - 0.02,
        "it fell: {} -> {}",
        goal.y,
        fallen.y
    );
    comes_to_rest(&mut solver, &rest, 900);
}

/// Runs the solver until it is calm (at most `frames` frames), then checks that every vertex is
/// within 3 cm of `rest`.
fn comes_to_rest(solver: &mut CpuSolver, rest: &[Vec3], frames: u32) {
    let mut frame = 0;
    while frame < frames {
        solver.frame();
        frame += 1;
        if frame > 60 && is_calm(solver.rms_speed(), solver.max_speed()) {
            break;
        }
    }
    assert!(solver.x.iter().all(|x| x.is_finite()));
    assert!(
        is_calm(solver.rms_speed(), solver.max_speed()),
        "still moving after {frame} frames"
    );
    let off = solver
        .x
        .iter()
        .zip(rest)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0f32, f32::max);
    assert!(off < 0.03, "{:.1} mm from where it hung", off * 1000.0);
}

#[test]
fn a_pull_in_the_plane_of_the_cloth_lets_it_go_back_and_come_to_rest() {
    // The view plane often is the cloth's plane (the cloth faces the camera). Up: the cloth above
    // the vertex folds. Down: the pins hold it, so the spring gives and the cloth stretches a
    // little. After the release, the cloth does not swing far past where it hung, and it comes
    // to rest there (a stiff spring stretched it so far that it did not).
    let settled = settled();
    let rest = settled.x.clone();
    let middle = rest.iter().map(|p| p.y).sum::<f32>() / rest.len() as f32;
    let slot = pick_from_front(&settled, 0.0, middle as f64).expect("the cloth is there");
    let start = rest[slot as usize];
    for (pull, follows) in [
        (Vec3::new(0.0, 0.1, 0.0), true),
        (Vec3::new(0.0, -0.05, 0.0), false),
    ] {
        let mut solver = settled.clone();
        for frame in 0..60 {
            let target = start + pull * ((frame + 1) as f32 / 30.0).min(1.0);
            solver.set_drag(Some(Drag::new(slot, target)));
            solver.frame();
        }
        let held = solver.x[slot as usize];
        if follows {
            assert!(
                held.distance(start + pull) < 0.005,
                "{pull}: {held} {start}"
            );
        } else {
            assert!(
                held.distance(start) < pull.length() / 2.0,
                "{pull}: the spring gives"
            );
        }
        assert!(
            max_stretch(&solver) < 0.3,
            "{pull}: {}",
            max_stretch(&solver)
        );
        solver.set_drag(None);
        let pulled = held.distance(start);
        for _ in 0..300 {
            solver.frame();
            let away = solver.x[slot as usize].distance(start);
            assert!(away < pulled + 2.0 * pull.length(), "{pull}: {away} m away");
        }
        comes_to_rest(&mut solver, &rest, 600);
    }
}

#[test]
fn a_far_target_or_a_stiff_spring_gives_no_nan() {
    let mut solver = settled();
    let slot = bottom_middle(&solver);
    let first = solver.setup().positions[slot as usize];
    // Far away and very stiff: the solver takes a target within reach and the stiffest spring.
    let far = Drag {
        slot,
        target: Vec3::new(1.0e4, -3.0e4, 2.0e4),
        stiffness: 1.0e12,
    };
    let used = solver.set_drag(Some(far)).expect("a drag");
    assert_eq!(used.stiffness, Drag::MAX_STIFFNESS);
    assert!((used.target.distance(first) - Drag::MAX_REACH).abs() < 1.0e-4);
    for frame in 0..60 {
        solver.frame();
        assert!(
            solver.x.iter().all(|x| x.is_finite()),
            "frame {frame} with the target far away"
        );
    }
    // Toward the target, as far as the pins let it.
    assert!(solver.x[slot as usize].distance(used.target) < Drag::MAX_REACH - 0.1);
    // Then a jump to the other side, then let go.
    solver.set_drag(Some(Drag {
        target: first - (used.target - first),
        ..used
    }));
    for _ in 0..30 {
        solver.frame();
    }
    solver.set_drag(None);
    for _ in 0..120 {
        solver.frame();
    }
    assert!(solver.x.iter().all(|x| x.is_finite()));
    assert!(solver.v.iter().all(|v| v.is_finite()));

    // No drag for a pinned slot, a slot that is not in the cloth, or a target that is not a number.
    let pin = solver.setup().pinned.iter().position(|&p| p).unwrap() as u32;
    for drag in [
        Drag::new(pin, first),
        Drag::new(solver.setup().vertex_count() as u32, first),
        Drag::new(slot, Vec3::NAN),
        Drag::new(slot, Vec3::INFINITY),
        Drag {
            stiffness: f32::NAN,
            ..Drag::new(slot, first)
        },
    ] {
        assert_eq!(solver.set_drag(Some(drag)), None, "{drag:?}");
    }
    // A negative stiffness pulls nothing.
    let soft = Drag {
        stiffness: -5.0,
        ..Drag::new(slot, first)
    };
    assert_eq!(solver.set_drag(Some(soft)).unwrap().stiffness, 0.0);
}

#[test]
fn a_dragged_vertex_stays_out_of_the_body() {
    // A ball behind the hanging cloth (ticket 15's body): the pointer pulls a vertex into it, but
    // the spring comes before the contact in the vertex's block, so the contact keeps it out.
    let settled = settled();
    let middle = settled.x.iter().copied().sum::<Vec3>() / settled.x.len() as f32;
    let center = middle - Vec3::new(0.0, 0.0, 0.12);
    let ball = move |p: DVec3| (p - center.as_dvec3()).length() - 0.08;
    let body = Body::from_distance(
        ball,
        center.as_dvec3() - DVec3::splat(0.15),
        center.as_dvec3() + DVec3::splat(0.15),
        0.005,
        0.0,
    );
    let mut solver = CpuSolver::new(
        settled.setup().clone().with_body(Arc::new(body)),
        SimParams::default(),
    );
    solver.x.clone_from(&settled.x);
    let slot = pick_from_front(&solver, middle.x as f64, middle.y as f64).expect("on the cloth");
    for frame in 0..90 {
        let target = solver.x[slot as usize].lerp(center, ((frame + 1) as f32 / 30.0).min(1.0));
        solver.set_drag(Some(Drag::new(slot, target)));
        solver.frame();
        let gap = ball(solver.x[slot as usize].as_dvec3());
        assert!(gap > 0.0, "frame {frame}: {:.1} mm inside", -gap * 1000.0);
    }
    // It went as far as the ball lets it: onto its surface.
    let gap = ball(solver.x[slot as usize].as_dvec3());
    assert!(gap < 0.01, "{:.1} mm from the ball", gap * 1000.0);
    assert!(solver.x.iter().all(|x| x.is_finite()));
}
