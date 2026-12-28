//! v2 ticket 35, step 2: the collarless jacket with a two-piece sleeve on the body of its size:
//! sewn, at rest, every seam closed, nothing inside the body. Run in release:
//! `cargo test --release -p toile-sim --test jacket -- --nocapture`.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::settle;
use glam::Vec3;
use toile_avatar::{Avatar, Measurement, Measurements};
use toile_engine::template::OptionValue;
use toile_engine::{Command, DesignNames, DesignSize, Engine};
use toile_mesher::{SeamCounts, mesh, mesh_inputs, mesh_inputs_scaled};
use toile_sim::sew::seam_gaps;
use toile_sim::{
    Body, ClothPiece, ClothSetup, CpuSolver, Fabric, SimParams, add_piece_folds, carry_state,
    cloth_seams, fold, fold::Folds, lay, unpin_sewn,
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
    // The collar, laid as the app lays it.
    let mut x = solver.x.clone();
    if let Some(leaf) = toile_sim::CollarLeaf::new(setup, |p| engine.worn(p)) {
        for (&slot, p) in leaf.slots().iter().zip(leaf.lay(&solver.x)) {
            x[slot as usize] = p;
        }
    }
    let mut of_slot = vec![0; solver.x.len()];
    let mut names = Vec::new();
    for (i, piece) in setup.pieces.iter().enumerate() {
        for &slot in &piece.slots {
            of_slot[slot as usize] = i;
        }
        names.push(format!("{:?}", engine.piece(piece.piece).unwrap().name()));
    }
    let vertices: Vec<String> = x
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

/// The tailored collar of a settled cloth, as the app lays it: where each place of its pattern is.
struct Laid {
    /// Its triangles: the pattern's corners from the center of the neck edge (mm: along it, and
    /// away from it), and where they are.
    triangles: Vec<([[f32; 2]; 3], [glam::Vec3; 3])>,
    /// The cloth of the garment under it.
    garment: Vec<[glam::Vec3; 3]>,
    /// The height of the stand at the center back, mm.
    stand: f32,
    /// Half the length of the collar along its neck edge, mm.
    half: f32,
}

impl Laid {
    fn new(engine: &Engine, solver: &CpuSolver, leaf: &toile_sim::CollarLeaf) -> Laid {
        let setup = solver.setup();
        let mut x = solver.x.clone();
        for (&slot, p) in leaf.slots().iter().zip(leaf.lay(&solver.x)) {
            x[slot as usize] = p;
        }
        let (mut collar, mut garment, mut stand) = (Vec::new(), Vec::new(), 0.0);
        for piece in &setup.pieces {
            let range = piece.triangles.start as usize..piece.triangles.end as usize;
            let worn = engine.worn(piece.piece);
            for t in &setup.triangles[range] {
                let v = [t.v[0], t.v[1], t.v[2]].map(|v| v as usize);
                let corners = v.map(|v| x[v]);
                match worn {
                    Some(worn) => {
                        stand = worn.stand as f32 * 1e3;
                        collar.push((v.map(|v| setup.pattern[v]), corners));
                    }
                    None => garment.push(corners),
                }
            }
        }
        let all = || collar.iter().flat_map(|(p, _)| p);
        let (left, right) =
            all().fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p[0]), r.max(p[0])));
        let middle = (left + right) / 2.0;
        // The neck edge at the center back: the least y there.
        let edge = all()
            .filter(|p| (p[0] - middle).abs() < 10.0)
            .fold(f32::MAX, |a, p| a.min(p[1]));
        for (pattern, _) in &mut collar {
            *pattern = pattern.map(|p| [p[0] - middle, p[1] - edge]);
        }
        Laid {
            triangles: collar,
            garment,
            stand,
            half: (right - left) / 2.0,
        }
    }

    /// Where the place (`along`, `across`) of the pattern is, if the collar has it.
    fn at(&self, along: f32, across: f32) -> Option<glam::Vec3> {
        self.triangles.iter().find_map(|([a, b, c], p)| {
            let den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
            let l0 = ((b[1] - c[1]) * (along - c[0]) + (c[0] - b[0]) * (across - c[1])) / den;
            let l1 = ((c[1] - a[1]) * (along - c[0]) + (a[0] - c[0]) * (across - c[1])) / den;
            let l2 = 1.0 - l0 - l1;
            (l0 >= -1e-4 && l1 >= -1e-4 && l2 >= -1e-4).then(|| p[0] * l0 + p[1] * l1 + p[2] * l2)
        })
    }

    /// The most that a place of one side is from the mirror image of its twin, m.
    fn lopsided(&self) -> f32 {
        let mut most: f32 = 0.0;
        for k in 1..(self.half / 10.0) as i32 {
            for j in 0..=6 {
                let (along, across) = (k as f32 * 10.0, j as f32 * 10.0 + 2.0);
                if let (Some(a), Some(b)) = (self.at(along, across), self.at(-along, across)) {
                    most = most.max(a.distance(b * glam::Vec3::new(-1.0, 1.0, 1.0)));
                }
            }
        }
        most
    }

    /// The most that the fold line (at the height of the stand) turns from one centimetre of it
    /// to the next, degrees, along the back and the sides of the neck.
    fn kink(&self) -> f32 {
        let across = self.stand;
        let reach = (self.half * 0.6 / 10.0) as i32;
        let line: Vec<glam::Vec3> = (-reach..=reach)
            .filter_map(|k| self.at(k as f32 * 10.0, across))
            .collect();
        assert!(line.len() > 12, "the fold line has {} places", line.len());
        line.windows(3)
            .map(|w| (w[1] - w[0]).angle_between(w[2] - w[1]).to_degrees())
            .fold(0.0, f32::max)
    }

    /// The most that the collar's outer edge stands off the cloth of the garment, m.
    fn off_the_cloth(&self) -> f32 {
        let mut most: f32 = 0.0;
        for k in 0..=(self.half / 10.0) as i32 {
            for along in [k as f32 * 10.0, k as f32 * -10.0] {
                // The last place of the pattern on the way out.
                let outer = (30..=90)
                    .rev()
                    .find_map(|across| self.at(along, across as f32));
                let Some(p) = outer else { continue };
                let near = self
                    .garment
                    .iter()
                    .map(|&[a, b, c]| nearest(p, a, b, c))
                    .fold(f32::MAX, f32::min);
                most = most.max(near);
            }
        }
        most
    }
}

