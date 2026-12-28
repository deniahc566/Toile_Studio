//! Ticket 15: the cloth collides with the avatar and the floor. A placed piece comes to rest on
//! the body with no vertex inside it; a piece that starts inside is pushed out first and stays
//! out; friction holds a piece on a slope that is not too steep and lets it slide on a steeper
//! one; a thicker fabric rests further out. Without its pins a lone piece slides off the body onto
//! the floor (why `ClothPiece::placed` keeps them until seams hold the pieces, ticket 16).

use std::sync::{Arc, OnceLock};

use glam::{DVec2, DVec3, Vec3};
use toile_avatar::{Avatar, Shape};
use toile_engine::geometry::{Point, Segment};
use toile_engine::{Command, Engine, PieceId};
use toile_mesher::{Mesh, MeshInput, mesh};
use toile_sim::body::{HARD_SHARE, SKIN_OFFSET};
use toile_sim::{Body, ClothPiece, ClothSetup, CpuSolver, Fabric, REST_TIME, SimParams, is_calm};

/// The avatar's field, made once for all the tests of this file.
fn mannequin_body() -> Arc<Body> {
    static BODY: OnceLock<Arc<Body>> = OnceLock::new();
    BODY.get_or_init(|| Arc::new(Body::of_shape(Shape::sample())))
        .clone()
}

#[test]
fn the_default_field_has_the_grid_of_ticket_15() {
    // Shape::bounds and the field's room give the grid the field had before ticket 44.
    let body = mannequin_body();
    assert_eq!(body.origin, Vec3::new(-0.80, -0.03, -0.26));
    assert_eq!(body.size, [161, 184, 56]);
}

#[test]
fn the_field_is_mirrored_as_the_body_is() {
    // v2 ticket 40: the grid's nodes stand in pairs about x = 0, so a garment's two sides touch
    // the same field. A size whose box is no whole number of cells wide.
    let mut measurements = toile_avatar::Measurements::proportional_of(
        toile_avatar::BodyKind::Female,
        167.0,
        97.0,
        79.0,
        102.0,
    );
    measurements.thigh = 57.0;
    let body = Body::of_shape(&Shape::new(measurements));
    let [nx, ny, nz] = body.size;
    let mut worst = 0.0f32;
    for k in 0..nz {
        for j in 0..ny {
            for i in 0..nx {
                let (here, there) = (body.node(i, j, k), body.node(nx - 1 - i, j, k));
                // Where cloth can touch it; further out the values are coarser.
                if here.abs() < 0.02 {
                    worst = worst.max((here - there).abs());
                }
            }
        }
    }
    assert!(worst < 2.0e-5, "{} mm", worst * 1000.0);
}

/// A 300 × 400 mm rectangle (coarse mesh, so that the debug build is quick) placed at `point`,
/// with `offset` mm and `rotation` degrees: its mesh, and the engine's piece.
fn placed_mesh(point: &str, offset: f64, rotation: f64) -> (Engine, PieceId, Mesh) {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    let corners = [
        (-150.0, -200.0),
        (150.0, -200.0),
        (150.0, 200.0),
        (-150.0, 200.0),
    ];
    engine
        .apply(Command::AddPiece {
            points: corners.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            name: "Piece".into(),
        })
        .unwrap();
    let id = engine.pieces().next().unwrap().id();
    engine
        .apply(Command::SetMeshEdgeLength {
            pieces: vec![id],
            length: 25.0,
        })
        .unwrap();
    engine
        .apply(Command::PlacePieces {
            pieces: vec![id],
            point: Some(point.to_owned()),
        })
        .unwrap();
    let mut placement = engine.piece(id).unwrap().placement().unwrap().clone();
    placement.offset = offset;
    placement.rotation = rotation;
    engine
        .apply(Command::SetPlacement {
            piece: id,
            placement,
        })
        .unwrap();
    let piece_mesh = mesh(&MeshInput::from_piece(engine.piece(id).unwrap())).unwrap();
    (engine, id, piece_mesh)
}

/// The nearest a vertex is to the true body surface (the mannequin's signed distance function,
/// not the field), metres: negative if a vertex is inside.
fn nearest_to_the_body(x: &[Vec3]) -> f64 {
    x.iter()
        .map(|p| Shape::sample().distance(p.as_dvec3()))
        .fold(f64::MAX, f64::min)
}

