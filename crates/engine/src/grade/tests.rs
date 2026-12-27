//! Sizes of a pattern of one's own (v2 ticket 33), through the commands of the engine.

use std::collections::BTreeMap;

use super::*;
use crate::design::{DesignNames, DesignSize};
use crate::geometry::Path;
use crate::piece::path_samples;
use crate::{Command, MirrorAxis, TracePart};

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn new_engine() -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
}

fn add(engine: &mut Engine, points: &[Point]) -> PieceId {
    engine
        .apply(Command::AddPiece {
            points: points.to_vec(),
            name: "Piece".into(),
        })
        .unwrap();
    engine.pieces().last().unwrap().id()
}

fn piece(engine: &Engine, id: PieceId) -> &Piece {
    engine.piece(id).unwrap()
}

fn start(engine: &Engine, id: PieceId, k: usize) -> PointId {
    piece(engine, id).outline()[k].start
}

fn table(engine: &mut Engine, names: &[&str], base: usize) {
    let sizes = names
        .iter()
        .map(|&name| SizeEntry {
            name: name.into(),
            from: engine
                .size_table()
                .and_then(|t| t.0.iter().position(|s| s == name)),
        })
        .collect();
    engine.apply(Command::SetSizes { sizes, base }).unwrap();
}

fn step(engine: &mut Engine, points: &[PointId], x: f64, y: f64) {
    engine
        .apply(Command::SetSteps {
            points: points.to_vec(),
            x: Some(x),
            y: Some(y),
            row: None,
        })
        .unwrap();
}

/// A 200 x 300 piece with a curve on its right side, in S, M and L; the right corners grow by
/// 10 mm a size in x, the bottom ones by 20 in y.
fn graded() -> (Engine, PieceId) {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 300.0), p(0.0, 300.0)],
    );
    let right = start(&engine, id, 1);
    engine
        .apply(Command::ConvertSegment {
            segment: right,
            kind: crate::SegmentKind::Cubic,
        })
        .unwrap();
    engine
        .apply(Command::MoveHandle {
            segment: right,
            handle: crate::HandleEnd::Start,
            position: p(240.0, 80.0),
        })
        .unwrap();
    table(&mut engine, &["S", "M", "L"], 1);
    let [_, b, c, d] = [0, 1, 2, 3].map(|k| start(&engine, id, k));
    step(&mut engine, &[b], 10.0, 0.0);
    step(&mut engine, &[c], 10.0, 20.0);
    step(&mut engine, &[d], 0.0, 20.0);
    (engine, id)
}

/// The outline of each piece on screen in the size `size`.
fn outlines(engine: &Engine, size: usize) -> BTreeMap<PieceId, Path> {
    engine
        .nest()
        .into_iter()
        .filter(|(s, _)| *s == size)
        .map(|(_, piece)| (piece.id(), piece.path()))
        .collect()
}

/// The farthest that a place of one outline is from the other, mm.
fn apart(a: &Path, b: &Path) -> f64 {
    let one = |a: &Path, b: &Path| {
        path_samples(a)
            .into_iter()
            .step_by(4)
            .map(|q| b.distance_to(q, 0.001))
            .fold(0.0, f64::max)
    };
    one(a, b).max(one(b, a))
}

#[track_caller]
fn same_sizes(engine: &Engine, before: &[BTreeMap<PieceId, Path>], id: PieceId, within: f64) {
    for (size, old) in before.iter().enumerate() {
        let now = &outlines(engine, size)[&id];
        let d = apart(&old[&id], now);
        assert!(d <= within, "size {size}: {d} mm");
    }
}

fn all_sizes(engine: &Engine) -> Vec<BTreeMap<PieceId, Path>> {
    (0..engine.size_table().unwrap().0.len())
        .map(|s| outlines(engine, s))
        .collect()
}

fn corner(engine: &Engine, id: PieceId, size: usize, point: PointId) -> Point {
    let (_, sized) = engine
        .nest()
        .into_iter()
        .find(|(s, q)| *s == size && q.id() == id)
        .unwrap();
    sized.point(point).unwrap()
}

#[test]
fn a_step_moves_a_point_by_equal_steps_and_the_shown_size_is_what_the_3d_view_reads() {
    let (mut engine, id) = graded();
    let c = start(&engine, id, 2);
    assert_eq!(corner(&engine, id, 0, c), p(190.0, 280.0));
    assert_eq!(corner(&engine, id, 1, c), p(200.0, 300.0));
    assert_eq!(corner(&engine, id, 2, c), p(210.0, 320.0));
    assert_eq!(
        engine.sized().piece(id).unwrap().point(c),
        Some(p(200.0, 300.0))
    );
    let revision = engine.revision();
    engine.apply(Command::ShowSize { size: 2 }).unwrap();
    assert_eq!(
        engine.sized().piece(id).unwrap().point(c),
        Some(p(210.0, 320.0))
    );
    assert_eq!(
        piece(&engine, id).point(c),
        Some(p(200.0, 300.0)),
        "the drawn size stays"
    );
    assert_eq!(engine.sized().revision(), revision + 1);
    engine.apply(Command::Undo).unwrap();
    assert_eq!(
        engine.sized().piece(id).unwrap().point(c),
        Some(p(200.0, 300.0))
    );
}

