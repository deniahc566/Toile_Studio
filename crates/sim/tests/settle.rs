//! V2 ticket 19: how long the live cloth takes to settle after a change, and where it rests. The
//! measuring tool: `cargo test --release -p toile-sim --test settle -- --ignored --nocapture`
//! (about some minutes). `SETTLE_CASE` picks cases by name, `SETTLE_PERTURB=<mm,..>` starts the
//! cloth a little apart (one run each), `SETTLE_THREADS` sets the runs at a time (3), `SETTLE_SAVE=<dir>` writes the rest positions and the triangles, `SETTLE_AGAINST=<dir>`
//! compares with them (mean and largest distance in mm, and the vertices over 2 mm in %), `SETTLE_TRACE=1` prints the motion every 12 frames,
//! `SETTLE_DAMPING=<1/s>` sets the air drag, `SETTLE_LENGTH=<cm>` the T-shirt's new length. The directories are from `crates/sim`.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{DVec2, Vec3};
use toile_avatar::{Avatar, Shape};
use toile_engine::sample::{SampleNames, sample};
use toile_engine::template::OptionValue;
use toile_engine::{Command, DesignId, DesignNames, DesignSize, Engine, PieceId};
use toile_mesher::{Mesh, MeshInput, SeamCounts, mesh, mesh_inputs_keeping};
use toile_sim::gpu::{MOTION_EVERY, RestWatch};
use toile_sim::sew::seam_gaps;
use toile_sim::{
    Body, ClothPiece, ClothSetup, ClothState, CpuSolver, Fabric, Moved, SimParams, carry_state,
    cloth_seams, unpin_sewn,
};

/// A piece's mesh as the app has it.
struct PieceMesh {
    piece: PieceId,
    input: MeshInput,
    mesh: Mesh,
    generation: u64,
}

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

fn build(engine: &Engine, meshes: &[PieceMesh], body: &Arc<Body>) -> ClothSetup {
    build_in(engine, meshes, body, None)
}

fn build_in(
    engine: &Engine,
    meshes: &[PieceMesh],
    body: &Arc<Body>,
    fabric: Option<&str>,
) -> ClothSetup {
    let avatar = Avatar::new(engine.mannequin());
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|m| {
            let mut piece = ClothPiece::placed_in(engine, m.piece, &m.mesh, m.generation, &avatar)?;
            piece.fabric = match fabric {
                Some(key) => Fabric::preset(key).unwrap(),
                None => Fabric::from(&engine.piece_fabric(m.piece)?.0),
            };
            Some(piece)
        })
        .collect();
    let seams = cloth_seams(engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    ClothSetup::sewn(&pieces, &seams)
        .with_held(|piece| engine.worn(piece).is_some())
        .with_body(body.clone())
}

fn design(template: &str, size: &str, options: &[(&str, OptionValue)]) -> (Engine, DesignId) {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject { name: "T".into() })
        .unwrap();
    let snapshot = engine
        .apply(Command::AddDesign {
            template: template.into(),
            size: chart(size),
            options: options
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone()))
                .collect(),
            names: DesignNames {
                design: "Design".into(),
                fabric: "Fabric".into(),
                pieces: BTreeMap::new(),
            },
        })
        .unwrap();
    let id = snapshot.project.as_ref().unwrap().designs[0].id;
    (engine, id)
}

fn chart(size: &str) -> DesignSize {
    DesignSize::Chart {
        chart: "vn-women".into(),
        size: size.into(),
    }
}

fn outline(engine: &Engine, piece: PieceId) -> Vec<DVec2> {
    let piece = engine.piece(piece).unwrap();
    let points = piece
        .outline()
        .iter()
        .map(|s| piece.point(s.start).unwrap());
    points.map(|p| DVec2::new(p.x, p.y)).collect()
}

/// The cloth at the start of a case: its setup and the state it starts from, and the avatar.
struct Start {
    setup: ClothSetup,
    state: ClothState,
    shape: Shape,
}

fn body_of(engine: &Engine) -> Arc<Body> {
    Arc::new(Body::of_shape(&Shape::new(engine.mannequin())))
}

/// The app's step settings; `SETTLE_DAMPING` sets another air drag.
fn params() -> SimParams {
    let mut params = SimParams::INTERACTIVE;
    if let Ok(damping) = std::env::var("SETTLE_DAMPING") {
        params.air_damping = damping.parse().unwrap();
    }
    params
}

/// The design from its placement (a new template, or another detail).
fn placed(engine: &Engine) -> Start {
    let body = body_of(engine);
    let mut kept = SeamCounts::new();
    let setup = build(engine, &meshes(engine, &mut kept, &[]), &body);
    Start {
        state: ClothState::first(&setup),
        setup,
        shape: Shape::new(engine.mannequin()),
    }
}

