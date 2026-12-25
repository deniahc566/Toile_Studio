//! v2 ticket 27: interfacing. The cloth of an interfaced piece (or a strip along an edge of it)
//! bends less and is heavier; without it the system is bit for bit as before.

use glam::{DVec2, Vec3};
use toile_engine::geometry::Point;
use toile_engine::{Command, Engine, Weight};
use toile_mesher::{Mesh, MeshInput, mesh};
use toile_sim::lab::{piece, vertices};
use toile_sim::{ClothPiece, ClothSetup, CpuSolver, Fabric, SimParams};

/// A 120 × 60 mm piece, or with `weight` a strip of it, meshed at 10 mm.
fn engine(edge: Option<(usize, f64)>, weight: Option<Weight>) -> (Engine, Mesh) {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    let p = |x: f64, y: f64| Point::new(x, y);
    engine
        .apply(Command::AddPiece {
            points: vec![p(0.0, 0.0), p(120.0, 0.0), p(120.0, 60.0), p(0.0, 60.0)],
            name: "Piece".into(),
        })
        .unwrap();
    let id = engine.pieces().next().unwrap().id();
    if let Some((edge, width)) = edge {
        let segment = engine.piece(id).unwrap().outline()[edge].start;
        engine
            .apply(Command::SetEdgeInterfacing {
                segment,
                width,
                weight,
            })
            .unwrap();
    } else if weight.is_some() {
        engine
            .apply(Command::SetInterfacing {
                pieces: vec![id],
                weight,
            })
            .unwrap();
    }
    let mut input = MeshInput::from_piece(engine.piece(id).unwrap());
    input.edge_length = 10.0;
    let mesh = mesh(&input).unwrap();
    (engine, mesh)
}

/// The piece lying flat (its pattern's x and y along x and z), clamped at its left half.
fn level<'a>(engine: &Engine, mesh: &'a Mesh) -> ClothPiece<'a> {
    let positions = (mesh.positions.iter())
        .map(|p| Vec3::new(p.x as f32 * 1.0e-3, 1.0, p.y as f32 * 1.0e-3))
        .collect();
    let pins = vertices(mesh, |p| p.x <= 60.5);
    let mut cloth = piece(
        mesh,
        Fabric::COTTON,
        (DVec2::new(1.0, 0.0), DVec2::new(0.0, 1.0)),
        positions,
        pins,
    );
    cloth.interfacing = toile_sim::interfacing(engine.pieces().next().unwrap(), mesh);
    cloth
}

/// How far the free end hangs below the clamp after 4 s, m.
fn droop(engine: &Engine, mesh: &Mesh) -> f32 {
    let mut solver = CpuSolver::new(
        ClothSetup::build(&[level(engine, mesh)]),
        SimParams::default(),
    );
    for _ in 0..240 {
        solver.frame();
    }
    1.0 - solver.x.iter().map(|x| x.y).fold(f32::MAX, f32::min)
}

#[test]
fn a_piece_without_interfacing_is_the_system_it_was() {
    let (engine, mesh) = engine(None, None);
    let with = level(&engine, &mesh);
    assert!(with.interfacing.is_empty());
    let mut without = with.clone();
    without.interfacing = Vec::new();
    assert_eq!(ClothSetup::build(&[with]), ClothSetup::build(&[without]));
}

#[test]
fn an_interfaced_piece_hangs_less_and_weighs_more() {
    let (plain, mesh) = engine(None, None);
    let free = droop(&plain, &mesh);
    let mut before = free;
    for weight in Weight::ALL {
        let (engine, mesh) = engine(None, Some(weight));
        let now = droop(&engine, &mesh);
        println!(
            "{weight:?}: {:.1} mm (none {:.1} mm)",
            now * 1e3,
            free * 1e3
        );
        assert!(now < before, "{weight:?}: {now} against {before}");
        before = now;
        let mass =
            |e: &Engine| -> f32 { ClothSetup::build(&[level(e, &mesh)]).masses.iter().sum() };
        let added = (weight.added().density * 1.0e-3 * 0.12 * 0.06) as f32;
        assert!((mass(&engine) - mass(&plain) - added).abs() < 1.0e-6);
    }
    assert!(before < 0.5 * free);
}

#[test]
fn a_strip_stiffens_the_cloth_within_its_width() {
    // Along the left edge's neighbour: the top edge, 25 mm wide.
    let (engine, mesh) = engine(Some((0, 25.0)), Some(Weight::Firm));
    let interfacing = toile_sim::interfacing(engine.pieces().next().unwrap(), &mesh);
    assert_eq!(interfacing.len(), mesh.triangle_count());
    let mut area = 0.0;
    for (added, t) in interfacing.iter().zip(&mesh.triangles) {
        let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
        let ys = [a.y, b.y, c.y];
        let share = added.bend / Weight::Firm.added().bend;
        if ys.iter().all(|&y| y <= 25.0) {
            assert!((share - 1.0).abs() < 1.0e-9);
        }
        if ys.iter().all(|&y| y >= 25.0) {
            assert_eq!(share, 0.0);
        }
        area += share * ((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs() * 0.5;
    }
    // The stiffened area is the strip's, whatever the mesh.
    assert!((area / (120.0 * 25.0) - 1.0).abs() < 0.08, "{area}");
}

#[test]
fn a_strip_stops_where_its_edge_stops() {
    let (mut engine, _) = engine(None, None);
    let segment = engine.pieces().next().unwrap().outline()[0].start;
    engine
        .apply(Command::InsertPoint { segment, t: 0.5 })
        .unwrap();
    engine
        .apply(Command::SetEdgeInterfacing {
            segment,
            width: 30.0,
            weight: Some(Weight::Firm),
        })
        .unwrap();
    let mut input = MeshInput::from_piece(engine.pieces().next().unwrap());
    input.edge_length = 10.0;
    let mesh = mesh(&input).unwrap();
    let added = toile_sim::interfacing(engine.pieces().next().unwrap(), &mesh);
    // The strip is along the top edge's first half: x 0 to 60, y 0 to 30.
    for (triangle, added) in mesh.triangles.iter().zip(&added) {
        let points = triangle.map(|i| mesh.positions[i as usize]);
        if points.iter().all(|p| p.x >= 60.0) {
            assert_eq!(added.bend, 0.0, "{points:?}");
        }
    }
    assert!(added.iter().any(|a| a.bend > 0.0));
}
