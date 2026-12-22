//! Ticket 19: the pattern is edited while the cloth simulates. The edited piece is meshed again,
//! its state moves to the new mesh (`carry_state`), and the simulation goes on from there: the
//! cloth keeps its shape, other pieces keep their state, the seams stay sewn and nothing jumps.
//!
//! In the test fabric of tickets 13, 15 and 25 (as `sew.rs`), and the sample bodice's edit again
//! in the app's default fabric (ticket 18, cotton poplin).

use std::sync::{Arc, OnceLock};
use std::time::Instant;

use glam::{DVec2, Vec3};
use toile_avatar::{Avatar, Measurements, Shape};
use toile_engine::geometry::Point;
use toile_engine::sample::{SampleNames, sample};
use toile_engine::{Command, Engine, PieceId};
use toile_mesher::{Mesh, MeshInput, SeamCounts, mesh, mesh_inputs_keeping};
use toile_sim::sew::{SEAM_CLOSED, SEAM_SPEED, seam_gaps};
use toile_sim::{
    Body, ClothPiece, ClothSetup, ClothState, CpuSolver, Fabric, Moved, REST_TIME, SimParams,
    carry_state, cloth_seams, is_calm, unpin_sewn,
};

/// The fabric of the cloth.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cloth {
    /// The test fabric of tickets 13, 15 and 25 (`Fabric::COTTON`), as in `sew.rs`.
    Test,
    /// The app's default fabric (ticket 18: the library's default preset, cotton poplin: stiffer
    /// in stretch, lighter and softer in bending).
    Default,
}

impl Cloth {
    fn fabric(self) -> Fabric {
        match self {
            Cloth::Test => Fabric::COTTON,
            Cloth::Default => Fabric::default(),
        }
    }
}

fn mannequin_body() -> Arc<Body> {
    static BODY: OnceLock<Arc<Body>> = OnceLock::new();
    BODY.get_or_init(|| Arc::new(Body::of_shape(Shape::sample())))
        .clone()
}

/// A piece's mesh as the app has it: the input it was made from, the mesh, its generation.
struct PieceMesh {
    piece: PieceId,
    input: MeshInput,
    mesh: Mesh,
    generation: u64,
}

/// The meshes of a project as the app makes them (`Meshes::sync`): with the seams' edge counts,
/// which a seam keeps while it can (`kept`). A piece whose input did not change keeps its mesh
/// and its generation; the others are meshed again.
fn remesh(engine: &Engine, kept: &mut SeamCounts, before: &[PieceMesh]) -> Vec<PieceMesh> {
    mesh_inputs_keeping(engine, kept)
        .into_iter()
        .map(|(piece, input)| {
            let old = before.iter().find(|m| m.piece == piece);
            match old {
                Some(old) if old.input.key() == input.key() => PieceMesh {
                    piece,
                    input,
                    mesh: old.mesh.clone(),
                    generation: old.generation,
                },
                _ => PieceMesh {
                    piece,
                    mesh: mesh(&input).unwrap(),
                    input,
                    generation: old.map_or(1, |o| o.generation + 1),
                },
            }
        })
        .collect()
}

/// The cloth of the placed pieces as the app builds it: sewn, sewn pieces without pins, with the
/// body.
fn build(engine: &Engine, meshes: &[PieceMesh], cloth: Cloth) -> ClothSetup {
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|m| {
            ClothPiece::placed(
                engine.piece(m.piece)?,
                &m.mesh,
                m.generation,
                Avatar::sample(),
            )
        })
        .map(|piece| ClothPiece {
            fabric: cloth.fabric(),
            ..piece
        })
        .collect();
    let seams = cloth_seams(engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    ClothSetup::sewn(&pieces, &seams).with_body(mannequin_body())
}