/// The distance from `p` to the triangle `a`, `b`, `c`.
fn nearest(p: glam::Vec3, a: glam::Vec3, b: glam::Vec3, c: glam::Vec3) -> f32 {
    let normal = (b - a).cross(c - a).normalize_or_zero();
    let on = p - normal * (p - a).dot(normal);
    let inside = [(a, b), (b, c), (c, a)]
        .iter()
        .all(|&(from, to)| (to - from).cross(on - from).dot(normal) >= 0.0);
    if inside {
        return p.distance(on);
    }
    [(a, b), (b, c), (c, a)]
        .iter()
        .map(|&(from, to)| {
            let t = ((p - from).dot(to - from) / (to - from).length_squared()).clamp(0.0, 1.0);
            p.distance(from.lerp(to, t))
        })
        .fold(f32::MAX, f32::min)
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
    let mut seams = cloth_seams(engine, &pieces);
    toile_sim::sew::free_gorge(engine, &pieces, &mut seams);
    let refined = toile_sim::sew::refine_laid(engine, &pieces, &mut seams);
    for fine in &refined {
        pieces[fine.piece].mesh = &fine.mesh;
        pieces[fine.piece].positions.clone_from(&fine.positions);
        pieces[fine.piece].interfacing.clear();
    }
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
    if label.starts_with("collarless") {
        back_is_alike(engine, &solver, label);
    }
    // The collar as it is laid.
    if let Some(leaf) = toile_sim::CollarLeaf::new(solver.setup(), |p| engine.worn(p)) {
        let collar = Laid::new(engine, &solver, &leaf);
        let [apart, turn, off] = [collar.lopsided(), collar.kink(), collar.off_the_cloth()];
        println!(
            "{label}: the laid collar: left and right {:.1} mm apart, its fold line turns {turn:.0}° at most, {:.1} mm off the garment at most",
            apart * 1e3,
            off * 1e3
        );
        // Both sides alike, no kink along the fold, and it lies on the garment.
        assert!(apart < 0.015, "{label}: left and right are {apart} m apart");
        assert!(turn < 22.0, "{label}: the fold line turns {turn}°");
        assert!(off < 0.015, "{label}: it stands {off} m off the garment");
    }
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

fn jacket(chart: &str, size: &str, shaping: &str) {
    let engine = design(
        "jacket",
        DesignSize::Chart {
            chart: chart.into(),
            size: size.into(),
        },
        &[("shaping", OptionValue::Choice(shaping.into()))],
    );
    let count = if shaping == "princess" { 13 } else { 11 };
    rests(
        &engine,
        engine.mannequin(),
        count,
        &format!("jacket {chart} {size}"),
        &[],
    );
}

/// The depth of the back between the armholes (3 to 26 cm under its top, on a grid of 5 mm) is
/// alike left and right: RMS under 6 mm, the limit of the shirt's upper back.
fn back_is_alike(engine: &Engine, solver: &CpuSolver, label: &str) {
    let setup = solver.setup();
    let back: Vec<[Vec3; 3]> = setup
        .pieces
        .iter()
        .filter(|p| {
            engine
                .piece(p.piece)
                .is_some_and(|q| q.name().to_lowercase().starts_with("back"))
        })
        .flat_map(|p| p.triangles.clone())
        .map(|t| {
            let v = setup.triangles[t as usize].v;
            [0, 1, 2].map(|k| solver.x[v[k] as usize])
        })
        .collect();
    let top = back.iter().flatten().map(|p| p.y).fold(f32::MIN, f32::max);
    let depth = |x: f32, y: f32| {
        back.iter()
            .filter_map(|&[a, b, c]| {
                let d = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
                let u = ((x - a.x) * (c.y - a.y) - (c.x - a.x) * (y - a.y)) / d;
                let v = ((b.x - a.x) * (y - a.y) - (x - a.x) * (b.y - a.y)) / d;
                (u >= 0.0 && v >= 0.0 && u + v <= 1.0)
                    .then_some(a.z + u * (b.z - a.z) + v * (c.z - a.z))
            })
            .reduce(f32::min)
    };
    let (mut sum, mut count) = (0.0, 0);
    for i in 0..28 {
        for j in 0..43 {
            let (x, y) = (0.005 + 0.005 * i as f32, top - 0.26 + 0.005 * j as f32);
            if let (Some(left), Some(right)) = (depth(x, y), depth(-x, y)) {
                sum += (left - right).powi(2);
                count += 1;
            }
        }
    }
    let unlike = (sum / count as f32).sqrt();
    println!(
        "{label}: left and right of the back {:.1} mm apart (RMS of {count})",
        unlike * 1e3
    );
    assert!(
        count > 500 && unlike < 6e-3,
        "{label}: left and right of the back are unlike"
    );
}

/// v2 ticket 46: the collarless jacket has no pressed fold, so the cloth round its armholes bends
/// less sharply.
fn collarless(chart: &str, size: &str, shaping: &str) {
    let engine = design(
        "jacket",
        DesignSize::Chart {
            chart: chart.into(),
            size: size.into(),
        },
        &[
            ("shaping", OptionValue::Choice(shaping.into())),
            ("neckline", OptionValue::Choice("collarless".into())),
        ],
    );
    let count = if shaping == "princess" { 12 } else { 10 };
    rests(
        &engine,
        engine.mannequin(),
        count,
        &format!("collarless jacket {chart} {size}"),
        &[],
    );
}

#[test]
fn the_womens_collarless_jacket_m_rests() {
    collarless("vn-women", "M", "princess");
}

#[test]
fn the_mens_collarless_jacket_xl_rests() {
    collarless("vn-men", "XL", "plain");
}

#[test]
fn the_womens_jacket_s_rests() {
    jacket("vn-women", "S", "princess");
}

#[test]
fn the_womens_jacket_m_rests() {
    jacket("vn-women", "M", "princess");
}

#[test]
fn the_womens_jacket_xl_rests() {
    jacket("vn-women", "XL", "princess");
}

#[test]
fn the_mens_jacket_s_rests() {
    jacket("vn-men", "S", "plain");
}

#[test]
fn the_mens_jacket_m_rests() {
    jacket("vn-men", "M", "plain");
}

#[test]
fn the_mens_jacket_xl_rests() {
    jacket("vn-men", "XL", "plain");
}

/// The pieces of each gorge seam, one on each side of the body.
const GORGE: [[&str; 2]; 2] = [
    ["lapelFrontLeft", "tailoredCollar"],
    ["lapelFrontRight", "tailoredCollar"],
];

/// The drape sews the collar round the neck only: its gorge, the seams to the turned part of the
/// lapels, is left open (the collar is laid along the lapels afterwards).
#[test]
fn free_gorge_takes_the_seams_of_the_gorge_and_no_others() {
    let engine = design(
        "jacket",
        DesignSize::Chart {
            chart: "vn-women".into(),
            size: "M".into(),
        },
        &[("shaping", OptionValue::Choice("princess".into()))],
    );
    let avatar = Avatar::new(engine.mannequin());
    let meshes: Vec<_> = mesh_inputs(&engine)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect();
    let pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|(id, mesh)| ClothPiece::placed_in(&engine, *id, mesh, 1, &avatar))
        .collect();
    let all = cloth_seams(&engine, &pieces);
    let mut seams = all.clone();
    toile_sim::sew::free_gorge(&engine, &pieces, &mut seams);
    let name = |i: usize| {
        let piece = engine.piece(pieces[i].piece).unwrap();
        piece.name().to_owned()
    };
    let mut removed: Vec<[String; 2]> = all
        .iter()
        .filter(|s| !seams.contains(s))
        .map(|s| {
            let mut pair = [name(s.a.piece), name(s.b.piece)];
            pair.sort();
            pair
        })
        .collect();
    removed.sort();
    // One on each side of the body; the neck's seams of the collar stay.
    assert_eq!(removed, GORGE.map(|p| p.map(str::to_owned)), "{removed:?}");
}