/// The drape before a change, at most 1200 frames.
fn before_change(setup: &ClothSetup) -> ClothState {
    let mut solver = CpuSolver::new(setup.clone(), params());
    let mut watch = RestWatch::default();
    for frame in 1..=1200 {
        solver.frame();
        if frame % MOTION_EVERY == 0 && watch.observe(&solver.motion(), solver.params().frame_time)
        {
            break;
        }
    }
    solver.state()
}

/// The design at rest, then `change`: the cloth goes on from its drape.
fn changed(mut engine: Engine, change: Command) -> Start {
    let body = body_of(&engine);
    let mut kept = SeamCounts::new();
    let first = meshes(&engine, &mut kept, &[]);
    let setup = build(&engine, &first, &body);
    let rested = before_change(&setup);
    let was: Vec<(PieceId, Vec<DVec2>)> = first
        .iter()
        .map(|m| (m.piece, outline(&engine, m.piece)))
        .collect();
    let mannequin = engine.mannequin();
    engine.apply(change).unwrap();
    let body = if engine.mannequin() == mannequin {
        body
    } else {
        body_of(&engine)
    };
    let after = meshes(&engine, &mut kept, &first);
    let new = build(&engine, &after, &body);
    let moved: Vec<(PieceId, Moved)> = was
        .iter()
        .filter(|(piece, _)| engine.piece(*piece).is_some())
        .filter_map(|(piece, old)| Some((*piece, Moved::remade(old, &outline(&engine, *piece))?)))
        .collect();
    let (mut state, _) = carry_state(&setup, &rested, &new, &moved);
    new.put_back(&mut state);
    Start {
        setup: new,
        state,
        shape: Shape::new(engine.mannequin()),
    }
}

fn long_sleeves(design: DesignId) -> Command {
    Command::SetDesignDetail {
        design,
        attach: "armhole".into(),
        detail: Some("sleeve-long".into()),
        names: BTreeMap::new(),
    }
}

fn set_option(design: DesignId, option: &str, value: f64) -> Command {
    Command::SetDesignOption {
        design,
        option: option.into(),
        value: Some(OptionValue::Number(value)),
        names: BTreeMap::new(),
    }
}

fn set_size(design: DesignId, size: &str) -> Command {
    Command::SetDesignSize {
        design,
        size: chart(size),
        names: Default::default(),
    }
}

/// The cases of the ticket.
const CASES: &[&str] = &[
    "tshirt-long-sleeves",
    "tshirt-length-64",
    "tshirt-size-L",
    "tshirt-placed",
    "skirt-zip",
    "skirt-elastic",
    "skirt-zip-size-L",
    "dress",
    "dress-size-L",
    "shirt",
    // The MVP's sample in the advanced editor: a loose bodice, open at the hem.
    "sample",
    "sample-folded",
    "sample-silk-satin",
    "sample-denim",
    "sample-jersey",
];

/// A sample of the advanced editor on the default avatar, in a library fabric or its own.
fn sample_in(key: &str, fabric: Option<&str>) -> Start {
    let names = SampleNames::new("Sample bodice", "Front", "Back");
    let mut engine = Engine::new();
    engine.load(&sample(key, &names).unwrap()).unwrap();
    let body = body_of(&engine);
    let mut kept = SeamCounts::new();
    let setup = build_in(&engine, &meshes(&engine, &mut kept, &[]), &body, fabric);
    Start {
        state: ClothState::first(&setup),
        setup,
        shape: Shape::new(engine.mannequin()),
    }
}

fn case(name: &str) -> Start {
    let t_shirt = || design("t-shirt", "M", &[]);
    let skirt = |finish: &str| {
        design(
            "a-line-skirt",
            "M",
            &[("waistFinish", OptionValue::Choice(finish.into()))],
        )
    };
    match name {
        "tshirt-long-sleeves" => {
            let (mut engine, id) = t_shirt();
            engine.apply(long_sleeves(id)).unwrap();
            placed(&engine)
        }
        "tshirt-length-64" => {
            let (engine, id) = t_shirt();
            // From the default of size M, 60 cm.
            let length = std::env::var("SETTLE_LENGTH").map_or(64.0, |v| v.parse().unwrap());
            changed(engine, set_option(id, "length", length))
        }
        "tshirt-size-L" => {
            let (engine, id) = t_shirt();
            changed(engine, set_size(id, "L"))
        }
        "tshirt-placed" => placed(&t_shirt().0),
        "skirt-zip" => placed(&skirt("zip").0),
        "skirt-elastic" => placed(&skirt("elastic").0),
        "skirt-zip-size-L" => {
            let (engine, id) = skirt("zip");
            changed(engine, set_size(id, "L"))
        }
        "dress" => placed(&design("shift-dress", "M", &[]).0),
        "dress-size-L" => {
            let (engine, id) = design("shift-dress", "M", &[]);
            changed(engine, set_size(id, "L"))
        }
        "shirt" => placed(&design("shirt", "M", &[]).0),
        "sample" => sample_in("bodice", None),
        "sample-folded" => sample_in("folded-bodice", None),
        "sample-silk-satin" => sample_in("bodice", Some("silk-satin")),
        "sample-denim" => sample_in("bodice", Some("denim")),
        "sample-jersey" => sample_in("bodice", Some("cotton-jersey")),
        _ => panic!("no case {name}"),
    }
}