/// Simulates until the app's rest rule holds (calm for `REST_TIME`), at most `limit` frames.
/// Returns the frame it came to rest at.
fn settle(solver: &mut CpuSolver, limit: usize) -> Option<usize> {
    let rest_frames = (REST_TIME / solver.params().frame_time).round() as usize;
    let mut calm_from = None;
    for frame in 1..=limit {
        solver.frame();
        if is_calm(solver.rms_speed(), solver.max_speed()) {
            let from = *calm_from.get_or_insert(frame);
            if frame + 1 - from >= rest_frames {
                return Some(frame);
            }
        } else {
            calm_from = None;
        }
    }
    None
}

/// The sample bodice sewn on the avatar and at rest: the project file, the cloth and its state.
struct Rested {
    file: Vec<u8>,
    setup: ClothSetup,
    state: ClothState,
}

fn rested_bodice(cloth: Cloth) -> &'static Rested {
    static RESTED: [OnceLock<Rested>; 2] = [OnceLock::new(), OnceLock::new()];
    RESTED[cloth as usize].get_or_init(|| {
        let file = sample(
            "bodice",
            &SampleNames::new("Sample bodice", "Front", "Back"),
        )
        .unwrap();
        let mut engine = Engine::new();
        engine.load(&file).unwrap();
        let meshes = remesh(&engine, &mut SeamCounts::new(), &[]);
        let setup = build(&engine, &meshes, cloth);
        let mut solver = CpuSolver::new(setup.clone(), SimParams::default());
        // Frame 272 in the test fabric, 377 in cotton poplin (ticket 31; see `tests/sew.rs`).
        let rest = settle(&mut solver, 600);
        println!("the bodice ({cloth:?} fabric) is at rest at frame {rest:?}");
        assert!(rest.is_some());
        Rested {
            file,
            setup,
            state: solver.state(),
        }
    })
}

/// The bodice at rest, opened again, with its meshes and the seams' counts as the app has them.
fn open_rested(cloth: Cloth) -> (Engine, SeamCounts, Vec<PieceMesh>, &'static Rested) {
    let rested = rested_bodice(cloth);
    let mut engine = Engine::new();
    engine.load(&rested.file).unwrap();
    let mut kept = SeamCounts::new();
    let meshes = remesh(&engine, &mut kept, &[]);
    // The same meshes as the rested cloth's.
    assert_eq!(build(&engine, &meshes, cloth).pattern, rested.setup.pattern);
    (engine, kept, meshes, rested)
}

/// Moves point `index` of the outline of the piece named `name` to `to` (mm).
fn move_point(engine: &mut Engine, name: &str, index: usize, to: (f64, f64)) -> PieceId {
    let piece = engine.pieces().find(|p| p.name() == name).unwrap();
    let id = piece.id();
    let point = piece.outline()[index].start;
    engine
        .apply(Command::SetPointPosition {
            point,
            position: Point::new(to.0, to.1),
        })
        .unwrap();
    id
}

/// The stretch of each triangle edge of `setup` at `x`: its length over its rest length.
fn stretches(setup: &ClothSetup, x: &[Vec3]) -> Vec<f32> {
    setup
        .rest_edges()
        .iter()
        .map(|&([a, b], rest)| x[a as usize].distance(x[b as usize]) / rest)
        .collect()
}

fn range(values: &[f32]) -> (f32, f32) {
    values
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)))
}

fn max_gap(setup: &ClothSetup, x: &[Vec3]) -> f32 {
    seam_gaps(setup, x).fold(0.0, f32::max)
}

fn nearest_to_the_body(x: &[Vec3]) -> f64 {
    x.iter()
        .map(|p| Shape::sample().distance(p.as_dvec3()))
        .fold(f64::MAX, f64::min)
}

/// What happens in the frames after a re-mesh.
#[derive(Debug)]
struct After {
    /// The fastest vertex in any frame, m/s.
    fastest: f32,
    /// The first frame the seams were closed (largest gap under 1 mm).
    closed: Option<usize>,
    /// The largest seam gap at the end, m.
    gap: f32,
    /// The farthest a vertex moved from where the re-mesh put it, m.
    moved: f32,
    /// The root mean square of those moves, m.
    rms_moved: f32,
}

