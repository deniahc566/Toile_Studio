//! v2 ticket 27: a lining hangs inside its garment. Draped on the body without the cloth
//! collision (the design editor's setting): almost no point of the garment is inside the lining,
//! the seams close and the lining's hem stays above the garment's.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::Vec3;
use toile_avatar::Avatar;
use toile_engine::{Command, DesignNames, DesignSize, Engine};
use toile_mesher::{mesh, mesh_inputs};
use toile_sim::fold::Folds;
use toile_sim::sew::seam_gaps;
use toile_sim::{Body, ClothPiece, ClothSetup, CpuSolver, SimParams, cloth_seams, lay, unpin_sewn};

fn design(template: &str, size: &str, lining: bool) -> Engine {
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
    if lining {
        let id = engine.snapshot().project.unwrap().designs[0].id;
        engine
            .apply(Command::SetDesignLining {
                design: id,
                shorter: Some(30.0),
                names: BTreeMap::new(),
                fabric_name: "Lining".into(),
            })
            .unwrap();
    }
    engine
}

struct Draped {
    solver: CpuSolver,
    of: Vec<usize>,
    rest: Option<usize>,
    contacts: usize,
}

fn drape(engine: &Engine, collide: bool) -> Draped {
    let avatar = Avatar::new(engine.mannequin());
    let body = Arc::new(Body::of_shape(avatar.shape()));
    let meshes: Vec<_> = mesh_inputs(engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect();
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|(id, mesh)| ClothPiece::placed_in(engine, *id, mesh, 1, &avatar))
        .collect();
    let seams = cloth_seams(engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    let mut folds = Folds::default();
    lay(engine, &mut pieces, &seams, &mut folds);
    let contacts = folds.between.len();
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
    // The app's rest rule also looks at how far the cloth goes (`STILL_REACH`): no vertex farther
    // than its first reach in half a second. These cloths tremble above its speeds.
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
        solver,
        of,
        rest,
        contacts,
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

/// Drapes a lined garment and counts the points of the garment with the lining outside them
/// (it shows through) and how high its hem is above the garment's.
fn inside(template: &str, size: &str, collide: bool) {
    let engine = design(template, size, true);
    let draped = drape(&engine, collide);
    let solver = &draped.solver;
    let setup = solver.setup();
    let name = |i: usize| {
        engine
            .piece(setup.pieces[i].piece)
            .unwrap()
            .name()
            .to_owned()
    };
    let linings: Vec<usize> = (0..setup.pieces.len())
        .filter(|&i| name(i).ends_with("Lining"))
        .collect();
    let mut through: BTreeMap<String, (usize, f32)> = BTreeMap::new();
    let mut lowest = [f32::MAX; 2];
    for (&p, &of) in solver.x.iter().zip(&draped.of) {
        let lined = linings.contains(&of);
        lowest[usize::from(lined)] = lowest[usize::from(lined)].min(p.y);
        if lined {
            continue;
        }
        let out = linings
            .iter()
            .filter_map(|&l| over(&draped, l, p))
            .map(|d| -d)
            .filter(|&d| d > 0.0005 && d < 0.02)
            .fold(0.0_f32, f32::max);
        if out > 0.0 {
            let e = through.entry(name(of)).or_default();
            e.0 += 1;
            e.1 = e.1.max(out);
        }
    }
    let gap = seam_gaps(setup, &solver.x).fold(0.0, f32::max);
    println!(
        "{template} {size} collide {collide}: rest {:?}, {} contacts, {} points; seam gap {:.2} mm; hem of the lining {:.1} mm higher; through {through:?}",
        draped.rest,
        draped.contacts,
        solver.x.len(),
        gap * 1e3,
        (lowest[1] - lowest[0]) * 1e3,
    );
    assert!(draped.rest.is_some(), "not at rest");
    assert!(gap < 1e-3, "a seam is {gap} m open");
    assert!(
        lowest[1] > lowest[0] + 0.02,
        "the lining hangs out at the hem"
    );
    let count: usize = through.values().map(|t| t.0).sum();
    assert!(count <= 3, "the lining shows through: {through:?}");
}

#[test]
fn the_lining_of_a_skirt_stays_inside() {
    inside("a-line-skirt", "M", false);
}

#[test]
fn the_lining_of_a_dress_stays_inside() {
    inside("shift-dress", "S", false);
}

#[test]
fn the_lining_of_a_waistcoat_stays_inside() {
    inside("waistcoat", "M", false);
}