#[test]
fn the_field_is_the_mannequin_near_its_surface() {
    let body = mannequin_body();
    // A 1 cm grid around the 1.75 m body: under 2 M nodes (under 4 MB of halves).
    let [nx, ny, nz] = body.size;
    assert!(nx * ny * nz < 2_000_000, "{:?}", body.size);
    assert_eq!(body.cell, 0.01);
    // Points near the surface (on the arrangement points' normals): the field is the distance
    // within the interpolation error.
    for point in Avatar::sample().points() {
        for gap in [-0.005f32, 0.0, 0.003, 0.01] {
            let p = point.position + point.normal * gap;
            let field = body.obstacle(p);
            let exact = Shape::sample().distance(p.as_dvec3()) as f32;
            assert!(
                (field.w - exact).abs() < 1.0e-3,
                "{} at {gap}: field {} vs {exact}",
                point.key,
                field.w
            );
            assert!(field.truncate().dot(point.normal) > 0.9, "{}", point.key);
        }
    }
    // The floor is the nearest obstacle below the body's reach.
    let floor = body.obstacle(Vec3::new(0.5, 0.004, 0.5));
    assert_eq!(floor, glam::Vec4::new(0.0, 1.0, 0.0, 0.004));
}

/// Runs `solver` for `frames` frames: the frame from which it stays calm by the app's rule
/// (`None` if it is not calm at the end), the first frame at which it is at rest by that rule
/// (calm for [`REST_TIME`]: the app stops there), and the nearest a vertex came to the true body
/// surface (checked every 10 frames and at the end), metres.
fn run(solver: &mut CpuSolver, frames: usize) -> (Option<usize>, Option<usize>, f64) {
    let rest_frames = (REST_TIME / solver.params().frame_time).round() as usize;
    let mut calm_from = None;
    let mut rest = None;
    let mut nearest = f64::MAX;
    for frame in 0..frames {
        solver.frame();
        assert!(solver.x.iter().all(|x| x.is_finite()), "frame {frame}");
        if frame % 10 == 9 {
            nearest = nearest.min(nearest_to_the_body(&solver.x));
        }
        if is_calm(solver.rms_speed(), solver.max_speed()) {
            let from = *calm_from.get_or_insert(frame);
            if frame + 1 - from >= rest_frames {
                rest.get_or_insert(frame);
            }
        } else {
            calm_from = None;
        }
    }
    (calm_from, rest, nearest.min(nearest_to_the_body(&solver.x)))
}

#[test]
fn a_placed_piece_comes_to_rest_on_the_body_with_no_vertex_inside() {
    // A sleeve-like piece at the left arm, the default 30 mm off the arm's cylinder, pinned at
    // its two top corners (a lone piece would slide off, see below): it falls onto the arm and
    // wraps round it.
    let (engine, id, piece_mesh) = placed_mesh("arm-left", 30.0, 0.0);
    let cloth =
        ClothPiece::placed(engine.piece(id).unwrap(), &piece_mesh, 1, Avatar::sample()).unwrap();
    assert_eq!(cloth.pins.len(), 2);
    let contact = SKIN_OFFSET + cloth.fabric.thickness_mm * 0.5e-3;
    let body = mannequin_body();
    let setup = ClothSetup::build(&[cloth]).with_body(body.clone());
    let first = setup.positions.clone();
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let (_, rest, nearest) = run(&mut solver, 300);
    // At rest by the app's rule within 5 s (frame 196). The app stops there; run on, its free end
    // can still stir: with the contact of ticket 31 a fold of it snaps at frame 266 and it is
    // calm again from frame 277.
    println!("the piece on the arm is at rest at frame {rest:?}");
    assert!(rest.is_some(), "not at rest within 5 s");
    // It fell onto the arm: vertices touch it (at their contact distance), it moved, and no
    // vertex went inside at any time.
    let touching = solver
        .x
        .iter()
        .filter(|x| body.obstacle(**x).w < contact + 5.0e-4)
        .count();
    assert!(touching >= 10, "{touching} vertices touch the body");
    let moved = solver
        .x
        .iter()
        .zip(&first)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0f32, f32::max);
    assert!(moved > 0.02, "the piece moved {moved} m");
    assert!(nearest > 1.0e-3, "a vertex came to {nearest} m of the body");
    let field = solver
        .x
        .iter()
        .map(|x| body.obstacle(*x).w)
        .fold(f32::MAX, f32::min);
    assert!(
        field > HARD_SHARE * contact,
        "{field} m from the body in the field"
    );
    // "At rest" is a speed threshold, not a proof (slow creep passes it): 3 s more, and the piece
    // stays about where it is (it creeps under a millimetre, less and less), still outside.
    let rest = solver.x.clone();
    let (_, _, later) = run(&mut solver, 180);
    let drift = solver
        .x
        .iter()
        .zip(&rest)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0f32, f32::max);
    assert!(drift < 2.0e-3, "it moved on {drift} m after coming to rest");
    assert!(later > 1.0e-3, "a vertex came to {later} m of the body");
}

