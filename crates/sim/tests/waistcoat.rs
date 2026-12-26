//! v2 ticket 35, step 1: the waistcoat on the body of its size, for women (princess seams) and
//! men (a plain front): sewn, at rest, every seam closed, nothing inside the body. Run in
//! release: `cargo test --release -p toile-sim --test waistcoat -- --nocapture`.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::settle;
use toile_avatar::{Avatar, Measurement, Measurements};
use toile_engine::template::OptionValue;
use toile_engine::{Command, DesignNames, DesignSize, Engine};
use toile_mesher::{mesh, mesh_inputs};
use toile_sim::sew::seam_gaps;
use toile_sim::{
    Body, ClothPiece, ClothSetup, CpuSolver, Fabric, SimParams, add_piece_folds, cloth_seams, fold,
    fold::Folds, lay, unpin_sewn,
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

/// With `TOILE_DUMP=<folder>`, writes the settled cloth there (the pieces' names, vertices and
/// triangles), to draw it and look at it.
fn dump(engine: &Engine, solver: &CpuSolver, label: &str) {
    let Ok(folder) = std::env::var("TOILE_DUMP") else {
        return;
    };
    let setup = solver.setup();
    let mut of_slot = vec![0; solver.x.len()];
    let mut names = Vec::new();
    for (i, piece) in setup.pieces.iter().enumerate() {
        for &slot in &piece.slots {
            of_slot[slot as usize] = i;
        }
        names.push(format!("{:?}", engine.piece(piece.piece).unwrap().name()));
    }
    let vertices: Vec<String> = solver
        .x
        .iter()
        .zip(&of_slot)
        .map(|(p, i)| format!("[{},{},{},{i}]", p.x, p.y, p.z))
        .collect();
    let triangles: Vec<String> = setup
        .triangles
        .iter()
        .map(|t| format!("[{},{},{}]", t.v[0], t.v[1], t.v[2]))
        .collect();
    let lines = stitched_marks(engine, solver);
    let file: String = label
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    let json = format!(
        "{{\"names\":[{}],\"vertices\":[{}],\"triangles\":[{}],\"lines\":[{}]}}",
        names.join(","),
        vertices.join(","),
        triangles.join(","),
        lines.join(",")
    );
    std::fs::write(format!("{folder}/{file}.json"), json).unwrap();
}

/// The stitched pocket marks (v2 ticket 18) on the settled cloth, as the app draws them: each
/// line's points, found in the pattern's triangles.
fn stitched_marks(engine: &Engine, solver: &CpuSolver) -> Vec<String> {
    let setup = solver.setup();
    let mut lines = Vec::new();
    for slots in &setup.pieces {
        let Some((marks, _)) = engine.mark_stitches(slots.piece) else {
            continue;
        };
        let range = slots.triangles.start as usize..slots.triangles.end as usize;
        let place = |x: f64, y: f64| {
            setup.triangles[range.clone()].iter().find_map(|t| {
                let [a, b, c] = [0, 1, 2].map(|k| setup.pattern[t.v[k] as usize].map(f64::from));
                let den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
                let l0 = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / den;
                let l1 = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / den;
                let l2 = 1.0 - l0 - l1;
                (l0 >= -1e-6 && l1 >= -1e-6 && l2 >= -1e-6).then(|| {
                    let p = |i: usize| solver.x[t.v[i] as usize];
                    p(0) * l0 as f32 + p(1) * l1 as f32 + p(2) * l2 as f32
                })
            })
        };
        for line in marks {
            let mut points = Vec::new();
            for pair in line.windows(2) {
                let steps = (pair[0].distance(pair[1]) / 4.0).ceil().max(1.0) as usize;
                for k in 0..=steps {
                    let t = k as f64 / steps as f64;
                    let x = pair[0].x + (pair[1].x - pair[0].x) * t;
                    let y = pair[0].y + (pair[1].y - pair[0].y) * t;
                    if let Some(p) = place(x, y) {
                        points.push(format!("[{},{},{}]", p.x, p.y, p.z));
                    }
                }
            }
            lines.push(format!("[{}]", points.join(",")));
        }
    }
    lines
}

/// The height of a group of pieces (by name): mean, lowest and highest vertex, metres.
fn heights(engine: &Engine, solver: &CpuSolver, prefix: &str) -> Option<[f32; 3]> {
    let ys: Vec<f32> = solver
        .setup()
        .pieces
        .iter()
        .filter(|p| {
            engine
                .piece(p.piece)
                .is_some_and(|p| p.name().starts_with(prefix))
        })
        .flat_map(|p| p.slots.iter().map(|&s| solver.x[s as usize].y))
        .collect();
    if ys.is_empty() {
        return None;
    }
    Some([
        ys.iter().sum::<f32>() / ys.len() as f32,
        ys.iter().copied().fold(f32::MAX, f32::min),
        ys.iter().copied().fold(f32::MIN, f32::max),
    ])
}

/// Sews the design on the body of `body` and settles it: at rest with every seam closed (under
/// 1 mm), no vertex inside the body, and the pieces named `band` at the waist line. It prints how
/// far they slid from the start. (The pieces are named by their template keys.)
fn rests(
    engine: &Engine,
    body: Measurements,
    pieces_wanted: usize,
    label: &str,
    band: &[&str],
) -> f32 {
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
            let piece = ClothPiece::placed_in(engine, *id, mesh, 1, &avatar)?;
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
    // As the app: the folds of the pressed pleats (v2 ticket 24), a pocket lies on its piece,
    // and a collar (the shirt's) is held where it starts.
    let mut folds = Folds::default();
    for (index, cloth) in pieces.iter_mut().enumerate() {
        if engine.worn(cloth.piece).is_none() {
            let piece = engine.piece(cloth.piece).unwrap();
            add_piece_folds(piece, &avatar, index, cloth, &mut folds);
        }
    }
    lay(engine, &mut pieces, &seams, &mut folds);
    let setup = ClothSetup::folded(&pieces, &seams, &folds)
        .with_held(|piece| engine.worn(piece).is_some())
        .with_body(field);
    let mut solver = CpuSolver::new(setup, SimParams::default());
    let shape = avatar.shape();
    let waist = shape.line_y(Measurement::Waist) as f32;
    let start: Vec<[f32; 3]> = band
        .iter()
        .map(|b| heights(engine, &solver, b).unwrap_or_else(|| panic!("{label}: no piece {b}")))
        .collect();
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
    dump(engine, &solver, label);
    let mut slides = String::new();
    for (b, start) in band.iter().zip(start) {
        let end = heights(engine, &solver, b).unwrap();
        slides.push_str(&format!(
            "; {b}: slid {:.1} mm down from the start, rests {:+.1} mm from the waist line (lowest {:+.1}, highest {:+.1})",
            (start[0] - end[0]) * 1e3,
            (end[0] - waist) * 1e3,
            (end[1] - waist) * 1e3,
            (end[2] - waist) * 1e3,
        ));
    }
    println!(
        "{label}: {} vertices, seams {:.0} mm open at the start; at rest at frame {rest:?} ({:.0} s here); seam gap {:.2} mm; nearest to the body {:.2} mm; lowest vertex {:.0} mm up{slides}",
        solver.x.len(),
        open * 1e3,
        begun.elapsed().as_secs_f64(),
        gap * 1e3,
        nearest * 1e3,
        lowest * 1e3,
    );
    assert!(rest.is_some(), "{label}: not at rest");
    assert!(gap < 1e-3, "{label}: a seam is {gap} m open");
    assert!(nearest > 0.0, "{label}: a vertex is inside the body");
    // Nor does the body come through the middle of a triangle of a tight knit (v2 ticket 37):
    // a chord over the calf is nearer to the body than its corners.
    if label.starts_with("leggings") {
        let through = solver
            .setup()
            .triangles
            .iter()
            .filter(|t| {
                let [a, b, c] = [0, 1, 2].map(|k| solver.x[t.v[k] as usize]);
                let middles = [
                    (a + b + c) / 3.0,
                    (a + b) / 2.0,
                    (b + c) / 2.0,
                    (c + a) / 2.0,
                ];
                middles.iter().any(|m| shape.distance(m.as_dvec3()) < 0.0)
            })
            .count();
        println!("{label}: the body comes through {through} triangles");
        assert_eq!(through, 0, "{label}: the body shows through");
    }
    // Every pressed fold is still folded, to its own side.
    let flattest = solver
        .setup()
        .hinges
        .iter()
        .filter(|h| fold::is_crease(h) && h.w[0].abs() > fold::FLAT as f32)
        .map(|h| fold::fold_angle(h.v.map(|v| solver.x[v as usize])) * h.w[0].signum())
        .map(|a| {
            if a < -std::f32::consts::FRAC_PI_2 {
                -a
            } else {
                a
            }
        })
        .fold(std::f32::consts::PI, f32::min);
    println!(
        "{label}: flattest pressed fold {:.0}°",
        flattest.to_degrees()
    );
    assert!(
        flattest.to_degrees() > 150.0,
        "{label}: a pressed fold opened to {:.0}°",
        flattest.to_degrees()
    );
    // The waistband stays at the waist: its mean height within 4 cm of the waist line.
    for b in band {
        let [mean, ..] = heights(engine, &solver, b).unwrap();
        assert!(
            (mean - waist).abs() < 0.04,
            "{label}: {b} rests {:.0} mm from the waist line",
            (mean - waist) * 1e3
        );
    }
    solver.x.iter().map(|p| p.y).fold(f32::MIN, f32::max)
}

fn waistcoat(chart: &str, size: &str, shaping: &str) {
    let engine = design(
        "waistcoat",
        DesignSize::Chart {
            chart: chart.into(),
            size: size.into(),
        },
        &[("shaping", OptionValue::Choice(shaping.into()))],
    );
    let count = if shaping == "princess" { 8 } else { 6 };
    rests(
        &engine,
        engine.mannequin(),
        count,
        &format!("waistcoat {chart} {size}"),
        &[],
    );
}

#[test]
fn the_womens_waistcoat_s_rests() {
    waistcoat("vn-women", "S", "princess");
}

#[test]
fn the_womens_waistcoat_m_rests() {
    waistcoat("vn-women", "M", "princess");
}

#[test]
fn the_womens_waistcoat_xl_rests() {
    waistcoat("vn-women", "XL", "princess");
}

#[test]
fn the_mens_waistcoat_s_rests() {
    waistcoat("vn-men", "S", "plain");
}

#[test]
fn the_mens_waistcoat_m_rests() {
    waistcoat("vn-men", "M", "plain");
}

#[test]
fn the_mens_waistcoat_xl_rests() {
    waistcoat("vn-men", "XL", "plain");
}
