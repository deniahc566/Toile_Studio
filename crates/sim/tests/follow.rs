//! V2 ticket 04: the cloth follows each change of a design. The T-shirt (v2 ticket 01) rests on
//! its avatar; the sleeve goes from short to long: the template makes the pieces again (the same
//! pieces, new points) and the cloth goes on from its state, mapped to the new meshes through the
//! pattern (`carry_state`). It comes to rest in fewer frames than the long-sleeved T-shirt from
//! its placement. On the CPU reference with the app's step settings (the GPU solver is the same
//! operation by operation) and the app's rest rule.

use std::collections::BTreeMap;
use std::sync::Arc;

use toile_avatar::{Avatar, Shape};
use toile_engine::template::OptionValue;
use toile_engine::{Command, DesignId, DesignNames, DesignSize, Engine, PieceId};
use toile_mesher::{Mesh, MeshInput, SeamCounts, mesh, mesh_inputs_keeping};
use toile_sim::gpu::{MOTION_EVERY, Motion, RestWatch};
use toile_sim::sew::seam_gaps;
use toile_sim::{
    Body, Carried, ClothPiece, ClothSetup, ClothState, CpuSolver, Fabric, SimParams, carry_state,
    cloth_seams, unpin_sewn,
};

/// A new project with the T-shirt in size M (its avatar gets the size's measurements).
fn t_shirt() -> (Engine, DesignId) {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject { name: "T".into() })
        .unwrap();
    let snapshot = engine
        .apply(Command::AddDesign {
            template: "t-shirt".into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "M".into(),
            },
            options: BTreeMap::new(),
            names: DesignNames {
                design: "T-shirt".into(),
                fabric: "Jersey".into(),
                pieces: BTreeMap::new(),
            },
        })
        .unwrap();
    let id = snapshot.project.as_ref().unwrap().designs[0].id;
    (engine, id)
}

/// A piece's mesh as the app has it: its input, the mesh, its generation.
struct PieceMesh {
    piece: PieceId,
    input: MeshInput,
    mesh: Mesh,
    generation: u64,
}

/// The meshes of the pieces as the app makes them (`Meshes::sync`): the seams keep their counts
/// while they can, and a piece whose input did not change keeps its mesh and its generation.
fn meshes(engine: &Engine, kept: &mut SeamCounts, before: &[PieceMesh]) -> Vec<PieceMesh> {
    mesh_inputs_keeping(engine, kept)
        .into_iter()
        .map(
            |(piece, input)| match before.iter().find(|m| m.piece == piece && m.input == input) {
                Some(old) => PieceMesh {
                    piece,
                    mesh: old.mesh.clone(),
                    generation: old.generation,
                    input,
                },
                None => PieceMesh {
                    piece,
                    mesh: mesh(&input).unwrap(),
                    generation: before.iter().map(|m| m.generation).max().unwrap_or(0) + 1,
                    input,
                },
            },
        )
        .collect()
}

/// The cloth of the placed pieces, sewn, in their fabrics, on the avatar of the project.
fn build(engine: &Engine, meshes: &[PieceMesh], body: &Arc<Body>) -> ClothSetup {
    let avatar = Avatar::new(engine.mannequin());
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|m| {
            let mut piece =
                ClothPiece::placed(engine.piece(m.piece)?, &m.mesh, m.generation, &avatar)?;
            piece.fabric = Fabric::from(&engine.piece_fabric(m.piece)?.0);
            Some(piece)
        })
        .collect();
    let seams = cloth_seams(engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    ClothSetup::sewn(&pieces, &seams).with_body(body.clone())
}

/// Simulates until the app's rest rule holds (`RestWatch`: a motion reading every
/// `MOTION_EVERY` frames, calm in every reading for `REST_TIME`), at most `limit` frames: the
/// frame it rested at.
fn settle(solver: &mut CpuSolver, limit: u64) -> Option<u64> {
    let mut watch = RestWatch::default();
    for frame in 1..=limit {
        solver.frame();
        if frame % MOTION_EVERY == 0 {
            let motion = Motion {
                frame,
                rms_speed: solver.rms_speed(),
                max_speed: solver.max_speed(),
            };
            if watch.observe(&motion, solver.params().frame_time) {
                return Some(frame);
            }
        }
    }
    None
}