#[test]
fn a_piece_that_starts_inside_the_body_is_pushed_out_first() {
    // No offset: the cylinder is round and the arm is not, and the piece's top reaches into the
    // shoulder.
    let (engine, id, piece_mesh) = placed_mesh("arm-left", 0.0, 0.0);
    let mut cloth =
        ClothPiece::placed(engine.piece(id).unwrap(), &piece_mesh, 1, Avatar::sample()).unwrap();
    // The test fabric of tickets 13 and 25. The default fabric (ticket 18, cotton poplin, lighter
    // and less stiff in bending) swings on and comes to rest here only after about 17 s.
    cloth.fabric = Fabric::COTTON;
    let contact = SKIN_OFFSET + cloth.fabric.thickness_mm * 0.5e-3;
    let inside = cloth
        .positions
        .iter()
        .filter(|p| Shape::sample().distance(p.as_dvec3()) < 0.0)
        .count();
    assert!(inside > 50, "{inside} vertices start inside the body");
    let body = mannequin_body();
    let setup = ClothSetup::build(&[cloth]).with_body(body.clone());
    // Out to the contact distance (a little short of it in the armpit, where the surface curves
    // round the point).
    for p in &setup.positions {
        assert!(body.obstacle(*p).w > 0.8 * contact, "{p} starts inside");
        assert!(
            Shape::sample().distance(p.as_dvec3()) > 1.0e-3,
            "{p} starts inside"
        );
    }
    // Pushed out, the piece is wound tight round the arm and pulls hard on it: it still does
    // not go in, and comes to rest (its long free end swings for a while). Vertices pressed hard stop at `keep_out`'s limit (half the
    // contact distance in the field, about 1.1 mm; the field is within a few tenths of a
    // millimetre of the true surface).
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let (calm_from, _, nearest) = run(&mut solver, 480);
    assert!(nearest > 0.5e-3, "a vertex came to {nearest} m of the body");
    assert!(calm_from.is_some(), "not at rest after 8 s");
}

#[test]
fn without_pins_a_lone_piece_slides_off_the_body_and_rests_on_the_floor() {
    let (engine, id, piece_mesh) = placed_mesh("torso-front", 30.0, 0.0);
    let mut cloth =
        ClothPiece::placed(engine.piece(id).unwrap(), &piece_mesh, 1, Avatar::sample()).unwrap();
    cloth.pins.clear();
    let contact = SKIN_OFFSET + cloth.fabric.thickness_mm * 0.5e-3;
    let setup = ClothSetup::build(&[cloth]).with_body(mannequin_body());
    let top = setup.positions.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let mut solver = CpuSolver::new(setup, SimParams::default());
    for _ in 0..240 {
        solver.frame();
    }
    let lowest = solver.x.iter().map(|x| x.y).fold(f32::MAX, f32::min);
    let highest = solver.x.iter().map(|x| x.y).fold(f32::MIN, f32::max);
    // The torso is about vertical in front: nothing holds the piece up. It lies on the floor
    // (and the feet) at its contact distance.
    assert!(
        highest < top - 0.8,
        "the top went from {top} to {highest} m"
    );
    assert!(
        (lowest - contact).abs() < 1.0e-3,
        "the lowest vertex is at {lowest} m"
    );
    assert!(nearest_to_the_body(&solver.x) > 0.0);
}