/// Runs `frames` frames of `solver` and measures them.
fn run(solver: &mut CpuSolver, frames: usize) -> After {
    let start = solver.x.clone();
    let mut fastest = 0.0f32;
    let mut closed = None;
    for frame in 1..=frames {
        solver.frame();
        assert!(
            solver.x.iter().all(|x| x.is_finite()),
            "NaN at frame {frame}"
        );
        fastest = fastest.max(solver.max_speed());
        if closed.is_none() && solver.max_seam_gap() < 2.0 * SEAM_CLOSED {
            closed = Some(frame);
        }
    }
    let moves: Vec<f32> = solver
        .x
        .iter()
        .zip(&start)
        .map(|(a, b)| a.distance(*b))
        .collect();
    After {
        fastest,
        closed,
        gap: solver.max_seam_gap(),
        moved: moves.iter().copied().fold(0.0, f32::max),
        rms_moved: (moves.iter().map(|m| m * m).sum::<f32>() / moves.len().max(1) as f32).sqrt(),
    }
}

/// The sample bodice at rest, its front's hem corner on the body's left 10 mm out: only the front
/// is meshed again, the state moves to it, and 120 frames go on from there. Checks what every
/// fabric must do (one piece meshed again, the back's state kept, no jump, the shape kept, the
/// seams closed again, on the shoulders, out of the body, at rest again); returns the 120 frames.
fn the_hem_out(cloth: Cloth) -> After {
    let (mut engine, mut kept, meshes, rested) = open_rested(cloth);
    // The front's hem corner on the body's left 10 mm out (the side seam stays about as long:
    // 260.2 → 260.8 mm).
    let front = move_point(&mut engine, "Front", 3, (270.0, 540.0));
    let edited = remesh(&engine, &mut kept, &meshes);
    // Only the front is meshed again: the back keeps its mesh.
    for (before, after) in meshes.iter().zip(&edited) {
        assert_eq!(
            after.generation != before.generation,
            after.piece == front,
            "{:?}",
            after.piece
        );
    }
    let setup = build(&engine, &edited, cloth);
    let started = Instant::now();
    let (state, carried) = carry_state(&rested.setup, &rested.state, &setup, &[]);
    let took = started.elapsed();
    assert_eq!((carried.kept, carried.mapped, carried.fresh), (1, 1, 0));
    assert!(state.is_finite());

    // The back's vertices are where they were, with their velocities.
    let back = 1;
    for (&new, &old) in setup.pieces[back]
        .slots
        .iter()
        .zip(&rested.setup.pieces[back].slots)
    {
        assert_eq!(
            state.positions[new as usize],
            rested.state.positions[old as usize]
        );
        assert_eq!(
            state.velocities[new as usize],
            rested.state.velocities[old as usize]
        );
    }
    // The front's vertices where the mesh did not change (the lattice is anchored at the pattern
    // origin: most of them) are where they were.
    let old_front = &rested.setup.pieces[0];
    let mut same = 0;
    let mut jump = 0.0f32;
    for &slot in &setup.pieces[0].slots {
        let [x, y] = setup.pattern[slot as usize];
        if let Some(&old) = old_front.slots.iter().find(|&&o| {
            let [ox, oy] = rested.setup.pattern[o as usize];
            (ox - x).abs() < 1.0e-3 && (oy - y).abs() < 1.0e-3
        }) {
            same += 1;
            jump = jump
                .max(state.positions[slot as usize].distance(rested.state.positions[old as usize]));
        }
    }
    let count = setup.pieces[0].slots.len();
    // Its shape: the edges stretch as much as before (a new vertex is placed on the old surface,
    // and the new strip outside the old outline in the plane of the old edge's triangles, not
    // folded flat onto the old edge).
    let (low, high) = range(&stretches(&setup, &state.positions));
    let (old_low, old_high) = range(&stretches(&rested.setup, &rested.state.positions));
    let gap = max_gap(&setup, &state.positions);
    println!(
        "{cloth:?} fabric: carried in {took:?}: {same} of {count} front vertices unchanged, moved at most {:.3} mm; \
         {} outside the old outline; stretch {low:.3}..{high:.3} (before {old_low:.3}..\
         {old_high:.3}); seam gap {:.2} mm",
        jump * 1000.0,
        carried.outside,
        gap * 1000.0
    );
    assert!(same > count / 2, "{same} of {count}");
    // Pushed out of the body at most (by less than a millimetre).
    assert!(jump < 1.0e-3, "a vertex jumped {} mm", jump * 1000.0);
    assert!(carried.outside > 0);
    // A new edge across a fold of the old surface is a chord, shorter than the cloth: in cotton
    // poplin at rest (the seams of ticket 31, the bending of ticket 32) the hem turns 60° at the
    // centre front, and the new edge across it (5 mm on one side, 15 mm on the other) is at 0.902.
    assert!(low > old_low - 0.1 && high < old_high + 0.05);
    // The seam vertices of the new strip are outside the old outline too: the side seam is open
    // at the hem by the corner's step at most (and closes again, below).
    assert!(gap < 0.0105, "seam gap {} mm", gap * 1000.0);

    // It goes on: the seams close, it stays on the shoulders, it comes to rest again.
    let mut solver = CpuSolver::new(setup, SimParams::default());
    solver.set_state(&state);
    let after = run(&mut solver, 120);
    let top = solver.x.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let nearest = nearest_to_the_body(&solver.x);
    println!(
        "{cloth:?} fabric: after 120 frames: seams closed at frame {:?}, fastest vertex {:.3} m/s, seam gap {:.2} \
         mm, moved at most {:.1} mm (rms {:.1} mm), top at {top:.3} m, nearest to the body \
         {:.2} mm",
        after.closed,
        after.fastest,
        after.gap * 1000.0,
        after.moved * 1000.0,
        after.rms_moved * 1000.0,
        nearest * 1000.0
    );
    assert!(after.closed.is_some_and(|f| f <= 60), "{:?}", after.closed);
    assert!(
        after.gap < 2.0 * SEAM_CLOSED,
        "seam gap {} mm",
        after.gap * 1000.0
    );
    assert!(top > 1.45, "top at {top} m");
    assert!(nearest > 0.0, "{} mm into the body", -nearest * 1000.0);
    // At rest again by the app's rule, within 6 s more.
    let rest = settle(&mut solver, 360);
    println!("{cloth:?} fabric: at rest again {rest:?} frames later");
    assert!(rest.is_some());
    after
}

