//! Ticket 16: the seams of the pattern sew the pieces together in the simulation. Ticket 31: in
//! the test fabric and in every fabric of the library, without a jerk.

use std::sync::{Arc, OnceLock};

use glam::{DVec2, Vec3};
use toile_avatar::mannequin;
use toile_engine::geometry::Point;
use toile_engine::sample::sample;
use toile_engine::{Command, EdgeSpan, Engine, PRESETS, PieceId, PointId};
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

/// The fabrics of these tests: the test fabric of tickets 13, 15 and 25 (ticket 16 was made with
/// it) and the library's (ticket 18), by key. Before ticket 31, in the default fabric (cotton
/// poplin: stiffer in stretch, lighter) the bodice sewed with a vertex at 8.3 m/s and the eased
/// seam closed to 1.07 mm.
fn fabrics() -> Vec<(&'static str, Fabric)> {
    let mut fabrics = vec![("test", Fabric::COTTON)];
    fabrics.extend(
        PRESETS
            .iter()
            .map(|p| (p.key, Fabric::preset(p.key).unwrap())),
    );
    fabrics
}

/// The pieces of the cloth as the app takes them: the placed pieces of `meshes` in `fabric`,
/// their seams, no pins on sewn pieces.
fn placed<'a>(
    engine: &Engine,
    meshes: &'a [(PieceId, Mesh)],
    fabric: Fabric,
) -> (Vec<ClothPiece<'a>>, Vec<ClothSeam>) {
    let mut pieces: Vec<ClothPiece<'a>> = meshes
        .iter()
        .filter_map(|(id, mesh)| ClothPiece::placed(engine.piece(*id)?, mesh, 1))
        .map(|piece| ClothPiece { fabric, ..piece })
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

/// The frames the bodice has to come to rest in: 15 s.
const FRAMES: usize = 900;

/// The sample bodice sewn on the avatar, simulated until it is at rest by the app's rule (the app
/// stops there) or for [`FRAMES`].
struct Sewn {
    /// The first frame with every seam closed (gap under 1 mm).
    closed: Option<usize>,
    /// The frame at which it is at rest.
    rest: Option<usize>,
    /// The fastest vertex in any frame, m/s.
    fastest: f32,
    /// At the end: the largest seam gap (m), the lowest and highest vertex (m), the elastic
    /// energy (J).
    gap: f32,
    low: f32,
    high: f32,
    energy: f32,
    /// The nearest vertex to the body (every 10 frames and at the end), m.
    nearest: f64,
}

fn sew(fabric: Fabric) -> Sewn {
    let (engine, meshes) = bodice();
    let (pieces, seams) = placed(&engine, &meshes, fabric);
    let setup = ClothSetup::sewn(&pieces, &seams).with_body(mannequin_body());
    let params = SimParams::default();
    let rest_frames = (REST_TIME / params.frame_time).round() as usize;
    let mut solver = CpuSolver::new(setup, params);
    let mut closed = None;
    let mut calm_from = None;
    let mut rest = None;
    let mut nearest = f64::MAX;
    let mut fastest = 0.0f32;
    for frame in 1..=FRAMES {
        solver.frame();
        fastest = fastest.max(solver.max_speed());
        if closed.is_none() && solver.max_seam_gap() < 2.0 * SEAM_CLOSED {
            closed = Some(frame);
        }
        if is_calm(solver.rms_speed(), solver.max_speed()) {
            let from = *calm_from.get_or_insert(frame);
            if frame + 1 - from >= rest_frames {
                rest = Some(frame);
                break;
            }
        } else {
            calm_from = None;
        }
        if frame % 10 == 0 {
            nearest = nearest.min(nearest_to_the_body(&solver.x));
        }
    }
    assert!(solver.x.iter().all(|x| x.is_finite()));
    let (low, high) = solver.x.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
        (lo.min(p.y), hi.max(p.y))
    });
    Sewn {
        closed,
        rest,
        fastest,
        gap: max_gap(solver.setup(), &solver.x),
        low,
        high,
        energy: solver.elastic_energy(),
        nearest: nearest.min(nearest_to_the_body(&solver.x)),
    }
}

impl Sewn {
    /// The rules of tickets 16 and 31 for the bodice sewn in the fabric `name`.
    fn check(&self, name: &str) {
        let Sewn {
            closed,
            rest,
            fastest,
            gap,
            low,
            high,
            energy,
            nearest,
        } = *self;
        println!(
            "{name}: closed at frame {closed:?}, at rest at frame {rest:?}, fastest vertex \
             {fastest:.2} m/s, seam gap {:.2} mm, nearest to the body {:.2} mm, y {low:.3}..{high:.3} \
             m, elastic energy {energy:.4} J",
            gap * 1000.0,
            nearest * 1000.0
        );
        // The edges meet within a second (the shoulder seams start 27 cm apart and close at
        // about `SEAM_SPEED` to `SEAM_TOP_SPEED`, 0.375 to 0.75 m/s).
        assert!(
            closed.is_some_and(|f| f <= 60),
            "{name}: closed at frame {closed:?}"
        );
        // It comes to rest by the app's rule (frames 245 to 607 in the six fabrics: the cloth
        // slides down the shoulders after the seams close, and its folds settle; in silk satin, the
        // lightest, single vertices still move at 1.5–15 cm/s now and then until frame 577).
        assert!(rest.is_some(), "{name}: not at rest after {FRAMES} frames");
        // At rest the seams are closed: the gap is at most 1 mm everywhere.
        assert!(
            gap < 2.0 * SEAM_CLOSED,
            "{name}: seam gap {} mm",
            gap * 1000.0
        );
        // No vertex inside the body.
        assert!(
            nearest > 0.0,
            "{name}: {} mm into the body",
            -nearest * 1000.0
        );
        // It hangs on the shoulders (at 1.45–1.5 m) and does not slide down the body: the hem
        // stays about where it started (the pattern is 54 cm long).
        assert!(high > 1.45 && high < 1.56, "{name}: top at {high} m");
        assert!(low > 0.95, "{name}: hem at {low} m");
        // Sewn without a jerk: the fastest vertex below the test fabric's before ticket 31 (2.8
        // m/s; 8.3 m/s in cotton poplin; 1.3–1.6 m/s now), and not crumpled at rest (a ramp on time
        // alone left 0.009 J of membrane and bending energy in the test fabric; now 0.0006 J in
        // silk satin to 0.0048 J in denim, which is stiffer in bending: the folds a garment
        // settles into depend on its fabric and its mesh).
        assert!(fastest < 2.5, "{name}: a vertex at {fastest} m/s");
        assert!(energy < 0.008, "{name}: elastic energy {energy} J at rest");
    }
}