/// Hips far wider than the waist: the side seam flares as far as they need, and no further.
#[test]
fn the_jacket_rests_on_wide_hips() {
    let engine = design(
        "jacket",
        DesignSize::Body {
            measurements: Measurements {
                waist: 70.0,
                hip: 122.0,
                thigh: 66.0,
                ..design(
                    "jacket",
                    DesignSize::Chart {
                        chart: "vn-women".into(),
                        size: "M".into(),
                    },
                    &[],
                )
                .mannequin()
            },
        },
        &[],
    );
    rests(&engine, engine.mannequin(), 13, "jacket wide hips", &[]);
}

/// The finer cloth of a final picture goes on from the drape: the jacket stays where it is.
fn keeps(chart: &str, size: &str) {
    let mut engine = design(
        "jacket",
        DesignSize::Chart {
            chart: chart.into(),
            size: "M".into(),
        },
        &[],
    );
    let id = engine.snapshot().project.unwrap().designs[0].id;
    engine
        .apply(Command::SetDesignSize {
            design: id,
            size: DesignSize::Chart {
                chart: chart.into(),
                size: size.into(),
            },
            names: Default::default(),
        })
        .unwrap();
    let mut solver = CpuSolver::new(built(&engine, 1.0, false), SimParams::INTERACTIVE);
    assert!(settle(&mut solver, 3000).is_some());
    let finer = built(&engine, 0.5, false);
    let (mut state, _) = carry_state(solver.setup(), &solver.state(), &finer, &[]);
    finer.put_back(&mut state);
    let from = state.positions.clone();
    let mut fine = CpuSolver::new(finer, SimParams::INTERACTIVE);
    fine.set_state(&state);
    let mut before = from.clone();
    let mut largest: f32 = 0.0;
    for frame in 1..=60 {
        fine.frame();
        let step = before
            .iter()
            .zip(&fine.x)
            .map(|(a, b)| a.distance(*b))
            .fold(0.0, f32::max)
            * 1e3;
        largest = largest.max(step);
        if frame % 20 == 0 {
            println!("{chart} {size} frame {frame}: step {step:.1} mm");
        }
        before.copy_from_slice(&fine.x);
    }
    let mut far: Vec<f32> = from
        .iter()
        .zip(&fine.x)
        .map(|(a, b)| a.distance(*b))
        .collect();
    far.sort_by(f32::total_cmp);
    let most = far[far.len() * 99 / 100] * 1e3;
    println!("{chart} {size}: largest step {largest:.1} mm, 99 % within {most:.1} mm");
    assert!(largest < 30.0, "a vertex moved {largest} mm in a frame");
    assert!(
        most < 40.0,
        "1 % of the finer cloth went more than {most} mm"
    );
}