/// What a run of a case gives.
struct Run {
    /// Frames until the app's rest rule holds.
    rest: u64,
    /// The first frame after which no vertex is more than 2 mm from its place at rest.
    looks: u64,
    /// The widest seam at rest, m.
    gap: f32,
    /// The nearest a vertex is to the body at rest, m.
    nearest: f64,
    /// The most a vertex moves in 3 s more, run on from the rest, m.
    drift: f32,
    x: Vec<Vec3>,
}

const LIMIT: u64 = 2400;
const LOOKS: f32 = 0.002;

fn run(start: &Start, perturb: f32, trace: bool) -> Run {
    let mut solver = CpuSolver::new(start.setup.clone(), params());
    let mut state = start.state.clone();
    // A small, fixed noise on the positions, for a second run that starts a little apart.
    let mut seed = 0x2545_f491_u32;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    if perturb > 0.0 {
        for p in &mut state.positions {
            *p += Vec3::new(random(), random(), random()) * perturb;
        }
    }
    solver.set_state(&state);
    let mut watch = RestWatch::default();
    let mut frames: Vec<Vec<Vec3>> = Vec::new();
    let mut readings = Vec::new();
    let mut rest = LIMIT;
    for frame in 1..=LIMIT {
        solver.frame();
        frames.push(solver.x.clone());
        if trace {
            readings.push(reading(&solver));
        }
        if frame % MOTION_EVERY == 0 && watch.observe(&solver.motion(), solver.params().frame_time)
        {
            rest = frame;
            break;
        }
    }
    let at_rest = solver.x.clone();
    let far = |at: &[Vec3]| {
        at.iter()
            .zip(&at_rest)
            .map(|(a, b)| a.distance(*b))
            .fold(0.0, f32::max)
    };
    let looks = frames
        .iter()
        .rposition(|f| far(f) > LOOKS)
        .map_or(0, |i| i as u64 + 2);
    if trace {
        for (i, (f, r)) in frames.iter().zip(&readings).enumerate() {
            if (i + 1) % 12 == 0 {
                println!("  {:4}: farthest {:7.1} mm, {r}", i + 1, far(f) * 1e3);
            }
        }
    }
    let nearest = solver
        .x
        .iter()
        .map(|p| start.shape.distance(p.as_dvec3()))
        .fold(f64::MAX, f64::min);
    for _ in 0..180 {
        solver.frame();
    }
    let drift = at_rest
        .iter()
        .zip(&solver.x)
        .map(|(a, b)| a.distance(*b))
        .fold(0.0, f32::max);
    Run {
        rest,
        looks,
        gap: seam_gaps(solver.setup(), &at_rest).fold(0.0, f32::max),
        nearest,
        drift,
        x: at_rest,
    }
}

/// One line of the motion now: the speeds, how many vertices are over the rest speed, and the
/// fastest one.
fn reading(solver: &CpuSolver) -> String {
    let setup = solver.setup();
    let (fastest, speed) = solver
        .v
        .iter()
        .enumerate()
        .map(|(i, v)| (i, v.length()))
        .fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a });
    let over = solver.v.iter().filter(|v| v.length() >= 0.015).count();
    let piece = setup
        .pieces
        .iter()
        .position(|p| p.slots.contains(&(fastest as u32)))
        .unwrap_or(0);
    let touching = setup.body.as_ref().is_some_and(|body| {
        body.obstacle(solver.x[fastest]).w < setup.contacts[fastest].distance + 5.0e-4
    });
    let n = solver.x.len() as f32;
    let mean_v = solver.v.iter().sum::<Vec3>() / n;
    let c = solver.x.iter().sum::<Vec3>() / n;
    // Turn about the vertical axis through the middle, rad/s.
    let (mut l, mut i) = (0.0, 0.0);
    for (x, v) in solver.x.iter().zip(&solver.v) {
        let r = Vec3::new(x.x - c.x, 0.0, x.z - c.z);
        l += r.z * v.x - r.x * v.z;
        i += r.length_squared();
    }
    format!(
        "turn {:6.2} mrad/s, down {:5.1} mm/s, side {:5.1} mm/s, rms {:6.1} mm/s, max {:7.1} mm/s (piece {piece}, y {:.2}, touches {touching}), {over} over, KE {:.2e} J, gap {:.2} mm",
        l / i * 1e3,
        -mean_v.y * 1e3,
        (mean_v.x.hypot(mean_v.z)) * 1e3,
        solver.rms_speed() * 1e3,
        speed * 1e3,
        solver.x[fastest].y,
        solver.kinetic_energy(),
        solver.max_seam_gap() * 1e3,
    )
}