#[test]
fn the_sample_bodice_sews_into_a_garment_that_rests_on_the_shoulders() {
    let (engine, meshes) = bodice();
    let (pieces, seams) = placed(&engine, &meshes, Fabric::COTTON);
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

    sew(Fabric::COTTON).check("test fabric");
}

/// Ticket 31: the bodice sews as smoothly in each fabric of the library (one test each, so they
/// run side by side).
fn sews_in(key: &str) {
    let fabric = Fabric::preset(key).unwrap();
    sew(fabric).check(key);
}

#[test]
fn the_sample_bodice_sews_in_silk_satin() {
    sews_in("silk-satin");
}

#[test]
fn the_sample_bodice_sews_in_cotton_poplin() {
    sews_in("cotton-poplin");
}

#[test]
fn the_sample_bodice_sews_in_cotton_jersey() {
    sews_in("cotton-jersey");
}

#[test]
fn the_sample_bodice_sews_in_wool_suiting() {
    sews_in("wool-suiting");
}

#[test]
fn the_sample_bodice_sews_in_denim() {
    sews_in("denim");
}

#[test]
fn every_fabric_of_the_library_has_a_bodice_test() {
    let keys: Vec<&str> = PRESETS.iter().map(|p| p.key).collect();
    assert_eq!(
        keys,
        [
            "silk-satin",
            "cotton-poplin",
            "cotton-jersey",
            "wool-suiting",
            "denim"
        ]
    );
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

/// A piece of `fabric` flat in the plane z = 0, metres (y up), moved right by `offset` mm,
/// without pins.
fn flat(piece: PieceId, mesh: &Mesh, offset: f64, fabric: Fabric) -> ClothPiece<'_> {
    ClothPiece {
        piece,
        mesh,
        generation: 1,
        warp: DVec2::Y,
        weft: DVec2::X,
        fabric,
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
    // In every fabric (ticket 31): the full stiffness of a seam follows the fabric's stretch
    // stiffness, so the eased seam closes as well in denim as in the test fabric.
    for (name, fabric) in fabrics() {
        let pieces = vec![
            flat(a, &meshes[0].1, 0.0, fabric),
            flat(b, &meshes[1].1, 220.0, fabric),
        ];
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
        let mut closed = None;
        let mut fastest = 0.0f32;
        for frame in 1..=120 {
            solver.frame();
            fastest = fastest.max(solver.max_speed());
            if closed.is_none() && solver.max_seam_gap() < 2.0 * SEAM_CLOSED {
                closed = Some(frame);
            }
        }
        let x = &solver.x;
        assert!(x.iter().all(|x| x.is_finite()));
        let gap = max_gap(solver.setup(), x);
        // How much each edge of B's side is shortened: its length now over its pattern length
        // (mm).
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
            "{name}: {n} vertices a side, closed at frame {closed:?}, fastest vertex {fastest:.2} \
             m/s, gap {:.2} mm, sewn length A {:.1} mm B {:.1} mm, B's edges at \
             {least:.3}..{most:.3} of their length",
            gap * 1000.0,
            length(&side_a) * 1000.0,
            length(&side_b) * 1000.0
        );
        // Closed: the two sides are sewn point to point along the whole seam (before ticket 31
        // the seam's ends stayed 0.67 mm open in the test fabric and up to 1.69 mm in denim).
        assert!(gap < 2.0 * SEAM_CLOSED, "{name}: gap {} mm", gap * 1000.0);
        for (&p, &q) in side_a.iter().zip(&side_b) {
            assert!(x[p].distance(x[q]) < 2.0 * SEAM_CLOSED, "{name}");
        }
        // B's side is now as long as A's, so B is eased onto A; over the whole seam, not bunched
        // at one end: each of B's edges is shortened by about the same share.
        assert!((length(&side_a) - length(&side_b)).abs() < 2.0e-3, "{name}");
        assert!(most < 1.0, "{name}: an edge of B is not eased: {most}");
        assert!(
            most - least < 0.05,
            "{name}: B's edges are eased unevenly: {least}..{most}"
        );
    }
}

#[test]
fn a_piece_with_no_seam_to_another_piece_of_the_cloth_keeps_its_pins() {
    let (engine, meshes) = bodice();
    // The front alone: its seams go to the back, which is not in the cloth.
    let (front, seams) = placed(&engine, &meshes[..1], Fabric::default());
    assert_eq!(front.len(), 1);
    assert!(seams.is_empty());
    assert_eq!(front[0].pins.len(), 2);
    assert_eq!(front[0].gravity_start, None);
    // With the back: both are sewn, without pins.
    let (both, seams) = placed(&engine, &meshes, Fabric::default());
    assert_eq!(seams.len(), 4);
    assert!(both.iter().all(|p| p.pins.is_empty()));
}
