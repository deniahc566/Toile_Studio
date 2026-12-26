//! v2 ticket 25: turned edges, draped as the app drapes them. A turned hem lies outside the
//! piece it is turned up on.
//!
//! With `TOILE_DUMP=<folder>` each case writes its cloth there. `-- --nocapture` prints numbers.

use std::collections::BTreeMap;
use std::sync::Arc;

use toile_avatar::Avatar;
use toile_engine::{Command, DesignNames, DesignSize, Engine};
use toile_mesher::{SeamCounts, mesh, mesh_inputs, mesh_inputs_scaled};
use toile_sim::collide::Collision;
use toile_sim::fold::{self, Folds};
use toile_sim::sew::seam_gaps;
use toile_sim::{
    Body, ClothPiece, ClothSetup, CpuSolver, Fabric, SimParams, add_piece_folds, carry_state,
    cloth_seams, gpu::RestWatch, lay, unpin_sewn,
};

fn design(template: &str, size: &str, details: &[(&str, &str)]) -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject { name: "T".into() })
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
    for &(attach, detail) in details {
        engine
            .apply(Command::SetDesignDetail {
                design: id,
                attach: attach.into(),
                detail: Some(detail.into()),
                names: BTreeMap::new(),
            })
            .unwrap();
    }
    engine
}

/// The strengths of the layer contacts of the design's folded pieces, soft ones and hard ones.
fn contacts(engine: &Engine) -> (usize, usize) {
    let avatar = Avatar::new(engine.mannequin());
    let mut folds = Folds::default();
    for (index, (id, input)) in mesh_inputs(engine).into_iter().enumerate() {
        let mesh = mesh(&input).unwrap();
        if let Some(mut cloth) = ClothPiece::placed_in(engine, id, &mesh, 1, &avatar) {
            add_piece_folds(
                engine.piece(id).unwrap(),
                &avatar,
                index,
                &mut cloth,
                &mut folds,
            );
        }
    }
    let soft = |c: &&(usize, toile_sim::fold::LayerContact)| c.1.strength < 0.5;
    let soft = folds.contacts.iter().filter(soft).count();
    (soft, folds.contacts.len() - soft)
}

/// The softness is on the turned fold itself: a copy of a piece keeps it, and another fold of the same kind has none.
#[test]
fn the_layers_of_a_turned_hem_are_held_softly_and_no_others() {
    let engine = design("t-shirt", "M", &[("armhole", "sleeve-turned")]);
    let (soft, hard) = contacts(&engine);
    assert!(soft > 0 && hard == 0, "{soft} soft, {hard} hard");
    // A fold of the same angle that the user draws is no turned hem.
    let mut engine = design("t-shirt", "M", &[]);
    let piece = engine.snapshot().project.unwrap().designs[0].pieces[0];
    // Across the back, from the middle to its side.
    let p = engine.piece(piece).unwrap();
    let across = |x: f64| {
        let mut point = p.point(p.outline().first().unwrap().start).unwrap();
        (point.x, point.y) = (x, 300.0);
        point
    };
    let points = vec![across(265.0), across(509.7)];
    engine
        .apply(Command::AddInternalLine { piece, points })
        .unwrap();
    let line = engine.piece(piece).unwrap().internal_lines()[0].id();
    engine
        .apply(Command::SetFoldAngle {
            lines: vec![line],
            angle: 180.0,
        })
        .unwrap();
    let (soft, hard) = contacts(&engine);
    assert!(soft == 0 && hard > 0, "{soft} soft, {hard} hard");
}

/// The cloth of the design as `crates/web/src/simulation.rs` builds it, meshed with `scale` times
/// its edge length.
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
    let seams = cloth_seams(engine, &pieces);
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

/// The cloth of the design at rest.
fn drape(engine: &Engine, name: &str) -> (CpuSolver, Option<usize>) {
    let mut solver = CpuSolver::new(built(engine, 1.0, false), SimParams::INTERACTIVE);
    // The app's rest rule (v2 ticket 19): it looks at how far the cloth goes.
    let mut watch = RestWatch::default();
    let frame_time = solver.params().frame_time;
    let rest = (1..=2500).find(|frame| {
        solver.frame();
        frame % 6 == 0 && watch.observe(&solver.motion(), frame_time)
    });
    if let Ok(folder) = std::env::var("TOILE_DUMP") {
        let mut bytes = Vec::new();
        bytes.extend((solver.x.len() as u32).to_le_bytes());
        for p in &solver.x {
            bytes.extend(p.to_array().iter().flat_map(|v| v.to_le_bytes()));
        }
        let indices = solver.setup().draw_indices();
        bytes.extend((indices.len() as u32 / 3).to_le_bytes());
        bytes.extend(indices.iter().flat_map(|v| v.to_le_bytes()));
        std::fs::write(format!("{folder}/{name}.bin"), bytes).unwrap();
    }
    (solver, rest)
}