#[test]
fn one_step_between_two_sizes_moves_the_sizes_beyond_it() {
    let (mut engine, id) = graded();
    table(&mut engine, &["S", "M", "L", "XL"], 1);
    let c = start(&engine, id, 2);
    assert_eq!(
        corner(&engine, id, 3, c),
        p(220.0, 340.0),
        "a new size goes on"
    );
    engine
        .apply(Command::SetSteps {
            points: vec![c],
            x: Some(30.0),
            y: Some(20.0),
            row: Some(1),
        })
        .unwrap();
    assert_eq!(corner(&engine, id, 2, c), p(230.0, 320.0));
    assert_eq!(corner(&engine, id, 3, c), p(240.0, 340.0));
    assert_eq!(corner(&engine, id, 0, c), p(190.0, 280.0));
}

#[test]
fn a_change_of_the_table_keeps_the_patterns_of_the_sizes_that_stay() {
    let (mut engine, id) = graded();
    let before = all_sizes(&engine);
    // L becomes the base: the drawn piece is size L.
    table(&mut engine, &["S", "M", "L"], 2);
    let c = start(&engine, id, 2);
    assert_eq!(piece(&engine, id).point(c), Some(p(210.0, 320.0)));
    same_sizes(&engine, &before, id, 0.01);
    // Without S.
    let sizes = vec![
        SizeEntry {
            name: "M".into(),
            from: Some(1),
        },
        SizeEntry {
            name: "Large".into(),
            from: Some(2),
        },
    ];
    engine.apply(Command::SetSizes { sizes, base: 0 }).unwrap();
    assert!(apart(&outlines(&engine, 0)[&id], &before[1][&id]) < 0.01);
    assert!(apart(&outlines(&engine, 1)[&id], &before[2][&id]) < 0.01);
    engine
        .apply(Command::SetSizes {
            sizes: vec![],
            base: 0,
        })
        .unwrap();
    assert!(engine.size_table().is_none() && engine.nest().is_empty());
}

#[test]
fn a_new_point_keeps_the_shape_of_every_size() {
    let (mut engine, id) = graded();
    let before = all_sizes(&engine);
    for k in [1, 0] {
        let segment = start(&engine, id, k);
        engine
            .apply(Command::InsertPoint { segment, t: 0.4 })
            .unwrap();
        same_sizes(&engine, &before, id, 0.01);
    }
}

#[test]
fn a_moved_point_keeps_its_steps_and_a_deleted_one_loses_them() {
    let (mut engine, id) = graded();
    let c = start(&engine, id, 2);
    engine
        .apply(Command::MovePoints {
            points: vec![c],
            delta: p(5.0, 5.0),
        })
        .unwrap();
    assert_eq!(corner(&engine, id, 2, c), p(215.0, 325.0));
    engine
        .apply(Command::DeletePoints { points: vec![c] })
        .unwrap();
    assert_eq!(piece(&engine, id).outline().len(), 3);
    assert_eq!(engine.steps_of(c), None);
}

#[test]
fn a_cut_keeps_every_size_and_its_seam_fits_and_the_join_gives_it_back() {
    let (mut engine, id) = graded();
    let before = all_sizes(&engine);
    engine
        .apply(Command::CutPiece {
            piece: id,
            points: vec![p(0.0, 100.0), p(100.0, 130.0), p(150.0, 0.0)],
        })
        .unwrap();
    let project = engine.snapshot().project.unwrap();
    assert_eq!(project.grading.as_ref().unwrap().gaps, []);
    let parts: Vec<PieceId> = engine.pieces().map(Piece::id).collect();
    assert_eq!(parts.len(), 2);
    // The two parts together have the area of the piece in each size.
    for (size, before) in before.iter().enumerate() {
        let area = |path: &Path| path.signed_area().abs();
        let sum: f64 = outlines(&engine, size).values().map(area).sum();
        let whole = area(&before[&id]);
        assert!(
            (sum - whole).abs() < 0.005 * whole,
            "size {size}: {sum} {whole}"
        );
    }
    let seam = project.seams[0].id;
    engine.apply(Command::JoinSeam { seam }).unwrap();
    same_sizes(&engine, &before, id, 0.5);
}

#[test]
fn a_turned_mirrored_or_copied_piece_turns_its_steps() {
    let (mut engine, id) = graded();
    let c = start(&engine, id, 2);
    let steps = |engine: &Engine| engine.steps_of(c).unwrap()[2];
    engine
        .apply(Command::RotatePieces {
            pieces: vec![id],
            angle: 90.0,
        })
        .unwrap();
    assert_eq!(steps(&engine), p(-20.0, 10.0));
    engine
        .apply(Command::MirrorPieces {
            pieces: vec![id],
            axis: MirrorAxis::Horizontal,
        })
        .unwrap();
    assert_eq!(steps(&engine), p(20.0, 10.0));
    engine
        .apply(Command::DuplicatePieces { pieces: vec![id] })
        .unwrap();
    let copy = engine.pieces().last().unwrap().id();
    let shape = |engine: &Engine, id: PieceId, size: usize| {
        let path = outlines(engine, size).remove(&id).unwrap();
        path.bounds()
    };
    for size in 0..3 {
        let (a, b) = (shape(&engine, id, size), shape(&engine, copy, size));
        assert!((a.width() - b.width()).abs() < 1e-6 && (a.height() - b.height()).abs() < 1e-6);
    }
}

