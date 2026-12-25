//! v2 ticket 28: a yoke cut into the back of the T-shirt drapes as the back did before the cut,
//! with the new seam closed. Both garments settle on the body of their size with the CPU solver.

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

fn t_shirt() -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: "t-shirt".into(),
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

/// The settled garment: at rest, every seam closed (under 1 mm). Where the yoke seam meets an
/// armhole, three corners are sewn together on tight cloth: there under 1.5 mm.
fn drape(engine: &Engine, label: &str) -> CpuSolver {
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
                fabric: Fabric::preset("cotton-jersey")?,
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
    println!("{label}: {} vertices, rest at {rest:?}", solver.x.len());
    let setup = solver.setup();
    let of = |slot: u32| {
        let p = setup
            .pieces
            .iter()
            .find(|p| p.slots.contains(&slot))
            .unwrap();
        engine.piece(p.piece).unwrap().name().to_owned()
    };
    let mut open: BTreeMap<(String, String), (usize, f32)> = BTreeMap::new();
    for (spring, g) in setup.springs.iter().zip(seam_gaps(setup, &solver.x)) {
        let e = open.entry((of(spring.v[0]), of(spring.v[1]))).or_default();
        *e = (e.0 + 1, e.1.max(g));
    }
    for ((a, b), (n, g)) in open {
        println!("  {a} - {b}: {n} stitches, widest {:.2} mm", g * 1e3);
        let corner = engine.pieces().any(|p| p.name() == "back 2") && a.starts_with("sleeve");
        let limit = if corner { 1.5e-3 } else { 1e-3 };
        assert!(g < limit, "{label}: {a} - {b} is {g} m open");
    }
    assert!(rest.is_some(), "{label}: not at rest");
    solver
}

/// Where the material at `q` of the pattern of the piece `name` is in space, and how far `q` is
/// outside the piece's mesh (a barycentric weight; 0 inside).
fn place(engine: &Engine, solver: &CpuSolver, name: &str, q: [f32; 2]) -> (Vec3, f32) {
    let setup = solver.setup();
    let slots = setup
        .pieces
        .iter()
        .find(|p| engine.piece(p.piece).unwrap().name() == name)
        .unwrap();
    let mut best = (Vec3::ZERO, f32::MAX);
    for t in &setup.triangles[slots.triangles.start as usize..slots.triangles.end as usize] {
        let [a, b, c] = [0, 1, 2].map(|k| setup.pattern[t.v[k] as usize]);
        let den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
        let l0 = ((b[1] - c[1]) * (q[0] - c[0]) + (c[0] - b[0]) * (q[1] - c[1])) / den;
        let l1 = ((c[1] - a[1]) * (q[0] - c[0]) + (a[0] - c[0]) * (q[1] - c[1])) / den;
        let l = [l0, l1, 1.0 - l0 - l1];
        let outside = l.iter().fold(0.0f32, |w, &l| w.max(-l));
        if outside < best.1 {
            let at = (0..3).map(|k| solver.x[t.v[k] as usize] * l[k]).sum();
            best = (at, outside);
        }
    }
    best
}

#[test]
fn a_yoke_cut_into_the_back_of_the_t_shirt_drapes_as_before() {
    let before = t_shirt();
    let mut after = t_shirt();
    let back = before.pieces().find(|p| p.name() == "back").unwrap();
    let id = back.id();
    // Across the back, from the fold to the armhole, 120 mm under the neck on the fold.
    let bounds = back.path().bounds();
    let y = bounds.min.y + 140.0;
    let mut polyline = Vec::new();
    back.path().flatten(0.001, |q| polyline.push(q));
    let mut xs: Vec<_> = (0..polyline.len())
        .filter_map(|i| {
            let (a, b) = (polyline[i], polyline[(i + 1) % polyline.len()]);
            ((a.y - y) * (b.y - y) <= 0.0 && a.y != b.y).then(|| a.lerp(b, (y - a.y) / (b.y - a.y)))
        })
        .collect();
    xs.sort_by(|a, b| a.x.total_cmp(&b.x));
    after
        .apply(Command::CutPiece {
            piece: id,
            points: vec![xs[0], xs[xs.len() - 1]],
        })
        .unwrap();
    // How far the new piece is drawn from where it was.
    let (yoke, offset) = {
        let seam = after.seams().last().unwrap().clone();
        let (kept, new) = if seam.a.piece == id {
            (seam.a, seam.b)
        } else {
            (seam.b, seam.a)
        };
        let points = |span: toile_engine::EdgeSpan| {
            let piece = after.piece(span.piece).unwrap();
            [
                piece.point(span.from).unwrap(),
                piece.point(span.to).unwrap(),
            ]
        };
        let (k, n) = (points(kept), points(new));
        // The two edges are the same line, run one way or the other.
        let (k, n) = (k[0].lerp(k[1], 0.5), n[0].lerp(n[1], 0.5));
        (
            after.piece(new.piece).unwrap().name().to_owned(),
            [(n.x - k.x) as f32, (n.y - k.y) as f32],
        )
    };
    let first = drape(&before, "before the cut");
    let second = drape(&after, "with the yoke");
    // The material of the back and of the yoke, where it was before the cut and where it is now.
    let setup = second.setup();
    let mut distances = Vec::new();
    let mut others = Vec::new();
    for slots in &setup.pieces {
        let name = after.piece(slots.piece).unwrap().name().to_owned();
        for &slot in &slots.slots {
            let mut q = setup.pattern[slot as usize];
            let in_yoke = name == yoke;
            if in_yoke {
                q = [q[0] - offset[0], q[1] - offset[1]];
            }
            let old = if in_yoke { "back" } else { &name };
            let (at, outside) = place(&before, &first, old, q);
            // The meshes differ at the outline by a chord's height.
            assert!(outside < 0.3, "{name}: {q:?} is not in {old} ({outside})");
            let d = at.distance(second.x[slot as usize]) * 1e3;
            if name == "back" || in_yoke {
                distances.push(d);
            } else {
                others.push(d);
            }
        }
    }
    let report = |label: &str, d: &mut Vec<f32>| {
        d.sort_by(f32::total_cmp);
        let mean = d.iter().sum::<f32>() / d.len() as f32;
        let p95 = d[d.len() * 95 / 100];
        let max = d[d.len() - 1];
        println!(
            "{label}: {} vertices moved mean {mean:.1} mm, 95 % under {p95:.1} mm, at most {max:.1} mm",
            d.len()
        );
        (mean, p95, max)
    };
    let back = report("back and yoke", &mut distances);
    report("the other pieces", &mut others);
    // The back rests where it did: close on the whole, the hem free to hang a little otherwise.
    assert!(back.0 < 8.0 && back.1 < 20.0, "{back:?}");
}
