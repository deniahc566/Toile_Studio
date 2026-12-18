//! Ticket 47: the mesh of a piece with darts and pleats. A dart's two legs get the same number of
//! edges (the simulation sews them vertex to vertex), a pleat's fold lines are edges of the mesh,
//! and a seam over a dart skips its legs (its side is in two runs).

use toile_engine::geometry::Point;
use toile_engine::sample::{SampleNames, sample};
use toile_engine::{Command, EdgeSpan, Engine, PieceId, PleatKind, PointId, SeamOrigin, SewnSeam};
use toile_mesher::{Mesh, mesh, mesh_inputs, side_runs, side_vertices};

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn engine() -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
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

/// The seams of the darts and pleats (`Engine::sewn_seams`).
fn run_seams(engine: &Engine) -> Vec<SewnSeam> {
    engine
        .sewn_seams()
        .into_iter()
        .filter(SewnSeam::is_run)
        .collect()
}

/// The seams of the project (`Engine::sewn_seams`).
fn project_seams(engine: &Engine) -> Vec<SewnSeam> {
    engine
        .sewn_seams()
        .into_iter()
        .filter(|seam| matches!(seam.origin, SeamOrigin::Project(_)))
        .collect()
}

fn meshes(engine: &Engine) -> Vec<(PieceId, Mesh)> {
    mesh_inputs(engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect()
}

fn mesh_of(meshes: &[(PieceId, Mesh)], piece: PieceId) -> &Mesh {
    &meshes.iter().find(|(id, _)| *id == piece).unwrap().1
}

/// The pattern positions of the vertices of what `seam` sews on its side `span`, from its start to
/// its end.
fn side(
    engine: &Engine,
    meshes: &[(PieceId, Mesh)],
    seam: &SewnSeam,
    span: &EdgeSpan,
) -> Vec<Point> {
    let piece = engine.piece(span.piece).unwrap();
    let mesh = mesh_of(meshes, span.piece);
    let edge = seam.edge(piece, span, &piece.taken_in()).unwrap();
    side_vertices(&piece.geometry(), mesh, span, &edge)
        .unwrap()
        .iter()
        .map(|&v| mesh.positions[v as usize])
        .collect()
}

/// The two sides of a seam of a dart or a pleat: as many vertices, side B in its sewing direction
/// (against its outline order), the k-th vertices at the same distance from their sides' starts.
fn check_folded(engine: &Engine, meshes: &[(PieceId, Mesh)], seam: &SewnSeam) {
    let a = side(engine, meshes, seam, &seam.a);
    let mut b = side(engine, meshes, seam, &seam.b);
    b.reverse();
    assert_eq!(a.len(), b.len());
    let (a0, b0) = (a[0], b[0]);
    for (x, y) in a.iter().zip(&b) {
        let (da, db) = (x.distance(a0), y.distance(b0));
        assert!((da - db).abs() < 1e-6, "{da} vs {db}");
    }
}

#[test]
fn the_darted_bodice_has_matching_dart_legs_and_seams() {
    let mut engine = Engine::new();
    engine
        .load(
            &sample(
                "darted-bodice",
                &SampleNames::new("Sample bodice with darts", "Front", "Back"),
            )
            .unwrap(),
        )
        .unwrap();
    let meshes = meshes(&engine);
    let darts = run_seams(&engine);
    assert_eq!(darts.len(), 4);
    for seam in &darts {
        check_folded(&engine, &meshes, seam);
        // The legs start apart (the width of the dart) and end at the apex: one vertex.
        let a = side(&engine, &meshes, seam, &seam.a);
        let b = side(&engine, &meshes, seam, &seam.b);
        assert!((a[0].distance(*b.last().unwrap()) - 24.0).abs() < 1e-6);
        assert_eq!(a.last(), b.first(), "the apex");
        // At about the edge length: 150 mm legs at 20 mm.
        assert!((8..=10).contains(&a.len()), "{}", a.len());
    }
    // The four seams of the bodice still match vertex to vertex.
    for seam in &project_seams(&engine) {
        let a = side(&engine, &meshes, seam, &seam.a);
        let b = side(&engine, &meshes, seam, &seam.b);
        assert_eq!(a.len(), b.len(), "{:?}", seam.origin);
    }
}

#[test]
fn the_fold_lines_of_a_pleat_are_edges_of_the_mesh() {
    let mut engine = engine();
    let (id, points) = add_piece(
        &mut engine,
        &[(0.0, 0.0), (300.0, 0.0), (300.0, 200.0), (0.0, 200.0)],
    );
    engine
        .apply(Command::AddPleat {
            segment: points[0],
            position: 150.0,
            kind: PleatKind::Box,
            depth: 20.0,
            length: 120.0,
            reverse: false,
        })
        .unwrap();
    let meshes = meshes(&engine);
    let mesh = mesh_of(&meshes, id);
    // Six fold lines, each a chain of mesh vertices from the top down 120 mm.
    assert_eq!(mesh.constraints.len(), 6);
    for chain in &mesh.constraints {
        let ends = [chain[0], *chain.last().unwrap()].map(|v| mesh.positions[v as usize]);
        assert!(ends[0].y.abs() < 1e-9, "{ends:?}");
        assert!((ends[1].y - 120.0).abs() < 1e-9, "{ends:?}");
        assert!(chain.len() >= 6, "{}", chain.len());
        assert!(
            chain
                .iter()
                .all(|&v| (mesh.positions[v as usize].x - ends[0].x).abs() < 1e-9)
        );
    }
    // The top is sewn folded: four seams, each of two equal sides.
    let seams = run_seams(&engine);
    assert_eq!(seams.len(), 4);
    for seam in &seams {
        check_folded(&engine, &meshes, seam);
    }
}

#[test]
fn a_seam_over_a_dart_skips_its_legs() {
    let mut engine = engine();
    // A 300 mm hem with a 20 mm dart, sewn to the 280 mm top of a band.
    let (a, pa) = add_piece(
        &mut engine,
        &[(0.0, 0.0), (300.0, 0.0), (300.0, 200.0), (0.0, 200.0)],
    );
    let (b, pb) = add_piece(
        &mut engine,
        &[
            (400.0, 300.0),
            (680.0, 300.0),
            (680.0, 350.0),
            (400.0, 350.0),
        ],
    );
    engine
        .apply(Command::AddDart {
            segment: pa[2],
            position: 150.0,
            width: 20.0,
            length: 80.0,
            angle: 0.0,
        })
        .unwrap();
    engine
        .apply(Command::AddSeam {
            a: EdgeSpan::new(a, pa[2], pa[3]),
            b: EdgeSpan::new(b, pb[0], pb[1]),
        })
        .unwrap();
    let meshes = meshes(&engine);
    let piece = engine.piece(a).unwrap();
    let seam = &project_seams(&engine)[0];
    let edge = piece.sewn_edge(&seam.a).unwrap();
    let runs = side_runs(&piece.geometry(), mesh_of(&meshes, a), &seam.a, &edge).unwrap();
    assert_eq!(runs.len(), 2, "the hem on each side of the dart");
    let mesh = mesh_of(&meshes, a);
    let at = |v: u32| mesh.positions[v as usize];
    assert!(at(*runs[0].last().unwrap()).distance(p(160.0, 200.0)) < 1e-9);
    assert!(at(runs[1][0]).distance(p(140.0, 200.0)) < 1e-9);
    // The hem's edges, without the legs, are as many as the band's.
    let edges_a: usize = runs.iter().map(|run| run.len() - 1).sum();
    let band = side(&engine, &meshes, seam, &seam.b);
    assert_eq!(edges_a, band.len() - 1);
}