#[test]
fn a_point_on_the_fold_never_leaves_it_and_unfold_mirrors_the_steps() {
    let (mut engine, id) = graded();
    let [a, b, _, d] = [0, 1, 2, 3].map(|k| start(&engine, id, k));
    // The left side (from d to a) is the fold.
    engine.apply(Command::SetFold { segment: d }).unwrap();
    step(&mut engine, &[a, d], 7.0, 5.0);
    assert_eq!(engine.steps_of(a).unwrap()[2], p(0.0, 5.0));
    assert_eq!(corner(&engine, id, 2, d).x, 0.0);
    engine.apply(Command::Unfold { piece: id }).unwrap();
    for size in 0..3 {
        let bounds = outlines(&engine, size)[&id].bounds();
        assert!(
            (bounds.min.x + bounds.max.x).abs() < 1e-6,
            "size {size}: {bounds:?}"
        );
    }
    assert_eq!(engine.steps_of(b).unwrap()[2].x, 10.0);
}

#[test]
fn darts_and_inner_lines_follow_the_outline() {
    let (mut engine, id) = graded();
    let [a, _, c, _] = [0, 1, 2, 3].map(|k| start(&engine, id, k));
    engine
        .apply(Command::AddDart {
            segment: c,
            position: 100.0,
            width: 30.0,
            length: 80.0,
            angle: 0.0,
        })
        .unwrap();
    engine
        .apply(Command::AddInternalLine {
            piece: id,
            points: vec![p(20.0, 150.0), p(150.0, 150.0)],
        })
        .unwrap();
    engine
        .apply(Command::AddNotch {
            segment: a,
            fraction: 0.5,
        })
        .unwrap();
    let dart = piece(&engine, id).darts()[0].points();
    let line = piece(&engine, id).internal_lines()[0].points()[1];
    for (k, point) in dart.into_iter().enumerate() {
        // The bottom edge goes down by 20 mm a size; its dart with it: the mouth on the edge,
        // the apex (80 mm up) by less.
        let moved = sub(corner(&engine, id, 2, point), corner(&engine, id, 1, point));
        let least = if k == 1 { 10.0 } else { 19.999 };
        assert!(moved.y > least && moved.y <= 20.001, "{moved:?}");
    }
    let moved = sub(corner(&engine, id, 2, line), corner(&engine, id, 1, line));
    assert!(
        moved.x > 3.0 && moved.x < 11.0 && moved.y > 4.0 && moved.y < 16.0,
        "{moved:?}"
    );
    // And it stays a dart in every size: the file opens again with the sizes.
    let bytes = engine.save().unwrap();
    let mut again = Engine::new();
    again.load(&bytes).unwrap();
    assert_eq!(all_sizes(&again), all_sizes(&engine));
}

#[test]
fn a_rounded_corner_and_a_traced_piece_have_sizes() {
    let (mut engine, id) = graded();
    let c = start(&engine, id, 2);
    engine
        .apply(Command::RoundCorner {
            point: c,
            radius: 20.0,
            sewn: false,
        })
        .unwrap();
    for size in 0..3 {
        let bounds = outlines(&engine, size)[&id].bounds();
        let want = 300.0 + 20.0 * (size as f64 - 1.0);
        assert!(
            (bounds.height() - want).abs() < 0.5,
            "size {size}: {bounds:?}"
        );
    }
    let top = start(&engine, id, 0);
    engine
        .apply(Command::TracePiece {
            parts: vec![TracePart {
                piece: id,
                edge: Some(top),
                line: None,
                offset: 0.0,
            }],
            width: 50.0,
            sew: true,
            name: "Facing".into(),
        })
        .unwrap();
    let new = engine.pieces().last().unwrap().id();
    let width = |size| outlines(&engine, size)[&new].bounds().width();
    assert!(
        (width(2) - width(1) - 10.0).abs() < 1.5,
        "{} {}",
        width(2),
        width(1)
    );
    let gaps = engine.snapshot().project.unwrap().grading.unwrap().gaps;
    assert!(gaps.iter().all(|g| g.mm.abs() < 5.0), "{gaps:?}");
}

#[test]
fn a_seam_that_does_not_fit_in_a_size_is_listed_with_its_length() {
    let (mut engine, id) = graded();
    let other = add(
        &mut engine,
        &[
            p(400.0, 0.0),
            p(600.0, 0.0),
            p(600.0, 300.0),
            p(400.0, 300.0),
        ],
    );
    let span = |engine: &Engine, id: PieceId| {
        crate::EdgeSpan::new(id, start(engine, id, 2), start(engine, id, 3))
    };
    let (a, b) = (span(&engine, id), span(&engine, other));
    engine.apply(Command::AddSeam { a, b }).unwrap();
    let gaps = engine.snapshot().project.unwrap().grading.unwrap().gaps;
    // The graded bottom is 190 / 200 / 210 mm; the other one 200 in every size.
    let sizes: Vec<(usize, f64)> = gaps.iter().map(|g| (g.size, g.mm.round())).collect();
    assert_eq!(sizes, [(0, -10.0), (2, 10.0)]);
    let from = start(&engine, id, 0);
    engine
        .apply(Command::CopyPieceSteps {
            from: id,
            to: other,
            flip_x: false,
            flip_y: false,
        })
        .unwrap();
    assert_eq!(engine.snapshot().project.unwrap().grading.unwrap().gaps, []);
    let to = start(&engine, other, 0);
    engine
        .apply(Command::CopySteps {
            from: start(&engine, id, 1),
            to: vec![to, from],
            flip_x: true,
            flip_y: false,
        })
        .unwrap();
    assert_eq!(engine.steps_of(to).unwrap()[2], p(-10.0, 0.0));
}

