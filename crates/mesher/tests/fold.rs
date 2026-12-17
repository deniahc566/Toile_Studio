//! A folded piece (ticket 09) meshes as the whole piece: the full outline, the mirrored internal
//! lines, and no edge along the fold line.

use toile_engine::geometry::Point;
use toile_engine::{Command, Engine, PieceId, PointId};
use toile_mesher::{MeshInput, mesh};

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// A half bodice on the right of the fold line x = 0: centre front (the last segment, from
/// (0, 400) up to (0, 0)), neckline, shoulder, armhole, side and hem.
fn half_bodice() -> (Engine, PieceId, Vec<PointId>) {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
        .apply(Command::AddPiece {
            points: vec![
                p(0.0, 0.0),
                p(70.0, -10.0),
                p(150.0, 10.0),
                p(170.0, 150.0),
                p(180.0, 400.0),
                p(0.0, 400.0),
            ],
            name: "Piece".into(),
        })
        .unwrap();
    let piece = engine.pieces().next().unwrap();
    let (id, ids) = (
        piece.id(),
        piece.outline().iter().map(|s| s.start).collect(),
    );
    (engine, id, ids)
}

#[test]
fn a_folded_piece_meshes_as_the_full_piece() {
    let (mut engine, id, ids) = half_bodice();
    engine
        .apply(Command::AddInternalLine {
            piece: id,
            points: vec![p(0.0, 250.0), p(100.0, 250.0)],
        })
        .unwrap();
    let half = MeshInput::from_piece(engine.piece(id).unwrap());
    let half_mesh = mesh(&half).unwrap();
    let half_area = engine.piece(id).unwrap().path().signed_area().abs();
    engine.apply(Command::SetFold { segment: ids[5] }).unwrap();

    let piece = engine.piece(id).unwrap();
    let input = MeshInput::from_piece(piece);
    assert_eq!(input.outline.len(), 10, "5 real and 5 mirrored segments");
    assert_eq!(input.internal_lines.len(), 2, "the line and its mirror");
    let full = mesh(&input).unwrap();
    // The area of the whole piece.
    assert!(
        (full.area() - 2.0 * half_area).abs() < 1e-6 * half_area,
        "{} vs {}",
        full.area(),
        2.0 * half_area
    );
    // About twice the vertices of the half (the fold line has vertices in the half, not in the
    // whole piece), and symmetric: as many on each side of the fold line.
    let (left, right) = full.positions.iter().fold((0, 0), |(l, r), at| {
        if at.x < -1e-9 {
            (l + 1, r)
        } else if at.x > 1e-9 {
            (l, r + 1)
        } else {
            (l, r)
        }
    });
    let diff = (left as f64 - right as f64).abs();
    assert!(
        diff <= 0.05 * right as f64,
        "{left} left, {right} right of the fold line"
    );
    let ratio = full.vertex_count() as f64 / half_mesh.vertex_count() as f64;
    assert!((1.8..2.1).contains(&ratio), "{ratio}");
    // The outline of the mesh goes around the full piece: from x = -180 to 180.
    let min_x = full
        .positions
        .iter()
        .map(|at| at.x)
        .fold(f64::MAX, f64::min);
    let max_x = full
        .positions
        .iter()
        .map(|at| at.x)
        .fold(f64::MIN, f64::max);
    assert_eq!((min_x, max_x), (-180.0, 180.0));
    // The two internal lines meet on the fold line: one vertex at (0, 250).
    let meet = full
        .positions
        .iter()
        .filter(|at| at.distance(p(0.0, 250.0)) < 1e-9)
        .count();
    assert_eq!(meet, 1);
    assert_eq!(full.constraints.len(), 2);
    // The key changes with the fold, so the cache meshes the piece again.
    assert_ne!(half.key(), input.key());
}