/// The seams closed, the folds at their angle and no layer through the other.
fn check(engine: &Engine, name: &str, through_allowed: usize) {
    let (solver, rest) = drape(engine, name);
    let x = &solver.x;
    let gap = seam_gaps(solver.setup(), x).fold(0.0, f32::max) * 1e3;
    let angles: Vec<f32> = solver
        .setup()
        .hinges
        .iter()
        .filter(|h| fold::is_crease(h))
        .map(|h| {
            fold::fold_angle(h.v.map(|v| x[v as usize]))
                .to_degrees()
                .abs()
        })
        .collect();
    let mean = angles.iter().sum::<f32>() / angles.len() as f32;
    let (mut through, mut contacts) = (0, 0);
    for h in &solver.setup().hinges {
        if fold::is_fold(h) && !fold::is_crease(h) {
            let [p, a, b, c] = h.v.map(|v| x[v as usize]);
            let n = (b - a).cross(c - a).normalize_or_zero();
            let q = a + (b - a) * h.w[0] + (c - a) * h.w[1];
            contacts += 1;
            through += usize::from(n.dot(p - q) * h.w[2].signum() < 0.0);
        }
    }
    println!(
        "{name}: {} vertices, rest {rest:?}, seam {gap:.2} mm, creases {mean:.0} deg, through {through} of {contacts}",
        x.len()
    );
    assert!(rest.is_some(), "{name}: not at rest");
    assert!(gap < 1.0, "{name}: a seam is {gap} mm open");
    assert!(contacts > 0, "{name}: no layers");
    assert!(mean > 150.0, "{name}: the fold opened to {mean}");
    assert!(
        through <= through_allowed,
        "{name}: {through} of {contacts} through"
    );
}

#[test]
fn a_turned_sleeve_lies_on_the_t_shirt() {
    let engine = design("t-shirt", "M", &[("armhole", "sleeve-turned")]);
    check(&engine, "sleeve-t-shirt-m", 0);
}

#[test]
fn a_turned_hem_lies_on_the_skirt() {
    let engine = design("a-line-skirt", "M", &[("hem", "hem-turned-skirt")]);
    check(&engine, "skirt-hem-m", 0);
}

/// The turned part at the sizes and on the garments where hard contacts left the sleeve caught
/// under the arm.
#[test]
fn a_turned_sleeve_lies_at_other_sizes_and_on_other_garments() {
    for (template, size) in [("t-shirt", "S"), ("shift-dress", "M")] {
        let engine = design(template, size, &[("armhole", "sleeve-turned")]);
        check(&engine, &format!("sleeve-{template}-{size}"), 0);
    }
}

#[test]
fn a_turned_hem_lies_on_the_skirt_at_xl() {
    let engine = design("a-line-skirt", "XL", &[("hem", "hem-turned-skirt")]);
    check(&engine, "skirt-hem-xl", 0);
}

/// A piece cut on the fold has its fold line in two halves that stop short of each other at the
/// center front. The mesh edge between them is part of the fold: as an ordinary bending edge of
/// 1 mm, folded flat, it threw the finer cloth of a picture apart.
#[test]
fn the_fold_of_a_turned_hem_has_no_gap_at_the_center_front() {
    let engine = design("a-line-skirt", "M", &[("hem", "hem-turned-skirt")]);
    for scale in [1.0, 0.5] {
        let setup = built(&engine, scale, false);
        let line = setup
            .hinges
            .iter()
            .find(|h| fold::is_crease(h))
            .map(|h| setup.pattern[h.v[0] as usize][1])
            .unwrap();
        let on_line = |v: u32| (setup.pattern[v as usize][1] - line).abs() < 0.01;
        let unfolded = setup
            .hinges
            .iter()
            .filter(|h| !fold::is_fold(h) && on_line(h.v[0]) && on_line(h.v[1]))
            .count();
        assert_eq!(
            unfolded, 0,
            "scale {scale}: edges of the fold line that are no crease"
        );
    }
}

/// The two sides of a fold line are drawn with their own normals. The edge that joins the halves
/// of a turned line cut on the fold marked both sides at its ends, a nick at the center front.
#[test]
fn the_two_sides_of_a_turned_hem_stay_apart_in_the_drawing() {
    let engine = design("a-line-skirt", "M", &[("hem", "hem-turned-skirt")]);
    for scale in [1.0, 0.5] {
        let setup = built(&engine, scale, false);
        let crease = setup.hinges.iter().find(|h| fold::is_crease(h)).unwrap();
        let line = setup.pattern[crease.v[0] as usize][1];
        for (slot, p) in setup.pattern.iter().enumerate() {
            if (p[1] - line).abs() >= 0.01 {
                continue;
            }
            // Per side of the line, the side bits of this corner in its triangles.
            let mut marks = [None; 2];
            for t in &setup.triangles {
                let Some(k) = (0..3).find(|&k| t.v[k] as usize == slot) else {
                    continue;
                };
                let centre: f32 = (0..3)
                    .map(|j| setup.pattern[t.v[j] as usize][1])
                    .sum::<f32>()
                    / 3.0;
                let side = usize::from(centre > line);
                let mark = (t.v[3] >> k) & 1;
                assert_eq!(
                    *marks[side].get_or_insert(mark),
                    mark,
                    "scale {scale}: one side of the line, two normals at {p:?}"
                );
            }
            if let [Some(a), Some(b)] = marks {
                assert_ne!(a, b, "scale {scale}: both sides share a normal at {p:?}");
            }
        }
    }
}