#[test]
fn a_drag_in_one_size_moves_every_size_or_that_size_only() {
    let (mut engine, id) = graded();
    let a = start(&engine, id, 0);
    let drag = |engine: &mut Engine, all: bool| {
        engine
            .apply(Command::MoveSizePoints {
                points: vec![a],
                size: 2,
                delta: p(-6.0, 0.0),
                all,
            })
            .unwrap();
    };
    drag(&mut engine, true);
    assert_eq!(
        engine.steps_of(a).unwrap(),
        [p(6.0, 0.0), p(0.0, 0.0), p(-6.0, 0.0)]
    );
    drag(&mut engine, false);
    assert_eq!(
        engine.steps_of(a).unwrap(),
        [p(6.0, 0.0), p(0.0, 0.0), p(-12.0, 0.0)]
    );
}

fn design_names() -> DesignNames {
    DesignNames {
        design: "Design".into(),
        fabric: "Cotton".into(),
        pieces: BTreeMap::new(),
    }
}

fn add_design(engine: &mut Engine, template: &str, size: &str) -> crate::id::DesignId {
    engine
        .apply(Command::AddDesign {
            template: template.into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: size.into(),
            },
            options: BTreeMap::new(),
            names: design_names(),
        })
        .unwrap();
    engine.shown_design().unwrap()
}

/// The pieces of a live design drafted at `size`, by name.
fn drafted_at(template: &str, size: &str) -> BTreeMap<String, Piece> {
    let mut engine = new_engine();
    add_design(&mut engine, template, size);
    engine
        .pieces()
        .map(|p| (p.name().to_owned(), p.clone()))
        .collect()
}

/// The outline of a piece with its anchor at the origin.
fn anchored(piece: &Piece) -> Path {
    let mut piece = piece.clone();
    let at = super::anchor(&piece);
    piece.translate(p(-at.x, -at.y));
    piece.path()
}

/// Every template, from two base sizes: each size of the detached design is the template's own
/// draft of that size.
#[test]
fn a_detached_design_has_the_sizes_that_its_template_drafts() {
    let mut worst: f64 = 0.0;
    for template in crate::template::templates() {
        for base in ["M", "XL"] {
            let mut engine = new_engine();
            add_design(&mut engine, &template.id, base);
            // Any edit of the pattern takes the design off its template.
            let pieces: Vec<PieceId> = engine.pieces().map(Piece::id).collect();
            engine
                .apply(Command::SetAllowance {
                    pieces: pieces.clone(),
                    width: 12.0,
                })
                .unwrap();
            let names = engine.size_table().unwrap().0.to_vec();
            assert_eq!(names, ["S", "M", "L", "XL"], "{}", template.id);
            for (size, name) in names.iter().enumerate() {
                let want = drafted_at(&template.id, name);
                for (s, sized) in engine.nest() {
                    if s != size {
                        continue;
                    }
                    let d = apart(&anchored(&sized), &anchored(&want[sized.name()]));
                    assert!(
                        d < 0.05,
                        "{} {base} {name} {}: {d} mm",
                        template.id,
                        sized.name()
                    );
                    worst = worst.max(d);
                }
                assert_eq!(engine.nest().len(), names.len() * want.len());
            }
            engine.apply(Command::Undo).unwrap();
            assert!(engine.size_table().is_none(), "undo gives the design back");
            assert!(engine.pieces().all(|p| p.size_count() == 0));
        }
    }
    println!("largest difference from a template's draft: {worst} mm");
}

#[test]
fn the_edit_that_detaches_is_in_every_size_and_grade_by_hand_takes_the_template_sizes() {
    let mut engine = new_engine();
    add_design(&mut engine, "t-shirt", "M");
    assert_eq!(
        engine.apply(Command::ShowSize { size: 0 }),
        Err(CommandError::Grade("error.gradeTemplate"))
    );
    let point = engine.pieces().next().unwrap().outline()[0].start;
    engine
        .apply(Command::MovePoints {
            points: vec![point],
            delta: p(0.0, -8.0),
        })
        .unwrap();
    let steps = engine.steps_of(point).unwrap();
    assert!(steps.iter().any(|s| s.x != 0.0 || s.y != 0.0));
    engine.apply(Command::Undo).unwrap();
    engine.apply(Command::GradeByHand).unwrap();
    assert_eq!(engine.steps_of(point).unwrap(), steps);
    assert!(!engine.snapshot().project.unwrap().designs[0].live);
    // The body goes with the size.
    let medium = engine.mannequin();
    engine.apply(Command::ShowSize { size: 3 }).unwrap();
    assert!(engine.mannequin().bust > medium.bust);
    engine.apply(Command::ShowSize { size: 1 }).unwrap();
    assert_eq!(engine.mannequin(), medium);
}

