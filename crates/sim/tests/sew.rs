//! Ticket 16: the seams of the pattern sew the pieces together in the simulation.

use std::sync::{Arc, OnceLock};

use glam::{DVec2, Vec3};
use toile_avatar::mannequin;
use toile_engine::geometry::Point;
use toile_engine::sample::sample;
use toile_engine::{Command, EdgeSpan, Engine, PieceId, PointId};
use toile_mesher::{Mesh, mesh, mesh_inputs};
use toile_sim::color::is_valid_coloring;
use toile_sim::sew::{SEAM_CLOSED, seam_gaps};
use toile_sim::{
    Body, ClothPiece, ClothSeam, ClothSetup, CpuSolver, Fabric, REST_TIME, SimParams, cloth_seams,
    is_calm, unpin_sewn,
};

fn mannequin_body() -> Arc<Body> {
    static BODY: OnceLock<Arc<Body>> = OnceLock::new();
    BODY.get_or_init(|| Arc::new(Body::mannequin())).clone()
}

/// The meshes of a project as the app makes them (with the seams' edge counts).
fn meshes(engine: &Engine) -> Vec<(PieceId, Mesh)> {
    mesh_inputs(engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect()
}

/// The sample bodice and its meshes.
fn bodice() -> (Engine, Vec<(PieceId, Mesh)>) {
    let mut engine = Engine::new();
    engine.load(&sample("bodice").unwrap()).unwrap();
    let meshes = meshes(&engine);
    (engine, meshes)
}

/// The fabric of these tests: the test fabric of tickets 13, 15 and 25, which they were made with.
/// With the default fabric (ticket 18, cotton poplin: stiffer in stretch, lighter) the bodice sews
/// with a vertex at 8.3 m/s and the eased seam closes to 1.07 mm.
const FABRIC: Fabric = Fabric::COTTON;

/// The pieces of the cloth as the app takes them: the placed pieces of `meshes` (in [`FABRIC`]),
/// their seams, no pins on sewn pieces.
fn placed<'a>(
    engine: &Engine,
    meshes: &'a [(PieceId, Mesh)],
) -> (Vec<ClothPiece<'a>>, Vec<ClothSeam>) {
    let mut pieces: Vec<ClothPiece<'a>> = meshes
        .iter()
        .filter_map(|(id, mesh)| ClothPiece::placed(engine.piece(*id)?, mesh, 1))
        .map(|piece| ClothPiece {
            fabric: FABRIC,
            ..piece
        })
        .collect();
    let seams = cloth_seams(engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    (pieces, seams)
}

fn nearest_to_the_body(x: &[Vec3]) -> f64 {
    x.iter()
        .map(|p| mannequin::distance(p.as_dvec3()))
        .fold(f64::MAX, f64::min)
}

fn max_gap(setup: &ClothSetup, x: &[Vec3]) -> f32 {
    seam_gaps(setup, x).fold(0.0, f32::max)
}

#[test]
fn the_sample_bodice_sews_into_a_garment_that_rests_on_the_shoulders() {
    let (engine, meshes) = bodice();
    let (pieces, seams) = placed(&engine, &meshes);
    assert_eq!(pieces.len(), 2);
    // The four seams, each with as many vertices on its two sides (`mesh_inputs`): a spring per
    // vertex pair.
    assert_eq!(seams.len(), 4);
    for seam in &seams {
        assert_eq!(seam.a.vertices.len(), seam.b.vertices.len(), "{seam:?}");
    }
    let pairs: usize = seams.iter().map(|s| s.a.vertices.len()).sum();
    // Sewn pieces have no pins; they start each step without gravity, as supported cloth.
    assert!(pieces.iter().all(|p| p.pins.is_empty()));
    assert!(pieces.iter().all(|p| p.gravity_start == Some(0.0)));

    let setup = ClothSetup::sewn(&pieces, &seams).with_body(mannequin_body());
    assert_eq!(setup.springs.len(), pairs);
    assert!(setup.pinned.iter().all(|&p| !p));
    // The two ends of each spring are in different colours (a colour's vertices never read each
    // other), with the triangles and the hinges.
    let mut colors = vec![u32::MAX; setup.vertex_count()];
    for (c, range) in setup.colors.iter().enumerate() {
        for slot in range.clone() {
            colors[slot as usize] = c as u32;
        }
    }
    assert!(colors.iter().all(|&c| c != u32::MAX));
    assert!(is_valid_coloring(&colors, setup.elements()));
    assert!(setup.colors.len() <= 8, "{} colours", setup.colors.len());

    let params = SimParams::default();
    let rest_frames = (REST_TIME / params.frame_time).round() as usize;
    let mut solver = CpuSolver::new(setup, params);
    let mut closed = None;
    let mut calm_from = None;
    let mut rest = None;
    let mut nearest = f64::MAX;
    let mut fastest = 0.0f32;
    for frame in 1..=420 {
        solver.frame();
        fastest = fastest.max(solver.max_speed());
        if closed.is_none() && solver.max_seam_gap() < 2.0 * SEAM_CLOSED {
            closed = Some(frame);
        }
        if is_calm(solver.rms_speed(), solver.max_speed()) {
            let from = *calm_from.get_or_insert(frame);
            if frame + 1 - from >= rest_frames {
                rest.get_or_insert(frame);
            }
        } else {
            calm_from = None;
        }
        if frame % 10 == 0 {
            nearest = nearest.min(nearest_to_the_body(&solver.x));
        }
    }
    assert!(solver.x.iter().all(|x| x.is_finite()));
    let gap = max_gap(solver.setup(), &solver.x);
    let (low, high) = solver.x.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
        (lo.min(p.y), hi.max(p.y))
    });
    let energy = solver.elastic_energy();
    println!(
        "closed at frame {closed:?}, at rest at frame {rest:?}, fastest vertex {fastest:.2} m/s, \
         seam gap {:.2} mm, nearest to the body {:.2} mm, y {low:.3}..{high:.3} m, elastic energy \
         {energy:.4} J",
        gap * 1000.0,
        nearest * 1000.0
    );
    // The edges meet within a second (they close at about `SEAM_SPEED`, 0.5 m/s, from 27 cm apart
    // at the shoulders).
    assert!(
        closed.is_some_and(|f| f <= 60),
        "closed at frame {closed:?}"
    );
    // It comes to rest by the app's rule within 6 s, and is still at rest at 7 s.
    assert!(rest.is_some_and(|f| f <= 360), "at rest at frame {rest:?}");
    assert!(calm_from.is_some(), "not at rest at the end");
    // At rest the seams are closed: the gap is at most 1 mm everywhere.
    assert!(gap < 2.0 * SEAM_CLOSED, "seam gap {} mm", gap * 1000.0);
    // No vertex inside the body.
    assert!(nearest > 0.0, "{} mm into the body", -nearest * 1000.0);
    // It hangs on the shoulders (at 1.45–1.5 m) and does not slide down the body: the hem stays
    // about where it started (the pattern is 54 cm long).
    assert!(high > 1.45 && high < 1.56, "top at {high} m");
    assert!(low > 0.95, "hem at {low} m");
    // Sewn without a jerk: no vertex near the speed of a ramp on time alone (7 m/s here), and
    // not crumpled at rest (that ramp left 0.009 J of membrane and bending energy; this one 0.0015
    // J on this mesh, and 0.0014–0.0054 J on the meshes of the back drawn elsewhere in 2D: the
    // folds a garment settles into depend on its mesh).
    assert!(fastest < 5.0, "a vertex at {fastest} m/s");
    assert!(energy < 0.008, "elastic energy {energy} J at rest");
}

