//! The pattern for printing (v2 ticket 09): a T-shirt at its size and at S–XL, the project
//! unchanged, a piece on a fold, and a piece that is not in a design.

use std::collections::BTreeMap;

use super::*;
use crate::geometry::Point;
use crate::{Command, DesignNames};

fn names() -> DesignNames {
    DesignNames {
        design: "T-shirt".into(),
        fabric: "Cotton jersey".into(),
        pieces: BTreeMap::from([
            ("back".into(), "Back".into()),
            ("front".into(), "Front".into()),
            ("neckbandFront".into(), "Front neckband".into()),
            ("neckbandBack".into(), "Back neckband".into()),
            ("sleeveLeft".into(), "Left sleeve".into()),
            ("sleeveRight".into(), "Right sleeve".into()),
        ]),
    }
}

fn t_shirt(size: &str) -> Engine {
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
                size: size.into(),
            },
            options: BTreeMap::new(),
            names: names(),
        })
        .unwrap();
    engine
}

fn sizes() -> Vec<String> {
    ["S", "M", "L", "XL"].map(str::to_owned).to_vec()
}

/// The area of a closed polyline `[x0, y0, x1, y1, …]`, mm².
fn area(points: &[f64]) -> f64 {
    let n = points.len() / 2;
    (0..n)
        .map(|i| {
            let (a, b) = ((points[2 * i], points[2 * i + 1]), {
                let j = (i + 1) % n;
                (points[2 * j], points[2 * j + 1])
            });
            a.0 * b.1 - b.0 * a.1
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

fn pieces_variants(pattern: &Pattern) -> Vec<&[PatternVariant]> {
    pattern
        .pieces
        .iter()
        .map(|p| p.variants.as_slice())
        .collect()
}

fn bounds(points: &[f64]) -> (f64, f64, f64, f64) {
    let xs = points.iter().step_by(2).copied();
    let ys = points.iter().skip(1).step_by(2).copied();
    (
        xs.clone().fold(f64::INFINITY, f64::min),
        ys.clone().fold(f64::INFINITY, f64::min),
        xs.fold(f64::NEG_INFINITY, f64::max),
        ys.fold(f64::NEG_INFINITY, f64::max),
    )
}

#[test]
fn a_t_shirt_is_three_pieces_with_a_pair_of_sleeves_and_two_on_a_fold() {
    let engine = t_shirt("M");
    let pattern = engine.pattern(None).unwrap();
    assert!(pattern.sizes.is_empty());
    let summary: Vec<_> = pattern
        .pieces
        .iter()
        .map(|p| {
            (
                p.key.as_deref().unwrap(),
                p.name.as_str(),
                p.cut,
                p.mirrored,
                p.on_fold,
            )
        })
        .collect();
    assert_eq!(pattern.pieces[4].names, ["Left sleeve", "Right sleeve"]);
    assert_eq!(
        summary,
        [
            ("back", "Back", 1, false, true),
            ("front", "Front", 1, false, true),
            ("neckbandFront", "Front neckband", 1, false, true),
            ("neckbandBack", "Back neckband", 1, false, true),
            ("sleeve", "Left sleeve", 2, true, false),
        ]
    );
    for piece in &pattern.pieces {
        assert_eq!(piece.variants.len(), 1);
        let variant = &piece.variants[0];
        assert_eq!(variant.size.as_deref(), Some("M"));
        assert_eq!(variant.fold.is_some(), piece.on_fold);
        // The cutting line is outside the stitching line.
        let cutting = variant.cutting.as_ref().expect("a seam allowance");
        assert!(area(cutting) > area(&variant.stitch), "{}", piece.name);
        assert!(variant.grain[1] != variant.grain[3] || variant.grain[0] != variant.grain[2]);
    }
}

#[test]
fn the_cutting_line_of_a_piece_on_a_fold_stops_at_the_fold() {
    let engine = t_shirt("M");
    let pattern = engine.pattern(None).unwrap();
    let front = &pattern.pieces[1].variants[0];
    let [x0, y0, x1, y1] = front.fold.unwrap();
    // The fold line is the line x = 0 of the template, and the half is on one side of it.
    assert!((x0 - x1).abs() < 1e-9 && (y0 - y1).abs() > 100.0);
    let (min_x, _, max_x, _) = bounds(front.cutting.as_ref().unwrap());
    let (stitch_min, _, stitch_max, _) = bounds(&front.stitch);
    // Only on the real side: one of the two extremes is the fold line itself, the other is
    // the seam allowance outside the stitching line.
    let on_fold = (min_x - x0).abs() < 1e-6 || (max_x - x0).abs() < 1e-6;
    assert!(
        on_fold,
        "the cutting line reaches the fold line: {min_x} {max_x} {x0}"
    );
    assert!(
        (min_x - stitch_min).abs() < 1e-6 || (max_x - stitch_max).abs() > 5.0,
        "{min_x} {stitch_min} {max_x} {stitch_max}"
    );
}

#[test]
fn the_sizes_grade_outward_and_nest() {
    let engine = t_shirt("M");
    let pattern = engine.pattern(Some(&sizes())).unwrap();
    assert_eq!(pattern.sizes, sizes());
    assert_eq!(pattern.pieces.len(), 5);
    for piece in &pattern.pieces {
        let labels: Vec<_> = piece
            .variants
            .iter()
            .map(|v| v.size.clone().unwrap())
            .collect();
        assert_eq!(labels, sizes());
        let stitch: Vec<f64> = piece.variants.iter().map(|v| area(&v.stitch)).collect();
        let cutting: Vec<f64> = piece
            .variants
            .iter()
            .map(|v| area(v.cutting.as_ref().unwrap()))
            .collect();
        for sizes in [&stitch, &cutting] {
            assert!(
                sizes.windows(2).all(|w| w[0] < w[1]),
                "{}: {sizes:?}",
                piece.name
            );
        }
        // The same size as the design's gives the same pieces as the first call.
    }
    // The body's width and length grow outward from the fold line and the neck, so the box of
    // S is inside the box of XL.
    let front = &pattern.pieces[1];
    let small = bounds(&front.variants[0].stitch);
    let large = bounds(&front.variants[3].stitch);
    assert!(
        large.2 > small.2 && large.3 > small.3,
        "{small:?} {large:?}"
    );
    assert!((large.0 - small.0).abs() < 1e-6, "they share the fold line");
    assert!(large.1.abs() < 1e-6 && small.1.abs() < 1e-6, "and the top");
    for variants in pieces_variants(&pattern) {
        let boxes: Vec<_> = variants
            .iter()
            .map(|v| bounds(v.cutting.as_ref().unwrap()))
            .collect();
        assert!(
            boxes
                .windows(2)
                .all(|w| w[1].0 <= w[0].0 + 1e-6 && w[1].2 > w[0].2 && w[1].3 >= w[0].3 - 1e-6),
            "{boxes:?}"
        );
    }
}

#[test]
fn the_size_of_the_design_gives_the_same_pieces_in_both_calls() {
    let engine = t_shirt("L");
    let now = engine.pattern(None).unwrap();
    let graded = engine.pattern(Some(&sizes())).unwrap();
    for (a, b) in now.pieces.iter().zip(&graded.pieces) {
        let l = b
            .variants
            .iter()
            .find(|v| v.size.as_deref() == Some("L"))
            .unwrap();
        assert_eq!(a.variants[0].stitch, l.stitch, "{}", a.name);
        assert_eq!(a.variants[0].cutting, l.cutting, "{}", a.name);
    }
}

#[test]
fn making_the_pattern_changes_nothing() {
    let engine = t_shirt("M");
    let before = (engine.save(), engine.revision(), engine.snapshot());
    engine.pattern(Some(&sizes())).unwrap();
    engine.pattern(None).unwrap();
    assert_eq!(
        before,
        (engine.save(), engine.revision(), engine.snapshot())
    );
}

#[test]
fn a_piece_that_is_not_in_a_design_comes_once_as_it_is() {
    let mut engine = t_shirt("M");
    engine
        .apply(Command::AddPiece {
            points: vec![
                Point::new(0.0, 0.0),
                Point::new(100.0, 0.0),
                Point::new(100.0, 60.0),
                Point::new(0.0, 60.0),
            ],
            name: "Pocket".into(),
        })
        .unwrap();
    for asked in [None, Some(sizes())] {
        let pattern = engine.pattern(asked.as_deref()).unwrap();
        assert_eq!(pattern.pieces.len(), 6);
        let pocket = pattern.pieces.last().unwrap();
        assert_eq!(
            (pocket.name.as_str(), pocket.cut, pocket.key.clone()),
            ("Pocket 1", 1, None)
        );
        assert_eq!(pocket.variants.len(), 1);
        assert_eq!(pocket.variants[0].size, None);
        assert_eq!(area(&pocket.variants[0].stitch), 6000.0);
        // The default allowance (10 mm) all round.
        assert!((area(pocket.variants[0].cutting.as_ref().unwrap()) - 120.0 * 80.0).abs() < 200.0);
    }
}

#[test]
fn an_edited_design_is_graded_by_the_steps_of_its_template() {
    let mut engine = t_shirt("M");
    let snapshot = engine.snapshot();
    let design = &snapshot.project.as_ref().unwrap().designs[0];
    let piece = &snapshot.project.as_ref().unwrap().pieces[0];
    let point = piece.points[0].id;
    engine
        .apply(Command::MovePoints {
            points: vec![point],
            delta: Point::new(2.0, 0.0),
        })
        .unwrap();
    assert!(!engine.snapshot().project.as_ref().unwrap().designs[0].live);
    let _ = design;
    let pattern = engine.pattern(Some(&sizes())).unwrap();
    assert_eq!(
        pattern.pieces.len(),
        6,
        "all the project's pieces, as they are"
    );
    // Each piece as it is now, in every size (v2 ticket 33): the detach kept the template's.
    assert!(
        pattern
            .pieces
            .iter()
            .all(|p| p.variants.len() == 4 && p.key.is_none())
    );
}

#[test]
fn a_size_the_chart_does_not_have_and_no_project_are_errors() {
    let engine = t_shirt("M");
    assert!(matches!(
        engine.pattern(Some(&["XXXL".to_owned()])),
        Err(PatternError::Command(CommandError::SizeNotFound(_)))
    ));
    assert!(matches!(
        Engine::new().pattern(None),
        Err(PatternError::Command(CommandError::NoProject))
    ));
}

#[test]
fn a_line_with_a_fold_angle_is_a_fold_with_its_angle() {
    let mut engine = t_shirt("M");
    let front = engine.pattern(None).unwrap().pieces[1].variants[0].clone();
    let snapshot = engine.snapshot();
    let piece = &snapshot.project.unwrap().pieces[1];
    let id = piece.id;
    // A line 30 mm over the hem, in the stored piece's own coordinates.
    let (low_x, high_x, low_y) = piece.points.iter().fold(
        (f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
        |(a, b, c), p| (a.min(p.x), b.max(p.x), c.max(p.y)),
    );
    let at = low_y - 30.0;
    engine
        .apply(Command::AddInternalLine {
            piece: id,
            points: vec![Point::new(low_x + 40.0, at), Point::new(high_x - 40.0, at)],
        })
        .unwrap();
    let plain = engine.pattern(None).unwrap().pieces[1].variants[0].clone();
    assert_eq!(plain.lines.len(), front.lines.len() + 1);
    assert!(plain.folds.is_empty());
    let line = engine.snapshot().project.unwrap().pieces[1]
        .internal_lines
        .last()
        .unwrap()
        .id;
    engine
        .apply(Command::SetFoldAngle {
            lines: vec![line],
            angle: -180.0,
        })
        .unwrap();
    let folded = engine.pattern(None).unwrap().pieces[1].variants[0].clone();
    assert_eq!(folded.lines, front.lines);
    assert_eq!(folded.folds.len(), 1);
    assert_eq!(folded.folds[0].angle, -180.0);
    assert_eq!(folded.folds[0].points, *plain.lines.last().unwrap());
}