#[test]
fn a_file_of_version_21_opens_without_sizes() {
    let (engine, _) = graded();
    let mut file: serde_json::Value = serde_json::from_slice(&engine.save().unwrap()).unwrap();
    file["version"] = 21.into();
    file["project"].as_object_mut().unwrap().remove("grading");
    for piece in file["project"]["pieces"].as_array_mut().unwrap() {
        let piece = piece.as_object_mut().unwrap();
        piece.remove("steps");
        piece.remove("bends");
    }
    let mut again = Engine::new();
    again.load(file.to_string().as_bytes()).unwrap();
    assert!(again.size_table().is_none());
    assert_eq!(again.pieces().count(), 1);
}

#[test]
fn the_printed_pattern_takes_the_sizes_of_the_table() {
    let (mut engine, _) = graded();
    let sizes: Vec<String> = ["S", "M", "L"].map(String::from).to_vec();
    let widest = |variant: &crate::PatternVariant| {
        let x = variant.stitch.iter().step_by(2);
        x.fold(0.0f64, |m, &x| m.max(x))
    };
    let pattern = engine.pattern(Some(&sizes)).unwrap();
    let variants = &pattern.pieces[0].variants;
    let names: Vec<_> = variants.iter().map(|v| v.size.clone().unwrap()).collect();
    assert_eq!(names, sizes);
    assert!(
        widest(&variants[0]) < widest(&variants[1]) && widest(&variants[1]) < widest(&variants[2])
    );
    engine.apply(Command::ShowSize { size: 2 }).unwrap();
    let now = engine.pattern(None).unwrap();
    assert_eq!(now.pieces[0].variants.len(), 1);
    assert_eq!(now.pieces[0].variants[0].size.as_deref(), Some("L"));
    assert_eq!(now.pieces[0].variants[0].stitch, variants[2].stitch);
}

#[test]
fn a_dart_move_and_a_slash_of_a_graded_dress_keep_every_size() {
    let mut engine = new_engine();
    add_design(&mut engine, "shift-dress", "M");
    engine.apply(Command::GradeByHand).unwrap();
    let front = engine
        .pieces()
        .find(|p| p.name() == "front")
        .unwrap()
        .clone();
    let gaps = |engine: &Engine| engine.snapshot().project.unwrap().grading.unwrap().gaps;
    assert_eq!(gaps(&engine), [], "the template fits in every size");
    let [n, s] = [0, 1].map(|i| front.point(front.outline()[i].start).unwrap());
    let at = front.outline_distance(n.lerp(s, 0.5));
    engine
        .apply(Command::MoveDart {
            piece: front.id(),
            dart: front.darts()[0].id(),
            at,
            share: 1.0,
        })
        .unwrap();
    assert_eq!(gaps(&engine), [], "after the dart move");
    // A slash opens a sewn edge: in each size by as much as in the base size; exactly when the
    // parts move apart, and within 3 mm when they turn (about the base size's closed end).
    for (amount, parallel, near) in [(20.0, true, 0.01), (9.0, false, 3.0)] {
        engine
            .apply(Command::SlashSpread {
                piece: front.id(),
                lines: Vec::new(),
                count: 1,
                across: false,
                flip: false,
                amounts: vec![amount],
                parallel,
                smooth: true,
            })
            .unwrap();
        let project = engine.project.as_ref().unwrap();
        let opened = gaps(&engine);
        assert!(!opened.is_empty());
        for gap in opened {
            let seam = project.seams.iter().find(|s| s.id == gap.seam).unwrap();
            let base = project.sewn_length(&seam.a) - project.sewn_length(&seam.b);
            assert!(
                (gap.mm - base).abs() < near,
                "size {}: {} mm against {base} mm in the base size",
                gap.size,
                gap.mm
            );
        }
        engine.apply(Command::Undo).unwrap();
    }
}

#[test]
fn the_first_drag_of_a_nest_point_is_an_undo_step_and_esc_takes_it_back() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(100.0, 0.0), p(100.0, 100.0), p(0.0, 100.0)],
    );
    table(&mut engine, &["S", "M", "L"], 1);
    let c = start(&engine, id, 2);
    let drag = |engine: &mut Engine| {
        engine.apply(Command::BeginGesture).unwrap();
        engine
            .apply(Command::MoveSizePoints {
                points: vec![c],
                size: 2,
                delta: p(5.0, 0.0),
                all: true,
            })
            .unwrap();
    };
    drag(&mut engine);
    let snapshot = engine.apply(Command::CancelGesture).unwrap();
    assert_eq!(engine.steps_of(c).unwrap()[2], p(0.0, 0.0), "Esc");
    assert_eq!(snapshot.undo.as_deref(), Some("undo.setSizes"));
    drag(&mut engine);
    let snapshot = engine.apply(Command::CommitGesture).unwrap();
    assert_eq!(snapshot.undo.as_deref(), Some("undo.gradePoints"));
    engine.apply(Command::Undo).unwrap();
    assert_eq!(engine.steps_of(c).unwrap()[2], p(0.0, 0.0));
}