#[test]
fn an_edit_that_keeps_the_seams_length_re_meshes_one_piece_and_the_garment_goes_on_from_its_state()
{
    let after = the_hem_out(Cloth::Test);
    // No jerk: the seam opened at the hem by the corner's step closes at the sew speed.
    assert!(
        after.fastest < SEAM_SPEED,
        "a vertex at {} m/s",
        after.fastest
    );
    // The cloth near the hem moves out with the wider hem; the rest stays where it was.
    assert!(
        after.moved < 0.03,
        "a vertex moved {} mm",
        after.moved * 1000.0
    );
}

#[test]
fn in_the_default_fabric_the_edited_bodice_stays_sewn_and_comes_to_rest_again() {
    let after = the_hem_out(Cloth::Default);
    // The opened seam closes at the sew speed; it pulls the back's hem corner along, and the
    // poplin, softer in bending, folds there anew (a few centimetres; still nothing like a jump).
    assert!(
        after.fastest < 2.0 * SEAM_SPEED,
        "a vertex at {} m/s",
        after.fastest
    );
    assert!(
        after.moved < 0.08,
        "a vertex moved {} mm",
        after.moved * 1000.0
    );
    assert!(
        after.rms_moved < 0.015,
        "rms move {} mm",
        after.rms_moved * 1000.0
    );
}

