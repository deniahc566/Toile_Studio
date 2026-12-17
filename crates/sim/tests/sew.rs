//! Ticket 16: the seams of the pattern sew the pieces together in the simulation. Ticket 31: in
//! the test fabric and in every fabric of the library, without a jerk. Ticket 36: a seam between
//! two folded pieces sews its mirror too, and the mirrored half has the mirrored grain.

use std::sync::{Arc, OnceLock};

use glam::{DVec2, Vec3};
use toile_avatar::mannequin;
use toile_engine::geometry::Point;
use toile_engine::sample::{SampleNames, sample};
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
    open_sample("bodice")
}

/// A sample (`toile_engine::sample`) and its meshes.
fn open_sample(key: &str) -> (Engine, Vec<(PieceId, Mesh)>) {
    let mut engine = Engine::new();
    engine
        .load(&sample(key, &SampleNames::new("Sample bodice", "Front", "Back")).unwrap())
        .unwrap();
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
    /// At the end: the largest gap of each seam of the cloth (`cloth_seams`: the seams, then the
    /// mirrors), m.
    seams: Vec<f32>,
}

fn sew(fabric: Fabric) -> Sewn {
    sew_sample("bodice", fabric)
}

fn sew_sample(key: &str, fabric: Fabric) -> Sewn {
    let (engine, meshes) = open_sample(key);
    let (pieces, seams) = placed(&engine, &meshes, fabric);
    let sides = seams.clone();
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
    let slots = &solver.setup().pieces;
    let seams = sides
        .iter()
        .map(|seam| {
            let at = |piece: usize, v: u32| solver.x[slots[piece].slots[v as usize] as usize];
            seam.a
                .vertices
                .iter()
                .zip(&seam.b.vertices)
                .map(|(&a, &b)| at(seam.a.piece, a).distance(at(seam.b.piece, b)))
                .fold(0.0, f32::max)
        })
        .collect();
    Sewn {
        closed,
        rest,
        fastest,
        gap: max_gap(solver.setup(), &solver.x),
        low,
        high,
        energy: solver.elastic_energy(),
        nearest: nearest.min(nearest_to_the_body(&solver.x)),
        seams,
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
            ..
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

/// Ticket 36: the folded bodice (the sample bodice drawn as two halves on fold lines) sews at
/// the shoulder and the side of the drawn half with two seams; their mirrors sew the other side.
/// It closes on both sides and rests on the shoulders as the bodice does.
#[test]
fn the_folded_bodice_sews_on_both_sides_and_rests() {
    let (engine, meshes) = open_sample("folded-bodice");
    let (pieces, seams) = placed(&engine, &meshes, Fabric::COTTON);
    assert_eq!(pieces.len(), 2);
    assert!(pieces.iter().all(|p| p.mirror.is_some()));
    // Two seams and their two mirrors, each with as many vertices on its two sides.
    let kinds: Vec<bool> = seams.iter().map(|s| s.mirror).collect();
    assert_eq!(kinds, [false, false, true, true]);
    for seam in &seams {
        assert_eq!(seam.a.vertices.len(), seam.b.vertices.len(), "{seam:?}");
    }
    // A mirror has the vertices of the mirror images of the seam's: the meshes are symmetric.
    let position = |piece: usize, v: u32| pieces[piece].mesh.positions[v as usize];
    for (seam, mirror) in seams[..2].iter().zip(&seams[2..]) {
        assert_eq!(seam.seam, mirror.seam);
        for (side, image) in [(&seam.a, &mirror.a), (&seam.b, &mirror.b)] {
            let fold = pieces[side.piece].mirror.unwrap();
            assert_eq!(side.vertices.len(), image.vertices.len());
            for (&v, &w) in side.vertices.iter().zip(&image.vertices) {
                let (p, q) = (
                    fold.point(position(side.piece, v)),
                    position(image.piece, w),
                );
                assert!((p.x - q.x).abs() < 1e-6 && (p.y - q.y).abs() < 1e-6);
            }
        }
    }
    // The straight grain along the fold line: the same frame on both halves, so the mirrored
    // half is the cloth of the bodice.
    let setup = ClothSetup::sewn(&pieces, &seams);
    let pairs: Vec<usize> = seams.iter().map(|s| s.a.vertices.len()).collect();
    println!("folded bodice: sewn pairs of S1, S2 and their mirrors: {pairs:?}");
    assert_eq!(setup.springs.len(), pairs.iter().sum::<usize>());

    let sewn = sew_sample("folded-bodice", Fabric::COTTON);
    sewn.check("folded bodice");
    let gaps: Vec<String> = sewn
        .seams
        .iter()
        .map(|g| format!("{:.2} mm", g * 1000.0))
        .collect();
    println!("folded bodice: the largest gap of each seam (S1, S2, their mirrors): {gaps:?}");
    // Both sides closed: each seam and each mirror.
    assert_eq!(sewn.seams.len(), 4);
    assert!(sewn.seams.iter().all(|&g| g < 2.0 * SEAM_CLOSED));
}

/// Ticket 36: a folded piece with a bias grainline (45°): the triangles of the mirrored half
/// have the mirror images of the warp and the weft (the weft turned back), the others the
/// grainline's.
#[test]
fn a_bias_grainline_on_a_folded_piece_gives_mirrored_warp_directions() {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    // The right half of a 400 × 300 mm rectangle, folded on its left side (x = 0).
    let (piece, points) = rectangle(&mut engine, 200.0, 300.0);
    engine
        .apply(Command::SetFold { segment: points[3] })
        .unwrap();
    engine
        .apply(Command::SetGrainAngle { piece, angle: 45.0 })
        .unwrap();
    let meshes = meshes(&engine);
    let mesh = &meshes[0].1;
    let folded = engine.piece(piece).unwrap();
    let grain = folded.grainline();
    let (warp, weft) = (
        DVec2::new(grain.warp().x, grain.warp().y),
        DVec2::new(grain.weft().x, grain.weft().y),
    );
    // 45° clockwise on the screen from the pattern's y axis.
    let half = std::f64::consts::FRAC_1_SQRT_2;
    assert!((warp.x.abs() - half).abs() < 1e-9 && (warp.y.abs() - half).abs() < 1e-9);
    let mirror = folded.image_mirror().unwrap();
    let mut piece = flat(piece, mesh, 0.0, Fabric::COTTON);
    piece.warp = warp;
    piece.weft = weft;
    piece.mirror = Some(mirror);
    let setup = ClothSetup::build(&[piece]);
    // The mirrored grain: x turned the other way.
    let (warp_m, weft_m) = toile_sim::mirrored_grain(&mirror, warp, weft);
    assert!((warp_m - DVec2::new(-warp.x, warp.y)).length() < 1e-12);
    assert!((weft_m - DVec2::new(weft.x, -weft.y)).length() < 1e-12);
    // In each triangle at rest (x = the pattern position), the deformation gradient's columns
    // are the warp and the weft in the pattern plane: `F = [p1 − p0, p2 − p0] · dm_inv`.
    let (mut drawn, mut mirrored) = (0, 0);
    for triangle in &setup.triangles {
        let [p0, p1, p2] = [0, 1, 2].map(|c| {
            let [x, y] = setup.pattern[triangle.v[c] as usize];
            DVec2::new(f64::from(x), f64::from(y)) * 1.0e-3
        });
        let (e1, e2) = (p1 - p0, p2 - p0);
        let [a, b, c, d] = triangle.dm_inv.map(f64::from);
        let (column_warp, column_weft) = (e1 * a + e2 * c, e1 * b + e2 * d);
        let centre = (p0 + p1 + p2) * (1000.0 / 3.0);
        let on_mirrored = mirror.side(Point::new(centre.x, centre.y)) > 0.0;
        let (w, f) = if on_mirrored {
            mirrored += 1;
            (warp_m, weft_m)
        } else {
            drawn += 1;
            (warp, weft)
        };
        assert!((column_warp - w).length() < 1e-4, "{column_warp} vs {w}");
        assert!((column_weft - f).length() < 1e-4, "{column_weft} vs {f}");
    }
    // About half the triangles on each half.
    let total = setup.triangles.len();
    println!("{drawn} triangles on the drawn half, {mirrored} on the mirrored half");
    assert!(drawn * 3 > total && mirrored * 3 > total);
    // The mirrored warp is not the warp: on the bias the two halves differ.
    assert!((warp_m - warp).length() > 1.0);
}

/// Ticket 31: the bodice sews as smoothly in each fabric of the library (one test each, so they
/// run side by side).
fn sews_in(key: &str) {
    let fabric = Fabric::preset(key).unwrap();
    sew(fabric).check(key);
}

#[test]
fn the_sample_bodice_sews_in_silk_organza() {
    sews_in("silk-organza");
}

#[test]
fn the_sample_bodice_sews_in_polyester_chiffon() {
    sews_in("polyester-chiffon");
}

#[test]
fn the_sample_bodice_sews_in_cotton_voile() {
    sews_in("cotton-voile");
}

#[test]
fn the_sample_bodice_sews_in_polyester_taffeta() {
    sews_in("polyester-taffeta");
}

#[test]
fn the_sample_bodice_sews_in_polyester_georgette() {
    sews_in("polyester-georgette");
}

#[test]
fn the_sample_bodice_sews_in_silk_satin() {
    sews_in("silk-satin");
}

#[test]
fn the_sample_bodice_sews_in_polyester_crepe() {
    sews_in("polyester-crepe");
}

#[test]
fn the_sample_bodice_sews_in_viscose_challis() {
    sews_in("viscose-challis");
}

#[test]
fn the_sample_bodice_sews_in_cotton_poplin() {
    sews_in("cotton-poplin");
}

#[test]
fn the_sample_bodice_sews_in_stretch_poplin() {
    sews_in("stretch-poplin");
}

#[test]
fn the_sample_bodice_sews_in_cotton_oxford() {
    sews_in("cotton-oxford");
}

#[test]
fn the_sample_bodice_sews_in_linen() {
    sews_in("linen");
}

#[test]
fn the_sample_bodice_sews_in_stretch_twill() {
    sews_in("stretch-twill");
}

#[test]
fn the_sample_bodice_sews_in_cotton_twill() {
    sews_in("cotton-twill");
}

#[test]
fn the_sample_bodice_sews_in_corduroy() {
    sews_in("corduroy");
}

#[test]
fn the_sample_bodice_sews_in_velvet() {
    sews_in("velvet");
}

#[test]
fn the_sample_bodice_sews_in_denim() {
    sews_in("denim");
}

#[test]
fn the_sample_bodice_sews_in_canvas() {
    sews_in("canvas");
}

#[test]
fn the_sample_bodice_sews_in_wool_crepe() {
    sews_in("wool-crepe");
}

#[test]
fn the_sample_bodice_sews_in_wool_suiting() {
    sews_in("wool-suiting");
}

#[test]
fn the_sample_bodice_sews_in_wool_flannel() {
    sews_in("wool-flannel");
}

#[test]
fn the_sample_bodice_sews_in_wool_coating() {
    sews_in("wool-coating");
}

#[test]
fn the_sample_bodice_sews_in_cotton_jersey() {
    sews_in("cotton-jersey");
}

#[test]
fn the_sample_bodice_sews_in_cotton_spandex_jersey() {
    sews_in("cotton-spandex-jersey");
}

#[test]
fn the_sample_bodice_sews_in_cotton_pique() {
    sews_in("cotton-pique");
}

#[test]
fn the_sample_bodice_sews_in_rib_knit() {
    sews_in("rib-knit");
}

#[test]
fn the_sample_bodice_sews_in_cotton_interlock() {
    sews_in("cotton-interlock");
}

#[test]
fn the_sample_bodice_sews_in_french_terry() {
    sews_in("french-terry");
}

#[test]
fn the_sample_bodice_sews_in_fleece() {
    sews_in("fleece");
}

#[test]
fn the_sample_bodice_sews_in_scuba() {
    sews_in("scuba");
}

#[test]
fn every_fabric_of_the_library_has_a_bodice_test() {
    let keys: Vec<&str> = PRESETS.iter().map(|p| p.key).collect();
    assert_eq!(
        keys,
        [
            "silk-organza",
            "polyester-chiffon",
            "cotton-voile",
            "polyester-taffeta",
            "polyester-georgette",
            "silk-satin",
            "polyester-crepe",
            "viscose-challis",
            "cotton-poplin",
            "stretch-poplin",
            "cotton-oxford",
            "linen",
            "stretch-twill",
            "cotton-twill",
            "corduroy",
            "velvet",
            "denim",
            "canvas",
            "wool-crepe",
            "wool-suiting",
            "wool-flannel",
            "wool-coating",
            "cotton-jersey",
            "cotton-spandex-jersey",
            "cotton-pique",
            "rib-knit",
            "cotton-interlock",
            "french-terry",
            "fleece",
            "scuba",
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
            name: "Piece".into(),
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
        mirror: None,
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
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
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
            a: EdgeSpan::new(a, pa[1], pa[2]),
            // B's left side runs up in outline order (bottom left to top left); the seam sews it
            // the other way, from the top.
            b: EdgeSpan::new(b, pb[3], pb[0]),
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
