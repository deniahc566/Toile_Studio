//! Ticket 16: the meshes of the two sides of a seam have matching vertices: the same number along
//! each side, spread by the fraction of its length, whatever the lengths and the mesh edge
//! lengths of the two pieces. While the pattern is edited (ticket 19) a seam keeps its count.
//! Ticket 36: a side on the mirrored half of a folded piece, and the mirror of a seam between two
//! folded pieces, match too.

use toile_engine::geometry::Point;
use toile_engine::sample::{SampleNames, sample};
use toile_engine::{Command, EdgeSpan, Engine, PieceId, PointId, Seam};
use toile_mesher::{
    Mesh, SeamCounts, edge_segments, mesh, mesh_inputs, mesh_inputs_keeping, side_vertices,
};

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn add_piece(engine: &mut Engine, points: &[(f64, f64)]) -> (PieceId, Vec<PointId>) {
    engine
        .apply(Command::AddPiece {
            points: points.iter().map(|&(x, y)| p(x, y)).collect(),
            name: "Piece".into(),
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

/// The pattern positions of the mesh vertices of a seam side, from its start to its end (on the
/// mirrored half: from the image of `from` to the image of `to`).
fn side(engine: &Engine, meshes: &[(PieceId, Mesh)], span: &EdgeSpan) -> Vec<Point> {
    let piece = engine.piece(span.piece).unwrap();
    let mesh = &meshes.iter().find(|(id, _)| *id == span.piece).unwrap().1;
    side_vertices(
        &piece.geometry(),
        mesh,
        span,
        &piece.sewn_edge(span).unwrap(),
    )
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
    engine
        .load(
            &sample(
                "bodice",
                &SampleNames::new("Sample bodice", "Front", "Back"),
            )
            .unwrap(),
        )
        .unwrap();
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
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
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
            a: EdgeSpan::new(a, pa[0], pa[1]),
            b: EdgeSpan::new(b, pb[0], pb[2]),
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
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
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
    let span = |piece, points: &[PointId], from: usize, to: usize| {
        EdgeSpan::new(piece, points[from], points[to])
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
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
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
            a: EdgeSpan::new(front, pf[2], pf[3]),
            b: EdgeSpan::new(back, pk[1], pk[2]),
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
fn sides_on_the_mirrored_half_match_and_the_mirror_of_a_seam_matches_too() {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    // Two halves folded on x = 0 (the last segment of each, from the bottom left to the top
    // left): a front with a two-segment right side, and a back. A plain piece.
    let (front, pf) = add_piece(
        &mut engine,
        &[
            (0.0, 0.0),
            (150.0, 0.0),
            (160.0, 120.0),
            (170.0, 400.0),
            (0.0, 400.0),
        ],
    );
    engine.apply(Command::SetFold { segment: pf[4] }).unwrap();
    let (back, pb) = add_piece(
        &mut engine,
        &[(300.0, 0.0), (450.0, 0.0), (460.0, 400.0), (300.0, 400.0)],
    );
    engine.apply(Command::SetFold { segment: pb[3] }).unwrap();
    let (plain, pk) = add_piece(
        &mut engine,
        &[(700.0, 0.0), (800.0, 0.0), (800.0, 150.0), (700.0, 150.0)],
    );
    engine
        .apply(Command::SetMeshEdgeLength {
            pieces: vec![back],
            length: 12.0,
        })
        .unwrap();
    // The front's right side (drawn, two segments) with the back's left side (mirrored), and the
    // back's mirrored top with the plain piece's top.
    for (a, b) in [
        (
            EdgeSpan::new(front, pf[1], pf[3]),
            EdgeSpan::new(back, pb[1], pb[2]).mirror(),
        ),
        (
            EdgeSpan::new(back, pb[0], pb[1]).mirror(),
            EdgeSpan::new(plain, pk[0], pk[1]),
        ),
    ] {
        engine.apply(Command::AddSeam { a, b }).unwrap();
    }
    let meshes = meshes(&engine);
    let mirrors = engine.mirror_seams();
    assert_eq!(mirrors.len(), 1);
    for seam in engine.seams().iter().chain(&mirrors) {
        check_matching(&engine, &meshes, seam, 1.0 / 30.0);
    }
    // A mirrored side runs from the image of `from` to the image of `to` (the back's fold is on
    // x = 300).
    let back_side = side(&engine, &meshes, &engine.seams()[0].b);
    assert_eq!(back_side[0], p(150.0, 0.0));
    assert_eq!(*back_side.last().unwrap(), p(140.0, 400.0));
    let top = side(&engine, &meshes, &engine.seams()[1].a);
    assert_eq!(
        (top[0], *top.last().unwrap()),
        (p(300.0, 0.0), p(150.0, 0.0))
    );
    // Every segment of the folded pieces has the count of its image: the meshes stay symmetric.
    for (piece, mesh) in [(front, &meshes[0].1), (back, &meshes[1].1)] {
        let geometry = engine.piece(piece).unwrap().geometry();
        for (k, segment) in geometry.segments.iter().enumerate() {
            let image = geometry
                .segments
                .iter()
                .position(|s| s.segment == segment.segment && s.mirrored != segment.mirrored);
            if let Some(image) = image {
                assert_eq!(
                    mesh.segment_vertices(k).len(),
                    mesh.segment_vertices(image).len()
                );
            }
        }
    }
    // The images of a span's segments follow each other in outline order, the other way.
    let piece = engine.piece(front).unwrap();
    let geometry = piece.geometry();
    let segments = |span: EdgeSpan| {
        edge_segments(&geometry, &span, &piece.sewn_edge(&span).unwrap())
            .unwrap()
            .concat()
    };
    let drawn = segments(EdgeSpan::new(front, pf[1], pf[3]));
    let images = segments(EdgeSpan::new(front, pf[1], pf[3]).mirror());
    assert_eq!(drawn.len(), 2);
    assert_eq!(images.len(), 2);
    assert!(drawn[1] == drawn[0] + 1 && images[1] == images[0] + 1);
    assert!(geometry.segments[images[0]].mirrored);
    assert_eq!(geometry.segments[images[0]].segment, pf[2]);
}

#[test]
fn while_the_pattern_is_edited_a_seam_keeps_its_count_so_only_the_edited_piece_is_meshed_again() {
    // Ticket 19. The sample's front hem corner on the body's left (point 3) 10 mm down: its side
    // seam is 270 mm instead of 260 mm, so a fresh mesh would give that seam 14 edges instead of
    // 13, and mesh the back again too.
    let mut engine = Engine::new();
    engine
        .load(
            &sample(
                "bodice",
                &SampleNames::new("Sample bodice", "Front", "Back"),
            )
            .unwrap(),
        )
        .unwrap();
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

/// v2 ticket 26: a side on an inner line is meshed as the side sewn to it, vertex for vertex.
#[test]
fn a_side_on_an_inner_line_matches_the_edges_sewn_to_it() {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    let (host, _) = add_piece(
        &mut engine,
        &[(0.0, 0.0), (300.0, 0.0), (300.0, 400.0), (0.0, 400.0)],
    );
    let u = [
        p(53.0, 71.0),
        p(53.0, 193.0),
        p(187.0, 193.0),
        p(187.0, 71.0),
    ];
    engine
        .apply(Command::AddInternalLine {
            piece: host,
            points: u.to_vec(),
        })
        .unwrap();
    let line = engine.piece(host).unwrap().internal_lines()[0]
        .points()
        .to_vec();
    let (pocket, at) = add_piece(
        &mut engine,
        &[(400.0, 0.0), (534.0, 0.0), (534.0, 122.0), (400.0, 122.0)],
    );
    // A finer mesh on the pocket: the seam takes its count.
    engine
        .apply(Command::SetMeshEdgeLength {
            pieces: vec![pocket],
            length: 13.0,
        })
        .unwrap();
    engine
        .apply(Command::AddSeam {
            a: EdgeSpan::new(pocket, at[1], at[0]),
            b: EdgeSpan::new(host, line[0], line[3]),
        })
        .unwrap();
    let meshes = meshes(&engine);
    let seam = engine.seams()[0].clone();
    check_matching(&engine, &meshes, &seam, 1e-6);
    let on_line = side(&engine, &meshes, &seam.b);
    assert_eq!(on_line.first(), Some(&u[0]));
    assert_eq!(on_line.last(), Some(&u[3]));
    // 390 mm at the pocket's 13 mm, not at the host's 20 mm.
    assert!(on_line.len() >= 28, "{}", on_line.len());
    // The vertices lie on the line of the host, corners kept.
    assert!(on_line.contains(&u[1]) && on_line.contains(&u[2]));
}

/// v2 ticket 26: a piece sewn onto an inner line of another one, sewn to it: the places of the
/// line's side on the mesh.
fn sewn_line(lines: &[&[(f64, f64)]], sewn: usize) -> Vec<Point> {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    let (host, _) = add_piece(
        &mut engine,
        &[(0.0, 0.0), (200.0, 0.0), (200.0, 300.0), (0.0, 300.0)],
    );
    for line in lines {
        engine
            .apply(Command::AddInternalLine {
                piece: host,
                points: line.iter().map(|&(x, y)| p(x, y)).collect(),
            })
            .unwrap();
    }
    let line = engine.piece(host).unwrap().internal_lines()[sewn]
        .points()
        .to_vec();
    let (strip, at) = add_piece(
        &mut engine,
        &[(400.0, 0.0), (500.0, 0.0), (500.0, 20.0), (400.0, 20.0)],
    );
    engine
        .apply(Command::AddSeam {
            a: EdgeSpan::new(strip, at[0], at[1]),
            b: EdgeSpan::new(host, line[0], line[line.len() - 1]),
        })
        .unwrap();
    let meshes = meshes(&engine);
    side(&engine, &meshes, &engine.seams()[0].b)
}

#[test]
fn of_two_lines_from_one_point_the_sewn_one_is_meshed_and_sewn() {
    let side = sewn_line(
        &[
            &[(50.0, 100.0), (150.0, 100.0)],
            &[(50.0, 100.0), (50.0, 200.0)],
        ],
        1,
    );
    assert!(side.iter().all(|q| (q.x - 50.0).abs() < 1e-6), "{side:?}");
}

/// The mesher joins the end of a line that comes near the outline to a vertex there: the seam is
/// still sewn.
#[test]
fn a_sewn_line_that_ends_near_the_outline_is_sewn() {
    let side = sewn_line(&[&[(2.0, 100.0), (102.0, 100.0)]], 0);
    assert!(side.len() > 3);
    assert!(side[0].distance(p(2.0, 100.0)) < 5.0, "{:?}", side[0]);
}
