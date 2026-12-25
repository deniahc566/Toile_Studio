//! v2 ticket 29: the shift dress drapes the same after its bust dart moved to the shoulder, and
//! after its darts became a princess seam (the same garment, cut another way), with every seam
//! closed; after slash and spread its skirt hangs with more flare. Each garment settles on the
//! body of its size with the CPU solver.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::settle;
use glam::Vec3;
use toile_avatar::Avatar;
use toile_engine::{Command, DesignNames, DesignSize, Engine};
use toile_mesher::{mesh, mesh_inputs};
use toile_sim::sew::seam_gaps;
use toile_sim::{
    Body, ClothPiece, ClothSetup, CpuSolver, Fabric, SimParams, cloth_seams, unpin_sewn,
};

fn shift_dress() -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: "shift-dress".into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "M".into(),
            },
            options: BTreeMap::new(),
            names: DesignNames {
                design: "Design".into(),
                fabric: "Fabric".into(),
                pieces: BTreeMap::new(),
            },
        })
        .unwrap();
    engine
}

/// The garment at rest and its widest seam gap, mm.
fn drape(engine: &Engine, label: &str) -> (CpuSolver, f32) {
    let avatar = Avatar::new(engine.mannequin());
    let meshes: Vec<_> = mesh_inputs(engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect();
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|(id, mesh)| {
            let piece = ClothPiece::placed_in(engine, *id, mesh, 1, &avatar)?;
            Some(ClothPiece {
                fabric: Fabric::preset("cotton-interlock")?,
                ..piece
            })
        })
        .collect();
    assert_eq!(pieces.len(), meshes.len(), "{label}: every piece is placed");
    let seams = cloth_seams(engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    let setup = ClothSetup::sewn(&pieces, &seams)
        .with_held(|piece| engine.worn(piece).is_some())
        .with_body(Arc::new(Body::of_shape(avatar.shape())));
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let rest = settle(&mut solver, 3000);
    let widest = seam_gaps(solver.setup(), &solver.x).fold(0.0f32, f32::max) * 1e3;
    println!(
        "{label}: {} vertices, rest at {rest:?}, widest seam gap {widest:.2} mm",
        solver.x.len()
    );
    assert!(rest.is_some(), "{label}: not at rest");
    (solver, widest)
}

fn to_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> f32 {
    let n = (b - a).cross(c - a).normalize_or_zero();
    let q = p - n * (p - a).dot(n);
    let inside = [(a, b), (b, c), (c, a)]
        .iter()
        .all(|&(s, e)| (e - s).cross(q - s).dot(n) >= 0.0);
    if inside {
        return p.distance(q);
    }
    [(a, b), (b, c), (c, a)]
        .iter()
        .map(|&(s, e)| {
            let t = ((p - s).dot(e - s) / (e - s).length_squared()).clamp(0.0, 1.0);
            p.distance(s.lerp(e, t))
        })
        .fold(f32::MAX, f32::min)
}

/// How far the cloth of `now` is from the surface of `before`: mean, 95 % and largest, mm.
fn apart(before: &CpuSolver, now: &CpuSolver, label: &str) -> (f32, f32, f32) {
    let triangles: Vec<[Vec3; 3]> = before
        .setup()
        .triangles
        .iter()
        .map(|t| [0, 1, 2].map(|k| before.x[t.v[k] as usize]))
        .collect();
    let mut d: Vec<f32> = now
        .x
        .iter()
        .map(|&p| {
            (triangles.iter())
                // A far triangle is not the nearest.
                .filter(|t| t[0].distance_squared(p) < 0.04)
                .map(|&[a, b, c]| to_triangle(p, a, b, c))
                .fold(0.2, f32::min)
                * 1e3
        })
        .collect();
    d.sort_by(f32::total_cmp);
    let out = (
        d.iter().sum::<f32>() / d.len() as f32,
        d[d.len() * 95 / 100],
        d[d.len() - 1],
    );
    println!(
        "{label}: the drape differs by {:.1} mm (mean), 95 % under {:.1} mm, at most {:.1} mm",
        out.0, out.1, out.2
    );
    out
}

fn piece(engine: &Engine, name: &str) -> toile_engine::Piece {
    engine.pieces().find(|p| p.name() == name).unwrap().clone()
}

/// The middle of the front's shoulder, as the distance along its outline.
fn shoulder(engine: &Engine) -> (toile_engine::PieceId, f64) {
    let front = piece(engine, "front");
    let [n, s] = [0, 1].map(|i| front.point(front.outline()[i].start).unwrap());
    (front.id(), front.outline_distance(n.lerp(s, 0.5)))
}

#[test]
fn the_shift_dress_drapes_the_same_with_its_bust_dart_at_the_shoulder() {
    let before = shift_dress();
    let mut after = shift_dress();
    let (id, at) = shoulder(&after);
    let bust = piece(&after, "front").darts()[0].id();
    after
        .apply(Command::MoveDart {
            piece: id,
            dart: bust,
            at,
            share: 1.0,
        })
        .unwrap();
    let (first, _) = drape(&before, "shift dress");
    let (second, gap) = drape(&after, "dart at the shoulder");
    assert!(gap < 1.5, "{gap}");
    let (mean, p95, _) = apart(&first, &second, "dart at the shoulder");
    assert!(mean < 6.0 && p95 < 20.0);
}

#[test]
fn the_shift_dress_drapes_the_same_with_a_princess_seam() {
    let before = shift_dress();
    let mut after = shift_dress();
    let (id, at) = shoulder(&after);
    after
        .apply(Command::PrincessSeam {
            piece: id,
            at,
            side_name: None,
        })
        .unwrap();
    let (first, _) = drape(&before, "shift dress");
    let (second, gap) = drape(&after, "princess seam");
    assert!(gap < 1.5, "{gap}");
    let (mean, p95, _) = apart(&first, &second, "princess seam");
    assert!(mean < 8.0 && p95 < 25.0);
}

/// The width of the lowest part of the garment, from side to side and from front to back, m.
fn hem(solver: &CpuSolver) -> (f32, f32) {
    let low = solver.x.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let hem: Vec<Vec3> = (solver.x.iter())
        .filter(|p| p.y < low + 0.03)
        .copied()
        .collect();
    let span = |f: fn(&Vec3) -> f32| {
        hem.iter().map(f).fold(f32::MIN, f32::max) - hem.iter().map(f).fold(f32::MAX, f32::min)
    };
    (span(|p| p.x), span(|p| p.z))
}

#[test]
fn slashes_in_the_skirt_of_the_shift_dress_make_it_hang_with_more_flare() {
    let before = shift_dress();
    let mut after = shift_dress();
    for name in ["skirtFront", "skirtBack"] {
        let id = piece(&after, name).id();
        after
            .apply(Command::SlashSpread {
                piece: id,
                lines: Vec::new(),
                count: 3,
                across: false,
                flip: false,
                amounts: vec![8.0],
                parallel: false,
                smooth: true,
            })
            .unwrap();
        println!("{name}: smoothing moved {:.1} mm", after.smoothed_move());
    }
    let (first, _) = drape(&before, "shift dress");
    let (second, gap) = drape(&after, "flared skirt");
    assert!(gap < 1.5, "{gap}");
    let (a, b) = (hem(&first), hem(&second));
    println!(
        "hem: {:.0} x {:.0} mm, flared {:.0} x {:.0} mm",
        a.0 * 1e3,
        a.1 * 1e3,
        b.0 * 1e3,
        b.1 * 1e3
    );
    assert!(b.0 > a.0 * 1.15, "wider: {a:?} {b:?}");
}