fn reopens(engine: &Engine) -> Engine {
    let bytes = engine.save().unwrap();
    let mut again = Engine::new();
    again.load(&bytes).unwrap();
    again
}

#[test]
fn a_piece_drawn_beside_the_only_design_is_graded_by_its_table() {
    let mut engine = new_engine();
    add_design(&mut engine, "t-shirt", "M");
    engine.apply(Command::GradeByHand).unwrap();
    let id = add(
        &mut engine,
        &[p(0.0, 900.0), p(100.0, 900.0), p(100.0, 1000.0)],
    );
    let b = start(&engine, id, 1);
    step(&mut engine, &[b], 4.0, 0.0);
    assert_eq!(corner(&engine, id, 3, b), p(108.0, 900.0));
    assert_eq!(engine.steps_of(b).unwrap().len(), 4);
    let now = all_sizes(&engine);
    same_sizes(&reopens(&engine), &now, id, 0.001);
}

#[test]
fn a_piece_of_no_design_beside_two_designs_has_no_sizes_and_the_file_opens() {
    let mut engine = new_engine();
    let first = add_design(&mut engine, "t-shirt", "M");
    engine.apply(Command::GradeByHand).unwrap();
    let second = add_design(&mut engine, "t-shirt", "M");
    engine.apply(Command::GradeByHand).unwrap();
    table(&mut engine, &["S", "M", "L"], 1);
    // A trace that is not sewn on a design on its template is in no design.
    add_design(&mut engine, "a-line-skirt", "M");
    let source = engine.pieces().last().unwrap().clone();
    let before = engine.pieces().count();
    engine
        .apply(Command::TracePiece {
            parts: vec![TracePart {
                piece: source.id(),
                edge: Some(source.outline()[0].start),
                line: None,
                offset: 0.0,
            }],
            width: 40.0,
            sew: false,
            name: "Band".into(),
        })
        .unwrap();
    assert_eq!(engine.pieces().count(), before + 1);
    let loose = engine.pieces().last().unwrap().clone();
    for (design, k) in [(first, 0), (second, 1)] {
        engine.apply(Command::ShowDesign { design }).unwrap();
        let point = loose.outline()[k].start;
        assert_eq!(
            engine.apply(Command::SetSteps {
                points: vec![point],
                x: Some(2.0),
                y: Some(0.0),
                row: None,
            }),
            Err(CommandError::Grade("error.gradeLoose"))
        );
    }
    reopens(&engine);
}

/// The graded piece with a dart on its bottom edge, which grows more to the left than to the right.
fn darted() -> (Engine, PieceId) {
    let (mut engine, id) = graded();
    let [c, d] = [2, 3].map(|k| start(&engine, id, k));
    step(&mut engine, &[d], -40.0, 20.0);
    engine
        .apply(Command::AddDart {
            segment: c,
            position: 60.0,
            width: 30.0,
            length: 80.0,
            angle: 0.0,
        })
        .unwrap();
    (engine, id)
}

fn legs(engine: &Engine, id: PieceId, size: usize) -> Vec<(f64, f64)> {
    let darts = piece(engine, id).darts().to_vec();
    darts
        .iter()
        .map(|dart| {
            let [s, a, e] = dart.points().map(|q| corner(engine, id, size, q));
            (a.distance(s), a.distance(e))
        })
        .collect()
}

#[track_caller]
fn equal_legs(engine: &Engine, id: PieceId) {
    for size in 0..3 {
        for (one, other) in legs(engine, id, size) {
            assert!((one - other).abs() < 0.05, "size {size}: {one} {other}");
        }
    }
}

#[test]
fn a_dart_added_by_hand_and_then_changed_has_equal_legs_in_every_size() {
    let (mut engine, id) = darted();
    equal_legs(&engine, id);
    let dart = piece(&engine, id).darts()[0].id();
    engine
        .apply(Command::SetDart {
            dart,
            position: 120.0,
            width: 20.0,
            length: 90.0,
            angle: 0.0,
        })
        .unwrap();
    equal_legs(&engine, id);
}

#[test]
fn a_dart_added_by_hand_and_moved_leaves_no_notch_in_any_size() {
    for share in [1.0, 0.5] {
        let (mut engine, id) = darted();
        let [a, b, c] = piece(&engine, id).darts()[0].points();
        let apex: Vec<Point> = (0..3).map(|s| corner(&engine, id, s, b)).collect();
        let ends: Vec<Point> = [a, c]
            .iter()
            .map(|&q| piece(&engine, id).point(q).unwrap())
            .collect();
        engine
            .apply(Command::MoveDart {
                piece: id,
                dart: piece(&engine, id).darts()[0].id(),
                at: 100.0,
                share,
            })
            .unwrap();
        let now = piece(&engine, id);
        equal_legs(&engine, id);
        for (size, apex) in apex.iter().enumerate() {
            // The bottom edge is at this height in the size.
            let bottom = 300.0 + 20.0 * (size as f64 - 1.0);
            for (k, &q) in [a, c].iter().enumerate() {
                // An end that stayed on the bottom edge is on it in every size.
                if now.point(q) == Some(ends[k]) {
                    let at = corner(&engine, id, size, q);
                    assert!((at.y - bottom).abs() < 0.05, "{share} {size}: {at:?}");
                }
            }
            if share < 1.0 {
                for dart in now.darts() {
                    let tip = corner(&engine, id, size, dart.points()[1]);
                    let d = tip.distance(*apex);
                    assert!(d < 25.5, "{size}: apex {d} mm from the pivot");
                }
            }
        }
    }
}

