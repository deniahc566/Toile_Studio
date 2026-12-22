//! v2 ticket 07: the shirt of the templates on the body of its size, women's and men's. The
//! pieces are placed, sewn and settle with the CPU solver (the GPU solver's reference; the browser
//! test compares them): at rest, every seam closed and no vertex inside the body.

use std::collections::BTreeMap;
use std::sync::Arc;

use toile_avatar::{Avatar, Measurements};
use toile_engine::template::OptionValue;
use toile_engine::{Command, DesignNames, DesignSize, Engine};
use toile_mesher::{mesh, mesh_inputs};
use toile_sim::sew::seam_gaps;
use toile_sim::{
    Body, ClothPiece, ClothSetup, CpuSolver, Fabric, REST_TIME, SimParams, cloth_seams, is_calm,
    unpin_sewn,
};

fn design(template: &str, size: DesignSize, options: &[(&str, OptionValue)]) -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
        .apply(Command::AddDesign {
            template: template.into(),
            size,
            options: options
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone()))
                .collect(),
            names: DesignNames {
                design: "Design".into(),
                fabric: "Fabric".into(),
                pieces: BTreeMap::new(),
            },
        })
        .unwrap();
    engine
}

fn chart(chart: &str, size: &str) -> DesignSize {
    DesignSize::Chart {
        chart: chart.into(),
        size: size.into(),
    }
}

fn choice(value: &str) -> OptionValue {
    OptionValue::Choice(value.into())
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

/// Sews the design on the body of `body` and settles it: at rest with every seam closed (under
/// 1 mm) and no vertex inside the body. With `TOILE_DUMP` set to a folder, it writes the cloth's
/// triangles there, one `<piece name> x y z x y z x y z` a line, to look at.
fn rests(engine: &Engine, body: Measurements, pieces_wanted: usize, label: &str) {
    let avatar = Avatar::new(body);
    let field = Arc::new(Body::of_shape(avatar.shape()));
    let meshes: Vec<_> = mesh_inputs(engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect();
    let preset = |id| {
        let fabric = engine.piece(id).unwrap().fabric();
        let project = engine.snapshot().project.unwrap();
        let key = project
            .fabrics
            .iter()
            .find(|f| Some(f.id) == fabric)
            .and_then(|f| f.preset.clone())
            .unwrap_or_else(|| "cotton-poplin".into());
        Fabric::preset(&key).unwrap()
    };
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|(id, mesh)| {
            let piece = ClothPiece::placed(engine.piece(*id)?, mesh, 1, &avatar)?;
            Some(ClothPiece {
                fabric: preset(*id),
                ..piece
            })
        })
        .collect();
    assert_eq!(
        pieces.len(),
        pieces_wanted,
        "{label}: the pieces are placed"
    );
    let seams = cloth_seams(engine, &pieces);
    unpin_sewn(&mut pieces, &seams);
    let setup = ClothSetup::sewn(&pieces, &seams).with_body(field);
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let shape = avatar.shape();
    let open = seam_gaps(solver.setup(), &solver.x).fold(0.0, f32::max);
    let begun = std::time::Instant::now();
    let rest = settle(&mut solver, 3000);
    let gap = seam_gaps(solver.setup(), &solver.x).fold(0.0, f32::max);
    let nearest = solver
        .x
        .iter()
        .map(|p| shape.distance(p.as_dvec3()))
        .fold(f64::MAX, f64::min);
    let lowest = solver.x.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    println!(
        "{label}: {} vertices, seams {:.0} mm open at the start; at rest at frame {rest:?} ({:.0} s here); seam gap {:.2} mm; nearest to the body {:.2} mm; lowest vertex {:.0} mm up",
        solver.x.len(),
        open * 1e3,
        begun.elapsed().as_secs_f64(),
        gap * 1e3,
        nearest * 1e3,
        lowest * 1e3,
    );
    dump(engine, &solver, label);
    assert!(rest.is_some(), "{label}: not at rest");
    assert!(gap < 1e-3, "{label}: a seam is {gap} m open");
    assert!(nearest > 0.0, "{label}: a vertex is inside the body");
}

fn dump(engine: &Engine, solver: &CpuSolver, label: &str) {
    let Ok(folder) = std::env::var("TOILE_DUMP") else {
        return;
    };
    let mut out = String::new();
    let setup = solver.setup();
    for p in &setup.pieces {
        let name = engine.piece(p.piece).map_or("?", |q| q.name()).to_owned();
        for t in p.triangles.clone() {
            out.push_str(&name);
            for &v in &setup.triangles[t as usize].v[..3] {
                let x = solver.x[v as usize];
                out.push_str(&format!(" {:.4} {:.4} {:.4}", x.x, x.y, x.z));
            }
            out.push('\n');
        }
    }
    let file = format!("{folder}/{}.txt", label.replace(' ', "-"));
    std::fs::write(file, out).unwrap();
}

/// The shirt with these options and details, on the body of its size.
fn shirt(
    chart_id: &str,
    size: &str,
    options: &[(&str, &str)],
    details: &[(&str, Option<&str>)],
    pieces: usize,
) {
    let options: Vec<(&str, OptionValue)> = options.iter().map(|(n, v)| (*n, choice(v))).collect();
    let mut engine = design("shirt", chart(chart_id, size), &options);
    let id = engine.snapshot().project.unwrap().designs[0].id;
    for (attach, detail) in details {
        engine
            .apply(Command::SetDesignDetail {
                design: id,
                attach: (*attach).into(),
                detail: detail.map(Into::into),
                names: BTreeMap::new(),
            })
            .unwrap();
    }
    let label = format!(
        "shirt {chart_id} {size} {:?} {details:?}",
        options.iter().map(|o| o.0).collect::<Vec<_>>()
    );
    let label: String = label
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || " -".contains(*c))
        .collect();
    rests(&engine, engine.mannequin(), pieces, &label);
}