#[test]
fn the_finer_cloth_keeps_the_womens_jacket() {
    keeps("vn-women", "XL");
}

fn built(engine: &Engine, scale: f64, collide: bool) -> ClothSetup {
    let avatar = Avatar::new(engine.mannequin());
    let body = Arc::new(Body::of_shape(avatar.shape()));
    let meshes: Vec<_> = mesh_inputs_scaled(engine, &mut SeamCounts::default(), scale)
        .into_iter()
        .map(|(id, input)| (id, mesh(&input).unwrap()))
        .collect();
    let mut pieces: Vec<ClothPiece<'_>> = meshes
        .iter()
        .filter_map(|(id, mesh)| {
            let mut piece = ClothPiece::placed_in(engine, *id, mesh, 1, &avatar)?;
            piece.fabric = Fabric::from(&engine.piece_fabric(*id)?.0);
            Some(piece)
        })
        .collect();
    let mut seams = cloth_seams(engine, &pieces);
    toile_sim::sew::free_gorge(engine, &pieces, &mut seams);
    let refined = toile_sim::sew::refine_laid(engine, &pieces, &mut seams);
    for fine in &refined {
        pieces[fine.piece].mesh = &fine.mesh;
        pieces[fine.piece].positions.clone_from(&fine.positions);
        pieces[fine.piece].interfacing.clear();
    }
    unpin_sewn(&mut pieces, &seams);
    let mut folds = Folds::default();
    for (index, cloth) in pieces.iter_mut().enumerate() {
        if engine.worn(cloth.piece).is_none() {
            add_piece_folds(
                engine.piece(cloth.piece).unwrap(),
                &avatar,
                index,
                cloth,
                &mut folds,
            );
        }
    }
    lay(engine, &mut pieces, &seams, &mut folds);
    ClothSetup::folded(&pieces, &seams, &folds)
        .with_held(|piece| engine.worn(piece).is_some())
        .with_cloth_collision(collide)
        .with_body(body)
}