#[test]
fn a_band_traced_over_two_pieces_grows_by_the_steps_of_both() {
    let mut engine = new_engine();
    let square = |x: f64| {
        [
            p(x, 0.0),
            p(x + 200.0, 0.0),
            p(x + 200.0, 300.0),
            p(x, 300.0),
        ]
    };
    let left = add(&mut engine, &square(0.0));
    let right = add(&mut engine, &square(400.0));
    let side = |engine: &Engine, id, k: usize| {
        crate::EdgeSpan::new(id, start(engine, id, k), start(engine, id, (k + 1) % 4))
    };
    let (a, b) = (side(&engine, left, 1), side(&engine, right, 3));
    engine.apply(Command::AddSeam { a, b }).unwrap();
    table(&mut engine, &["S", "M", "L"], 1);
    let outer = [
        start(&engine, left, 0),
        start(&engine, left, 3),
        start(&engine, right, 1),
        start(&engine, right, 2),
    ];
    step(&mut engine, &outer[..2], -10.0, 0.0);
    step(&mut engine, &outer[2..], 6.0, 0.0);
    let top = |id| TracePart {
        piece: id,
        edge: Some(start(&engine, id, 0)),
        line: None,
        offset: 0.0,
    };
    let parts = vec![top(left), top(right)];
    engine
        .apply(Command::TracePiece {
            parts,
            width: 50.0,
            sew: false,
            name: "Facing".into(),
        })
        .unwrap();
    let new = engine.pieces().last().unwrap().id();
    let width = |size| outlines(&engine, size)[&new].bounds().width();
    assert!((width(1) - 400.0).abs() < 0.1, "{}", width(1));
    for size in [0, 2] {
        let want = 400.0 + 16.0 * (size as f64 - 1.0);
        assert!(
            (width(size) - want).abs() < 0.1,
            "size {size}: {}",
            width(size)
        );
    }
}

#[test]
fn a_handle_square_to_the_fold_stays_so_in_every_size() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 60.0), p(100.0, 0.0), p(100.0, 300.0), p(0.0, 300.0)],
    );
    let neck = start(&engine, id, 0);
    engine
        .apply(Command::ConvertSegment {
            segment: neck,
            kind: crate::SegmentKind::Cubic,
        })
        .unwrap();
    engine
        .apply(Command::MoveHandle {
            segment: neck,
            handle: crate::HandleEnd::Start,
            position: p(60.0, 60.0),
        })
        .unwrap();
    engine
        .apply(Command::SetFold {
            segment: start(&engine, id, 3),
        })
        .unwrap();
    table(&mut engine, &["S", "M", "L"], 1);
    let shoulder = start(&engine, id, 1);
    step(&mut engine, &[shoulder], 8.0, -12.0);
    for size in 0..3 {
        let path = &outlines(&engine, size)[&id];
        let crate::geometry::Segment::Cubic { ctrl1, .. } = path.segments[0] else {
            panic!("a curve");
        };
        assert!(
            (ctrl1.y - path.start.y).abs() < 1e-6,
            "size {size}: {ctrl1:?} from {:?}",
            path.start
        );
    }
}

#[test]
fn a_curve_made_a_line_forgets_the_corrections_of_its_handles() {
    // A template's own drafts give its curves corrections.
    let mut engine = new_engine();
    add_design(&mut engine, "t-shirt", "M");
    engine.apply(Command::GradeByHand).unwrap();
    let curves: Vec<PointId> = engine
        .pieces()
        .flat_map(|piece| piece.outline().to_vec())
        .filter(|s| s.curve != crate::Curve::Line)
        .map(|s| s.start)
        .collect();
    for &segment in &curves {
        for kind in [crate::SegmentKind::Line, crate::SegmentKind::Cubic] {
            engine
                .apply(Command::ConvertSegment { segment, kind })
                .unwrap();
        }
    }
    for (size, sized) in engine.nest() {
        for &start in &curves {
            let Some((from, segment)) = sized.segment(start) else {
                continue;
            };
            let off = segment
                .point_at(from, 0.5)
                .distance(from.lerp(segment.end(), 0.5));
            assert!(off < 1e-6, "size {size}: {off} mm from the line");
        }
    }
}

#[test]
fn a_typed_x_for_several_points_keeps_each_points_y() {
    let (mut engine, id) = graded();
    let [b, c] = [1, 2].map(|k| start(&engine, id, k));
    for row in [None, Some(1)] {
        engine
            .apply(Command::SetSteps {
                points: vec![b, c],
                x: Some(6.0),
                y: None,
                row,
            })
            .unwrap();
        assert_eq!(engine.steps_of(b).unwrap()[2], p(6.0, 0.0));
        assert_eq!(engine.steps_of(c).unwrap()[2], p(6.0, 20.0));
    }
}

