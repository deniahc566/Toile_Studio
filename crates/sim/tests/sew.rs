//! Ticket 16: the seams of the pattern sew the pieces together in the simulation. Ticket 31: in
//! the test fabric and in every fabric of the library, without a jerk. Ticket 36: a seam between
//! two folded pieces sews its mirror too, and the mirrored half has the mirrored grain.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use glam::{DVec2, Vec3};
use toile_avatar::{Avatar, Shape};
use toile_engine::geometry::Point;
use toile_engine::sample::{SampleNames, sample};
use toile_engine::{Command, EdgeSpan, Engine, PRESETS, PieceId, PointId, SeamOrigin};
use toile_mesher::{Mesh, mesh, mesh_inputs};
use toile_sim::color::is_valid_coloring;
use toile_sim::sew::{SEAM_CLOSED, seam_gaps};
use toile_sim::{
    Body, ClothPiece, ClothSeam, ClothSetup, CpuSolver, Fabric, REST_TIME, SimParams, cloth_seams,
    is_calm, unpin_sewn,
};

fn mannequin_body() -> Arc<Body> {
    static BODY: OnceLock<Arc<Body>> = OnceLock::new();
    BODY.get_or_init(|| Arc::new(Body::of_shape(Shape::sample())))
        .clone()
}

/// The meshes of a project as the app makes them (with the seams' edge counts).
fn meshes(engine: &Engine) -> Vec<(PieceId, Mesh)> {
    mesh_inputs(engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect()
}

/// A sample opened and meshed, read-only (the tests place and sew it, they do not edit it).
type Opened = (Engine, Vec<(PieceId, Mesh)>);

/// The sample bodice and its meshes.
fn bodice() -> &'static Opened {
    open_sample("bodice")
}