/// What a turned part lies on finds the same place of a seam as the turned part does, or the
/// collision takes them for strangers there and pushes them apart.
#[test]
fn a_turned_part_and_what_it_lies_on_agree_about_the_seams() {
    for (template, size, detail) in [
        ("t-shirt", "XL", ("armhole", "sleeve-turned")),
        ("a-line-skirt", "M", ("hem", "hem-turned-skirt")),
    ] {
        let engine = design(template, size, &[detail]);
        let setup = built(&engine, 1.0, true);
        let collision = Collision::new(&setup).unwrap();
        let near = |slot: usize, seam: u32| {
            collision.seams[slot]
                .iter()
                .find(|s| s[0] == seam && f32::from_bits(s[1]) < 0.008)
                .map(|s| f32::from_bits(s[2]))
        };
        let mut worst = 0.0f32;
        for piece in &setup.pieces {
            let turned = |&s: &u32| setup.lies[s as usize] != setup.pattern[s as usize];
            for &t in piece.slots.iter().filter(|s| turned(s)) {
                for &b in piece.slots.iter().filter(|s| !turned(s)) {
                    let (p, q) = (setup.lies[t as usize], setup.pattern[b as usize]);
                    if (p[0] - q[0]).hypot(p[1] - q[1]) > 6.0 {
                        continue;
                    }
                    for seam in collision.seams[t as usize].map(|s| s[0]) {
                        if let (Some(x), Some(y)) = (near(t as usize, seam), near(b as usize, seam))
                        {
                            worst = worst.max((x - y).abs());
                        }
                    }
                }
            }
        }
        assert!(
            worst < 0.01,
            "{template}: places 6 mm apart are {} mm apart along a seam",
            worst * 1e3
        );
    }
}

/// The finer cloth of a final picture goes on from the drape: its turned hem stays where it is.
#[test]
fn the_finer_cloth_keeps_a_turned_hem() {
    for (template, detail) in [
        ("a-line-skirt", ("hem", "hem-turned-skirt")),
        ("t-shirt", ("armhole", "sleeve-turned")),
    ] {
        let engine = design(template, "M", &[detail]);
        let (solver, _) = drape(&engine, template);
        let finer = built(&engine, 0.5, false);
        let (mut state, _) = carry_state(solver.setup(), &solver.state(), &finer, &[]);
        finer.put_back(&mut state);
        let from = state.positions.clone();
        let mut fine = CpuSolver::new(finer, SimParams::INTERACTIVE);
        fine.set_state(&state);
        let mut before = from.clone();
        for frame in 1..=120 {
            fine.frame();
            let step = before
                .iter()
                .zip(&fine.x)
                .map(|(a, b)| a.distance(*b))
                .fold(0.0, f32::max)
                * 1e3;
            before.copy_from_slice(&fine.x);
            assert!(
                step < 30.0,
                "{template}: a vertex of the finer cloth moved {step} mm in frame {frame}"
            );
        }
        let mut far: Vec<f32> = from
            .iter()
            .zip(&fine.x)
            .map(|(a, b)| a.distance(*b))
            .collect();
        far.sort_by(f32::total_cmp);
        let most = far[far.len() * 99 / 100] * 1e3;
        assert!(
            most < 40.0,
            "{template}: 1 % of the finer cloth went more than {most} mm"
        );
    }
}

/// With the cloth collision on, what a turned part lies on is its neighbour there: judged by the
/// flat pattern, the turned part of a sleeve and the sleeve pushed each other apart where the
/// underarm seam closes, and the seam stayed open (75 mm on size XL).
#[test]
fn with_the_cloth_collision_a_turned_sleeve_closes_its_underarm_seam() {
    let engine = design("t-shirt", "XL", &[("armhole", "sleeve-turned")]);
    let mut solver = CpuSolver::new(built(&engine, 1.0, true), SimParams::INTERACTIVE);
    for _ in 0..200 {
        solver.frame();
    }
    let state = solver.state();
    let open = state
        .springs
        .iter()
        .map(|s| {
            let at = |k: usize| state.positions[s.v[k] as usize] * s.w[k];
            (at(0) + at(1) + at(2)).length()
        })
        .fold(0.0, f32::max)
        * 1e3;
    assert!(open < 10.0, "a seam is {open} mm open");
}