/// The seams that do not fit in some size.
fn size_gaps(engine: &Engine) -> Vec<SizeGap> {
    engine
        .project
        .as_ref()
        .unwrap()
        .grading_snapshot(None)
        .unwrap()
        .gaps
}

/// v2 ticket 26 with 33: a pocket and the line it is sewn onto, drafted by the templates: graded
/// by hand, they fit in every size.
#[test]
fn a_template_pocket_and_its_line_grade_together() {
    for (template, attach, detail) in [
        ("t-shirt", "chestPocket", "pocket-chest-t-shirt"),
        ("shirt", "chestPocket", "pocket-chest-shirt"),
        ("a-line-skirt", "pocket", "pocket-patch-skirt"),
        ("shift-dress", "pocket", "pocket-patch-dress"),
    ] {
        let mut engine = new_engine();
        let design = add_design(&mut engine, template, "M");
        engine
            .apply(Command::SetDesignDetail {
                design,
                attach: attach.into(),
                detail: Some(detail.into()),
                names: BTreeMap::new(),
            })
            .unwrap();
        engine.apply(Command::GradeByHand).unwrap();
        assert!(engine.size_table().unwrap().0.len() > 1);
        assert_eq!(size_gaps(&engine), [], "{template}");
    }
}

/// The same for a pattern drawn and graded by hand: the line goes with the front as a whole and
/// keeps the shape of the pocket, also when the pocket itself is graded.
#[test]
fn a_drawn_pocket_line_keeps_the_shape_of_the_pocket_in_every_size() {
    let mut engine = new_engine();
    let front = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 300.0), p(0.0, 300.0)],
    );
    engine
        .apply(Command::AddInternalLine {
            piece: front,
            points: vec![
                p(60.0, 80.0),
                p(60.0, 160.0),
                p(140.0, 160.0),
                p(140.0, 80.0),
            ],
        })
        .unwrap();
    let line = piece(&engine, front).internal_lines()[0].points().to_vec();
    let pocket = add(
        &mut engine,
        &[p(300.0, 0.0), p(380.0, 0.0), p(380.0, 80.0), p(300.0, 80.0)],
    );
    let [a, b, c] = [0, 1, 2].map(|k| start(&engine, pocket, k));
    let span = |piece, from, to| crate::EdgeSpan {
        piece,
        from,
        to,
        mirrored: false,
    };
    engine
        .apply(Command::AddSeam {
            a: span(pocket, b, a),
            b: span(front, line[0], line[3]),
        })
        .unwrap();
    table(&mut engine, &["S", "M", "L"], 1);
    let corners = [1, 2, 3].map(|k| start(&engine, front, k));
    step(&mut engine, &[corners[0]], 30.0, 0.0);
    step(&mut engine, &[corners[1]], 30.0, 50.0);
    step(&mut engine, &[corners[2]], 0.0, 50.0);
    assert_eq!(size_gaps(&engine), [], "an ungraded pocket");
    // The line moved with the front, as a whole.
    let moved = |engine: &Engine, k: usize| {
        let at = piece(engine, front).point(line[k]).unwrap();
        sub(corner(engine, front, 2, line[k]), at)
    };
    assert!(moved(&engine, 0).x > 1.0 && moved(&engine, 0).y > 1.0);
    assert!(moved(&engine, 0).distance(moved(&engine, 2)) < 1e-9);
    // A wider pocket in L: its line is wider too.
    step(&mut engine, &[b, c], 10.0, 0.0);
    assert_eq!(size_gaps(&engine), [], "a graded pocket");
    let width =
        |k: usize| corner(&engine, front, k, line[3]).x - corner(&engine, front, k, line[0]).x;
    assert!((width(2) - 90.0).abs() < 1e-6, "{}", width(2));
    assert!((width(0) - 70.0).abs() < 1e-6, "{}", width(0));
}

/// v2 ticket 26: the place that the seam gave a pocket follows the template at another size.
#[test]
fn a_pocket_is_placed_anew_at_another_size() {
    let pocket = |engine: &Engine| {
        let piece = engine
            .pieces()
            .find(|p| p.name().to_lowercase().contains("pocket"))
            .unwrap();
        piece.placement().unwrap().clone()
    };
    let with_pocket = |size: &str| {
        let mut engine = new_engine();
        let design = add_design(&mut engine, "a-line-skirt", size);
        engine
            .apply(Command::SetDesignDetail {
                design,
                attach: "pocket".into(),
                detail: Some("pocket-patch-skirt".into()),
                names: BTreeMap::new(),
            })
            .unwrap();
        (engine, design)
    };
    let (mut engine, design) = with_pocket("S");
    let small = pocket(&engine);
    engine
        .apply(Command::SetDesignSize {
            design,
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "XL".into(),
            },
            names: Default::default(),
        })
        .unwrap();
    let (fresh, _) = with_pocket("XL");
    assert_ne!(pocket(&fresh).shift, small.shift);
    let now = pocket(&engine);
    assert!(
        now.shift.distance(pocket(&fresh).shift) < 1e-6,
        "{now:?} {:?}",
        pocket(&fresh)
    );
}
