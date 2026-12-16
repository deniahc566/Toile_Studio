//! Ticket 16: the meshes of the two sides of a seam have matching vertices: the same number along
//! each side, spread by the fraction of its length, whatever the lengths and the mesh edge
//! lengths of the two pieces. While the pattern is edited (ticket 19) a seam keeps its count.

use toile_engine::geometry::Point;
use toile_engine::sample::sample;
use toile_engine::{Command, EdgeSpan, Engine, PieceId, PointId, Seam};
use toile_mesher::{
    Mesh, SeamCounts, mesh, mesh_inputs, mesh_inputs_keeping, span_segments, span_vertices,
};

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn add_piece(engine: &mut Engine, points: &[(f64, f64)]) -> (PieceId, Vec<PointId>) {
    engine
        .apply(Command::AddPiece {
            points: points.iter().map(|&(x, y)| p(x, y)).collect(),
        })
        .unwrap();
    let piece = engine.pieces().last().unwrap();
    (
        piece.id(),
        piece.outline().iter().map(|s| s.start).collect(),
    )
}

/// Every piece's mesh, from `mesh_inputs` (with the seams' edge counts).
fn meshes(engine: &Engine) -> Vec<(PieceId, Mesh)> {
    mesh_inputs(engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect()
}

/// The mesh vertices of a seam side, in outline order, and their pattern positions.
fn side(engine: &Engine, meshes: &[(PieceId, Mesh)], span: &EdgeSpan) -> Vec<Point> {
    let piece = engine.piece(span.piece).unwrap();
    let segments = span_segments(piece, &piece.geometry(), span).unwrap();
    let mesh = &meshes.iter().find(|(id, _)| *id == span.piece).unwrap().1;
    span_vertices(mesh, &segments)
        .unwrap()
        .iter()
        .map(|&v| mesh.positions[v as usize])
        .collect()
}

/// The fraction of the side's length at each vertex (along the vertices).
fn fractions(points: &[Point]) -> Vec<f64> {
    let mut along = vec![0.0];
    for pair in points.windows(2) {
        along.push(along.last().unwrap() + (pair[1].x - pair[0].x).hypot(pair[1].y - pair[0].y));
    }
    let total = *along.last().unwrap();
    along.iter().map(|s| s / total).collect()
}

/// Both sides of `seam` have the same number of vertices; side B in its sewing direction; the
/// k-th vertices are at fractions of their sides' lengths that differ by at most `tolerance`.
fn check_matching(engine: &Engine, meshes: &[(PieceId, Mesh)], seam: &Seam, tolerance: f64) {
    let a = side(engine, meshes, &seam.a);
    let mut b = side(engine, meshes, &seam.b);
    if !seam.reversed {
        b.reverse();
    }
    assert_eq!(a.len(), b.len(), "seam {}", seam.tag());
    for (fa, fb) in fractions(&a).iter().zip(fractions(&b)) {
        assert!(
            (fa - fb).abs() <= tolerance,
            "seam {}: {fa} vs {fb}",
            seam.tag()
        );
    }
}

#[test]
fn the_sample_bodice_has_matching_vertices_on_its_four_seams() {
    let mut engine = Engine::new();
    engine.load(&sample("bodice").unwrap()).unwrap();
    let meshes = meshes(&engine);
    assert_eq!(engine.seams().len(), 4);
    for seam in engine.seams() {
        // One segment on each side: equal steps, the same fractions.
        check_matching(&engine, &meshes, seam, 1e-6);
    }
}

#[test]
fn sides_of_different_lengths_and_edge_lengths_get_the_same_count() {
    let mut engine = Engine::new();
    engine.apply(Command::NewProject).unwrap();
    // A: 300 mm edge at 20 mm; B: 330 mm edge made of two segments, at 12 mm.
    let (a, pa) = add_piece(
        &mut engine,
        &[(0.0, 0.0), (300.0, 0.0), (300.0, 200.0), (0.0, 200.0)],
    );
    let (b, pb) = add_piece(
        &mut engine,
        &[
            (400.0, 0.0),
            (500.0, 0.0),
            (730.0, 0.0),
            (730.0, 200.0),
            (400.0, 200.0),
        ],
    );
    engine
        .apply(Command::SetMeshEdgeLength {
            pieces: vec![b],
            length: 12.0,
        })
        .unwrap();
    // A's top edge with B's top edge (two segments).
    engine
        .apply(Command::AddSeam {
            a: EdgeSpan {
                piece: a,
                from: pa[0],
                to: pa[1],
            },
            b: EdgeSpan {
                piece: b,
                from: pb[0],
                to: pb[2],
            },
        })
        .unwrap();
    let meshes = meshes(&engine);
    let seam = &engine.seams()[0];
    // The side that needs more edges decides: B's 100 / 12 ≈ 8 and 230 / 12 ≈ 19, 27 edges on
    // both sides (A alone would have 15).
    let count = side(&engine, &meshes, &seam.a).len();
    assert_eq!(count, 28);
    // B's two segments share them by length (8 and 19): the fractions differ by under one
    // edge's share at the corner.
    check_matching(&engine, &meshes, seam, 1.0 / 27.0);
    // A's top edge got 27 edges, its other edges the automatic count.
    let a_mesh = &meshes[0].1;
    assert_eq!(a_mesh.segment_vertices(0).len(), 28);
    assert_eq!(a_mesh.segment_vertices(1).len(), 11);
}

#[test]
fn a_segment_in_two_seams_keeps_the_first_count() {
    let mut engine = Engine::new();
    engine.apply(Command::NewProject).unwrap();
    let square = [(0.0, 0.0), (200.0, 0.0), (200.0, 200.0), (0.0, 200.0)];
    let (a, pa) = add_piece(&mut engine, &square);
    let (b, pb) = add_piece(&mut engine, &square.map(|(x, y)| (x + 300.0, y)));
    let (c, pc) = add_piece(&mut engine, &square.map(|(x, y)| (x + 600.0, y)));
    engine
        .apply(Command::SetMeshEdgeLength {
            pieces: vec![c],
            length: 10.0,
        })
        .unwrap();
    let span = |piece, points: &[PointId], from: usize, to: usize| EdgeSpan {
        piece,
        from: points[from],
        to: points[to],
    };
    // A's top with B's top, then A's top again with C's top and right edges (M:N).
    for (x, y) in [
        (span(a, &pa, 0, 1), span(b, &pb, 0, 1)),
        (span(a, &pa, 0, 1), span(c, &pc, 0, 2)),
    ] {
        engine.apply(Command::AddSeam { a: x, b: y }).unwrap();
    }
    let meshes = meshes(&engine);
    for seam in engine.seams() {
        check_matching(&engine, &meshes, seam, 0.051);
    }
    // The first seam fixed A's top at 10 edges (20 mm); C's two edges share them.
    assert_eq!(meshes[0].1.segment_vertices(0).len(), 11);
    assert_eq!(meshes[2].1.segment_vertices(0).len(), 6);
    assert_eq!(meshes[2].1.segment_vertices(1).len(), 6);
}

#[test]
fn a_folded_piece_sews_its_real_half_and_keeps_its_mesh_symmetric() {
    let mut engine = Engine::new();
    engine.apply(Command::NewProject).unwrap();
    // A half front, fold line x = 0 (the last segment), and a back without a fold.
    let (front, pf) = add_piece(
        &mut engine,
        &[
            (0.0, 0.0),
            (70.0, -10.0),
            (150.0, 10.0),
            (170.0, 400.0),
            (0.0, 400.0),
        ],
    );
    engine.apply(Command::SetFold { segment: pf[4] }).unwrap();
    let (back, pk) = add_piece(
        &mut engine,
        &[(300.0, 10.0), (450.0, 10.0), (450.0, 400.0), (300.0, 400.0)],
    );
    engine
        .apply(Command::SetMeshEdgeLength {
            pieces: vec![back],
            length: 15.0,
        })
        .unwrap();
    // The front's side (170, 400 mm away from the shoulder) with the back's right edge.
    engine
        .apply(Command::AddSeam {
            a: EdgeSpan {
                piece: front,
                from: pf[2],
                to: pf[3],
            },
            b: EdgeSpan {
                piece: back,
                from: pk[1],
                to: pk[2],
            },
        })
        .unwrap();
    let meshes = meshes(&engine);
    check_matching(&engine, &meshes, &engine.seams()[0], 1e-6);
    // The real side segment and its mirror image have the same count.
    let piece = engine.piece(front).unwrap();
    let geometry = piece.geometry();
    let side = geometry
        .segments
        .iter()
        .position(|s| !s.mirrored && s.segment == pf[2])
        .unwrap();
    let image = geometry
        .segments
        .iter()
        .position(|s| s.mirrored && s.segment == pf[2])
        .unwrap();
    let front_mesh = &meshes[0].1;
    let count = front_mesh.segment_vertices(side).len();
    assert_eq!(count, front_mesh.segment_vertices(image).len());
    // 390 mm at 15 mm (the back's finer edge length): 26 edges.
    assert_eq!(count, 27);
}

#[test]
fn while_the_pattern_is_edited_a_seam_keeps_its_count_so_only_the_edited_piece_is_meshed_again() {
    // Ticket 19. The sample's front hem corner on the body's left (point 3) 10 mm down: its side
    // seam is 270 mm instead of 260 mm, so a fresh mesh would give that seam 14 edges instead of
    // 13, and mesh the back again too.
    let mut engine = Engine::new();
    engine.load(&sample("bodice").unwrap()).unwrap();
    let mut kept = SeamCounts::new();
    let first = mesh_inputs_keeping(&engine, &mut kept);
    assert_eq!(first, mesh_inputs(&engine));
    assert_eq!(kept.len(), 4);
    let front = engine.pieces().next().unwrap();
    let (front_id, corner) = (front.id(), front.outline()[3].start);
    let move_corner = |engine: &mut Engine, y: f64| {
        engine
            .apply(Command::SetPointPosition {
                point: corner,
                position: p(260.0, y),
            })
            .unwrap();
    };
    let key = |inputs: &[(PieceId, toile_mesher::MeshInput)], piece: PieceId| {
        inputs.iter().find(|(id, _)| *id == piece).unwrap().1.key()
    };
    let back_id = engine.pieces().nth(1).unwrap().id();

    move_corner(&mut engine, 550.0);
    let fresh = mesh_inputs(&engine);
    assert_ne!(
        key(&fresh, back_id),
        key(&first, back_id),
        "a fresh mesh changes the back"
    );
    let edited = mesh_inputs_keeping(&engine, &mut kept);
    assert_eq!(
        key(&edited, back_id),
        key(&first, back_id),
        "the back keeps its mesh"
    );
    assert_ne!(key(&edited, front_id), key(&first, front_id));
    // The two sides still match.
    let meshes: Vec<(PieceId, Mesh)> = edited
        .iter()
        .map(|(id, input)| (*id, mesh(input).unwrap()))
        .collect();
    for seam in engine.seams() {
        check_matching(&engine, &meshes, seam, 0.04);
    }

    // Far beyond (100 mm longer: 18 edges fresh, 13 is less than 1 / 1.25 of it): the seam gets a
    // fresh count, both pieces are meshed again.
    move_corner(&mut engine, 640.0);
    let far = mesh_inputs_keeping(&engine, &mut kept);
    assert_eq!(far, mesh_inputs(&engine));
    assert_ne!(key(&far, back_id), key(&first, back_id));
}