#[test]
fn an_edit_that_opens_a_seam_closes_it_again_without_a_jerk() {
    let (mut engine, mut kept, meshes, rested) = open_rested(Cloth::Test);
    // The front's hem corner 10 mm down: its side seam is 10 mm longer than the back's (260 →
    // 270 mm). A fresh mesh would give that seam 14 edges instead of 13; it keeps 13, so the back
    // is not meshed again.
    let front = move_point(&mut engine, "Front", 3, (260.0, 550.0));
    let edited = remesh(&engine, &mut kept, &meshes);
    for (before, after) in meshes.iter().zip(&edited) {
        assert_eq!(after.generation != before.generation, after.piece == front);
    }
    let setup = build(&engine, &edited, Cloth::Test);
    let (state, carried) = carry_state(&rested.setup, &rested.state, &setup, &[]);
    assert_eq!((carried.kept, carried.mapped), (1, 1));
    let opened = max_gap(&setup, &state.positions);
    // The springs that the edit opened start soft; the others keep their stiffness.
    let soft = state
        .springs
        .iter()
        .filter(|s| s.stiffness[0] < 1.0e-3 * s.stiffness[1])
        .count();

    let mut solver = CpuSolver::new(setup, SimParams::default());
    solver.set_state(&state);
    let after = run(&mut solver, 120);
    let top = solver.x.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    println!(
        "seam gap after the edit {:.1} mm, {soft} of {} springs start soft; closed at frame \
         {:?}, fastest vertex {:.3} m/s, gap after 120 frames {:.2} mm, moved at most {:.1} mm, \
         top at {top:.3} m",
        opened * 1000.0,
        state.springs.len(),
        after.closed,
        after.fastest,
        after.gap * 1000.0,
        after.moved * 1000.0
    );
    // The side seam opened by up to the 10 mm the edit added; it closes again within a second,
    // eased along the seam, at about the seams' speed.
    assert!(opened > 2.0e-3 && opened < 0.012, "{} mm", opened * 1000.0);
    assert!(
        soft > 0 && soft < state.springs.len() / 2,
        "{soft} soft springs"
    );
    assert!(after.closed.is_some_and(|f| f <= 60), "{:?}", after.closed);
    assert!(after.fastest < 1.0, "a vertex at {} m/s", after.fastest);
    assert!(after.gap < 2.0 * SEAM_CLOSED);
    assert!(top > 1.45, "top at {top} m");
}