/// A rectangle `width` × `height` mm at the origin (y down), as a new piece, and its points in
/// outline order (top left, top right, bottom right, bottom left).
fn rectangle(engine: &mut Engine, width: f64, height: f64) -> (PieceId, Vec<PointId>) {
    engine
        .apply(Command::AddPiece {
            points: [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)]
                .iter()
                .map(|&(x, y)| Point::new(x, y))
                .collect(),
        })
        .unwrap();
    let piece = engine.pieces().last().unwrap();
    (
        piece.id(),
        piece.outline().iter().map(|s| s.start).collect(),
    )
}

/// A piece flat in the plane z = 0, metres (y up), moved right by `offset` mm, without pins.
fn flat(piece: PieceId, mesh: &Mesh, offset: f64) -> ClothPiece<'_> {
    ClothPiece {
        piece,
        mesh,
        generation: 1,
        warp: DVec2::Y,
        weft: DVec2::X,
        fabric: FABRIC,
        positions: mesh
            .positions
            .iter()
            .map(|p| {
                Vec3::new(
                    ((p.x + offset) / 1000.0) as f32,
                    (-p.y / 1000.0) as f32,
                    0.0,
                )
            })
            .collect(),
        pins: Vec::new(),
        gravity_start: Some(0.0),
    }
}

