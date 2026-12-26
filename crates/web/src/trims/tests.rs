//! The trims on the meshes of a T-shirt placed on the avatar (v2 ticket 17): the anchors are on
//! their pieces, and the side of the cloth they sit on faces out from the body.

use std::collections::BTreeMap;

use glam::Vec3;
use toile_avatar::Avatar;
use toile_engine::{Command, DesignNames, DesignSize, Engine, placed_positions};
use toile_mesher::MeshCache;
use toile_render::trim::Shape;

use super::*;

fn t_shirt() -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    let snapshot = engine
        .apply(Command::AddDesign {
            template: "t-shirt".into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "M".into(),
            },
            options: Default::default(),
            names: DesignNames {
                design: "T-shirt".into(),
                fabric: "Cotton jersey".into(),
                pieces: Default::default(),
            },
        })
        .unwrap();
    let design = snapshot.project.unwrap().designs[0].id;
    for key in ["frontButtons", "hemStitch"] {
        engine
            .apply(Command::SetDesignTrim {
                design,
                key: key.into(),
                on: true,
            })
            .unwrap();
    }
    engine
}

/// The meshes of the placed pieces and their positions.
fn placed(
    engine: &Engine,
) -> (
    BTreeMap<PieceId, PieceGeometry>,
    BTreeMap<PieceId, Vec<Vec3>>,
) {
    let avatar = Avatar::new(engine.mannequin());
    let mut cache = MeshCache::default();
    cache.update(toile_mesher::mesh_inputs(engine));
    for job in cache.jobs(engine.pieces().count()) {
        let mesh = toile_mesher::mesh(&job.input).unwrap();
        assert!(cache.accept(job.id, mesh));
    }
    let mut geometry = BTreeMap::new();
    let mut positions = BTreeMap::new();
    for (index, piece) in engine.pieces().enumerate() {
        let placement = piece.placement().unwrap();
        let point = placement.arrangement_point(&avatar).unwrap();
        let mesh = cache.mesh(piece.id()).unwrap();
        positions.insert(
            piece.id(),
            placed_positions(&mesh.positions, placement, point),
        );
        geometry.insert(
            piece.id(),
            PieceGeometry {
                source: TrimSource::Piece(index),
                pattern: mesh
                    .positions
                    .iter()
                    .map(|p| [p.x as f32, p.y as f32])
                    .collect(),
                triangles: mesh.triangles.clone(),
                flip: placement.flip,
                covered: Vec::new(),
            },
        );
    }
    (geometry, positions)
}

#[test]
fn buttons_and_tape_sit_on_the_outer_side_of_the_placed_pieces() {
    let mut engine = t_shirt();
    // A zipper down each side seam (the front to the back).
    let [back, front] = [0, 1].map(|i| engine.pieces().nth(i).unwrap().id());
    let sides: Vec<_> = engine
        .sewn_seams()
        .iter()
        .flat_map(|s| [(s.a, s.b), (s.b, s.a)])
        .filter(|(a, b)| a.piece == front && b.piece == back)
        .map(|(a, _)| a)
        .collect();
    // Both sides and both shoulders.
    assert_eq!(sides.len(), 4);
    engine
        .apply(Command::AddTrim {
            places: sides.clone(),
            spec: TrimSpec::Zip {
                length: 200.0,
                invisible: false,
            },
            color: None,
        })
        .unwrap();
    let (geometry, positions) = placed(&engine);
    let batches = batches(&engine, &geometry);
    let mut buttons = 0;
    let mut tape = 0;
    for batch in &batches {
        let (piece, _) = geometry
            .iter()
            .find(|(_, g)| g.source == batch.source)
            .unwrap();
        let at = &positions[piece];
        for run in &batch.runs {
            for anchor in &run.anchors {
                let frame = anchor.frame(|v| at[v as usize]);
                // Out from the vertical axis of the body (or of the arm, for a sleeve).
                let out = Vec3::new(frame.point.x, 0.0, frame.point.z).normalize();
                assert!(
                    frame.normal.dot(out) > 0.0,
                    "{piece:?} {:?} {} {}",
                    run.shape,
                    frame.point,
                    frame.normal
                );
            }
            match run.shape {
                Shape::Button => buttons += run.instances(),
                Shape::Tape => tape += run.instances(),
                _ => {}
            }
        }
    }
    assert_eq!(buttons, 5);
    // Both sides of each of the zipper's places: 200 mm (or the edge) in steps of 10 mm.
    let zip = engine.trims().last().unwrap();
    let steps: usize = engine
        .zip_sides(zip)
        .iter()
        .flat_map(|(line, partner)| {
            let length = line.length().min(200.0);
            std::iter::once(line)
                .chain(partner)
                .map(move |side| (length.min(side.length()) / 10.0).ceil() as usize)
        })
        .collect::<Vec<_>>()
        .iter()
        .sum();
    assert_eq!(tape, steps);
    // The buttons go down the center of the front, at the front of the body.
    let row = batches
        .iter()
        .flat_map(|b| &b.runs)
        .find(|r| r.shape == Shape::Button)
        .unwrap();
    let at = &positions[&front];
    let heights: Vec<f32> = row
        .anchors
        .iter()
        .map(|a| {
            let f = a.frame(|v| at[v as usize]);
            assert!(f.point.x.abs() < 0.002 && f.point.z > 0.05, "{}", f.point);
            f.point.y
        })
        .collect();
    assert!(heights.windows(2).all(|w| w[0] > w[1]), "{heights:?}");
}