fn save(path: &std::path::Path, x: &[Vec3]) {
    let bytes: Vec<u8> = x
        .iter()
        .flat_map(|p| p.to_array())
        .flat_map(f32::to_le_bytes)
        .collect();
    std::fs::write(path, bytes).unwrap();
}

fn load(path: &std::path::Path) -> Option<Vec<Vec3>> {
    let bytes = std::fs::read(path).ok()?;
    let floats: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect();
    Some(floats.chunks_exact(3).map(Vec3::from_slice).collect())
}

/// The mean and the largest distance between two rest shapes, mm, and the vertices over 2 mm, %.
fn apart(a: &[Vec3], b: &[Vec3]) -> (f32, f32, f32) {
    assert_eq!(a.len(), b.len());
    let distances: Vec<f32> = a.iter().zip(b).map(|(a, b)| a.distance(*b) * 1e3).collect();
    let n = distances.len() as f32;
    (
        distances.iter().sum::<f32>() / n,
        distances.iter().copied().fold(0.0, f32::max),
        distances.iter().filter(|&&d| d > 2.0).count() as f32 / n * 100.0,
    )
}

#[test]
#[ignore]
fn numbers() {
    let var = |name: &str| std::env::var(name).ok();
    // The starts, mm apart, e.g. `SETTLE_PERTURB=0,0.05,0.1`.
    let perturbs: Vec<f32> = var("SETTLE_PERTURB").map_or(vec![0.0], |v| {
        v.split(',').map(|v| v.parse().unwrap()).collect()
    });
    let threads = var("SETTLE_THREADS").map_or(3, |v| v.parse().unwrap());
    let trace = var("SETTLE_TRACE").is_some();
    let wanted = var("SETTLE_CASE");
    let runs: Vec<(&str, f32)> = CASES
        .iter()
        .copied()
        .filter(|c| {
            wanted
                .as_ref()
                .is_none_or(|w| w.split(',').any(|w| *c == w))
        })
        .flat_map(|name| perturbs.iter().map(move |&p| (name, p)))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(&(name, perturb)) =
                    runs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    measure(name, perturb, trace);
                }
            });
        }
    });
}

/// One run of a case, printed on one line.
fn measure(name: &str, perturb: f32, trace: bool) {
    let var = |name: &str| std::env::var(name).ok();
    let clock = std::time::Instant::now();
    let start = case(name);
    let made = clock.elapsed().as_secs_f32();
    let r = run(&start, perturb * 1e-3, trace);
    let mut line = format!(
        "{name:20} {perturb:4} {:5} vertices: rest {:4}, looks settled {:4}, seam {:.2} mm, body {:.2} mm, 3 s more {:.1} mm, made in {made:.1} s",
        r.x.len(),
        r.rest,
        r.looks,
        r.gap * 1e3,
        r.nearest * 1e3,
        r.drift * 1e3
    );
    let file = format!("{name}-{perturb}.bin");
    if let Some(dir) = var("SETTLE_SAVE") {
        std::fs::create_dir_all(&dir).unwrap();
        save(&std::path::Path::new(&dir).join(&file), &r.x);
        // The triangles of the case, for a picture.
        let triangles: Vec<u8> = start
            .setup
            .draw_indices()
            .iter()
            .flat_map(|i| i.to_le_bytes())
            .collect();
        std::fs::write(
            std::path::Path::new(&dir).join(format!("{name}.tri")),
            triangles,
        )
        .unwrap();
    }
    // Against each saved start of the case.
    if let Some(dir) = var("SETTLE_AGAINST") {
        for other in var("SETTLE_WITH")
            .unwrap_or_else(|| "0,0.05,0.1".into())
            .split(',')
        {
            let file = format!("{name}-{other}.bin");
            if let Some(x) = load(&std::path::Path::new(&dir).join(&file)) {
                let (mean, most, over) = apart(&r.x, &x);
                line.push_str(&format!("; to {other}: {mean:.2} {most:.1} {over:.1}"));
            }
        }
    }
    println!("{line}");
}
