//! v2 ticket 23: folds on a garment, made by hand (the pleat detail itself is ticket 24).
//!
//! - The T-shirt's front with a vertical crease on each side (a pressed line).
//! - An A-line skirt with two and with six pressed knife folds under the waistband: a block of
//!   its own (size M), the front cut and spread by twice the depth at each pleat, its folds two
//!   creases from the waist to the hem, sewn through all three layers into a waistband. It starts
//!   folded by geometry.
//!
//! At rest: every seam closed, nothing inside the body, the creases at their angle, no layer
//! through the one over it. With `TOILE_DUMP=<folder>` each case writes its cloth there to draw
//! it. `-- --nocapture` prints the numbers.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::settle;
use glam::{DVec2, DVec3, Vec3};
use toile_avatar::Avatar;
use toile_engine::geometry::{Path, Point, Segment};
use toile_engine::{
    Command, DesignNames, DesignSize, Engine, PieceId, Placement, SeamId, SeamOrigin,
};
use toile_mesher::{Mesh, MeshInput, mesh, mesh_inputs};
use toile_sim::fold::{self, Crease, FoldLine, Folds};
use toile_sim::lab::grain;
use toile_sim::sew::seam_gaps;
use toile_sim::{
    Body, ClothPiece, ClothSeam, ClothSetup, ClothState, CpuSolver, Fabric, SewnSide, SimParams,
    add_piece_folds, cloth_seams, unpin_sewn,
};

fn design(template: &str) -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject { name: "T".into() })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: template.into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "M".into(),
            },
            options: BTreeMap::new(),
            names: DesignNames {
                design: "Design".into(),
                fabric: "Fabric".into(),
                pieces: BTreeMap::new(),
            },
        })
        .unwrap();
    engine
}

/// Writes the cloth to `TOILE_DUMP/<name>.bin`: the vertex count, the positions (f32 LE), the
/// triangle count, the indices.
fn dump(name: &str, solver: &CpuSolver) {
    let Ok(folder) = std::env::var("TOILE_DUMP") else {
        return;
    };
    let mut bytes = Vec::new();
    bytes.extend((solver.x.len() as u32).to_le_bytes());
    for p in &solver.x {
        bytes.extend(p.to_array().iter().flat_map(|v| v.to_le_bytes()));
    }
    let indices = solver.setup().draw_indices();
    bytes.extend((indices.len() as u32 / 3).to_le_bytes());
    bytes.extend(indices.iter().flat_map(|v| v.to_le_bytes()));
    std::fs::write(format!("{folder}/{name}.bin"), bytes).unwrap();
}

/// What a garment at rest measures.
struct Rest {
    frame: Option<usize>,
    /// The widest seam, mm.
    gap: f32,
    /// The nearest a vertex is to the body, mm.
    body: f64,
    /// The mean and the least size of the creases' angles, degrees (NaN without creases).
    crease: [f64; 2],
    /// The layer contacts whose vertex is through the triangle over it, and all of them.
    through: [usize; 2],
    /// The farthest a vertex moves in 3 s more, mm (only for the report).
    drift: Option<f32>,
}