/// A sample (`toile_engine::sample`) and its meshes, opened and meshed once per sample: every
/// fabric's bodice test sews the same pieces (ticket 45).
fn open_sample(key: &'static str) -> &'static Opened {
    static OPENED: OnceLock<Mutex<HashMap<&'static str, &'static Opened>>> = OnceLock::new();
    let mut opened = OPENED.get_or_init(Default::default).lock().unwrap();
    opened.entry(key).or_insert_with(|| {
        let mut engine = Engine::new();
        engine
            .load(&sample(key, &SampleNames::new("Sample bodice", "Front", "Back")).unwrap())
            .unwrap();
        let meshes = meshes(&engine);
        Box::leak(Box::new((engine, meshes)))
    })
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
        .filter_map(|(id, mesh)| ClothPiece::placed(engine.piece(*id)?, mesh, 1, Avatar::sample()))
        .map(|piece| ClothPiece { fabric, ..piece })
        .collect();
    let seams = cloth_seams(engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    (pieces, seams)
}

fn nearest_to_the_body(x: &[Vec3]) -> f64 {
    x.iter()
        .map(|p| Shape::sample().distance(p.as_dvec3()))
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
    /// mirrors, then the darts), m.
    seams: Vec<f32>,
    /// At the end: the length of the hem around the body (ticket 47), m: the 3D length of the
    /// outline vertices on the pattern's hem line (y = 540 mm), in outline order, front and back.
    hem: f32,
    /// The seam springs of the cloth.
    springs: usize,
}

/// The fabric of a key of [`fabrics`]: "test" is the test fabric.
fn fabric(key: &str) -> Fabric {
    if key == "test" {
        Fabric::COTTON
    } else {
        Fabric::preset(key).unwrap()
    }
}

/// The sample bodice sewn in the fabric `key` (see [`fabric`]).
fn sew(key: &'static str) -> &'static Sewn {
    sew_sample("bodice", key)
}

/// A sample sewn in the fabric `fabric` (a key, see [`fabric`]), once per sample and fabric: the
/// darted bodice's test compares its hem with the bodice's, which the bodice's own test sews too.
/// The lock is not held while it sews, so the tests still sew side by side.
fn sew_sample(key: &'static str, fabric: &'static str) -> &'static Sewn {
    type Cache = Mutex<HashMap<(&'static str, &'static str), &'static Sewn>>;
    static SEWN: OnceLock<Cache> = OnceLock::new();
    let cache = SEWN.get_or_init(Default::default);
    if let Some(&sewn) = cache.lock().unwrap().get(&(key, fabric)) {
        return sewn;
    }
    let sewn: &'static Sewn = Box::leak(Box::new(simulate(key, self::fabric(fabric))));
    cache.lock().unwrap().entry((key, fabric)).or_insert(sewn)
}

/// A sample sewn in `fabric` on the avatar until it is at rest or for [`FRAMES`].
fn simulate(key: &'static str, fabric: Fabric) -> Sewn {
    let (engine, meshes) = open_sample(key);
    let (pieces, seams) = placed(engine, meshes, fabric);
    let sides = seams.clone();
    let setup = ClothSetup::sewn(&pieces, &seams).with_body(mannequin_body());
    let springs = setup.springs.len();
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
    let hem = slots
        .iter()
        .zip(&pieces)
        .map(|(slots, piece)| {
            let mesh = piece.mesh;
            let on_hem: Vec<Vec3> = (0..mesh.boundary_len() as u32)
                .filter(|&v| (mesh.positions[v as usize].y - 540.0).abs() < 1e-6)
                .map(|v| solver.x[slots.slots[v as usize] as usize])
                .collect();
            on_hem.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>()
        })
        .sum();
    Sewn {
        closed,
        rest,
        fastest,
        hem,
        springs,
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
    let (pieces, seams) = placed(engine, meshes, Fabric::COTTON);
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

    sew("test").check("test fabric");
}

/// Ticket 36: the folded bodice (the sample bodice drawn as two halves on fold lines) sews at
/// the shoulder and the side of the drawn half with two seams; their mirrors sew the other side.
/// It closes on both sides and rests on the shoulders as the bodice does.
#[test]
fn the_folded_bodice_sews_on_both_sides_and_rests() {
    let (engine, meshes) = open_sample("folded-bodice");
    let (pieces, seams) = placed(engine, meshes, Fabric::COTTON);
    assert_eq!(pieces.len(), 2);
    assert!(pieces.iter().all(|p| p.mirror.is_some()));
    // Two seams and their two mirrors, each with as many vertices on its two sides.
    let kinds: Vec<bool> = seams
        .iter()
        .map(|s| matches!(s.origin, SeamOrigin::Mirror(_)))
        .collect();
    assert_eq!(kinds, [false, false, true, true]);
    for seam in &seams {
        assert_eq!(seam.a.vertices.len(), seam.b.vertices.len(), "{seam:?}");
    }
    // A mirror has the vertices of the mirror images of the seam's: the meshes are symmetric.
    let position = |piece: usize, v: u32| pieces[piece].mesh.positions[v as usize];
    for (seam, mirror) in seams[..2].iter().zip(&seams[2..]) {
        let id = |origin| match origin {
            SeamOrigin::Project(id) | SeamOrigin::Mirror(id) => Some(id),
            _ => None,
        };
        assert_eq!(id(seam.origin), id(mirror.origin));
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

    let sewn = sew_sample("folded-bodice", "test");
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

/// Ticket 47: the darted bodice (the sample bodice with two waist darts in each piece) sews its
/// darts closed as seams of each piece with itself, and rests on the shoulders as the bodice
/// does, narrower at the hem.
#[test]
fn the_darted_bodice_closes_its_darts_and_rests() {
    let (engine, meshes) = open_sample("darted-bodice");
    let (pieces, seams) = placed(engine, meshes, Fabric::COTTON);
    // The four seams, then the four darts: on one piece each, legs of as many vertices.
    assert_eq!(seams.len(), 8);
    for seam in &seams[4..] {
        assert_eq!(seam.a.piece, seam.b.piece);
        assert_eq!(seam.a.vertices.len(), seam.b.vertices.len(), "{seam:?}");
        assert_eq!(seam.a.vertices.last(), seam.b.vertices.last(), "the apex");
    }
    // The darts do not take the pins off; the seams to the other piece do.
    assert!(pieces.iter().all(|p| p.pins.is_empty()));
    let pairs: usize = seams
        .iter()
        .map(|s| s.a.vertices.len() - usize::from(s.a.piece == s.b.piece))
        .sum();

    let sewn = sew_sample("darted-bodice", "test");
    assert_eq!(sewn.springs, pairs, "no spring from the apex to itself");
    sewn.check("darted bodice");
    let gaps: Vec<String> = sewn
        .seams
        .iter()
        .map(|g| format!("{:.2} mm", g * 1000.0))
        .collect();
    println!("darted bodice: the largest gap of each seam and dart: {gaps:?}");
    assert!(sewn.seams.iter().all(|&g| g < 2.0 * SEAM_CLOSED));
    // Narrower at the hem than the bodice: the darts take in 4 × 24 mm of its 1 040 mm.
    let plain = sew("test");
    println!(
        "hem girth at rest: {:.0} mm with darts, {:.0} mm without",
        sewn.hem * 1000.0,
        plain.hem * 1000.0
    );
    assert!(sewn.hem < plain.hem - 0.06, "{} vs {}", sewn.hem, plain.hem);
}

/// Ticket 47: a skirt panel with a knife pleat at its top, sewn to a waistband that is pinned
/// along its top. The panel's top is sewn folded: the pleat's fold `F` meets its placement line
/// `P` and its two layers lie under the panel at `Q`; the waistband's seam skips the layers, so
/// it sews the 260 mm of the closed top to the 260 mm band. Below the top the pleat falls open.
#[test]
fn a_knife_pleat_is_sewn_folded_under_a_waistband() {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    let (panel, pp) = rectangle(&mut engine, 300.0, 300.0);
    let (band, pb) = rectangle(&mut engine, 260.0, 40.0);
    engine
        .apply(Command::AddPleat {
            segment: pp[0],
            position: 150.0,
            kind: toile_engine::PleatKind::Knife,
            depth: 20.0,
            length: 200.0,
            reverse: false,
        })
        .unwrap();
    let pleat = engine.piece(panel).unwrap().pleats()[0].clone();
    let [q, f, m, p] = [0, 1, 2, 3].map(|k| pleat.points()[k]);
    // The panel's top (A → B) to the band's bottom (its D → C runs the other way: a zip).
    engine
        .apply(Command::AddSeam {
            a: EdgeSpan::new(panel, pp[0], pp[1]),
            b: EdgeSpan::new(band, pb[2], pb[3]),
        })
        .unwrap();
    let meshes = meshes(&engine);
    // The band 10 mm above the panel, centred.
    let mut pieces = vec![
        flat(panel, &meshes[0].1, 0.0, Fabric::COTTON),
        flat(band, &meshes[1].1, 20.0, Fabric::COTTON),
    ];
    for x in &mut pieces[1].positions {
        x.y += 0.05;
    }
    let seams = cloth_seams(&engine, &pieces);
    // The waist seam (over the pleat: in two runs), then the pleat's two seams.
    assert_eq!(seams.len(), 3);
    assert_eq!(seams[0].a.jumps.len(), 1);
    unpin_sewn(&mut pieces, &seams);
    // The band's top held.
    let band_mesh = &meshes[1].1;
    pieces[1].pins = (0..band_mesh.boundary_len() as u32)
        .filter(|&v| band_mesh.positions[v as usize].y.abs() < 1e-6)
        .collect();
    let setup = ClothSetup::sewn(&pieces, &seams);
    // The springs of the waist seam come first.
    let waist = ClothSetup::sewn(&pieces, &seams[..1]).springs.len();
    let slots: Vec<Vec<u32>> = setup.pieces.iter().map(|p| p.slots.clone()).collect();
    let slot = |piece: usize, v: u32| slots[piece][v as usize] as usize;
    // The outline vertices at the pleat's points on the panel's top.
    let piece = engine.piece(panel).unwrap();
    let mesh = &meshes[0].1;
    let vertex_at = |point: toile_engine::PointId| {
        let at = piece.point(point).unwrap();
        (0..mesh.boundary_len() as u32)
            .find(|&v| {
                let p = mesh.positions[v as usize];
                (p.x - at.x).hypot(p.y - at.y) < 1e-6
            })
            .unwrap()
    };
    let [sq, sf, sm, sp] = [q, f, m, p].map(|point| slot(0, vertex_at(point)));
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let mut fastest = 0.0f32;
    let mut rest = None;
    for frame in 1..=600 {
        solver.frame();
        fastest = fastest.max(solver.max_speed());
        if rest.is_none() && frame > 30 && is_calm(solver.rms_speed(), solver.max_speed()) {
            rest = Some(frame);
        }
    }
    let x = &solver.x;
    assert!(x.iter().all(|x| x.is_finite()));
    let waist_gap = seam_gaps(solver.setup(), x).take(waist).fold(0.0, f32::max);
    let mm = |d: f32| d * 1000.0;
    let (fp, qm) = (x[sf].distance(x[sp]), x[sq].distance(x[sm]));
    println!(
        "knife pleat (20 mm deep, 20 mm mesh): calm at frame {rest:?}; after 600 frames F to P \
         {:.2} mm, Q to M {:.2} mm (40 mm in the pattern), the waist seam's largest gap {:.2} mm, \
         fastest vertex {fastest:.2} m/s",
        mm(fp),
        mm(qm),
        mm(waist_gap),
    );
    // Folded at the top: F on P (40 mm apart in the pattern). The two layers go back under Q
    // as far as a fold of a flat cloth can (the bending of a hinge grows without bound at 180°:
    // the fold angle of the fold lines is ticket 52).
    assert!(fp < 3.0e-3, "F to P {} mm", mm(fp));
    assert!(qm < 20.0e-3, "Q to M {} mm", mm(qm));
    // Sewn to the band: the panel hangs from it, still. The waist seam is closed to about 1 mm
    // next to the pleat, where the layers pull (1.09 mm at 20 mm).
    assert!(waist_gap < 4.0 * SEAM_CLOSED, "{} mm", mm(waist_gap));
    assert!(rest.is_some());
    assert!(fastest < 2.5, "a vertex at {fastest} m/s");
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
fn sews_in(key: &'static str) {
    sew(key).check(key);
}

/// One bodice test per fabric of the library (run side by side), and the list of their keys.
macro_rules! bodice_tests {
    ($($name:ident => $key:literal,)*) => {
        $(
            #[test]
            fn $name() {
                sews_in($key);
            }
        )*
        /// The keys that have a bodice test.
        const BODICE_TESTS: &[&str] = &[$($key),*];
    };
}

bodice_tests! {
    the_sample_bodice_sews_in_silk_organza => "silk-organza",
    the_sample_bodice_sews_in_polyester_chiffon => "polyester-chiffon",
    the_sample_bodice_sews_in_cotton_voile => "cotton-voile",
    the_sample_bodice_sews_in_polyester_taffeta => "polyester-taffeta",
    the_sample_bodice_sews_in_polyester_georgette => "polyester-georgette",
    the_sample_bodice_sews_in_silk_satin => "silk-satin",
    the_sample_bodice_sews_in_polyester_crepe => "polyester-crepe",
    the_sample_bodice_sews_in_viscose_challis => "viscose-challis",
    the_sample_bodice_sews_in_cotton_poplin => "cotton-poplin",
    the_sample_bodice_sews_in_stretch_poplin => "stretch-poplin",
    the_sample_bodice_sews_in_cotton_oxford => "cotton-oxford",
    the_sample_bodice_sews_in_linen => "linen",
    the_sample_bodice_sews_in_cotton_jersey => "cotton-jersey",
    the_sample_bodice_sews_in_cotton_spandex_jersey => "cotton-spandex-jersey",
    the_sample_bodice_sews_in_cotton_pique => "cotton-pique",
    the_sample_bodice_sews_in_rib_knit => "rib-knit",
    the_sample_bodice_sews_in_swim_knit => "swim-knit",
    the_sample_bodice_sews_in_cotton_interlock => "cotton-interlock",
    the_sample_bodice_sews_in_french_terry => "french-terry",
    the_sample_bodice_sews_in_fleece => "fleece",
    the_sample_bodice_sews_in_scuba => "scuba",
    the_sample_bodice_sews_in_wool_crepe => "wool-crepe",
    the_sample_bodice_sews_in_wool_suiting => "wool-suiting",
    the_sample_bodice_sews_in_wool_flannel => "wool-flannel",
    the_sample_bodice_sews_in_wool_coating => "wool-coating",
    the_sample_bodice_sews_in_stretch_twill => "stretch-twill",
    the_sample_bodice_sews_in_cotton_twill => "cotton-twill",
    the_sample_bodice_sews_in_corduroy => "corduroy",
    the_sample_bodice_sews_in_velvet => "velvet",
    the_sample_bodice_sews_in_denim => "denim",
    the_sample_bodice_sews_in_canvas => "canvas",
    the_sample_bodice_sews_in_quilted => "quilted",
    the_sample_bodice_sews_in_faux_leather => "faux-leather",
    the_sample_bodice_sews_in_leather => "leather",
}

#[test]
fn every_fabric_of_the_library_has_a_bodice_test() {
    let library: std::collections::BTreeSet<&str> = PRESETS.iter().map(|p| p.key).collect();
    let tested: std::collections::BTreeSet<&str> = BODICE_TESTS.iter().copied().collect();
    assert_eq!(tested, library);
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
        layer: 0,
        elastic: Vec::new(),
        interfacing: Vec::new(),
        on_arm: false,
        on_back: false,
        on_torso: false,
        placed_on: None,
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
    let (front, seams) = placed(engine, &meshes[..1], Fabric::default());
    assert_eq!(front.len(), 1);
    assert!(seams.is_empty());
    assert_eq!(front[0].pins.len(), 2);
    assert_eq!(front[0].gravity_start, None);
    // With the back: both are sewn, without pins.
    let (both, seams) = placed(engine, meshes, Fabric::default());
    assert_eq!(seams.len(), 4);
    assert!(both.iter().all(|p| p.pins.is_empty()));
}

/// v2 ticket 27: the strips that cover the opening of each seam in the drawing of a lined garment.
#[test]
fn seam_covers_close_the_opening_of_a_seam_and_leave_the_cloth_alone() {
    use toile_sim::lab::{piece, vertices};
    let input = |dy: f64, edge: f64| {
        let mut engine = toile_engine::Engine::new();
        engine
            .apply(toile_engine::Command::NewProject {
                name: "Untitled".into(),
            })
            .unwrap();
        let p = |x: f64, y: f64| toile_engine::geometry::Point::new(x, y + dy);
        engine
            .apply(toile_engine::Command::AddPiece {
                points: vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 50.0), p(0.0, 50.0)],
                name: "Piece".into(),
            })
            .unwrap();
        let mut input = toile_mesher::MeshInput::from_piece(engine.pieces().next().unwrap());
        input.edge_length = edge;
        toile_mesher::mesh(&input).unwrap()
    };
    // The bottom of the first is the top of the second; the second is meshed finer.
    let meshes = [input(0.0, 20.0), input(50.0, 10.0)];
    let pieces: Vec<ClothPiece> = meshes
        .iter()
        .map(|mesh| {
            let positions = (mesh.positions.iter())
                .map(|p| glam::Vec3::new(p.x as f32 * 1.0e-3, 1.0, p.y as f32 * 1.0e-3))
                .collect();
            let pins = vertices(mesh, |_| false);
            piece(
                mesh,
                Fabric::COTTON,
                (glam::DVec2::new(1.0, 0.0), glam::DVec2::new(0.0, 1.0)),
                positions,
                pins,
            )
        })
        .collect();
    let on_line = |mesh: &toile_mesher::Mesh| {
        let mut list: Vec<u32> = (0..mesh.positions.len() as u32)
            .filter(|&v| (mesh.positions[v as usize].y - 50.0).abs() < 1.0e-6)
            .collect();
        list.sort_by(|&a, &b| {
            mesh.positions[a as usize]
                .x
                .total_cmp(&mesh.positions[b as usize].x)
        });
        list
    };
    let [a, b] = [on_line(&meshes[0]), on_line(&meshes[1])];
    let edges = a.len() - 1 + b.len() - 1;
    let seam = ClothSeam {
        origin: toile_engine::SeamOrigin::Project(toile_engine::SeamId(1)),
        a: toile_sim::SewnSide {
            piece: 0,
            vertices: a,
            jumps: Vec::new(),
        },
        b: toile_sim::SewnSide {
            piece: 1,
            vertices: b,
            jumps: Vec::new(),
        },
    };
    let plain = ClothSetup::sewn(&pieces, std::slice::from_ref(&seam));
    let drawn = plain.draw_indices();
    let covered = plain.clone().with_seam_covers(|_| false);
    let all = covered.draw_indices();
    assert_eq!(all[..drawn.len()], drawn[..]);
    assert_eq!(all.len(), drawn.len() + 3 * edges);
    assert_eq!(covered.triangles, plain.triangles);
    // Each cover goes along the border edge of one side against its triangle's direction, as a
    // neighbour would: it faces the same way as the cloth.
    let directed: std::collections::BTreeSet<(u32, u32)> = drawn
        .chunks_exact(3)
        .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
        .collect();
    for t in all[drawn.len()..].chunks_exact(3) {
        assert!(
            [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]
                .iter()
                .any(|&(u, v)| directed.contains(&(v, u))),
            "{t:?}"
        );
    }
    // Nothing for the seams of a lining to itself.
    let lining = plain.clone().with_seam_covers(|_| true);
    assert_eq!(lining.draw_indices(), drawn);
}