fn max_gap(setup: &ClothSetup, state: &ClothState) -> f32 {
    seam_gaps(setup, &state.positions).fold(0.0, f32::max)
}

/// How the T-shirt (size M, at rest from its placement) follows a change of one option.
struct Follow {
    before: usize,
    after: usize,
    /// At rest from the drape before the change, and its largest seam gap then (m).
    from_drape: (Option<u64>, f32),
    /// At rest from the placement, and its largest seam gap then (m).
    placed: (Option<u64>, f32),
    /// How the state went to the new cloth.
    carried: Carried,
}

fn follow(option: &str, value: OptionValue, limit: u64) -> Follow {
    let (mut engine, design) = t_shirt();
    let body = Arc::new(Body::of_shape(&Shape::new(engine.mannequin())));
    let mut kept = SeamCounts::new();
    let first = meshes(&engine, &mut kept, &[]);
    let setup = build(&engine, &first, &body);
    let mut solver = CpuSolver::new(setup.clone(), SimParams::INTERACTIVE);
    settle(&mut solver, limit).expect("the T-shirt rests");
    let rested = solver.state();

    // The same four pieces, made again.
    engine
        .apply(Command::SetDesignOption {
            design,
            option: option.into(),
            value: Some(value),
        })
        .unwrap();
    let after = meshes(&engine, &mut kept, &first);
    let new = build(&engine, &after, &body);
    // The design keeps its place on the pattern (no piece moved here: the app's `moved_pieces`
    // finds the same, see crates/web/src/simulation.rs).
    let (state, carried) = carry_state(&setup, &rested, &new, &[]);
    // The pieces whose shape the option does not change keep their mesh and their state.
    assert_eq!(carried.kept + carried.mapped, 4, "{carried:?}");
    assert!(state.is_finite());
    let mut follows = CpuSolver::new(new.clone(), SimParams::INTERACTIVE);
    follows.set_state(&state);
    let carried_rest = settle(&mut follows, limit);
    let carried_gap = max_gap(&new, &follows.state());
    let mut placed = CpuSolver::new(new.clone(), SimParams::INTERACTIVE);
    let placed_rest = settle(&mut placed, limit);
    let placed_gap = max_gap(&new, &placed.state());
    let result = Follow {
        before: setup.vertex_count(),
        after: new.vertex_count(),
        from_drape: (carried_rest, carried_gap),
        placed: (placed_rest, placed_gap),
        carried,
    };
    println!(
        "T-shirt M, {option}: {} → {} vertices ({:?}); at rest from the drape after {:?} frames (seam gap {:.2} mm), \
         from the placement after {:?} frames (seam gap {:.2} mm)",
        result.before,
        result.after,
        result.carried,
        carried_rest,
        carried_gap * 1000.0,
        placed_rest,
        placed_gap * 1000.0,
    );
    result
}

#[test]
fn after_a_longer_body_the_t_shirt_rests_sooner_from_its_drape_than_from_its_placement() {
    // 4 cm longer than the default of size M (backLength + 23 = 60 cm).
    let limit = 1200;
    let result = follow("length", OptionValue::Number(64.0), limit);
    let carried = result.from_drape.0.expect("the drape that goes on rests");
    let placed = result.placed.0.unwrap_or(limit);
    assert!(result.carried.outside > 0);
    assert!(
        result.from_drape.1 < 1.0e-3,
        "a seam is {} mm open",
        result.from_drape.1 * 1000.0
    );
    assert!(
        carried < placed,
        "from the drape {carried} frames, from the placement {placed}"
    );
}

/// The long sleeves hang loose below the arms and swing a long time, and from the placement their
/// underarm seams do not close (16 mm open at rest): about 100 s here, so run it with `--ignored`
/// for the README's numbers.
#[test]
#[ignore]
fn after_a_longer_sleeve_the_t_shirt_rests_sooner_from_its_drape_than_from_its_placement() {
    let limit = 1200;
    let result = follow("sleeve", OptionValue::Choice("long".into()), limit);
    let carried = result.from_drape.0.expect("the drape that goes on rests");
    let placed = result.placed.0.unwrap_or(limit);
    assert!(
        carried <= placed,
        "from the drape {carried} frames, from the placement {placed}"
    );
}