/// A 200 × 200 mm piece of `fabric` (no pins) lying on a plane tilted `angle` degrees (rising
/// toward −z), the warp down the slope: how far it slid down the slope in `frames` frames (m), and
/// how far it is from the plane (m, the mean).
fn on_a_slope(angle: f32, fabric: Fabric, frames: usize) -> (f32, f32) {
    let theta = angle.to_radians();
    let normal = Vec3::new(0.0, theta.cos(), theta.sin());
    let down = Vec3::new(0.0, -theta.sin(), theta.cos());
    let origin = Vec3::new(0.0, 1.0, 0.0);
    let (o, n) = (origin.as_dvec3(), normal.as_dvec3());
    // The plane's signed distance on a 1 cm grid (the floor far below).
    let body = Arc::new(Body::from_distance(
        move |p: DVec3| (p - o).dot(n),
        DVec3::new(-0.2, 0.7, -0.4),
        DVec3::new(0.2, 1.3, 0.6),
        0.01,
        -10.0,
    ));
    let corners = [
        Point::new(-100.0, -100.0),
        Point::new(100.0, -100.0),
        Point::new(100.0, 100.0),
        Point::new(-100.0, 100.0),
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
    let piece_mesh = mesh(&MeshInput::new(outline, 25.0)).unwrap();
    let contact = SKIN_OFFSET + fabric.thickness_mm * 0.5e-3;
    let positions = piece_mesh
        .positions
        .iter()
        .map(|p| {
            origin
                + normal * contact
                + Vec3::X * (p.x * 1.0e-3) as f32
                + down * (p.y * 1.0e-3) as f32
        })
        .collect();
    let piece = ClothPiece {
        piece: PieceId(1),
        mesh: &piece_mesh,
        generation: 1,
        warp: DVec2::new(0.0, 1.0),
        weft: DVec2::new(1.0, 0.0),
        mirror: None,
        fabric,
        positions,
        pins: Vec::new(),
        gravity_start: None,
        layer: 0,
        elastic: Vec::new(),
        interfacing: Vec::new(),
        on_arm: false,
        on_back: false,
        on_torso: false,
        placed_on: None,
    };
    let setup = ClothSetup::build(&[piece]).with_body(body);
    let first = setup.positions.clone();
    let mut solver = CpuSolver::new(setup, SimParams::default());
    for _ in 0..frames {
        solver.frame();
    }
    let count = first.len() as f32;
    let slid = solver
        .x
        .iter()
        .zip(&first)
        .map(|(x, f)| (*x - *f).dot(down))
        .sum::<f32>()
        / count;
    let gap = solver
        .x
        .iter()
        .map(|x| (*x - origin).dot(normal))
        .sum::<f32>()
        / count;
    (slid, gap)
}

#[test]
fn friction_holds_a_piece_on_a_gentle_slope_and_lets_it_slide_on_a_steep_one() {
    // 20°: tan 20° = 0.36. With μ = 0.5 friction holds the piece; with μ = 0.2 it slides with
    // g (sin θ − μ cos θ), slowed by the air drag (2/s): x(t) = a/c t − a/c² (1 − e^(−ct)).
    let fabric = |friction| Fabric {
        friction,
        ..Fabric::COTTON
    };
    let (held, gap) = on_a_slope(20.0, fabric(0.5), 30);
    assert!(held.abs() < 1.0e-3, "it crept {held} m");
    assert!(
        (gap - (SKIN_OFFSET + 0.15e-3)).abs() < 1.0e-4,
        "{gap} m from the plane"
    );
    let theta = 20.0f32.to_radians();
    let expected = |mu: f32| {
        let a = 9.81 * (theta.sin() - mu * theta.cos());
        let (c, t) = (2.0f32, 0.5f32);
        a / c * t - a / (c * c) * (1.0 - (-c * t).exp())
    };
    for mu in [0.0, 0.2] {
        let (slid, _) = on_a_slope(20.0, fabric(mu), 30);
        assert!(
            (slid / expected(mu) - 1.0).abs() < 0.05,
            "μ = {mu}: slid {slid} m, not {} m",
            expected(mu)
        );
    }
}

#[test]
fn a_thicker_fabric_rests_further_from_the_body() {
    // Half the thickness is outside the cloth's middle surface, plus the skin offset.
    for thickness in [0.3f32, 4.0] {
        let fabric = Fabric {
            thickness_mm: thickness,
            friction: 0.8,
            ..Fabric::COTTON
        };
        let (_, gap) = on_a_slope(10.0, fabric, 20);
        let expected = SKIN_OFFSET + thickness * 0.5e-3;
        assert!(
            (gap - expected).abs() < 1.0e-4,
            "{thickness} mm: {gap} m from the plane, not {expected}"
        );
    }
}
