//! v2 ticket 26: patch pockets are cloth sewn onto a line of the front. Draped on the body without
//! the cloth collision, the pocket lies on the front and no point of it goes under.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::settle;
use glam::Vec3;
use toile_avatar::Avatar;
use toile_engine::{Command, DesignNames, DesignSize, Engine, TracePart};
use toile_mesher::{mesh, mesh_inputs};
use toile_sim::fold::Folds;
use toile_sim::sew::seam_gaps;
use toile_sim::{
    Body, ClothPiece, ClothSetup, CpuSolver, Fabric, SimParams, cloth_seams, lay, unpin_sewn,
};

fn design(template: &str, size: &str, pocket: (&str, &str)) -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: template.into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: size.into(),
            },
            options: BTreeMap::new(),
            names: DesignNames {
                design: "Design".into(),
                fabric: "Fabric".into(),
                pieces: BTreeMap::new(),
            },
        })
        .unwrap();
    let id = engine.snapshot().project.unwrap().designs[0].id;
    engine
        .apply(Command::SetDesignDetail {
            design: id,
            attach: pocket.0.into(),
            detail: Some(pocket.1.into()),
            names: BTreeMap::new(),
        })
        .unwrap();
    engine
}

struct Draped {
    solver: CpuSolver,
    /// The piece of each slot.
    of: Vec<usize>,
    /// The index of each pocket in the pieces of the cloth, and of the piece under it.
    pockets: Vec<(usize, usize)>,
    rest: Option<usize>,
}