#[test]
fn a_piece_meshed_again_keeps_its_3d_shape() {
    // A rectangle on the left arm, pinned at its top corners, at rest on the arm.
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
    for command in [
        Command::SetMeshEdgeLength {
            pieces: vec![id],
            length: 25.0,
        },
        Command::PlacePieces {
            pieces: vec![id],
            point: Some("arm-left".to_owned()),
        },
    ] {
        engine.apply(command).unwrap();
    }
    let mut kept = SeamCounts::new();
    let meshes = remesh(&engine, &mut kept, &[]);
    let setup = build(&engine, &meshes, Cloth::Test);
    let mut solver = CpuSolver::new(setup.clone(), SimParams::default());
    let rest = settle(&mut solver, 420);
    assert!(rest.is_some());
    let old = solver.state();

    let points: Vec<_> = engine
        .piece(id)
        .unwrap()
        .outline()
        .iter()
        .map(|s| s.start)
        .collect();
    let step = DVec2::new(37.0, 13.0);
    for (what, command, moved) in [
        // A finer mesh of the same outline: every vertex is new.
        (
            "edge length 25 → 18 mm",
            Command::SetMeshEdgeLength {
                pieces: vec![id],
                length: 18.0,
            },
            vec![],
        ),
        // A corner 30 mm out and 20 mm down: a strip of new cloth outside the old outline.
        (
            "a bottom corner moved (30, 20) mm",
            Command::SetPointPosition {
                point: points[2],
                position: Point::new(180.0, 220.0),
            },
            vec![],
        ),
        // The whole piece moved in 2D (all its points): another mesh of the same shape, found
        // where it was.
        (
            "the piece moved (37, 13) mm in 2D",
            Command::MovePoints {
                points: points.clone(),
                delta: Point::new(step.x, step.y),
            },
            vec![(id, Moved::Step(step))],
        ),
    ] {
        let mut edited_engine = Engine::new();
        edited_engine.load(&engine.save().unwrap()).unwrap();
        edited_engine.apply(command).unwrap();
        let mut kept = kept.clone();
        let edited = remesh(&edited_engine, &mut kept, &meshes);
        let new_setup = build(&edited_engine, &edited, Cloth::Test);
        let (state, carried) = carry_state(&setup, &old, &new_setup, &moved);
        assert_eq!(carried.mapped, 1);
        // The same shape: every new vertex is on the old surface (or, outside the old outline,
        // on its extension), so no edge is much shorter or longer than its rest length. (An edge
        // across a crease of the old mesh is a chord of it: a little shorter.)
        let (low, high) = range(&stretches(&new_setup, &state.positions));
        let (old_low, old_high) = range(&stretches(&setup, &old.positions));
        let mut solver = CpuSolver::new(new_setup, SimParams::default());
        solver.set_state(&state);
        let after = run(&mut solver, 60);
        println!(
            "{what}: {} vertices ({} outside the old outline), stretch {low:.3}..{high:.3} \
             (before {old_low:.3}..{old_high:.3}); in 60 frames the fastest vertex {:.3} m/s, \
             moved at most {:.1} mm (rms {:.1} mm)",
            state.positions.len(),
            carried.outside,
            after.fastest,
            after.moved * 1000.0,
            after.rms_moved * 1000.0
        );
        assert!(low > 0.9 && high < 1.1, "stretch {low}..{high}");
        // No jolt. The finer mesh settles into folds the coarse one could not make: with the
        // bending of ticket 32 (tan²(θ / 2)) the fastest vertex is 0.54 m/s for 25 → 18 mm, 0.39
        // with the quadratic hinge before; other pairs (25 → 15, 20, 30 → 20, 22; 20 → 15) give
        // 0.2–0.59 m/s, so the limit is 0.6 (it was 0.5).
        assert!(after.fastest < 0.6, "a vertex at {} m/s", after.fastest);
        // It was at rest: it stays about where it was (the new mesh settles into the folds it
        // can make, and the new strip falls a little).
        assert!(
            after.moved < 0.03,
            "a vertex moved {} mm",
            after.moved * 1000.0
        );
        assert!(
            after.rms_moved < 0.005,
            "rms move {} mm",
            after.rms_moved * 1000.0
        );
    }
}

/// The bodice's cloth with `fabric` on every piece and the grainline's warp turned by `turn`
/// radians, from the same meshes (ticket 30: a fabric or grainline change keeps the mesh).
fn build_with(engine: &Engine, meshes: &[PieceMesh], fabric: Fabric, turn: f64) -> ClothSetup {
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|m| {
            ClothPiece::placed(
                engine.piece(m.piece)?,
                &m.mesh,
                m.generation,
                Avatar::sample(),
            )
        })
        .map(|mut piece| {
            piece.fabric = fabric;
            let (s, c) = turn.sin_cos();
            let w = piece.warp;
            piece.warp = DVec2::new(w.x * c - w.y * s, w.x * s + w.y * c);
            piece.weft = DVec2::new(-piece.warp.y, piece.warp.x);
            piece
        })
        .collect();
    let seams = cloth_seams(engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    ClothSetup::sewn(&pieces, &seams).with_body(mannequin_body())
}