/// What the cloth at rest measures; for the `report` also how far it moves in 3 s more.
fn measure(solver: &mut CpuSolver, avatar: &Avatar, frame: Option<usize>, report: bool) -> Rest {
    let x = &solver.x;
    let gap = seam_gaps(solver.setup(), x).fold(0.0, f32::max);
    let body = x
        .iter()
        .map(|p| avatar.shape().distance(p.as_dvec3()))
        .fold(f64::MAX, f64::min);
    let angles: Vec<f64> = solver
        .setup()
        .hinges
        .iter()
        .filter(|h| fold::is_crease(h))
        .map(|h| {
            f64::from(fold::fold_angle(h.v.map(|v| x[v as usize])))
                .abs()
                .to_degrees()
        })
        .collect();
    let crease = if angles.is_empty() {
        [f64::NAN; 2]
    } else {
        [
            angles.iter().sum::<f64>() / angles.len() as f64,
            angles.iter().copied().fold(f64::MAX, f64::min),
        ]
    };
    let mut through = [0, 0];
    for h in &solver.setup().hinges {
        if fold::is_fold(h) && !fold::is_crease(h) {
            let [p, a, b, c] = h.v.map(|v| x[v as usize]);
            let n = (b - a).cross(c - a).normalize_or_zero();
            let q = a + (b - a) * h.w[0] + (c - a) * h.w[1];
            through[1] += 1;
            if n.dot(p - q) * h.w[2].signum() < 0.0 {
                through[0] += 1;
            }
        }
    }
    let drift = report.then(|| {
        let before = solver.x.clone();
        for _ in 0..180 {
            solver.frame();
        }
        before
            .iter()
            .zip(&solver.x)
            .map(|(a, b)| a.distance(*b))
            .fold(0.0, f32::max)
    });
    Rest {
        frame,
        gap: gap * 1e3,
        body: body * 1e3,
        crease,
        through,
        drift: drift.map(|drift| drift * 1e3),
    }
}

fn line(name: &str, vertices: usize, r: &Rest, seconds: f64) -> String {
    format!(
        "{name:28} {vertices:5} vertices: rest {:>5}, seam {:.2} mm, body {:.2} mm, creases {:.0} (least {:.0}), through {} of {}{} ({seconds:.0} s)",
        r.frame.map_or("never".into(), |f| f.to_string()),
        r.gap,
        r.body,
        r.crease[0],
        r.crease[1],
        r.through[0],
        r.through[1],
        r.drift
            .map_or(String::new(), |d| format!(", 3 s more {d:.1} mm"))
    )
}

// --- The T-shirt -------------------------------------------------------------------------------