fn drape(engine: &Engine, fabric: &str, collide: bool) -> Draped {
    let avatar = Avatar::new(engine.mannequin());
    let body = Arc::new(Body::of_shape(avatar.shape()));
    let meshes: Vec<_> = mesh_inputs(engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect();
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|(id, mesh)| {
            let piece = ClothPiece::placed_in(engine, *id, mesh, 1, &avatar)?;
            Some(ClothPiece {
                fabric: Fabric::preset(fabric).unwrap(),
                ..piece
            })
        })
        .collect();
    let seams = cloth_seams(engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    let mut folds = Folds::default();
    lay(engine, &mut pieces, &seams, &mut folds);
    let mut pockets: Vec<(usize, usize)> = Vec::new();
    for c in &folds.between {
        let name = engine.piece(pieces[c.vertex_piece].piece).unwrap().name();
        if name.to_lowercase().contains("pocket") && !pockets.iter().any(|p| p.0 == c.vertex_piece)
        {
            pockets.push((c.vertex_piece, c.triangle_piece));
        }
    }
    let setup = ClothSetup::folded(&pieces, &seams, &folds)
        .with_cloth_collision(collide)
        .with_held(|piece| engine.worn(piece).is_some())
        .with_body(body);
    let mut of = vec![0; setup.positions.len()];
    for (i, piece) in setup.pieces.iter().enumerate() {
        for &slot in &piece.slots {
            of[slot as usize] = i;
        }
    }
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let rest = settle(&mut solver, 3000);
    Draped {
        solver,
        of,
        pockets,
        rest,
    }
}

/// The signed distance of `p` from the nearest triangle of `piece` (positive on the right side of
/// the cloth), if `p` is over a triangle.
fn over(draped: &Draped, piece: usize, p: Vec3) -> Option<f32> {
    let setup = draped.solver.setup();
    let range = &setup.pieces[piece].triangles;
    let mut nearest: Option<(f32, f32)> = None;
    for t in &setup.triangles[range.start as usize..range.end as usize] {
        let [a, b, c] = [0, 1, 2].map(|k| draped.solver.x[t.v[k] as usize]);
        let n = (b - a).cross(c - a);
        let area = n.length();
        let n = n / area;
        let along = n.dot(p - a);
        let q = p - n * along;
        let wb = (q - a).cross(c - a).dot(n) / area;
        let wc = (b - a).cross(q - a).dot(n) / area;
        if wb >= 0.0 && wc >= 0.0 && wb + wc <= 1.0 && nearest.is_none_or(|x| along.abs() < x.0) {
            nearest = Some((along.abs(), along));
        }
    }
    nearest.map(|n| n.1)
}

/// The pockets lie outside the piece under them, near it, the garment at rest and its seams
/// closed.
fn lies_on(engine: &Engine, fabric: &str, collide: bool, pockets: usize, label: &str) {
    let draped = drape(engine, fabric, collide);
    let solver = &draped.solver;
    assert_eq!(
        draped.pockets.len(),
        pockets,
        "{label}: pockets with contacts"
    );
    for &(pocket, host) in &draped.pockets {
        let apart: Vec<f32> = solver
            .x
            .iter()
            .zip(&draped.of)
            .filter(|&(_, &of)| of == pocket)
            .filter_map(|(&p, _)| over(&draped, host, p))
            .collect();
        let under = apart.iter().filter(|&&d| d < -0.0005).count();
        let lowest = apart.iter().copied().fold(f32::MAX, f32::min);
        let highest = apart.iter().copied().fold(f32::MIN, f32::max);
        // The points of the front that come through the pocket.
        let through = solver
            .x
            .iter()
            .zip(&draped.of)
            .filter(|&(_, &of)| of == host)
            .filter_map(|(&p, _)| over(&draped, pocket, p))
            .filter(|&d| d > 0.0005 && d < 0.01)
            .count();
        let gap = seam_gaps(solver.setup(), &solver.x).fold(0.0, f32::max);
        println!(
            "{label}: rest {:?}; pocket {pocket}: {} points over the front, {under} under it (lowest {:.1} mm, highest {:.1} mm); {through} points of the front through it; seam gap {:.2} mm",
            draped.rest,
            apart.len(),
            lowest * 1e3,
            highest * 1e3,
            gap * 1e3
        );
        assert!(draped.rest.is_some(), "{label}: not at rest");
        assert!(gap < 1e-3, "{label}: a seam is {gap} m open");
        assert_eq!(under, 0, "{label}: the pocket goes under");
        assert_eq!(through, 0, "{label}: the front comes through");
        assert!(highest < 0.03, "{label}: the pocket stands off {highest} m");
    }
}

#[test]
fn a_chest_pocket_lies_on_the_t_shirt() {
    let engine = design("t-shirt", "S", ("chestPocket", "pocket-chest-t-shirt"));
    lies_on(&engine, "cotton-jersey", false, 1, "t-shirt S jersey");
}

#[test]
fn a_stiff_chest_pocket_lies_on_the_shirt_at_xl() {
    let engine = design("shirt", "XL", ("chestPocket", "pocket-chest-shirt"));
    lies_on(&engine, "denim", false, 1, "shirt XL denim");
}

#[test]
fn a_chest_pocket_lies_on_the_t_shirt_with_the_cloth_collision() {
    let engine = design("t-shirt", "M", ("chestPocket", "pocket-chest-t-shirt"));
    lies_on(
        &engine,
        "cotton-poplin",
        true,
        1,
        "t-shirt M poplin, collision",
    );
}

#[test]
fn the_patch_pockets_lie_on_the_skirt() {
    let engine = design("a-line-skirt", "S", ("pocket", "pocket-patch-skirt"));
    lies_on(&engine, "cotton-poplin", false, 2, "skirt S poplin");
}

#[test]
fn the_patch_pockets_lie_on_the_dress_at_xl() {
    let engine = design("shift-dress", "XL", ("pocket", "pocket-patch-dress"));
    lies_on(&engine, "viscose-challis", false, 2, "dress XL viscose");
}

/// Ticket 30's neck facing of the T-shirt front: traced, placed inside and sewn along the neck.
#[test]
fn a_front_neck_facing_lies_inside_the_t_shirt() {
    let mut engine = design("t-shirt", "M", ("chestPocket", "pocket-chest-t-shirt"));
    let front = engine.pieces().find(|p| p.name() == "front").unwrap();
    let neck = TracePart {
        piece: front.id(),
        edge: Some(front.outline()[6].start),
        line: None,
        offset: 0.0,
    };
    engine
        .apply(Command::TracePiece {
            parts: vec![neck],
            width: 50.0,
            sew: true,
            name: "facing".into(),
        })
        .unwrap();
    let draped = drape(&engine, "cotton-jersey", false);
    let solver = &draped.solver;
    let piece_of = |name: &str| {
        solver
            .setup()
            .pieces
            .iter()
            .position(|p| engine.piece(p.piece).unwrap().name() == name)
            .unwrap()
    };
    let (facing, front) = (piece_of("facing"), piece_of("front"));
    let apart: Vec<f32> = solver
        .x
        .iter()
        .zip(&draped.of)
        .filter(|&(_, &of)| of == facing)
        .filter_map(|(&p, _)| over(&draped, front, p))
        .collect();
    let out = apart.iter().filter(|&&d| d > 0.0005).count();
    let deepest = apart.iter().copied().fold(f32::MAX, f32::min);
    let gap = seam_gaps(solver.setup(), &solver.x).fold(0.0, f32::max);
    println!(
        "facing: rest {:?}; {} points under the front, {out} out of it, deepest {:.1} mm; seam gap {:.2} mm",
        draped.rest,
        apart.len(),
        deepest * 1e3,
        gap * 1e3
    );
    assert!(draped.rest.is_some(), "not at rest");
    assert!(gap < 1e-3, "a seam is {gap} m open");
    assert!(out <= 1, "the facing shows through: {out}");
    assert!(apart.len() > 30);
}
