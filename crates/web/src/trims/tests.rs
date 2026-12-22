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