/// The T-shirt M with a line down each side of its front, 9 cm from the centre, creased at
/// `degrees` (none: 0). With `drape`, it first settles flat, then gets the fold angle and goes on
/// from its drape.
fn t_shirt(degrees: f32, drape: bool, name: &str, report: bool) -> Rest {
    let mut engine = design("t-shirt");
    let front = engine
        .snapshot()
        .project
        .unwrap()
        .pieces
        .iter()
        .find(|p| p.name.to_lowercase().contains("front"))
        .map(|p| p.id)
        .unwrap();
    // The front is whole (its own mirror): its corners give its centre and its hem.
    let corners: Vec<Point> = engine
        .piece(front)
        .unwrap()
        .geometry()
        .outline
        .segments_from()
        .map(|(p, _)| p)
        .collect();
    let max = |of: &dyn Fn(&Point) -> f64| corners.iter().map(of).fold(f64::MIN, f64::max);
    let centre = 0.5 * (max(&|p| p.x) - max(&|p| -p.x));
    let hem = max(&|p| p.y);
    // One half is the piece, the other its image on the fold: a line in either half is on both.
    let crease_at = |side: f64| Command::AddInternalLine {
        piece: front,
        points: vec![
            Point::new(centre + side, 140.0),
            Point::new(centre + side, hem - 0.5),
        ],
    };
    if engine.apply(crease_at(90.0)).is_err() {
        engine.apply(crease_at(-90.0)).unwrap();
    }
    let avatar = Avatar::new(engine.mannequin());
    let meshes: Vec<(PieceId, Mesh)> = mesh_inputs(&engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect();
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|(id, mesh)| {
            let mut piece = ClothPiece::placed(engine.piece(*id)?, mesh, 1, &avatar)?;
            piece.fabric = Fabric::from(&engine.piece_fabric(*id)?.0);
            Some(piece)
        })
        .collect();
    let seams = cloth_seams(&engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    let index = pieces.iter().position(|p| p.piece == front).unwrap();
    let creases: Vec<Crease> = pieces[index]
        .mesh
        .constraints
        .iter()
        .map(|line| Crease {
            piece: index,
            line: line.clone(),
            angle: degrees.to_radians(),
            strength: fold::STRENGTH,
        })
        .collect();
    assert_eq!(creases.len(), 2, "the line and its image");
    let folds = Folds {
        creases: if degrees == 0.0 { Vec::new() } else { creases },
        ..Folds::default()
    };
    let body = Arc::new(Body::of_shape(avatar.shape()));
    let started = std::time::Instant::now();
    let setup = ClothSetup::folded(&pieces, &seams, &folds).with_body(body.clone());
    let mut solver = if drape {
        let flat = ClothSetup::sewn(&pieces, &seams).with_body(body);
        let mut first = CpuSolver::new(flat, SimParams::INTERACTIVE);
        settle(&mut first, 2000);
        // The same slots: the line's edges had hinges already, so only the records changed.
        let state: ClothState = first.state();
        assert_eq!(state.positions.len(), setup.vertex_count());
        let flat_slots: Vec<Vec<u32>> = first
            .setup()
            .pieces
            .iter()
            .map(|p| p.slots.clone())
            .collect();
        let mut moved = state.clone();
        for (old, new) in flat_slots.iter().zip(&setup.pieces) {
            for (&o, &n) in old.iter().zip(&new.slots) {
                moved.positions[n as usize] = state.positions[o as usize];
                moved.velocities[n as usize] = state.velocities[o as usize];
            }
        }
        for (new, old) in moved.springs.iter_mut().zip(&state.springs) {
            new.stiffness = old.stiffness;
        }
        let mut solver = CpuSolver::new(setup, SimParams::INTERACTIVE);
        solver.set_state(&moved);
        solver
    } else {
        CpuSolver::new(setup, SimParams::INTERACTIVE)
    };
    let frame = settle(&mut solver, 2000);
    dump(name, &solver);
    let r = measure(&mut solver, &avatar, frame, report);
    println!(
        "{}",
        line(name, solver.x.len(), &r, started.elapsed().as_secs_f64())
    );
    r
}

/// The T-shirt M with a 3 cm hem turned under on its front and its back, from the lines of the
/// pattern alone (what the app does).
fn hemmed(name: &str) -> Rest {
    let mut engine = design("t-shirt");
    let pieces: Vec<PieceId> = engine
        .snapshot()
        .project
        .unwrap()
        .pieces
        .iter()
        .filter(|p| p.name == "front" || p.name == "back")
        .map(|p| p.id)
        .collect();
    for &piece in &pieces {
        let mut outline = Vec::new();
        // The drawn outline: on a folded piece the line is drawn on one half, its image makes
        // it whole.
        engine
            .piece(piece)
            .unwrap()
            .path()
            .flatten(0.05, |p| outline.push(p));
        let hem = outline.iter().map(|p| p.y).fold(f64::MIN, f64::max);
        let y = hem - 30.0;
        // Where the line at `y` meets the sides.
        let mut at: Vec<f64> = (0..outline.len())
            .filter_map(|i| {
                let (p, q) = (outline[i], outline[(i + 1) % outline.len()]);
                ((p.y > y) != (q.y > y)).then(|| p.x + (q.x - p.x) * (y - p.y) / (q.y - p.y))
            })
            .collect();
        at.sort_by(f64::total_cmp);
        let points = vec![
            Point::new(at[0] + 0.05, y),
            Point::new(at[at.len() - 1] - 0.05, y),
        ];
        engine
            .apply(Command::AddInternalLine { piece, points })
            .unwrap();
        let line = engine
            .piece(piece)
            .unwrap()
            .internal_lines()
            .last()
            .unwrap()
            .id();
        engine
            .apply(Command::SetFoldAngle {
                lines: vec![line],
                angle: -180.0,
            })
            .unwrap();
    }
    let avatar = Avatar::new(engine.mannequin());
    let meshes: Vec<(PieceId, Mesh)> = mesh_inputs(&engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect();
    let mut cloth: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|(id, mesh)| {
            let mut piece = ClothPiece::placed(engine.piece(*id)?, mesh, 1, &avatar)?;
            piece.fabric = Fabric::from(&engine.piece_fabric(*id)?.0);
            Some(piece)
        })
        .collect();
    let seams = cloth_seams(&engine, &cloth);
    unpin_sewn(&mut cloth, &seams);
    let mut folds = Folds::default();
    for (index, piece) in cloth.iter_mut().enumerate() {
        add_piece_folds(
            engine.piece(piece.piece).unwrap(),
            &avatar,
            index,
            piece,
            &mut folds,
        );
    }
    assert!(!folds.contacts.is_empty(), "the hems start folded");
    let started = std::time::Instant::now();
    let setup = ClothSetup::folded(&cloth, &seams, &folds)
        .with_body(Arc::new(Body::of_shape(avatar.shape())));
    let mut solver = CpuSolver::new(setup, SimParams::INTERACTIVE);
    let frame = settle(&mut solver, 2000);
    dump(name, &solver);
    let r = measure(&mut solver, &avatar, frame, false);
    println!(
        "{}",
        line(name, solver.x.len(), &r, started.elapsed().as_secs_f64())
    );
    r
}

#[test]
fn a_t_shirt_with_a_turned_hem_holds_it() {
    // Turned under: at rest, sewn, nothing through, the fold near flat. The layers are held
    // 2.4 mm apart and the side seams cross the hem, so it is not flat to the degree.
    let r = hemmed("tshirt-hem");
    assert!(r.frame.is_some(), "not at rest");
    assert!(r.gap < 1.0, "a seam is {} mm open", r.gap);
    assert!(r.body > 0.0, "inside the body");
    assert_eq!(r.through[0], 0, "through the layer over them");
    assert!(r.crease[0] > 160.0, "the hem is at {}", r.crease[0]);
}

// --- The skirt ---------------------------------------------------------------------------------

/// The finished block of size M, mm: a quarter of the waist and its dip, the hip and the hem, the
/// hip depth and the length.
const WAIST: f64 = 180.0;
const HIP: f64 = 245.0;
const HEM: f64 = 285.0;
const HIP_DEPTH: f64 = 198.0;
const LENGTH: f64 = 569.0;
const BAND: f64 = 35.0;

/// A panel of the skirt, whole (x from the centre), with the pleats' fabric spread in: each pleat
/// at `pleats` (its fold's distance from the centre, on each side) adds `2 depth` to its side.
struct Panel {
    mesh: Mesh,
    /// The fold lines: each pleat's two creases, on the left and the right.
    lines: Vec<FoldLine>,
    /// The mesh's internal lines in the order of `lines`.
    creases: Vec<Vec<u32>>,
}

/// The waist's height at the finished distance `x` from the centre.
fn waist_y(x: f64, dip: f64) -> f64 {
    dip * (1.0 - x.abs() / WAIST)
}

fn closed(points: &[DVec2]) -> Vec<(Point, Segment)> {
    let point = |p: DVec2| Point::new(p.x, p.y);
    (0..points.len())
        .map(|i| {
            let to = point(points[(i + 1) % points.len()]);
            (point(points[i]), Segment::Line { to })
        })
        .collect()
}

fn straight(a: DVec2, b: DVec2) -> Path {
    Path {
        start: Point::new(a.x, a.y),
        segments: vec![Segment::Line {
            to: Point::new(b.x, b.y),
        }],
        closed: false,
    }
}

fn panel(dip: f64, pleats: &[f64], depth: f64, h: f64) -> Panel {
    // The right half, from the centre of the waist round to the centre of the hem.
    let spread = 2.0 * depth * pleats.len() as f64;
    let mut half = vec![DVec2::new(0.0, waist_y(0.0, dip))];
    let mut folds = Vec::new();
    for (i, &p) in pleats.iter().enumerate() {
        let f = p + 2.0 * depth * i as f64;
        for x in [f, f + depth] {
            half.push(DVec2::new(x, waist_y(p, dip)));
            folds.push((x, waist_y(p, dip)));
        }
    }
    half.push(DVec2::new(WAIST + spread, 0.0));
    // The side: a curve from the waist to the hip, straight to the hem.
    let curve = [
        DVec2::new(WAIST, 0.0),
        DVec2::new(WAIST + 25.0, 60.0),
        DVec2::new(HIP, 130.0),
        DVec2::new(HIP, HIP_DEPTH),
    ];
    for i in 1..=10 {
        let t = f64::from(i) / 10.0;
        let u = 1.0 - t;
        let p = curve[0] * u * u * u
            + curve[1] * 3.0 * u * u * t
            + curve[2] * 3.0 * u * t * t
            + curve[3] * t * t * t;
        half.push(p + DVec2::new(spread, 0.0));
    }
    half.push(DVec2::new(HEM + spread, LENGTH));
    half.extend(folds.iter().rev().map(|&(x, _)| DVec2::new(x, LENGTH)));
    half.push(DVec2::new(0.0, LENGTH));
    let mut outline = half.clone();
    outline.extend(
        half.iter()
            .rev()
            .skip(1)
            .take(half.len() - 2)
            .map(|p| DVec2::new(-p.x, p.y)),
    );
    let mut input = MeshInput::new(closed(&outline), h);
    let mut lines = Vec::new();
    for side in [-1.0, 1.0] {
        for (n, &(x, y)) in folds.iter().enumerate() {
            let (a, b) = (DVec2::new(side * x, y), DVec2::new(side * x, LENGTH));
            input.internal_lines.push(straight(a, b));
            // The fold line turns under (wrong sides together), the inner fold back.
            let angle = if n % 2 == 0 { -178.0f64 } else { 178.0 };
            lines.push(FoldLine {
                a,
                b,
                angle: angle.to_radians(),
            });
        }
    }
    let mesh = mesh(&input).unwrap();
    let creases = mesh.constraints.clone();
    Panel {
        mesh,
        lines,
        creases,
    }
}

/// The waistband of one half of the body: a strip as long as the finished waist, with a cut at
/// each place where a layer of a pleat starts or ends.
fn band(dip: f64, cuts: &[f64]) -> Mesh {
    let slope = (1.0 + (dip / WAIST).powi(2)).sqrt();
    let end = WAIST * slope;
    let mut at: Vec<f64> = cuts.iter().flat_map(|&c| [-c * slope, c * slope]).collect();
    at.sort_by(f64::total_cmp);
    let mut points = vec![DVec2::new(-end, 0.0), DVec2::new(end, 0.0)];
    points.push(DVec2::new(end, BAND));
    points.extend(at.iter().rev().map(|&x| DVec2::new(x, BAND)));
    points.push(DVec2::new(-end, BAND));
    let mut input = MeshInput::new(closed(&points), 10.0);
    input.internal_lines = at
        .iter()
        .map(|&x| straight(DVec2::new(x, 0.0), DVec2::new(x, BAND)))
        .collect();
    mesh(&input).unwrap()
}

/// The mesh vertices that `keep` holds for, in the order of `key`.
fn sorted(mesh: &Mesh, keep: impl Fn(Point) -> bool, key: impl Fn(u32) -> f64) -> Vec<u32> {
    let mut list: Vec<u32> = (0..mesh.boundary_len() as u32)
        .filter(|&v| keep(mesh.positions[v as usize]))
        .collect();
    list.sort_by(|&a, &b| key(a).total_cmp(&key(b)));
    list
}

fn seam(a: (usize, Vec<u32>), b: (usize, Vec<u32>)) -> ClothSeam {
    let side = |(piece, vertices)| SewnSide {
        piece,
        vertices,
        jumps: Vec::new(),
    };
    ClothSeam {
        origin: SeamOrigin::Project(SeamId(0)),
        a: side(a),
        b: side(b),
    }
}

/// The strength of the line below the pressed length, N: about the fabric's own bending.
const SOFT: f32 = 0.001;

struct Skirt {
    pleats: &'static [f64],
    depth: f64,
    /// The creases go this far down from the waist, mm.
    pressed: f64,
    fabric: &'static str,
}

fn skirt(options: &Skirt, name: &str, report: bool) -> Rest {
    let engine = design("a-line-skirt");
    let avatar = Avatar::new(engine.mannequin());
    let height = engine.mannequin().height * 10.0;
    let front = panel(7.0, options.pleats, options.depth, 10.0);
    let back = panel(10.0, &[], 0.0, 20.0);
    // The layers of a pleat end at its fold and a depth before it.
    let cuts: Vec<f64> = options
        .pleats
        .iter()
        .flat_map(|&p| [p - options.depth, p])
        .collect();
    let bands = [band(7.0, &cuts), band(10.0, &[])];
    let slopes = [7.0f64, 10.0].map(|d| (1.0 + (d / WAIST).powi(2)).sqrt());

    // The front's folded shape, by geometry, and the back's flat one.
    let points = |mesh: &Mesh| -> Vec<DVec2> {
        mesh.positions
            .iter()
            .map(|p| DVec2::new(p.x, p.y))
            .collect()
    };
    let shape = |p: &Panel| {
        fold::folded_shape(
            &points(&p.mesh),
            &p.mesh.triangles,
            &p.lines,
            DVec2::new(0.0, 0.5 * LENGTH),
            fold::LAYER_GAP,
            0.0,
        )
    };
    let front_shape = shape(&front);
    let back_shape = shape(&back);

    // Placed round the hips: the folded x goes round the wrap cylinder, the layers go toward the
    // body by their depth.
    let place = |positions: &[DVec3], point: &str, offset: f64, shift_y: f64, middle: f64| {
        let mut placement = Placement::at(point);
        placement.offset = offset;
        let at = placement.arrangement_point(&avatar).unwrap();
        let radius = at.wrap_radius(offset);
        positions
            .iter()
            .map(|p| {
                // `p` is x right, y up (the pattern's −y), z out.
                let around = p.x * 1e-3;
                let along = (p.y + middle + shift_y) * 1e-3;
                let out = radius + p.z * 1e-3;
                at.on_cylinder(around * out / radius, along, out).as_vec3()
            })
            .collect::<Vec<Vec3>>()
    };
    let panel_shift = 0.09 * height - 0.5 * LENGTH - 3.0;
    let band_shift = 0.09 * height + 0.5 * BAND;
    let flat_band = |m: &Mesh| -> Vec<DVec3> {
        m.positions
            .iter()
            .map(|p| DVec3::new(p.x, -p.y, 0.0))
            .collect()
    };
    let positions = [
        place(
            &front_shape.positions,
            "hips-front",
            25.0,
            panel_shift,
            0.5 * LENGTH,
        ),
        place(
            &back_shape.positions,
            "hips-back",
            25.0,
            panel_shift,
            0.5 * LENGTH,
        ),
        place(
            &flat_band(&bands[0]),
            "hips-front",
            30.0,
            band_shift,
            0.5 * BAND,
        ),
        place(
            &flat_band(&bands[1]),
            "hips-back",
            30.0,
            band_shift,
            0.5 * BAND,
        ),
    ];
    let meshes = [&front.mesh, &back.mesh, &bands[0], &bands[1]];
    let fabric = Fabric::preset(options.fabric).unwrap();
    let (warp, weft) = grain(0.0);
    let pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .zip(positions)
        .enumerate()
        .map(|(i, (&mesh, positions))| ClothPiece {
            piece: PieceId(i as u64 + 1),
            mesh,
            generation: 1,
            warp,
            weft,
            mirror: None,
            fabric,
            positions,
            pins: Vec::new(),
            gravity_start: Some(0.0),
            layer: 0,
            elastic: Vec::new(),
            interfacing: Vec::new(),
            on_arm: false,
            on_back: false,
            on_torso: false,
            placed_on: None,
        })
        .collect();

    // The seams.
    let mut seams = Vec::new();
    // The front waist, layer by layer: the pieces of the waist between the creases, each to the
    // part of the band over it.
    let folded_x: Vec<f64> = front_shape.positions.iter().map(|p| p.x).collect();
    let flat = points(&front.mesh);
    let mut marks: Vec<f64> = front.lines.iter().map(|l| l.a.x).collect();
    let widest = WAIST + 2.0 * options.depth * options.pleats.len() as f64;
    marks.extend([-widest, widest]);
    marks.sort_by(f64::total_cmp);
    let waist_top = |x: f64| -> f64 {
        // The waist's line in the flat pattern.
        let i = options
            .pleats
            .iter()
            .enumerate()
            .filter(|&(i, &p)| x.abs() > p + 2.0 * options.depth * i as f64 + 1e-6)
            .count();
        waist_y((x.abs() - 2.0 * options.depth * i as f64).min(WAIST), 7.0)
    };
    let on_waist = |p: Point| p.y < 8.0 && (p.y - waist_top(p.x)).abs() < 1.5;
    for pair in marks.windows(2) {
        let (lo, hi) = (pair[0] - 0.01, pair[1] + 0.01);
        let skirt = sorted(
            &front.mesh,
            |p| p.x >= lo && p.x <= hi && on_waist(p),
            |v| flat[v as usize].x,
        );
        let (Some(&first), Some(&last)) = (skirt.first(), skirt.last()) else {
            continue;
        };
        let (from, to) = (folded_x[first as usize], folded_x[last as usize]);
        let (min, max) = (from.min(to) * slopes[0], from.max(to) * slopes[0]);
        let mut under = sorted(
            &bands[0],
            |p| p.y > BAND - 0.01 && p.x >= min - 0.6 && p.x <= max + 0.6,
            |v| bands[0].positions[v as usize].x,
        );
        if to < from {
            under.reverse();
        }
        if skirt.len() > 1 && under.len() > 1 {
            seams.push(seam((0, skirt), (2, under)));
        }
    }
    // The back waist.
    let back_flat = points(&back.mesh);
    seams.push(seam(
        (
            1,
            sorted(
                &back.mesh,
                |p| p.y < 11.0 && (p.y - waist_y(p.x, 10.0)).abs() < 1.5,
                |v| back_flat[v as usize].x,
            ),
        ),
        (
            3,
            sorted(
                &bands[1],
                |p| p.y > BAND - 0.01,
                |v| bands[1].positions[v as usize].x,
            ),
        ),
    ));
    // The side seams: the front's +x side is the back's −x side (the back is seen from behind).
    let side_of = |mesh: &Mesh, sign: f64, spread: f64| {
        let edge = move |p: Point| {
            // Past the hip curve and the straight side.
            let x = sign * p.x - spread;
            let limit = if p.y >= HIP_DEPTH {
                HIP + (HEM - HIP) * (p.y - HIP_DEPTH) / (LENGTH - HIP_DEPTH)
            } else {
                WAIST - 1.0
            };
            if p.y >= HIP_DEPTH {
                (x - limit).abs() < 0.5
            } else {
                x >= limit
            }
        };
        sorted(mesh, edge, |v| mesh.positions[v as usize].y)
    };
    let spread = 2.0 * options.depth * options.pleats.len() as f64;
    for sign in [-1.0, 1.0] {
        seams.push(seam(
            (0, side_of(&front.mesh, sign, spread)),
            (1, side_of(&back.mesh, -sign, 0.0)),
        ));
    }
    // The bands' ends.
    for sign in [-1.0, 1.0] {
        let end = |m: &Mesh, sign: f64, slope: f64| {
            sorted(
                m,
                |p| (p.x - sign * WAIST * slope).abs() < 0.01,
                |v| m.positions[v as usize].y,
            )
        };
        seams.push(seam(
            (2, end(&bands[0], sign, slopes[0])),
            (3, end(&bands[1], -sign, slopes[1])),
        ));
    }

    let mut folds = Folds::default();
    for (line, at) in front.creases.iter().zip(&front.lines) {
        let pressed: Vec<u32> = line
            .iter()
            .copied()
            .filter(|&v| front.mesh.positions[v as usize].y <= options.pressed)
            .collect();
        let rest: Vec<u32> = line[pressed.len().saturating_sub(1)..].to_vec();
        folds.creases.push(Crease {
            piece: 0,
            line: pressed,
            angle: at.angle as f32,
            strength: fold::STRENGTH,
        });
        // Below the pressed length the line wants to be flat, softly: it starts folded, and
        // the plain bending hinge at 180 degrees would throw it open.
        if rest.len() > 1 && options.pressed < LENGTH {
            folds.creases.push(Crease {
                piece: 0,
                line: rest,
                angle: 0.0,
                strength: SOFT,
            });
        }
    }
    // Layer contacts where the fold is pressed: a layer that falls open slides off its
    // triangle, and the triangle's plane would go on pushing it from beside.
    folds.contacts = front_shape
        .contacts
        .iter()
        .filter(|c| front.mesh.positions[c.vertex as usize].y <= options.pressed)
        .map(|&c| (0, c))
        .collect();
    let started = std::time::Instant::now();
    let setup = ClothSetup::folded(&pieces, &seams, &folds)
        .with_body(Arc::new(Body::of_shape(avatar.shape())));
    let open = seam_gaps(&setup, &setup.positions).fold(0.0, f32::max);
    let mut solver = CpuSolver::new(setup, SimParams::INTERACTIVE);
    let frame = settle(&mut solver, 2000);
    dump(name, &solver);
    let r = measure(&mut solver, &avatar, frame, report);
    println!(
        "{}; seams {:.0} mm open at the start",
        line(name, solver.x.len(), &r, started.elapsed().as_secs_f64()),
        open * 1e3
    );
    r
}

// --- The tests ---------------------------------------------------------------------------------

const TWO: &[f64] = &[85.0];
const SIX: &[f64] = &[40.0, 85.0, 130.0];

fn pressed(pleats: &'static [f64], depth: f64) -> Skirt {
    Skirt {
        pleats,
        depth,
        pressed: LENGTH,
        fabric: "cotton-poplin",
    }
}

/// At rest, sewn, outside the body, the folds where they were pressed.
fn holds(r: &Rest, degrees: f64, gap: f32) {
    assert!(r.frame.is_some(), "not at rest");
    assert!(r.gap < gap, "a seam is {} mm open", r.gap);
    assert!(r.body > 0.0, "inside the body");
    // A flat fold's layers are held 1.2 mm apart, which opens it by about 7° at a 10 mm mesh.
    let within = if degrees > 150.0 { 12.0 } else { 10.0 };
    assert!(
        (r.crease[0] - degrees).abs() < within,
        "creases at {}",
        r.crease[0]
    );
    assert!(
        r.through[0] * 50 <= r.through[1],
        "{} of {} through the layer over them",
        r.through[0],
        r.through[1]
    );
}

#[test]
fn a_t_shirt_with_pressed_creases_holds_them() {
    let r = t_shirt(-45.0, false, "tshirt-crease45", false);
    holds(&r, 45.0, 1.0);
}

#[test]
fn a_skirt_with_six_knife_folds_keeps_them() {
    let r = skirt(&pressed(SIX, 20.0), "skirt-6", false);
    holds(&r, 178.0, 3.0);
}

/// The other cases of the report: `cargo test --release -p toile-sim --test pressed -- --ignored
/// --nocapture`.
#[test]
#[ignore]
fn others() {
    t_shirt(0.0, false, "tshirt-plain", true);
    t_shirt(-90.0, false, "tshirt-crease90", true);
    t_shirt(-45.0, true, "tshirt-crease45-from-drape", true);
    holds(&skirt(&pressed(TWO, 25.0), "skirt-2", true), 178.0, 3.0);
    skirt(&pressed(&[], 0.0), "skirt-0", true);
    skirt(
        &Skirt {
            fabric: "denim",
            ..pressed(SIX, 20.0)
        },
        "skirt-6-denim",
        true,
    );
}

/// Pleats pressed for 15 cm, falling open below (ticket 24 asks for it).
#[test]
#[ignore]
fn falls_open() {
    skirt(
        &Skirt {
            pressed: 150.0,
            ..pressed(SIX, 20.0)
        },
        "skirt-6-pressed-15cm",
        true,
    );
}
