//! The start of the app's cloth: a piece placed on the avatar (ticket 14) starts where the 3D view
//! shows it and hangs from its two top corners; a piece without a placement is not simulated.

use toile_avatar::Avatar;
use toile_engine::geometry::Point;
use toile_engine::{Command, Engine, placed_positions};
use toile_mesher::{MeshInput, mesh};
use toile_sim::{ClothPiece, ClothSetup, CpuSolver, SimParams, is_calm};

#[test]
fn a_placed_piece_starts_where_the_arrangement_put_it_and_hangs_from_its_top_corners() {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    let corners = [
        (-150.0, -200.0),
        (150.0, -200.0),
        (150.0, 200.0),
        (-150.0, 200.0),
    ];
    engine
        .apply(Command::AddPiece {
            points: corners.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            name: "Piece".into(),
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
    assert!(
        ClothPiece::placed(engine.piece(id).unwrap(), &piece_mesh, 1, Avatar::sample()).is_none()
    );

    engine
        .apply(Command::PlacePieces {
            pieces: vec![id],
            point: Some("torso-front".to_owned()),
        })
        .unwrap();
    let piece = engine.piece(id).unwrap();
    let cloth = ClothPiece::placed(piece, &piece_mesh, 1, Avatar::sample()).expect("placed");
    let placement = piece.placement().unwrap();
    let expected = placed_positions(
        &piece_mesh.positions,
        placement,
        placement.arrangement_point(Avatar::sample()).unwrap(),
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

#[test]
fn a_heavy_and_a_light_fabric_drape_differently_on_the_same_piece() {
    // Ticket 18: the same placed piece (300 × 400 mm, the app's default 20 mm mesh edge) in denim
    // (340 g/m², bending length 36 / 32 mm) and in silk satin (82 g/m², 15 mm), at rest.
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    let corners = [
        (-150.0, -200.0),
        (150.0, -200.0),
        (150.0, 200.0),
        (-150.0, 200.0),
    ];
    engine
        .apply(Command::AddPiece {
            points: corners.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            name: "Piece".into(),
        })
        .unwrap();
    let id = engine.pieces().next().unwrap().id();
    engine
        .apply(Command::PlacePieces {
            pieces: vec![id],
            point: Some("torso-front".to_owned()),
        })
        .unwrap();
    let piece = engine.piece(id).unwrap();
    let piece_mesh = mesh(&MeshInput::from_piece(piece)).unwrap();
    let rest = |key: &str| {
        let mut cloth = ClothPiece::placed(piece, &piece_mesh, 1, Avatar::sample()).unwrap();
        cloth.fabric = toile_sim::Fabric::preset(key).unwrap();
        let mut solver = CpuSolver::new(ClothSetup::build(&[cloth]), SimParams::INTERACTIVE);
        let mut frames = 0;
        while frames < 1800 {
            for _ in 0..30 {
                solver.frame();
            }
            frames += 30;
            if frames >= 600 && is_calm(solver.rms_speed(), solver.max_speed()) {
                break;
            }
        }
        (solver.x.clone(), frames)
    };
    let ((heavy, heavy_frames), (light, light_frames)) = std::thread::scope(|scope| {
        let heavy = scope.spawn(|| rest("denim"));
        let light = scope.spawn(|| rest("silk-satin"));
        (heavy.join().unwrap(), light.join().unwrap())
    });
    let distances: Vec<f32> = heavy
        .iter()
        .zip(&light)
        .map(|(a, b)| a.distance(*b))
        .collect();
    let max = distances.iter().copied().fold(0.0, f32::max);
    let mean = distances.iter().sum::<f32>() / distances.len() as f32;
    let lowest = |x: &[glam::Vec3]| x.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    println!(
        "denim ({heavy_frames} frames) against silk satin ({light_frames} frames), {} vertices: \
         mean distance {:.1} mm, max {:.1} mm; lowest point {:.3} m and {:.3} m",
        distances.len(),
        mean * 1.0e3,
        max * 1.0e3,
        lowest(&heavy),
        lowest(&light),
    );
    assert!(heavy.iter().chain(&light).all(|x| x.is_finite()));
    // Hanging from its two top corners (no body yet, ticket 15), the piece's weight sets most of
    // its shape: the two differ by 26 mm at most, 3 mm on average (the browser test checks the
    // same on the GPU).
    assert!(max > 0.015, "the drapes differ by {max} m at most");
}
