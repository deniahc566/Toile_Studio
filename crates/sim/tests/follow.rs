//! V2 ticket 04: the cloth follows each change of a design. The T-shirt (v2 ticket 01) rests on
//! its avatar; its design changes (the body length, the size with its avatar, the sleeves): the
//! template makes the pieces again (the same pieces, new points) and the cloth goes on from its
//! state, mapped to the new meshes through the pattern (`carry_state`), and rests again. The same
//! T-shirt from its placement for comparison. On the CPU reference with the app's step settings
//! (the GPU solver is the same operation by operation) and the app's rest rule.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::DVec2;
use toile_avatar::{Avatar, Shape};
use toile_engine::template::OptionValue;
use toile_engine::{Command, DesignId, DesignNames, DesignSize, Engine, PieceId};
use toile_mesher::{Mesh, MeshInput, SeamCounts, mesh, mesh_inputs_keeping};
use toile_sim::gpu::{MOTION_EVERY, Motion, RestWatch};
use toile_sim::sew::seam_gaps;
use toile_sim::{
    Body, Carried, ClothPiece, ClothSetup, ClothState, CpuSolver, Fabric, Moved, SimParams,
    carry_state, cloth_seams, opens_seams, unpin_sewn,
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

/// The outline points of a piece, mm.
fn outline(engine: &Engine, piece: PieceId) -> Vec<DVec2> {
    let piece = engine.piece(piece).unwrap();
    let points = piece
        .outline()
        .iter()
        .map(|s| piece.point(s.start).unwrap());
    points.map(|p| DVec2::new(p.x, p.y)).collect()
}

/// How the T-shirt (size M, at rest from its placement) follows a change.
struct Follow {
    before: usize,
    after: usize,
    /// At rest from the drape before the change, and its largest seam gap then (m).
    from_drape: (Option<u64>, f32),
    /// At rest from the placement, and its largest seam gap then (m).
    placed: (Option<u64>, f32),
    /// The seams open wide where the drape goes on: the app starts from the placement.
    wide: bool,
    /// How the state went to the new cloth.
    carried: Carried,
}

fn follow(
    label: &str,
    start: &[fn(DesignId) -> Command],
    change: impl FnOnce(DesignId) -> Command,
    limit: u64,
) -> Follow {
    let (mut engine, design) = t_shirt();
    for command in start {
        engine.apply(command(design)).unwrap();
    }
    let body = Arc::new(Body::of_shape(&Shape::new(engine.mannequin())));
    let mut kept = SeamCounts::new();
    let first = meshes(&engine, &mut kept, &[]);
    let setup = build(&engine, &first, &body);
    let mut solver = CpuSolver::new(setup.clone(), SimParams::INTERACTIVE);
    settle(&mut solver, limit).expect("the T-shirt rests");
    let rested = solver.state();

    // The same pieces, made again; a size sets the avatar's measurements too.
    let was: Vec<(PieceId, Vec<DVec2>)> = first
        .iter()
        .map(|m| (m.piece, outline(&engine, m.piece)))
        .collect();
    let mannequin = engine.mannequin();
    engine.apply(change(design)).unwrap();
    let body = if engine.mannequin() == mannequin {
        body
    } else {
        Arc::new(Body::of_shape(&Shape::new(engine.mannequin())))
    };
    let after = meshes(&engine, &mut kept, &first);
    let new = build(&engine, &after, &body);
    let moved: Vec<(PieceId, Moved)> = was
        .iter()
        .map(|(piece, old)| {
            (
                *piece,
                Moved::remade(old, &outline(&engine, *piece)).unwrap(),
            )
        })
        .collect();
    let (state, carried) = carry_state(&setup, &rested, &new, &moved);
    let start_gap = max_gap(&new, &state);
    let wide = opens_seams(&setup, &rested, &new, &state);
    // The pieces whose shape the option does not change keep their mesh and their state.
    assert_eq!(carried.kept + carried.mapped, 6, "{carried:?}");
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
        wide,
        carried,
    };
    println!(
        "T-shirt M, {label}: {} → {} vertices ({:?}); at rest from the drape after {:?} frames (seam gap {:.2} mm, {:.1} at the start, wide: {wide}), \
         from the placement after {:?} frames (seam gap {:.2} mm)",
        result.before,
        result.after,
        result.carried,
        carried_rest,
        carried_gap * 1000.0,
        start_gap * 1000.0,
        placed_rest,
        placed_gap * 1000.0,
    );
    result
}