#[test]
fn the_export_has_a_mesh_for_the_buttons_and_the_topstitch_of_each_piece() {
    let engine = t_shirt();
    let (geometry, positions) = placed(&engine);
    let batches = batches(&engine, &geometry);
    let mut names = Vec::new();
    for piece in engine.pieces() {
        let mesh = &geometry[&piece.id()];
        let runs: Vec<TrimRun> = batches
            .iter()
            .filter(|b| b.source == mesh.source)
            .flat_map(|b| b.runs.clone())
            .collect();
        let at: Vec<[f32; 3]> = positions[&piece.id()]
            .iter()
            .map(|v| v.to_array())
            .collect();
        let indices: Vec<u32> = mesh.triangles.iter().flatten().copied().collect();
        let (mut meshes, mut materials) = (Vec::new(), Vec::new());
        crate::export_trims::add_trims(
            &mut meshes,
            &mut materials,
            piece.name(),
            &runs,
            &crate::look::piece_stitches(&engine, piece.id()),
            &at,
            &mesh.pattern,
            &indices,
            mesh.flip,
        );
        assert_eq!(meshes.len(), materials.len());
        for scene in meshes {
            assert_eq!(scene.positions.len(), scene.normals.len());
            assert!(scene.indices.len() >= 6);
            // Wound to the side of the normals.
            for t in scene.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from_array(scene.positions[t[i] as usize]));
                let n: Vec3 = t
                    .iter()
                    .map(|&i| Vec3::from_array(scene.normals[i as usize]))
                    .sum();
                assert!((b - a).cross(c - a).dot(n) >= -1e-12);
            }
            names.push(scene.name);
        }
    }
    names.sort();
    assert_eq!(
        names,
        [
            "back topstitch",
            "front buttons",
            "front topstitch",
            "sleeveLeft topstitch",
            "sleeveRight topstitch"
        ]
    );
    // One stitch each 4 mm, on both rows of each hem.
    let back = engine.pieces().next().unwrap().id();
    let mesh = &geometry[&back];
    let thread = crate::look::piece_stitches(&engine, back);
    assert_eq!(thread.len(), 1);
    // Two rows on each half of the folded hem.
    assert_eq!(thread[0].lines.len(), 4);
    let length: f32 = thread[0]
        .lines
        .iter()
        .flat_map(|line| line.windows(2))
        .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
        .sum();
    let found =
        crate::export_trims::stitches(&thread[0].lines, &mesh.pattern, &mesh.triangles, mesh.flip);
    assert!(
        (found.len() as f32 - length / 4.0).abs() <= 4.0,
        "{} {length}",
        found.len()
    );
}

/// v2 ticket 35: the trims of a garment under another one are not drawn where it covers them,
/// and a zipper's tape that the cover cuts stays in two parts.
#[test]
fn a_covered_trim_is_left_out() {
    let anchor = |vertices: [u32; 3]| Anchor {
        vertices,
        weights: [0.6, 0.2, 0.2],
        along: [0.0; 3],
        across: [0.0; 3],
        sign: 1.0,
    };
    let run = TrimRun {
        shape: Shape::Tape,
        kind: kind::TAPE,
        anchors: vec![
            anchor([0, 1, 2]),
            anchor([3, 0, 1]),
            anchor([1, 0, 2]),
            anchor([3, 1, 2]),
        ],
        size: 0.003,
        color: [0.0; 3],
        arcs: vec![0.0, 1.0, 2.0, 3.0],
    };
    // Vertex 3 is under the outer garment: an anchor with most of its weight there.
    let parts = uncovered(run.clone(), &[false, false, false, true]);
    let arcs: Vec<&[f32]> = parts.iter().map(|r| &*r.arcs).collect();
    assert_eq!(arcs, [&[0.0][..], &[2.0][..]]);
    assert!(parts.iter().all(|r| r.anchors.len() == 1));
    assert_eq!(uncovered(run.clone(), &[]), std::slice::from_ref(&run));
    assert!(uncovered(run, &[true; 4]).is_empty());
}
