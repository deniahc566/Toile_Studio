//! v2 ticket 02 (and 16: the men's chart `size-chart-vn-men.json`, the male body): the T-shirt drafted at a size rests on the body of that size. Size S on body S
//! and size XL on body XL (`size-chart-vn-women.json`): the design sets the project's mannequin,
//! the avatar of those measurements gives the placement points and the collision field, the
//! cloth (cotton jersey, the template's fabric) is sewn on it and settles with the seams closed
//! and no vertex inside the body. The CPU solver is the GPU solver's reference (the browser test
//! compares them). v2 ticket 05: also with other details put on the design that has the first ones
//! (a boat neck, then long sleeves, which go further down the arm than the short ones).

use std::collections::BTreeMap;
use std::sync::Arc;

use toile_avatar::Avatar;
use toile_engine::{Command, DesignNames, DesignSize, Engine};
use toile_mesher::{mesh, mesh_inputs};
use toile_sim::sew::seam_gaps;
use toile_sim::{
    Body, ClothPiece, ClothSetup, CpuSolver, Fabric, REST_TIME, SimParams, cloth_seams, is_calm,
    unpin_sewn,
};

fn t_shirt(chart: &str, size: &str) -> Engine {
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
                chart: chart.into(),
                size: size.into(),
            },
            options: BTreeMap::new(),
            names: DesignNames {
                design: "T-shirt".into(),
                fabric: "Cotton jersey".into(),
                pieces: BTreeMap::new(),
            },
        })
        .unwrap();
    engine
}

/// Simulates until the app's rest rule holds (calm for `REST_TIME`), at most `limit` frames.
fn settle(solver: &mut CpuSolver, limit: usize) -> Option<usize> {
    let rest_frames = (REST_TIME / solver.params().frame_time).round() as usize;
    let mut calm_from = None;
    for frame in 1..=limit {
        solver.frame();
        if is_calm(solver.rms_speed(), solver.max_speed()) {
            let from = *calm_from.get_or_insert(frame);
            if frame + 1 - from >= rest_frames {
                return Some(frame);
            }
        } else {
            calm_from = None;
        }
    }
    None
}

/// Puts `detail` on an attach point of the design, in place of the one there.
fn set_detail(engine: &mut Engine, attach: &str, detail: &str) {
    let design = engine.snapshot().project.unwrap().designs[0].id;
    engine
        .apply(Command::SetDesignDetail {
            design,
            attach: attach.into(),
            detail: Some(detail.into()),
            names: BTreeMap::new(),
        })
        .unwrap();
}

fn rests_on_its_body(chart: &str, size: &str) {
    rests(&t_shirt(chart, size), chart, size);
}

/// The T-shirt of `engine` (six pieces: the body, two neckline pieces and two sleeves) sews and
/// comes to rest on its body.
fn rests(engine: &Engine, chart: &str, size: &str) {
    let body = engine.mannequin();
    let sizes = toile_engine::template::size_chart(chart).unwrap();
    assert_eq!(
        body,
        sizes.measurements(size).unwrap(),
        "the design sets the body"
    );
    let avatar = Avatar::new(body);
    let field = Arc::new(Body::of_shape(avatar.shape()));
    let meshes: Vec<_> = mesh_inputs(engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect();
    let jersey = Fabric::preset("cotton-jersey").unwrap();
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|(id, mesh)| ClothPiece::placed(engine.piece(*id)?, mesh, 1, &avatar))
        .map(|piece| ClothPiece {
            fabric: jersey,
            ..piece
        })
        .collect();
    assert_eq!(pieces.len(), 6, "{size}: the six pieces are placed");
    let seams = cloth_seams(engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    let setup = ClothSetup::sewn(&pieces, &seams).with_body(field);
    let start = std::time::Instant::now();
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let open = seam_gaps(solver.setup(), &solver.x).fold(0.0, f32::max);
    let rest = settle(&mut solver, 3000);
    let gap = seam_gaps(solver.setup(), &solver.x).fold(0.0, f32::max);
    let shape = avatar.shape();
    let nearest = solver
        .x
        .iter()
        .map(|p| shape.distance(p.as_dvec3()))
        .fold(f64::MAX, f64::min);
    println!(
        "T-shirt {chart} {size} on body {size}: {} vertices, seams {:.1} mm open at the start; at rest at frame {rest:?} ({:.1} s); seam gap {:.2} mm; nearest to the body {:.2} mm",
        solver.x.len(),
        open * 1e3,
        start.elapsed().as_secs_f64(),
        gap * 1e3,
        nearest * 1e3
    );
    assert!(open > 0.05, "{size}: the pieces start apart");
    assert!(rest.is_some(), "{size}: not at rest");
    assert!(gap < 1e-3, "{size}: a seam is {gap} m open");
    assert!(nearest > 0.0, "{size}: a vertex is inside the body");
}

#[test]
fn the_t_shirt_s_rests_on_body_s() {
    rests_on_its_body("vn-women", "S");
}

#[test]
fn the_t_shirt_xl_rests_on_body_xl() {
    rests_on_its_body("vn-women", "XL");
}

#[test]
fn the_men_s_t_shirt_m_rests_on_the_male_body_m() {
    rests_on_its_body("vn-men", "M");
}

#[test]
fn the_men_s_t_shirt_xl_rests_on_the_male_body_xl() {
    rests_on_its_body("vn-men", "XL");
}

#[test]
fn the_t_shirt_with_a_boat_neck_and_long_sleeves_rests_on_body_m() {
    let mut engine = t_shirt("vn-women", "M");
    set_detail(&mut engine, "neckline", "neckline-boat");
    set_detail(&mut engine, "armhole", "sleeve-long");
    rests(&engine, "vn-women", "M");
}

#[test]
fn the_men_s_t_shirt_with_a_v_neck_and_long_sleeves_rests_on_the_male_body_m() {
    let mut engine = t_shirt("vn-men", "M");
    set_detail(&mut engine, "neckline", "neckline-v");
    set_detail(&mut engine, "armhole", "sleeve-long");
    rests(&engine, "vn-men", "M");
}
