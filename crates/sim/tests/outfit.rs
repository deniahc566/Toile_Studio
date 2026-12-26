//! v2 ticket 34: a garment over another one. The inner garment drapes alone and is held still;
//! the outer one drapes on the body with it (`toile_sim::under`). At rest the two have not
//! crossed where a person sees it. Run in release: `cargo test --release -p toile-sim --test
//! outfit -- --nocapture`.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::Vec3;
use toile_avatar::Avatar;
use toile_engine::{Command, DesignNames, DesignSize, Engine};
use toile_mesher::{mesh, mesh_inputs};
use toile_sim::collide::nearest_on_triangle;
use toile_sim::fold::Folds;
use toile_sim::sew::seam_gaps;
use toile_sim::{
    Body, ClothPiece, ClothSetup, CpuSolver, SimParams, cloth_seams, lay, under, unpin_sewn,
};

fn design(template: &str, size: &str) -> Engine {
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
    engine
}

struct Draped {
    setup: ClothSetup,
    x: Vec<Vec3>,
    rest: Option<usize>,
}

/// The cloth of `engine`'s garment at rest on `body` (the app's rest rule, roughly).
fn drape(engine: &Engine, avatar: &Avatar, body: Arc<Body>) -> Draped {
    let meshes: Vec<_> = mesh_inputs(engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect();
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|(id, mesh)| ClothPiece::placed_in(engine, *id, mesh, 1, avatar))
        .collect();
    let seams = cloth_seams(engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    let mut folds = Folds::default();
    lay(engine, &mut pieces, &seams, &mut folds);
    let setup = ClothSetup::folded(&pieces, &seams, &folds)
        .with_held(|piece| engine.worn(piece).is_some())
        .with_body(body);
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let mut marks = toile_sim::Marks::new(&solver.x);
    let mut since = 0;
    let mut rest = None;
    for frame in 1..=900 {
        solver.frame();
        if marks.measure(&solver.x)[0] >= toile_sim::STILL_REACH[0] {
            since = frame;
        } else if frame - since >= 30 {
            rest = Some(frame);
            break;
        }
    }
    Draped {
        setup: solver.setup().clone(),
        x: solver.x.clone(),
        rest,
    }
}

/// The nearest point of `of` to `p`: the distance, and the point.
fn nearest(of: &Draped, p: Vec3) -> (f32, Vec3) {
    let mut best = (f32::MAX, Vec3::ZERO);
    for t in &of.setup.triangles {
        let [a, b, c] = [0, 1, 2].map(|k| of.x[t.v[k] as usize]);
        let (_, wb, wc) = nearest_on_triangle(p, a, b, c);
        let q = a + (b - a) * wb + (c - a) * wc;
        let d = p.distance(q);
        if d < best.0 {
            best = (d, q);
        }
    }
    best
}

fn wear(inner: &str, outer: &str, size: &str) {
    let (inner_engine, outer_engine) = (design(inner, size), design(outer, size));
    let avatar = Avatar::new(outer_engine.mannequin());
    let body = Arc::new(Body::of_shape(avatar.shape()));
    let mut under_drape = drape(&inner_engine, &avatar, body.clone());
    // The outer garment's first positions, for the tuck.
    let first = {
        let meshes: Vec<_> = mesh_inputs(&outer_engine)
            .into_iter()
            .map(|(id, input)| (id, mesh(&input).unwrap()))
            .collect();
        let pieces: Vec<ClothPiece<'_>> = meshes
            .iter()
            .filter_map(|(id, m)| ClothPiece::placed_in(&outer_engine, *id, m, 1, &avatar))
            .collect();
        ClothSetup::folded(&pieces, &[], &Folds::default())
    };
    under::press(&body, &under_drape.setup, &mut under_drape.x, &first);
    let start = std::time::Instant::now();
    let both = Arc::new(under::over(
        &body,
        &under_drape.setup,
        &under_drape.x,
        |_| true,
    ));
    let field = start.elapsed();
    let over_drape = drape(&outer_engine, &avatar, both.clone());

    // Points of the outer garment under the inner one's cloth.
    let (mut deep, mut deepest) = (0, 0.0_f32);
    for &p in &over_drape.x {
        let (d, q) = nearest(&under_drape, p);
        // On the body's side of the inner cloth, and not past a hem.
        if d < 0.03
            && d > 0.001
            && body.sample(p).w < body.sample(q).w - 0.001
            && both.sample(p).w < -0.001
        {
            deep += 1;
            deepest = deepest.max(d);
        }
    }
    let outer_as_draped = ClothSetup {
        positions: over_drape.x.clone(),
        ..over_drape.setup.clone()
    };
    let start = std::time::Instant::now();
    let drawn = under::cover(
        &body,
        &under_drape.setup,
        &under_drape.x,
        &outer_as_draped,
        &over_drape.x,
    );
    let cover = start.elapsed();
    // Inner points outside the outer cloth, where the outer covers them: the outer cloth is under
    // them (nearer the body) and none is over them.
    let through = |positions: &[Vec3], hidden: &[bool]| {
        let mut seen = vec![false; positions.len()];
        for (t, &h) in under_drape.setup.triangles.iter().zip(hidden) {
            if !h {
                t.v[..3].iter().for_each(|&v| seen[v as usize] = true);
            }
        }
        let (mut n, mut most) = (0, 0.0_f32);
        for (p, _) in positions.iter().zip(&seen).filter(|(_, s)| **s) {
            let (d, q) = nearest(&over_drape, *p);
            // Outside: farther from the body than the outer cloth next to it.
            let out = body.sample(*p).w - body.sample(q).w;
            if d < 0.02 && out > 0.0005 && out > 0.7 * d {
                n += 1;
                most = most.max(out);
            }
        }
        (n, most)
    };
    let none = vec![false; under_drape.setup.triangles.len()];
    let raw = through(&under_drape.x, &none);
    let shown = through(&drawn.positions, &drawn.hidden);
    let gap = seam_gaps(&over_drape.setup, &over_drape.x).fold(0.0, f32::max);
    println!(
        "{outer} over {inner} {size}: rest {:?} / {:?}; seam gap {:.2} mm; field {field:?}, cover {cover:?}; outer under inner {deep} ({:.1} mm); inner outside outer {raw:?}, drawn {shown:?}; hidden {} of {}",
        under_drape.rest,
        over_drape.rest,
        gap * 1e3,
        deepest * 1e3,
        drawn.hidden.iter().filter(|h| **h).count(),
        drawn.hidden.len(),
    );
    assert!(over_drape.rest.is_some(), "not at rest");
    assert!(gap < 1.5e-3, "a seam is {gap} m open");
    assert!(
        deep <= over_drape.x.len() / 500,
        "{deep} points of the outer garment are under the inner one"
    );
    assert_eq!(shown.0, 0, "the inner garment shows through: {shown:?}");
}

#[test]
fn a_dress_over_a_t_shirt() {
    for size in ["S", "M", "XL"] {
        wear("t-shirt", "shift-dress", size);
    }
}

#[test]
fn a_skirt_over_a_tucked_t_shirt() {
    for size in ["S", "M", "XL"] {
        wear("t-shirt", "a-line-skirt", size);
    }
}

#[test]
fn a_t_shirt_over_a_skirt() {
    for size in ["S", "M", "XL"] {
        wear("a-line-skirt", "t-shirt", size);
    }
}

#[test]
fn a_shirt_over_a_t_shirt() {
    wear("t-shirt", "shirt", "M");
}