/// Sets one option of the design.
fn option(name: &str, value: OptionValue) -> impl FnOnce(DesignId) -> Command {
    let option = name.into();
    move |design| Command::SetDesignOption {
        design,
        option,
        value: Some(value),
        names: BTreeMap::new(),
    }
}

/// Moved by one step instead of with their outlines, the pieces of size L kept a seam 40 mm open.
#[test]
fn at_another_size_the_t_shirt_goes_on_from_its_drape_with_its_seams_closed() {
    let limit = 1200;
    let result = follow(
        "size L",
        &[],
        |design| Command::SetDesignSize {
            design,
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "L".into(),
            },
        },
        limit,
    );
    result.from_drape.0.expect("the drape that goes on rests");
    assert!(
        result.from_drape.1 < 1.0e-3,
        "a seam is {} mm open",
        result.from_drape.1 * 1000.0
    );
}

#[test]
fn after_a_longer_body_the_t_shirt_rests_sooner_from_its_drape_than_from_its_placement() {
    // 4 cm longer than the default of size M (backLength + 23 = 60 cm).
    let limit = 1200;
    let result = follow(
        "length 64 cm",
        &[],
        option("length", OptionValue::Number(64.0)),
        limit,
    );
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

/// Puts the long sleeves on.
fn long_sleeves(design: DesignId) -> Command {
    Command::SetDesignDetail {
        design,
        attach: "armhole".into(),
        detail: Some("sleeve-long".into()),
        names: BTreeMap::new(),
    }
}

/// Sets one option of the detail at `attach`.
fn detail_option(attach: &str, name: &str, value: f64) -> impl FnOnce(DesignId) -> Command {
    let (attach, option) = (attach.into(), name.into());
    move |design| Command::SetDetailOption {
        design,
        attach,
        option,
        value: Some(OptionValue::Number(value)),
    }
}

#[test]
fn a_shorter_long_sleeve_goes_on_from_its_drape_with_its_seams_closed() {
    let result = follow(
        "long sleeves 54 to 50 cm",
        &[long_sleeves],
        detail_option("armhole", "sleeveLength", 50.0),
        1200,
    );
    assert!(result.carried.mapped > 0, "the sleeves changed");
    assert!(!result.wide);
    result.from_drape.0.expect("the drape that goes on rests");
    assert!(result.from_drape.1 < 1.0e-3);
}

/// More changes, for the README's numbers (`--ignored --nocapture`).
#[test]
#[ignore]
fn numbers_of_more_changes() {
    let limit = 1200;
    for (label, start, change) in [
        (
            "long sleeves 54 to 64 cm",
            &[long_sleeves as fn(DesignId) -> Command][..],
            Box::new(detail_option("armhole", "sleeveLength", 64.0))
                as Box<dyn FnOnce(DesignId) -> Command>,
        ),
        (
            "neck depth to 10 cm",
            &[],
            Box::new(detail_option("neckline", "neckDepth", 10.0)),
        ),
        (
            "band width to 3 cm",
            &[],
            Box::new(detail_option("neckline", "bandWidth", 3.0)),
        ),
        (
            "short sleeves 18 to 24 cm",
            &[],
            Box::new(detail_option("armhole", "sleeveLength", 24.0)),
        ),
        ("short to long sleeves", &[], Box::new(long_sleeves)),
    ] {
        follow(label, start, change, limit);
    }
}