/// Ticket 30: the carried state over a fabric or grainline change is the state itself (the mesh
/// is the same), the new material applies from the next step, and the garment settles again.
fn material_change(fabric: Fabric, turn: f64, limit: usize) {
    let (engine, _, meshes, rested) = open_rested(Cloth::Default);
    let setup = build_with(&engine, &meshes, fabric, turn);
    assert_eq!(setup.pattern, rested.setup.pattern);
    if turn == 0.0 {
        assert_ne!(setup.masses, rested.setup.masses, "the new density applies");
    }
    let (state, carried) = carry_state(&rested.setup, &rested.state, &setup, &[]);
    assert_eq!(carried.kept, setup.pieces.len());
    assert_eq!(carried.mapped + carried.fresh + carried.outside, 0);
    // Every vertex's position and velocity, and every seam spring's stiffness, as they were.
    assert_eq!(state.positions, rested.state.positions);
    assert_eq!(state.velocities, rested.state.velocities);
    assert_eq!(state.springs.len(), rested.state.springs.len());
    for (a, b) in state.springs.iter().zip(&rested.state.springs) {
        assert_eq!(a.stiffness[0], b.stiffness[0]);
    }
    // The cloth goes on from there with the new fabric: it moves, no vertex jumps, and it rests
    // again on the shoulders, sewn.
    let mut solver = CpuSolver::new(setup.clone(), SimParams::default());
    solver.set_state(&state);
    let before = state.positions.clone();
    solver.frame();
    let first = solver
        .state()
        .positions
        .iter()
        .zip(&before)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f32::max);
    assert!(first < 0.01, "a vertex jumped {} mm", first * 1000.0);
    let rest = settle(&mut solver, limit);
    println!("new fabric: at rest at frame {rest:?} (limit {limit})");
    assert!(rest.is_some(), "the cloth does not come to rest");
    let end = solver.state().positions;
    assert!(max_gap(&setup, &end) < 0.001);
    assert!(nearest_to_the_body(&end) > -0.001);
    let moved = end
        .iter()
        .zip(&before)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f32::max);
    println!("the cloth settled {} mm from where it was", moved * 1000.0);
    assert!(moved > 0.0005, "the new fabric changes nothing");
}

#[test]
fn a_fabric_change_keeps_the_cloths_state_and_it_settles_to_a_new_shape() {
    material_change(Fabric::preset("denim").unwrap(), 0.0, 600);
    material_change(Fabric::preset("silk-satin").unwrap(), 0.0, 1800);
}

#[test]
fn a_grainline_change_keeps_the_cloths_state_and_it_settles_to_a_new_shape() {
    material_change(Fabric::default(), 0.5, 1800);
}

/// V2 ticket 04: a design's size sets the avatar's measurements, and the cloth goes on from its
/// state on the new body. The pieces that kept their mesh keep their state, pushed out of the
/// new body where it is larger: no vertex starts inside it.
#[test]
fn on_a_larger_body_the_kept_pieces_are_pushed_out_of_it() {
    let (engine, mut kept, before, rested) = open_rested(Cloth::Test);
    let meshes = remesh(&engine, &mut kept, &before);
    let larger = Measurements {
        bust: 96.0,
        waist: 78.0,
        hip: 104.0,
        ..Measurements::DEFAULT
    };
    let shape = Shape::new(larger);
    let body = Arc::new(Body::of_shape(&shape));
    let new = build(&engine, &meshes, Cloth::Test).with_body(body);
    let inside = |x: &[Vec3]| {
        x.iter()
            .map(|p| shape.distance(p.as_dvec3()))
            .fold(f64::MAX, f64::min)
    };
    let at_rest = inside(&rested.state.positions);
    assert!(
        at_rest < 0.0,
        "the rested bodice is in the larger body ({at_rest} m)"
    );
    let (state, carried) = carry_state(&rested.setup, &rested.state, &new, &[]);
    assert_eq!(carried.kept, 2, "{carried:?}");
    let nearest = inside(&state.positions);
    println!("nearest to the larger body: at rest {at_rest} m, carried {nearest} m");
    assert!(
        nearest > 0.0,
        "a vertex starts {} mm inside",
        -nearest * 1000.0
    );
    // On the same body nothing moves.
    let same = build(&engine, &meshes, Cloth::Test);
    let (state, _) = carry_state(&rested.setup, &rested.state, &same, &[]);
    assert_eq!(state.positions, rested.state.positions);
}
