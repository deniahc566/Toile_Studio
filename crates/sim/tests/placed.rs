//! The start of the app's cloth: a piece placed on the avatar (ticket 14) starts where the 3D view
//! shows it and hangs from its two top corners; a piece without a placement is not simulated.

use toile_engine::geometry::Point;
use toile_engine::{Command, Engine, placed_positions};
use toile_mesher::{MeshInput, mesh};
use toile_sim::{ClothPiece, ClothSetup, CpuSolver, SimParams, is_calm};

#[test]
fn a_placed_piece_starts_where_the_arrangement_put_it_and_hangs_from_its_top_corners() {
    let mut engine = Engine::new();
    engine.apply(Command::NewProject).unwrap();
    let corners = [
        (-150.0, -200.0),
        (150.0, -200.0),
        (150.0, 200.0),
        (-150.0, 200.0),
    ];
    engine
        .apply(Command::AddPiece {
            points: corners.iter().map(|&(x, y)| Point::new(x, y)).collect(),
        })
        .unwrap();
    let id = engine.pieces().next().unwrap().id();
    // Coarse, so that the CPU solver is quick in a debug build.
    engine
        .apply(Command::SetMeshEdgeLength {
            pieces: vec![id],
            length: 40.0,
        })
        .unwrap();
    let piece_mesh = mesh(&MeshInput::from_piece(engine.piece(id).unwrap())).unwrap();

    // Not on the avatar: not simulated.
    assert!(ClothPiece::placed(engine.piece(id).unwrap(), &piece_mesh, 1).is_none());

    engine
        .apply(Command::PlacePieces {
            pieces: vec![id],
            point: Some("torso-front".to_owned()),
        })
        .unwrap();
    let piece = engine.piece(id).unwrap();
    let cloth = ClothPiece::placed(piece, &piece_mesh, 1).expect("placed");
    let placement = piece.placement().unwrap();
    let expected = placed_positions(
        &piece_mesh.positions,
        placement,
        placement.arrangement_point().unwrap(),
    );
    // The same positions as the 3D view's preview.
    assert_eq!(cloth.positions, expected);
    // Pinned at the two corners of the top edge (pattern y = −200), the highest vertices.
    assert_eq!(cloth.pins.len(), 2);
    let top = expected.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    for &pin in &cloth.pins {
        let pattern = piece_mesh.positions[pin as usize];
        assert!((pattern.y + 200.0).abs() < 1.0e-9 && (pattern.x.abs() - 150.0).abs() < 1.0e-9);
        assert!((expected[pin as usize].y - top).abs() < 1.0e-6);
    }

    // It hangs: the pins stay, the rest moves (curved around the body, it sags little: a few
    // centimetres where it flattens), comes to rest by the app's rule, and nothing is NaN.
    let setup = ClothSetup::build(&[cloth]);
    let first = setup.positions.clone();
    let mut solver = CpuSolver::new(setup, SimParams::default());
    for _ in 0..300 {
        solver.frame();
    }
    assert!(solver.x.iter().all(|x| x.is_finite()));
    let pinned = &solver.setup().pinned;
    let mut moved = 0.0f32;
    for (slot, x) in solver.x.iter().enumerate() {
        if pinned[slot] {
            assert_eq!(*x, first[slot]);
        } else {
            moved = moved.max(x.distance(first[slot]));
        }
    }
    assert!(moved > 0.01, "the piece moved {moved} m");
    assert!(
        is_calm(solver.rms_speed(), solver.max_speed()),
        "still moving after 5 s: {} m/s",
        solver.max_speed()
    );
}