// Two fronts, the yoke, the back under it, two sleeves and two cuffs: eight pieces.

// The shirt starts with the mandarin collar and cuffed sleeves: two fronts, the yoke, the back
// under it, two sleeves, two cuffs and the collar: nine pieces. The shirt collar has two (a stand
// and a leaf); it is not in the Details list until it looks right (v2 ticket 21).

#[test]
fn the_shirt_m_with_its_collar_rests() {
    shirt("vn-women", "M", &[], &[], 9);
}

#[test]
fn the_shirt_s_and_xl_rest() {
    shirt("vn-women", "S", &[], &[], 9);
    shirt("vn-women", "XL", &[], &[], 9);
}

#[test]
fn the_shirt_of_a_man_rests_at_s_and_xl() {
    shirt("vn-men", "S", &[], &[], 9);
    shirt("vn-men", "XL", &[], &[], 9);
}

#[test]
fn the_shirt_with_a_raw_neck_and_no_yoke_rests() {
    shirt("vn-men", "M", &[("yoke", "none")], &[("neckline", None)], 7);
}

#[test]
fn the_shirt_with_the_other_collars_rests() {
    shirt(
        "vn-women",
        "M",
        &[],
        &[("neckline", Some("collar-shirt"))],
        10,
    );
    shirt(
        "vn-women",
        "M",
        &[],
        &[("neckline", Some("collar-peter-pan"))],
        11,
    );
}

#[test]
fn the_shirt_without_sleeves_or_with_short_ones_rests() {
    shirt(
        "vn-women",
        "M",
        &[],
        &[("armhole", Some("sleeve-short"))],
        7,
    );
    shirt(
        "vn-women",
        "M",
        &[],
        &[("armhole", Some("sleeve-sleeveless"))],
        5,
    );
}

/// A collar on a closed neckline of a knit top: the T-shirt and the shift dress.
#[test]
fn a_collar_rests_on_the_t_shirt_and_on_the_shift_dress() {
    for (template, collar, pieces) in [
        ("t-shirt", "collar-mandarin", 5),
        ("shift-dress", "collar-peter-pan", 7),
    ] {
        let mut engine = design(template, chart("vn-women", "M"), &[]);
        let id = engine.snapshot().project.unwrap().designs[0].id;
        engine
            .apply(Command::SetDesignDetail {
                design: id,
                attach: "neckline".into(),
                detail: Some(collar.into()),
                names: BTreeMap::new(),
            })
            .unwrap();
        rests(
            &engine,
            engine.mannequin(),
            pieces,
            &format!("{template} {collar}"),
        );
    }
}