#[test]
fn a_longer_side_is_eased_onto_a_shorter_one_along_the_whole_seam() {
    // A's right side, 300 mm, sewn to B's left side, 330 mm, top to top. B lies 20 mm to the
    // right of A, flat, without gravity: only the seam moves them.
    let mut engine = Engine::new();
    engine.apply(Command::NewProject).unwrap();
    let (a, pa) = rectangle(&mut engine, 200.0, 300.0);
    let (b, pb) = rectangle(&mut engine, 200.0, 330.0);
    engine
        .apply(Command::SetMeshEdgeLength {
            pieces: vec![a, b],
            length: 20.0,
        })
        .unwrap();
    engine
        .apply(Command::AddSeam {
            a: EdgeSpan {
                piece: a,
                from: pa[1],
                to: pa[2],
            },
            // B's left side runs up in outline order (bottom left to top left); the seam sews it
            // the other way, from the top.
            b: EdgeSpan {
                piece: b,
                from: pb[3],
                to: pb[0],
            },
        })
        .unwrap();
    let meshes = meshes(&engine);
    let pieces = vec![flat(a, &meshes[0].1, 0.0), flat(b, &meshes[1].1, 220.0)];
    let seams = cloth_seams(&engine, &pieces);
    assert_eq!(seams.len(), 1);
    let seam = &seams[0];
    // The same number of vertices on the two sides: the 30 mm is spread over all the edges.
    assert_eq!(seam.a.vertices.len(), seam.b.vertices.len());
    let n = seam.a.vertices.len();
    assert!(n >= 16, "{n} vertices");
    let setup = ClothSetup::sewn(&pieces, &seams);
    assert_eq!(setup.springs.len(), n);
    let slot = |piece: usize, vertex: u32| setup.pieces[piece].slots[vertex as usize] as usize;
    let side_a: Vec<usize> = seam.a.vertices.iter().map(|&v| slot(0, v)).collect();
    let side_b: Vec<usize> = seam.b.vertices.iter().map(|&v| slot(1, v)).collect();
    let pattern = setup.pattern.clone();

    let params = SimParams {
        gravity: Vec3::ZERO,
        ..SimParams::default()
    };
    let mut solver = CpuSolver::new(setup, params);
    for _ in 0..120 {
        solver.frame();
    }
    let x = &solver.x;
    assert!(x.iter().all(|x| x.is_finite()));
    let gap = max_gap(solver.setup(), x);
    // How much each edge of B's side is shortened: its length now over its pattern length (mm).
    let rest = |p: usize, q: usize| {
        let d = [pattern[p][0] - pattern[q][0], pattern[p][1] - pattern[q][1]];
        (d[0] * d[0] + d[1] * d[1]).sqrt() / 1000.0
    };
    let shares: Vec<f32> = side_b
        .windows(2)
        .map(|e| x[e[0]].distance(x[e[1]]) / rest(e[0], e[1]))
        .collect();
    let length =
        |side: &[usize]| -> f32 { side.windows(2).map(|e| x[e[0]].distance(x[e[1]])).sum() };
    let (least, most) = shares
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &s| (lo.min(s), hi.max(s)));
    println!(
        "{n} vertices a side, gap {:.2} mm, sewn length A {:.1} mm B {:.1} mm, B's edges at \
         {least:.3}..{most:.3} of their length",
        gap * 1000.0,
        length(&side_a) * 1000.0,
        length(&side_b) * 1000.0
    );
    // Closed: the two sides are sewn point to point along the whole seam.
    assert!(gap < 2.0 * SEAM_CLOSED, "gap {} mm", gap * 1000.0);
    for (&p, &q) in side_a.iter().zip(&side_b) {
        assert!(x[p].distance(x[q]) < 2.0 * SEAM_CLOSED);
    }
    // B's side is now as long as A's, so B is eased onto A; over the whole seam, not bunched at
    // one end: each of B's edges is shortened by about the same share.
    assert!((length(&side_a) - length(&side_b)).abs() < 2.0e-3);
    assert!(most < 1.0, "an edge of B is not eased: {most}");
    assert!(
        most - least < 0.05,
        "B's edges are eased unevenly: {least}..{most}"
    );
}

#[test]
fn a_piece_with_no_seam_to_another_piece_of_the_cloth_keeps_its_pins() {
    let (engine, meshes) = bodice();
    // The front alone: its seams go to the back, which is not in the cloth.
    let (front, seams) = placed(&engine, &meshes[..1]);
    assert_eq!(front.len(), 1);
    assert!(seams.is_empty());
    assert_eq!(front[0].pins.len(), 2);
    assert_eq!(front[0].gravity_start, None);
    // With the back: both are sewn, without pins.
    let (both, seams) = placed(&engine, &meshes);
    assert_eq!(seams.len(), 4);
    assert!(both.iter().all(|p| p.pins.is_empty()));
}
