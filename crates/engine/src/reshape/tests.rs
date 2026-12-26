//! Cut, join, duplicate, rotate and mirror (v2 ticket 28), through the commands of the engine.

use std::collections::BTreeMap;

use crate::design::{DesignNames, DesignSize};
use crate::edit::SegmentKind;
use crate::geometry::Point;
use crate::id::{PieceId, PointId, SeamId};
use crate::piece::Piece;
use crate::seam::EdgeSpan;
use crate::trim::{ButtonRow, TrimSpec};
use crate::{Command, CommandError, Engine, MirrorAxis, Placement};

pub(crate) fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

pub(crate) fn new_engine() -> Engine {
    let mut engine = Engine::new();
    engine
        .apply(Command::NewProject {
            name: "Untitled".into(),
        })
        .unwrap();
    engine
}

pub(crate) fn add(engine: &mut Engine, points: &[Point]) -> PieceId {
    engine
        .apply(Command::AddPiece {
            points: points.to_vec(),
            name: "Piece".into(),
        })
        .unwrap();
    engine.pieces().last().unwrap().id()
}

pub(crate) fn template(id: &str) -> Engine {
    let mut engine = new_engine();
    engine
        .apply(Command::AddDesign {
            template: id.into(),
            size: DesignSize::Chart {
                chart: "vn-women".into(),
                size: "M".into(),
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

pub(crate) fn piece<'a>(engine: &'a Engine, name: &str) -> &'a Piece {
    engine
        .pieces()
        .find(|p| p.name() == name)
        .unwrap_or_else(|| {
            panic!(
                "no piece {name}: {:?}",
                engine.pieces().map(Piece::name).collect::<Vec<_>>()
            )
        })
}

pub(crate) fn area(piece: &Piece) -> f64 {
    piece.full_path().signed_area().abs()
}

pub(crate) fn total_area(engine: &Engine) -> f64 {
    engine.pieces().map(area).sum()
}

/// The sewn length of all seams, both sides.
fn sewn_length(engine: &Engine) -> f64 {
    let snapshot = engine.snapshot();
    let project = snapshot.project.as_ref().unwrap();
    project.seams.iter().map(|s| s.a.length + s.b.length).sum()
}

/// Every point of `before` is a point of `after` at the same place, and `after` has no more.
fn same_shape(before: &Piece, after: &Piece) {
    let points = |p: &Piece| -> Vec<(PointId, Point)> {
        p.outline()
            .iter()
            .map(|s| (s.start, p.point(s.start).unwrap()))
            .collect()
    };
    let (a, b) = (points(before), points(after));
    assert_eq!(
        a.len(),
        b.len(),
        "outline points of {}: {a:?}\n{b:?}",
        before.name()
    );
    for (id, at) in &a {
        let now = after
            .point(*id)
            .unwrap_or_else(|| panic!("point {id:?} of {} is gone", before.name()));
        assert!(at.distance(now) < 0.01, "{id:?}: {at:?} → {now:?}");
    }
    let n = 200;
    let (x, y) = (before.path(), after.path());
    assert!((x.length() - y.length()).abs() < 0.01, "outline length");
    assert!((x.signed_area() - y.signed_area()).abs() < 1.0, "area");
    let _ = n;
    assert_eq!(before.notches().len(), after.notches().len(), "notches");
    for notch in before.notches() {
        let at = |p: &Piece| {
            let n = p.notch(notch.id()).expect("the notch");
            p.outline_position(n.segment(), n.fraction()).unwrap().0
        };
        assert!(at(before).distance(at(after)) < 0.01, "notch moved");
    }
    assert_eq!(before.fold(), after.fold());
    assert_eq!(before.name(), after.name());
    assert_eq!(before.fabric(), after.fabric());
    assert_eq!(before.layer(), after.layer());
    assert_eq!(before.grainline().angle(), after.grainline().angle());
    match (before.placement(), after.placement()) {
        (None, None) => {}
        (Some(a), Some(b)) => {
            assert_eq!(a.point, b.point);
            assert!(a.shift.distance(b.shift) < 0.01, "placement {a:?} {b:?}");
            assert!((a.rotation - b.rotation).abs() < 1e-6);
        }
        (a, b) => panic!("placement {a:?} {b:?}"),
    }
}

/// The last seam (the one a cut adds).
fn last_seam(engine: &Engine) -> crate::id::SeamId {
    engine.seams().last().unwrap().id
}

/// A cut along a straight line across the piece at the height `f` (0 top, 1 bottom) of its box.
fn across(piece: &Piece, f: f64) -> Vec<Point> {
    let bounds = piece.path().bounds();
    let y = bounds.min.y + f * (bounds.max.y - bounds.min.y);
    let path = piece.path();
    let mut polyline = Vec::new();
    path.flatten(0.001, |q| polyline.push(q));
    let mut xs: Vec<Point> = (0..polyline.len())
        .filter_map(|i| {
            let (a, b) = (polyline[i], polyline[(i + 1) % polyline.len()]);
            ((a.y - y) * (b.y - y) <= 0.0 && a.y != b.y).then(|| a.lerp(b, (y - a.y) / (b.y - a.y)))
        })
        .collect();
    xs.sort_by(|a, b| a.x.total_cmp(&b.x));
    xs.dedup_by(|a, b| a.distance(*b) < 0.1);
    assert_eq!(
        xs.len(),
        2,
        "{} is crossed twice at {f}: {xs:?}",
        piece.name()
    );
    xs
}

pub(super) fn cut(engine: &mut Engine, name: &str, points: Vec<Point>) {
    let id = piece(engine, name).id();
    engine
        .apply(Command::CutPiece { piece: id, points })
        .unwrap_or_else(|e| panic!("cut {name}: {e:?}"));
}

#[test]
fn a_cut_of_a_rectangle_makes_two_pieces_with_a_seam_and_notches() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 300.0), p(0.0, 300.0)],
    );
    let before = engine.piece(id).unwrap().clone();
    cut(&mut engine, "Piece 1", vec![p(0.0, 100.0), p(200.0, 100.0)]);
    let (body, top) = (piece(&engine, "Piece 1"), piece(&engine, "Piece 2"));
    assert_eq!(body.id(), id, "the larger part keeps the piece");
    assert!((area(body) - 40000.0).abs() < 1e-6);
    assert!((area(top) - 20000.0).abs() < 1e-6);
    let seam = &engine.seams()[0];
    assert_eq!(engine.span(&seam.a).unwrap().length, 200.0);
    assert_eq!(engine.span(&seam.b).unwrap().length, 200.0);
    assert_eq!(body.notches().len(), 1);
    assert_eq!(top.notches().len(), 1);
    // The new part is drawn away from the other.
    assert!(top.path().bounds().max.y < body.path().bounds().min.y);
    let snapshot = engine.snapshot();
    assert_eq!(snapshot.undo.as_deref(), Some("undo.cutPiece"));
    // One undo step.
    engine.apply(Command::Undo).unwrap();
    assert_eq!(engine.piece(id), Some(&before));
    assert_eq!(engine.pieces().count(), 1);
    assert!(engine.seams().is_empty());
    engine.apply(Command::Redo).unwrap();
    assert_eq!(engine.pieces().count(), 2);
    // And back again.
    let seam = last_seam(&engine);
    engine.apply(Command::JoinSeam { seam }).unwrap();
    assert_eq!(engine.pieces().count(), 1);
    assert!(engine.seams().is_empty());
    same_shape(&before, engine.piece(id).unwrap());
    assert!(engine.piece(id).unwrap().notches().is_empty());
}

#[test]
fn cuts_that_do_not_go_from_edge_to_edge_are_refused() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 300.0), p(0.0, 300.0)],
    );
    let cut = |engine: &mut Engine, points: &[Point]| {
        engine
            .apply(Command::CutPiece {
                piece: id,
                points: points.to_vec(),
            })
            .unwrap_err()
    };
    let e = &mut engine;
    assert_eq!(
        cut(e, &[p(0.0, 100.0), p(150.0, 100.0)]),
        CommandError::CutNotAcross
    );
    assert_eq!(
        cut(e, &[p(-10.0, 100.0), p(210.0, 100.0)]),
        CommandError::CutNotAcross
    );
    // Along the edge.
    assert_eq!(
        cut(e, &[p(0.0, 0.0), p(200.0, 0.0)]),
        CommandError::CutLeavesPiece
    );
    // Out of the piece and back.
    assert_eq!(
        cut(e, &[p(0.0, 100.0), p(260.0, 150.0), p(200.0, 200.0)]),
        CommandError::CutLeavesPiece
    );
    // Over itself.
    assert_eq!(
        cut(
            e,
            &[
                p(0.0, 100.0),
                p(150.0, 200.0),
                p(150.0, 100.0),
                p(100.0, 200.0),
                p(200.0, 250.0)
            ]
        ),
        CommandError::CutCrossesItself
    );
    assert_eq!(engine.pieces().count(), 1);
    assert_eq!(
        engine.piece(id).unwrap().outline().len(),
        4,
        "nothing changed"
    );
}

#[test]
fn a_cut_along_a_curved_inner_line_keeps_the_curve_and_the_other_lines() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 300.0), p(0.0, 300.0)],
    );
    for points in [
        vec![p(0.0, 100.0), p(200.0, 120.0)],
        // A line across the cut, with a fold angle, and one below it.
        vec![p(50.0, 20.0), p(50.0, 250.0)],
        vec![p(100.0, 200.0), p(150.0, 220.0)],
    ] {
        engine
            .apply(Command::AddInternalLine { piece: id, points })
            .unwrap();
    }
    let lines: Vec<_> = engine
        .piece(id)
        .unwrap()
        .internal_lines()
        .iter()
        .map(|l| (l.id(), l.points()[0]))
        .collect();
    engine
        .apply(Command::ConvertSegment {
            segment: lines[0].1,
            kind: SegmentKind::Cubic,
        })
        .unwrap();
    engine
        .apply(Command::MoveHandle {
            segment: lines[0].1,
            handle: crate::edit::HandleEnd::Start,
            position: p(60.0, 150.0),
        })
        .unwrap();
    engine
        .apply(Command::SetFoldAngle {
            lines: vec![lines[1].0],
            angle: 90.0,
        })
        .unwrap();
    assert_eq!(
        engine
            .apply(Command::CutAlongLine { line: lines[1].0 })
            .unwrap_err(),
        CommandError::CutFoldLine
    );
    let before = engine.piece(id).unwrap().clone();
    let curve = before.line_path(before.internal_line(lines[0].0).unwrap());
    engine
        .apply(Command::CutAlongLine { line: lines[0].0 })
        .unwrap();
    let (body, top) = (piece(&engine, "Piece 1"), piece(&engine, "Piece 2"));
    assert_eq!(
        body.internal_lines().len(),
        2,
        "the fold line's part and the low line"
    );
    assert_eq!(top.internal_lines().len(), 1);
    assert_eq!(top.fold_angle(top.internal_lines()[0].id()), 90.0);
    // The new edge is the curve itself.
    let seam = &engine.seams()[0];
    let edge = engine.span(&seam.a).unwrap();
    assert_eq!(edge.segments.len(), 1);
    assert!((edge.length - curve.length()).abs() < 1e-6);
    assert!((area(body) + area(top) - 60000.0).abs() < 0.5);
    let seam = last_seam(&engine);
    engine.apply(Command::JoinSeam { seam }).unwrap();
    let after = engine.piece(id).unwrap();
    same_shape(&before, after);
    // The two parts of the crossing line are one line again, with its angle.
    assert_eq!(after.internal_lines().len(), 2);
    let crossing = after
        .internal_lines()
        .iter()
        .find(|l| l.fold_angle() == 90.0)
        .unwrap();
    assert!((after.line_path(crossing).length() - 230.0).abs() < 0.01);
}

/// Each trim of the garment: its kind, and the places of its buttons or of its lines.
fn trims(engine: &Engine) -> Vec<(String, Vec<Point>)> {
    let mut out: Vec<(String, Vec<Point>)> = engine
        .trims()
        .iter()
        .map(|t| {
            let mut places = Vec::new();
            for line in engine.trim_lines(t) {
                if let crate::TrimSpec::Buttons {
                    row, first, last, ..
                } = t.spec
                {
                    places.extend(
                        line.buttons(row, first, last)
                            .iter()
                            .map(|&s| line.sample(s).0),
                    );
                } else {
                    places.push(line.sample(0.0).0);
                    places.push(line.sample(line.length()).0);
                }
            }
            (t.spec.kind().to_owned(), places)
        })
        .collect();
    let key = |t: &(String, Vec<Point>)| {
        let places: Vec<(i64, i64)> =
            t.1.iter()
                .map(|p| (p.x.round() as i64, p.y.round() as i64))
                .collect();
        (t.0.clone(), places)
    };
    out.sort_by_key(key);
    out
}

#[test]
fn template_pieces_come_back_after_a_cut_and_a_join() {
    // Straight and curved cuts over seams and notches of template pieces.
    for (id, name, height, bend) in [
        ("t-shirt", "back", 0.25, 0.0),
        ("t-shirt", "back", 0.25, 25.0),
        ("t-shirt", "front", 0.6, -30.0),
        ("t-shirt", "sleeveLeft", 0.7, 0.0),
        ("t-shirt", "sleeveLeft", 0.5, 15.0),
        ("shirt", "backLower", 0.3, 0.0),
        ("shirt", "frontLeft", 0.45, 20.0),
        ("shirt", "sleeveLeft", 0.4, -10.0),
        ("shirt", "collarLeaf", 0.5, 0.0),
        ("a-line-skirt", "", 0.4, 10.0),
        ("shift-dress", "", 0.3, 0.0),
    ] {
        let mut engine = template(id);
        let name = if name.is_empty() {
            engine.pieces().next().unwrap().name().to_owned()
        } else {
            name.to_owned()
        };
        let target = piece(&engine, &name);
        let piece_id = target.id();
        let line = across(target, height);
        let before: Vec<Piece> = engine.pieces().cloned().collect();
        let seams_before: Vec<_> = engine.seams().to_vec();
        let trims_before = trims(&engine);
        let (area_before, sewn_before) = (total_area(&engine), sewn_length(&engine));
        let case = format!("{id} {name} {height} {bend}");
        // A bent line: a curve through two handles, as an inner line the student drew.
        if bend == 0.0 {
            cut(&mut engine, &name, line);
        } else {
            engine
                .apply(Command::AddInternalLine {
                    piece: piece_id,
                    points: line.clone(),
                })
                .unwrap();
            let target = piece(&engine, &name);
            let inner = target.internal_lines().last().unwrap();
            let (line_id, start) = (inner.id(), inner.points()[0]);
            engine
                .apply(Command::ConvertSegment {
                    segment: start,
                    kind: SegmentKind::Cubic,
                })
                .unwrap();
            engine
                .apply(Command::MoveHandle {
                    segment: start,
                    handle: crate::edit::HandleEnd::Start,
                    position: p(line[0].x + (line[1].x - line[0].x) / 3.0, line[0].y + bend),
                })
                .unwrap();
            engine
                .apply(Command::CutAlongLine { line: line_id })
                .unwrap_or_else(|e| panic!("{case}: {e:?}"));
        }
        assert_eq!(engine.pieces().count(), before.len() + 1, "{case}");
        assert!(
            (total_area(&engine) - area_before).abs() < 1.0,
            "{case}: area"
        );
        let new_seam = last_seam(&engine);
        let added = {
            let snapshot = engine.snapshot();
            let seam = snapshot
                .project
                .as_ref()
                .unwrap()
                .seams
                .iter()
                .find(|s| s.id == new_seam)
                .unwrap()
                .clone();
            assert!(seam.difference < 0.01, "{case}: the new seam fits");
            seam.a.length + seam.b.length
        };
        assert!(
            (sewn_length(&engine) - added - sewn_before).abs() < 0.05,
            "{case}: sewn length {} + {added} != {sewn_before}",
            sewn_length(&engine) - added
        );
        engine
            .apply(Command::JoinSeam { seam: new_seam })
            .unwrap_or_else(|e| panic!("{case}: join: {e:?}"));
        assert_eq!(engine.pieces().count(), before.len(), "{case}");
        for old in &before {
            same_shape(old, engine.piece(old.id()).unwrap());
        }
        assert_eq!(engine.seams(), seams_before, "{case}: seams");
        let after = trims(&engine);
        assert_eq!(
            after.len(),
            trims_before.len(),
            "{case}: {trims_before:?}\n{after:?}"
        );
        for ((kind, places), (now_kind, now)) in trims_before.iter().zip(&after) {
            assert_eq!(kind, now_kind, "{case}");
            assert_eq!(places.len(), now.len(), "{case}: {kind}");
            for (a, b) in places.iter().zip(now) {
                assert!(a.distance(*b) < 0.1, "{case}: {kind}: {a:?} {b:?}");
            }
        }
    }
}

/// v2 ticket 25: a join makes one seam of two that a cut made only if both are folded alike; the
/// angle stays.
#[test]
fn a_join_keeps_the_fold_of_a_seam_and_merges_no_two_folds() {
    for both in [true, false] {
        let mut engine = template("t-shirt");
        let name = piece(&engine, "back").name().to_owned();
        let before: Vec<_> = engine.seams().iter().map(|s| s.id).collect();
        let line = across(piece(&engine, &name), 0.25);
        cut(&mut engine, &name, line);
        let new_seam = last_seam(&engine);
        // The two halves of a seam that the cut split: one keeps the ID, the other is new.
        let half = (engine.seams().iter())
            .find(|s| !before.contains(&s.id) && s.id != new_seam)
            .unwrap()
            .clone();
        let folded: Vec<_> = (engine.seams().iter())
            .filter(|s| s.id != new_seam)
            // Both halves (and every other seam), or one half only.
            .filter(|s| both || s.id == half.id)
            .map(|s| s.id)
            .collect();
        for &seam in &folded {
            engine
                .apply(Command::SetSeamFold { seam, angle: 30.0 })
                .unwrap();
        }
        let count = engine.seams().len();
        engine.apply(Command::JoinSeam { seam: new_seam }).unwrap();
        let kept = engine.seams().iter().filter(|s| s.fold == 30.0).count();
        if both {
            assert_eq!(engine.seams().len(), before.len());
            assert_eq!(kept, before.len(), "a fold is gone");
        } else {
            assert_eq!(
                engine.seams().len(),
                count - 1,
                "only the join's own seam goes"
            );
            assert_eq!(kept, 1);
        }
    }
}

#[test]
fn a_cut_splits_the_seams_that_it_crosses() {
    let mut engine = template("t-shirt");
    let back = piece(&engine, "back");
    let seams_on_back = engine
        .seams()
        .iter()
        .filter(|s| s.a.piece == back.id() || s.b.piece == back.id())
        .count();
    let line = across(back, 0.5);
    let count = engine.seams().len();
    cut(&mut engine, "back", line);
    // Both side seams are crossed: one more seam for each side that reaches the line, and the new
    // seam.
    assert!(engine.seams().len() > count + 1, "{seams_on_back}");
    let snapshot = engine.snapshot();
    for seam in &snapshot.project.as_ref().unwrap().seams {
        assert!(!seam.unequal, "{}: {}", seam.tag, seam.difference);
    }
    // The design left its template.
    assert!(!snapshot.project.as_ref().unwrap().designs[0].live);
}

#[test]
fn a_cut_asks_before_a_design_leaves_its_template() {
    let engine = template("t-shirt");
    let back = piece(&engine, "back");
    let command = Command::CutPiece {
        piece: back.id(),
        points: across(back, 0.25),
    };
    assert!(engine.detaches_design(&command));
    assert!(engine.detaches_design(&Command::DuplicatePieces {
        pieces: vec![back.id()]
    }));
    assert!(engine.detaches_design(&Command::MirrorPieces {
        pieces: vec![piece(&engine, "sleeveLeft").id()],
        axis: MirrorAxis::Horizontal,
    }));
}

#[test]
fn a_cut_of_a_piece_on_a_fold_keeps_both_parts_on_the_fold_or_says_why() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(100.0, 0.0), p(100.0, 300.0), p(0.0, 300.0)],
    );
    let outline: Vec<_> = engine
        .piece(id)
        .unwrap()
        .outline()
        .iter()
        .map(|s| s.start)
        .collect();
    // The left side is the fold.
    engine
        .apply(Command::SetFold {
            segment: outline[3],
        })
        .unwrap();
    let before = engine.piece(id).unwrap().clone();
    let err = engine
        .apply(Command::CutPiece {
            piece: id,
            points: vec![p(50.0, 0.0), p(50.0, 300.0)],
        })
        .unwrap_err();
    assert_eq!(err, CommandError::CutFold);
    cut(&mut engine, "Piece 1", vec![p(0.0, 100.0), p(100.0, 100.0)]);
    let (body, top) = (piece(&engine, "Piece 1"), piece(&engine, "Piece 2"));
    assert!(body.fold().is_some() && top.fold().is_some());
    assert!((area(body) - 40000.0).abs() < 0.1, "{}", area(body));
    assert!((area(top) - 20000.0).abs() < 0.1);
    // The seam of the other half is sewn too.
    assert_eq!(engine.mirror_seams().len(), 1);
    let seam = last_seam(&engine);
    engine.apply(Command::JoinSeam { seam }).unwrap();
    same_shape(&before, engine.piece(id).unwrap());
}

#[test]
fn a_dart_stays_on_its_part_and_a_cut_through_it_is_refused() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 300.0), p(0.0, 300.0)],
    );
    let bottom = engine.piece(id).unwrap().outline()[2].start;
    engine
        .apply(Command::AddDart {
            segment: bottom,
            position: 100.0,
            width: 30.0,
            length: 100.0,
            angle: 0.0,
        })
        .unwrap();
    let err = engine
        .apply(Command::CutPiece {
            piece: id,
            points: vec![p(100.0, 0.0), p(100.0, 200.0)],
        })
        .unwrap_err();
    assert_eq!(err, CommandError::CutDartOrPleat);
    cut(&mut engine, "Piece 1", vec![p(0.0, 100.0), p(200.0, 100.0)]);
    assert_eq!(piece(&engine, "Piece 1").darts().len(), 1);
    assert_eq!(piece(&engine, "Piece 2").darts().len(), 0);
}

#[test]
fn a_join_refuses_edges_that_do_not_fit_and_says_by_how_much() {
    let mut engine = new_engine();
    let a = add(
        &mut engine,
        &[p(0.0, 0.0), p(100.0, 0.0), p(100.0, 100.0), p(0.0, 100.0)],
    );
    let b = add(
        &mut engine,
        &[
            p(200.0, 0.0),
            p(300.0, 0.0),
            p(300.0, 104.0),
            p(200.0, 104.0),
        ],
    );
    let points = |engine: &Engine, id: PieceId| -> Vec<PointId> {
        engine
            .piece(id)
            .unwrap()
            .outline()
            .iter()
            .map(|s| s.start)
            .collect()
    };
    let (pa, pb) = (points(&engine, a), points(&engine, b));
    let sew = |engine: &mut Engine, from, to, from_b, to_b| {
        engine
            .apply(Command::AddSeam {
                a: crate::EdgeSpan::new(a, from, to),
                b: crate::EdgeSpan::new(b, from_b, to_b),
            })
            .unwrap();
        last_seam(engine)
    };
    let seam = sew(&mut engine, pa[1], pa[2], pb[3], pb[0]);
    match engine.apply(Command::JoinSeam { seam }).unwrap_err() {
        CommandError::JoinDoesNotFit(mm) => assert!((mm - 4.0).abs() < 0.01, "{mm}"),
        other => panic!("{other:?}"),
    }
    // The top edges run the same way: the pieces would lie on each other... but two top edges of
    // two rectangles fit after a half turn.
    let seam = sew(&mut engine, pa[0], pa[1], pb[0], pb[1]);
    engine.apply(Command::JoinSeam { seam }).unwrap();
    assert_eq!(engine.pieces().count(), 1);
    // The larger piece stays.
    let joined = engine.piece(b).unwrap();
    assert!((area(joined) - 20400.0).abs() < 0.01);
}

#[test]
fn a_duplicate_has_the_marks_and_a_rotation_and_a_mirror_turn_the_grain() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(150.0, 300.0), p(0.0, 300.0)],
    );
    let start = engine.piece(id).unwrap().outline()[1].start;
    engine
        .apply(Command::AddNotch {
            segment: start,
            fraction: 0.25,
        })
        .unwrap();
    engine
        .apply(Command::SetGrainAngle {
            piece: id,
            angle: 30.0,
        })
        .unwrap();
    engine
        .apply(Command::AddInternalLine {
            piece: id,
            points: vec![p(20.0, 20.0), p(100.0, 60.0)],
        })
        .unwrap();
    engine
        .apply(Command::DuplicatePieces { pieces: vec![id] })
        .unwrap();
    let (old, copy) = (piece(&engine, "Piece 1"), piece(&engine, "Piece 2"));
    assert_eq!(copy.notches().len(), 1);
    assert_eq!(copy.internal_lines().len(), 1);
    assert!((area(copy) - area(old)).abs() < 1e-6);
    assert!(copy.path().bounds().min.x > old.path().bounds().max.x);
    let copy_id = copy.id();
    let notch_at = |engine: &Engine| {
        let piece = engine.piece(copy_id).unwrap();
        let n = piece.notches()[0];
        piece.outline_position(n.segment(), n.fraction()).unwrap().0
    };
    let before = engine.piece(copy_id).unwrap().clone();
    let (center, at) = (before.full_path().bounds().center(), notch_at(&engine));
    engine
        .apply(Command::MirrorPieces {
            pieces: vec![copy_id],
            axis: MirrorAxis::Horizontal,
        })
        .unwrap();
    let mirrored = engine.piece(copy_id).unwrap();
    assert_eq!(mirrored.grainline().angle(), -30.0);
    assert!(mirrored.path().signed_area() > 0.0, "still clockwise");
    assert!(notch_at(&engine).distance(p(2.0 * center.x - at.x, at.y)) < 1e-6);
    engine
        .apply(Command::MirrorPieces {
            pieces: vec![copy_id],
            axis: MirrorAxis::Horizontal,
        })
        .unwrap();
    same_shape(&before, engine.piece(copy_id).unwrap());
    engine
        .apply(Command::RotatePieces {
            pieces: vec![copy_id],
            angle: 90.0,
        })
        .unwrap();
    let turned = engine.piece(copy_id).unwrap();
    assert_eq!(turned.grainline().angle(), -60.0);
    let c = turned.full_path().bounds().center();
    assert!(c.distance(center) < 1e-6, "about its middle");
    assert!(
        notch_at(&engine).distance(p(
            center.x - (at.y - center.y),
            center.y + (at.x - center.x)
        )) < 1e-6
    );
}

#[test]
fn a_placed_piece_that_turns_or_is_cut_stays_on_the_avatar() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(150.0, 300.0), p(0.0, 300.0)],
    );
    let mut placement = Placement::at("torso-front");
    placement.rotation = 20.0;
    engine
        .apply(Command::SetPlacement {
            piece: id,
            placement,
        })
        .unwrap();
    // Where a place of the pattern is on the cylinder: around and along, mm.
    let on_body = |piece: &Piece, at: Point| -> (f64, f64) {
        let place = piece.placement().unwrap();
        let c = piece.full_path().bounds().center();
        let (u, v) = (at.x - c.x, -(at.y - c.y));
        let (sin, cos) = place.rotation.to_radians().sin_cos();
        (
            u * cos - v * sin + place.shift.x,
            u * sin + v * cos + place.shift.y,
        )
    };
    let corner = engine.piece(id).unwrap().outline()[2].start;
    let at = |engine: &Engine| {
        let piece = engine.pieces().find(|p| p.point(corner).is_some()).unwrap();
        on_body(piece, piece.point(corner).unwrap())
    };
    let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6;
    let first = at(&engine);
    engine
        .apply(Command::RotatePieces {
            pieces: vec![id],
            angle: 90.0,
        })
        .unwrap();
    assert!(near(first, at(&engine)), "{first:?} {:?}", at(&engine));
    engine.apply(Command::Undo).unwrap();
    cut(
        &mut engine,
        "Piece 1",
        vec![p(0.0, 100.0), p(183.333333, 100.0)],
    );
    assert!(near(first, at(&engine)), "{first:?} {:?}", at(&engine));
    assert!(engine.pieces().all(|p| p.placement().is_some()));
}

#[test]
fn every_cut_template_saves_and_opens_the_same() {
    for id in ["t-shirt", "shirt", "a-line-skirt", "shift-dress"] {
        let mut engine = template(id);
        let names: Vec<String> = engine.pieces().map(|p| p.name().to_owned()).collect();
        for name in names {
            let line = across(piece(&engine, &name), 0.45);
            let target = piece(&engine, &name).id();
            // A cut that the piece refuses (a dart, a fold) changes nothing.
            let _ = engine.apply(Command::CutPiece {
                piece: target,
                points: line,
            });
        }
        let bytes = engine.save().unwrap();
        let mut loaded = Engine::new();
        loaded
            .load(&bytes)
            .unwrap_or_else(|e| panic!("{id}: {}", e.detail()));
        assert_eq!(loaded.pieces().count(), engine.pieces().count(), "{id}");
        // To the last digit of a number, as for every saved piece.
        for (a, b) in loaded.pieces().zip(engine.pieces()) {
            assert_eq!(a.outline().len(), b.outline().len(), "{id}");
            assert_eq!(a.notches().len(), b.notches().len(), "{id}");
            assert_eq!(a.fold(), b.fold(), "{id}");
            assert!((area(a) - area(b)).abs() < 1e-6, "{id}");
        }
        assert_eq!(loaded.seams(), engine.seams());
    }
}

#[test]
fn a_join_moves_the_smaller_piece_to_the_larger_one() {
    let mut engine = new_engine();
    let a = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 100.0), p(0.0, 100.0)],
    );
    // A triangle whose long side is 100 mm, turned by an angle.
    let (sin, cos) = 37f64.to_radians().sin_cos();
    let corner = |x: f64, y: f64| p(500.0 + cos * x - sin * y, 200.0 + sin * x + cos * y);
    let b = add(
        &mut engine,
        &[corner(0.0, 0.0), corner(100.0, 0.0), corner(50.0, 40.0)],
    );
    let points = |engine: &Engine, id: PieceId| -> Vec<PointId> {
        engine
            .piece(id)
            .unwrap()
            .outline()
            .iter()
            .map(|s| s.start)
            .collect()
    };
    let (pa, pb) = (points(&engine, a), points(&engine, b));
    engine
        .apply(Command::AddSeam {
            a: crate::EdgeSpan::new(a, pa[1], pa[2]),
            b: crate::EdgeSpan::new(b, pb[0], pb[1]),
        })
        .unwrap();
    let seam = last_seam(&engine);
    let flip = engine.apply(Command::FlipSeam { seam }).map(|_| ());
    flip.unwrap();
    assert_eq!(
        engine.apply(Command::JoinSeam { seam }).unwrap_err(),
        CommandError::JoinOverlap
    );
    engine.apply(Command::FlipSeam { seam }).unwrap();
    engine.apply(Command::JoinSeam { seam }).unwrap();
    let joined = engine.piece(a).unwrap();
    assert_eq!(joined.name(), "Piece 1");
    assert!((area(joined) - 22000.0).abs() < 0.01, "{}", area(joined));
    let bounds = joined.path().bounds();
    assert!((bounds.max.x - 240.0).abs() < 0.01, "{bounds:?}");
    assert_eq!(engine.pieces().count(), 1);
    // Two edges of one piece.
    let points: Vec<_> = joined.outline().iter().map(|s| s.start).collect();
    engine
        .apply(Command::AddSeam {
            a: crate::EdgeSpan::new(a, points[0], points[1]),
            b: crate::EdgeSpan::new(a, points[2], points[3]),
        })
        .unwrap();
    let seam = last_seam(&engine);
    assert_eq!(
        engine.apply(Command::JoinSeam { seam }).unwrap_err(),
        CommandError::JoinSamePiece
    );
}

#[test]
fn a_logo_and_a_colorway_go_with_the_part_that_has_them() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 300.0), p(0.0, 300.0)],
    );
    engine
        .apply(Command::AddImage {
            name: "Badge".into(),
            bytes: crate::ImageBytes::new(crate::image::tests::png(10, 10, 0)),
            usage: Default::default(),
            pieces: vec![],
        })
        .unwrap();
    let image = engine.snapshot().project.unwrap().images[0].id;
    engine
        .apply(Command::AddLogo {
            image,
            pieces: vec![id],
        })
        .unwrap();
    engine
        .apply(Command::AddFabric {
            preset: "denim".into(),
            name: "Denim".into(),
            pieces: vec![id],
        })
        .unwrap();
    engine
        .apply(Command::AddColorway {
            name: "Second".into(),
        })
        .unwrap();
    let logo = &engine.logos()[0];
    engine
        .apply(Command::SetLogo {
            logo: logo.id,
            x: 20.0,
            y: 40.0,
            width: 50.0,
            angle: 0.0,
        })
        .unwrap();
    // Where the logo's middle is on the pattern.
    let middle = |engine: &Engine| {
        let logo = &engine.logos()[0];
        let bounds = engine.piece(logo.piece).unwrap().full_path().bounds();
        (
            logo.piece,
            p(
                (bounds.min.x + bounds.max.x) / 2.0 + logo.x,
                bounds.min.y + logo.y,
            ),
        )
    };
    let before = middle(&engine).1;
    cut(&mut engine, "Piece 1", vec![p(0.0, 100.0), p(200.0, 100.0)]);
    let top = piece(&engine, "Piece 2");
    assert_eq!(middle(&engine).0, top.id(), "the logo is in the top part");
    assert_eq!(top.fabric(), piece(&engine, "Piece 1").fabric());
    let looks = engine.snapshot().project.unwrap().colorways.len();
    assert_eq!(looks, 2);
    let seam = last_seam(&engine);
    engine.apply(Command::JoinSeam { seam }).unwrap();
    assert_eq!(middle(&engine).0, id);
    assert!(middle(&engine).1.distance(before) < 0.01);
}

/// A 200 × 300 mm piece drawn as its right half: the left side (x = 0) is the fold.
fn folded_rectangle() -> (Engine, PieceId) {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(100.0, 0.0), p(100.0, 300.0), p(0.0, 300.0)],
    );
    let fold = engine.piece(id).unwrap().outline()[3].start;
    engine.apply(Command::SetFold { segment: fold }).unwrap();
    (engine, id)
}

#[test]
fn a_line_drawn_over_a_fold_cuts_the_own_half_and_ends_square_on_the_fold() {
    let cut = |drawn: &[Point]| -> Engine {
        let (mut engine, id) = folded_rectangle();
        engine
            .apply(Command::CutPiece {
                piece: id,
                points: drawn.to_vec(),
            })
            .unwrap_or_else(|e| panic!("{drawn:?}: {e:?}"));
        engine
    };
    let outlines = |engine: &Engine| -> Vec<(String, Vec<(i64, i64)>)> {
        engine
            .pieces()
            .map(|piece| {
                let points = piece.outline().iter().map(|s| {
                    let at = piece.point(s.start).unwrap();
                    ((at.x * 100.0).round() as i64, (at.y * 100.0).round() as i64)
                });
                (piece.name().to_owned(), points.collect())
            })
            .collect()
    };
    let expected = outlines(&cut(&[p(0.0, 50.0), p(100.0, 50.0)]));
    let same = |drawn: &[Point]| {
        let mut got = outlines(&cut(drawn));
        let mut want = expected.clone();
        for (_, points) in got.iter_mut().chain(&mut want) {
            points.sort_unstable();
        }
        assert_eq!(got, want, "{drawn:?}");
    };
    // Armhole to armhole, from either side.
    same(&[p(100.0, 50.0), p(-100.0, 50.0)]);
    same(&[p(-100.0, 50.0), p(100.0, 50.0)]);
    // Clicks on the mirrored half count as their images.
    same(&[p(-100.0, 50.0), p(0.0, 50.0)]);
    same(&[p(0.0, 50.0), p(-100.0, 50.0)]);
    // A few mm apart: the own half, and square to the fold.
    same(&[p(100.0, 50.0), p(-100.0, 53.0)]);
    same(&[p(-100.0, 53.0), p(100.0, 50.0)]);
    // Within 10 degrees of square: snapped.
    same(&[p(100.0, 50.0), p(0.0, 60.0)]);
}

#[test]
fn a_folded_cut_says_when_the_halves_differ_or_leave_a_corner() {
    let (engine, id) = folded_rectangle();
    let piece = engine.piece(id).unwrap();

    let uneven = piece.folded_cut(&[p(-100.0, 50.0), p(100.0, 120.0)]);
    assert!(uneven.uneven && uneven.corner);
    // The half with the first point, on the own side.
    assert!(uneven.points[0].distance(p(100.0, 50.0)) < 1e-6);
    assert!(uneven.points[1].distance(p(0.0, 85.0)) < 1e-6);

    let steep = piece.folded_cut(&[p(100.0, 50.0), p(0.0, 90.0)]);
    assert!(!steep.uneven && steep.corner);
    assert_eq!(steep.points[1], p(0.0, 90.0));

    let square = piece.folded_cut(&[p(100.0, 50.0), p(0.0, 60.0)]);
    assert!(!square.uneven && !square.corner);
    assert!(square.points[1].distance(p(0.0, 50.0)) < 1e-6);

    // The image of the cut: what the other half of the cloth gets.
    let image = piece.mirror().unwrap().point(square.points[0]);
    assert!(image.distance(p(-100.0, 50.0)) < 1e-6);
}

// The review's cases (v2 ticket 28).

/// The project saves, and the file opens with the same pieces, seams and trims.
pub(crate) fn assert_reopens(engine: &Engine) {
    let file = engine.save().expect("a project");
    let mut again = Engine::new();
    again
        .load(&file)
        .unwrap_or_else(|e| panic!("the file does not open: {e:?}"));
    let project = |e: &Engine| {
        let project = e.project.as_ref().unwrap();
        serde_json::to_value((&project.pieces, &project.seams, &project.trims)).unwrap()
    };
    same_values(&project(engine), &project(&again));
}

/// Equal but for the last digits of a number that went through a file.
fn same_values(a: &serde_json::Value, b: &serde_json::Value) {
    use serde_json::Value;
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            assert!((x - y).abs() < 1e-9, "{x} is now {y}");
        }
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{a}\n{b}");
            x.iter().zip(y).for_each(|(x, y)| same_values(x, y));
        }
        (Value::Object(x), Value::Object(y)) => {
            assert!(x.keys().eq(y.keys()), "{a}\n{b}");
            x.iter().for_each(|(k, v)| same_values(v, &y[k]));
        }
        _ => assert_eq!(a, b),
    }
}

fn corner(engine: &Engine, piece: PieceId, at: Point) -> PointId {
    let piece = engine.piece(piece).unwrap();
    piece
        .outline()
        .iter()
        .map(|s| s.start)
        .find(|&id| piece.point(id).unwrap().distance(at) < 1e-6)
        .unwrap_or_else(|| panic!("no point at {at:?}"))
}

pub(super) fn rectangle(engine: &mut Engine, x: f64, y: f64, width: f64, height: f64) -> PieceId {
    add(
        engine,
        &[
            p(x, y),
            p(x + width, y),
            p(x + width, y + height),
            p(x, y + height),
        ],
    )
}

fn sew(engine: &mut Engine, a: (PieceId, Point, Point), b: (PieceId, Point, Point)) {
    let span = |engine: &Engine, (piece, from, to): (PieceId, Point, Point)| {
        EdgeSpan::new(
            piece,
            corner(engine, piece, from),
            corner(engine, piece, to),
        )
    };
    let (a, b) = (span(engine, a), span(engine, b));
    engine.apply(Command::AddSeam { a, b }).unwrap();
}

#[test]
fn a_cut_never_puts_a_point_into_a_pleat_of_the_sewn_piece() {
    let mut engine = new_engine();
    let band = rectangle(&mut engine, 0.0, 0.0, 320.0, 40.0);
    let skirt = rectangle(&mut engine, 0.0, 100.0, 400.0, 300.0);
    engine
        .apply(Command::AddPleat {
            segment: corner(&engine, skirt, p(0.0, 100.0)),
            position: 200.0,
            kind: crate::PleatKind::Knife,
            depth: 40.0,
            length: 80.0,
            reverse: false,
        })
        .unwrap();
    sew(
        &mut engine,
        (band, p(320.0, 40.0), p(0.0, 40.0)),
        (skirt, p(0.0, 100.0), p(400.0, 100.0)),
    );
    let pleat = engine.piece(skirt).unwrap().pleats()[0].points().to_vec();
    let at = |i: usize| engine.piece(skirt).unwrap().point(pleat[i]).unwrap();
    // The middle of the part of the pleat that is sewn (the others are folded away).
    let taken = engine.piece(skirt).unwrap().taken_in();
    let shown = (0..pleat.len() - 1)
        .find(|&i| !taken.contains(pleat[i]))
        .unwrap();
    let x = at(shown).lerp(at(shown + 1), 0.5).x;
    let folded: f64 = (0..pleat.len() - 1)
        .filter(|&i| taken.contains(pleat[i]) && at(i).x < x)
        .map(|i| at(i).distance(at(i + 1)))
        .sum();
    let on_band = x - folded;
    let result = engine.apply(Command::CutPiece {
        piece: band,
        points: vec![p(on_band, 0.0), p(on_band, 40.0)],
    });
    assert_eq!(result.unwrap_err(), CommandError::CutSewnDart);
    assert_reopens(&engine);
    // Beside the pleat the cut is made.
    cut(&mut engine, "Piece 1", vec![p(60.0, 0.0), p(60.0, 40.0)]);
    assert_eq!(engine.piece(skirt).unwrap().pleats().len(), 1);
    assert_reopens(&engine);
}

#[test]
fn a_join_renames_the_points_of_the_darts_of_the_piece_that_moves() {
    let mut engine = new_engine();
    let large = rectangle(&mut engine, -300.0, 60.0, 400.0, 40.0);
    let small = rectangle(&mut engine, 100.0, 0.0, 100.0, 100.0);
    // A dart on the left side of the small piece, from y = 60 to y = 40.
    let left = corner(&engine, small, p(100.0, 100.0));
    engine
        .apply(Command::AddDart {
            segment: left,
            position: 50.0,
            width: 20.0,
            length: 40.0,
            angle: 0.0,
        })
        .unwrap();
    sew(
        &mut engine,
        (large, p(100.0, 60.0), p(100.0, 100.0)),
        (small, p(100.0, 100.0), p(100.0, 60.0)),
    );
    let seam = last_seam(&engine);
    engine.apply(Command::JoinSeam { seam }).unwrap();
    assert_eq!(engine.pieces().count(), 1);
    assert_eq!(engine.pieces().next().unwrap().darts().len(), 1);
    assert_reopens(&engine);
}

/// Where the buttons of the project are, and the far end of each zip.
fn trim_places(engine: &Engine) -> Vec<(i64, i64)> {
    let project = engine.project.as_ref().unwrap();
    let mut out = Vec::new();
    for trim in &project.trims {
        for place in &trim.places {
            let place = *place;
            let piece = engine.piece(place.piece).unwrap();
            let line = crate::trim::edge_line(piece, &place).unwrap();
            let at = match trim.spec {
                TrimSpec::Buttons {
                    row, first, last, ..
                } => line.buttons(row, first, last),
                TrimSpec::Zip { length, .. } => vec![0.0, length],
                TrimSpec::Topstitch { .. } => Vec::new(),
            };
            out.extend(at.into_iter().map(|d| {
                let at = line.sample(d).0;
                ((at.x * 10.0).round() as i64, (at.y * 10.0).round() as i64)
            }));
        }
    }
    out.sort_unstable();
    out
}

fn buttons(count: u32, first: f64, last: f64) -> TrimSpec {
    TrimSpec::Buttons {
        size: 12.0,
        row: ButtonRow::Count(count),
        first,
        last,
        offset: 10.0,
    }
}

#[test]
fn buttons_on_a_mirrored_edge_stay_where_they_are_after_a_cut() {
    let (mut engine, id) = folded_rectangle();
    let side = EdgeSpan {
        mirrored: true,
        ..EdgeSpan::new(
            id,
            corner(&engine, id, p(100.0, 0.0)),
            corner(&engine, id, p(100.0, 300.0)),
        )
    };
    engine
        .apply(Command::AddTrim {
            places: vec![side],
            spec: buttons(4, 20.0, 80.0),
            color: None,
        })
        .unwrap();
    let before = trim_places(&engine);
    cut(&mut engine, "Piece 1", vec![p(0.0, 110.0), p(100.0, 110.0)]);
    // The upper part is the new one; it is drawn above.
    let top = piece(&engine, "Piece 2").path().bounds().min.y;
    assert!(top < -1.0, "the upper part moved: {top}");
    let shift = (top * 10.0).round() as i64;
    let mut shifted: Vec<(i64, i64)> = before
        .iter()
        .map(|&(x, y)| (x, if y < 1100 { y + shift } else { y }))
        .collect();
    shifted.sort_unstable();
    let after = trim_places(&engine);
    assert_eq!(after.len(), shifted.len(), "{after:?}\n{shifted:?}");
    for (a, b) in after.iter().zip(&shifted) {
        assert!((a.1 - b.1).abs() <= 2, "{after:?}\n{shifted:?}");
    }
    assert_reopens(&engine);
}

#[test]
fn buttons_on_a_curved_edge_stay_where_they_are_after_a_cut_through_its_bottom() {
    let mut engine = new_engine();
    let id = rectangle(&mut engine, 0.0, 0.0, 200.0, 50.0);
    let bottom = corner(&engine, id, p(200.0, 50.0));
    engine
        .apply(Command::ConvertSegment {
            segment: bottom,
            kind: SegmentKind::Cubic,
        })
        .unwrap();
    for (handle, position) in [
        (crate::edit::HandleEnd::Start, p(200.0, 200.0)),
        (crate::edit::HandleEnd::End, p(0.0, 200.0)),
    ] {
        engine
            .apply(Command::MoveHandle {
                segment: bottom,
                handle,
                position,
            })
            .unwrap();
    }
    // The U from the right top corner round to the left one.
    let edge = EdgeSpan::new(
        id,
        corner(&engine, id, p(200.0, 0.0)),
        corner(&engine, id, p(0.0, 0.0)),
    );
    engine
        .apply(Command::AddTrim {
            places: vec![edge],
            spec: buttons(9, 10.0, 70.0),
            color: None,
        })
        .unwrap();
    let before = trim_places(&engine);
    cut(&mut engine, "Piece 1", vec![p(129.6, 0.0), p(129.6, 158.0)]);
    let new = piece(&engine, "Piece 2");
    let left = new.path().bounds().min.x;
    assert!(left > 129.6, "the right part moved: {left}");
    let shift = ((left - 129.6) * 10.0).round() as i64;
    let mut shifted: Vec<(i64, i64)> = before
        .iter()
        .map(|&(x, y)| (if x > 1296 { x + shift } else { x }, y))
        .collect();
    shifted.sort_unstable();
    let after = trim_places(&engine);
    assert_eq!(after.len(), shifted.len(), "{after:?}\n{shifted:?}");
    for (a, b) in after.iter().zip(&shifted) {
        assert!(
            (a.0 - b.0).abs() <= 2 && (a.1 - b.1).abs() <= 2,
            "{after:?}\n{shifted:?}"
        );
    }
}

#[test]
fn a_zip_on_the_lower_part_of_an_edge_stays_there_after_a_join() {
    let mut engine = new_engine();
    let id = rectangle(&mut engine, 0.0, 0.0, 100.0, 300.0);
    cut(&mut engine, "Piece 1", vec![p(0.0, 120.0), p(100.0, 120.0)]);
    let lower = engine.pieces().map(Piece::id).find(|&i| i != id).unwrap();
    let new_part = engine.piece(lower).unwrap();
    // The part that is lower on the pattern.
    let (low, high) = if new_part.path().bounds().min.y > 100.0 {
        (lower, id)
    } else {
        (id, lower)
    };
    let bounds = engine.piece(low).unwrap().path().bounds();
    let edge = EdgeSpan::new(
        low,
        corner(&engine, low, p(bounds.max.x, bounds.min.y)),
        corner(&engine, low, p(bounds.max.x, bounds.max.y)),
    );
    engine
        .apply(Command::AddTrim {
            places: vec![edge],
            spec: TrimSpec::Zip {
                length: 150.0,
                invisible: false,
            },
            color: None,
        })
        .unwrap();
    let length = |engine: &Engine| {
        let project = engine.project.as_ref().unwrap();
        let place = project.trims[0].places[0];
        let line = crate::trim::edge_line(engine.piece(place.piece).unwrap(), &place).unwrap();
        let TrimSpec::Zip { length, .. } = project.trims[0].spec else {
            panic!("a zip");
        };
        // How far from the bottom of the edge its two ends are.
        let end = |d: f64| {
            let y = line.sample(d).0.y;
            engine.piece(place.piece).unwrap().path().bounds().max.y - y
        };
        (end(0.0).round(), end(length).round())
    };
    let before = length(&engine);
    let seam = last_seam(&engine);
    engine.apply(Command::JoinSeam { seam }).unwrap();
    assert_eq!(engine.pieces().count(), 1);
    assert_eq!(length(&engine), before);
    let _ = high;
    assert_reopens(&engine);
}

/// Every seam of the project sews something on both sides.
pub(crate) fn assert_seams_sew(engine: &Engine) {
    let snapshot = engine.snapshot();
    for seam in &snapshot.project.unwrap().seams {
        assert!(
            seam.a.length > 0.05 && seam.b.length > 0.05,
            "an empty side: {seam:?}"
        );
    }
}

#[test]
fn a_cut_right_beside_the_end_of_a_seam_leaves_no_empty_seam() {
    let mut engine = new_engine();
    let long = rectangle(&mut engine, 0.0, 0.0, 100.0, 200.0);
    let short = rectangle(&mut engine, 300.0, 0.0, 100.0, 100.0);
    sew(
        &mut engine,
        (long, p(100.0, 0.0), p(100.0, 200.0)),
        (short, p(300.0, 100.0), p(300.0, 0.0)),
    );
    // 0.7 mm below the top corner: 0.35 mm on the shorter side.
    cut(&mut engine, "Piece 1", vec![p(0.0, 60.0), p(100.0, 0.7)]);
    assert_seams_sew(&engine);
    // The whole shorter side is still sewn.
    let project = engine.project.as_ref().unwrap();
    let on_short: f64 = engine
        .snapshot()
        .project
        .unwrap()
        .seams
        .iter()
        .flat_map(|s| [s.a.clone(), s.b.clone()])
        .filter(|side| side.piece == short)
        .map(|side| side.length)
        .sum();
    assert!(
        (on_short - 100.0).abs() < 0.5,
        "{on_short}: {:?}",
        project.seams
    );
    assert_reopens(&engine);
}

#[test]
fn a_cut_at_the_end_of_the_dart_that_a_seam_begins_with_is_refused() {
    let mut engine = new_engine();
    let a = rectangle(&mut engine, 0.0, 0.0, 200.0, 300.0);
    let b = rectangle(&mut engine, 300.0, 0.0, 200.0, 300.0);
    let top = corner(&engine, a, p(0.0, 0.0));
    engine
        .apply(Command::AddDart {
            segment: top,
            position: 30.0,
            width: 20.0,
            length: 60.0,
            angle: 0.0,
        })
        .unwrap();
    let dart = engine.piece(a).unwrap().darts()[0].points();
    let at = |id| engine.piece(a).unwrap().point(id).unwrap();
    let (start, end) = (at(dart[0]), at(dart[2]));
    sew(
        &mut engine,
        (a, start, p(200.0, 0.0)),
        (b, p(500.0, 300.0), p(500.0, 0.0)),
    );
    // The review suspected a seam that stays over both parts: the cut is refused before, since
    // its end is the dart's own point.
    let refused = engine.apply(Command::CutPiece {
        piece: a,
        points: vec![end, p(end.x, 300.0)],
    });
    assert_eq!(refused.unwrap_err(), CommandError::CutDartOrPleat);
    assert_reopens(&engine);
}

/// The parts of the straight line through `a` along `d` that are inside the piece's outline: a
/// cut from edge to edge each.
fn chords(piece: &Piece, a: Point, d: Point) -> Vec<[Point; 2]> {
    let mut outline = Vec::new();
    piece.path().flatten(0.005, |at| outline.push(at));
    let side = |q: Point| d.x * (q.y - a.y) - d.y * (q.x - a.x);
    let mut at: Vec<f64> = (0..outline.len())
        .filter_map(|i| {
            let (p0, p1) = (outline[i], outline[(i + 1) % outline.len()]);
            let (s0, s1) = (side(p0), side(p1));
            ((s0 > 0.0) != (s1 > 0.0)).then(|| {
                let x = p0.lerp(p1, s0 / (s0 - s1));
                (x.x - a.x) * d.x + (x.y - a.y) * d.y
            })
        })
        .collect();
    at.sort_by(f64::total_cmp);
    let point = |t: f64| p(a.x + d.x * t, a.y + d.y * t);
    at.chunks_exact(2)
        .filter(|w| w[1] - w[0] > 5.0)
        .map(|w| [point(w[0]), point(w[1])])
        .collect()
}

/// The designs of the guard: every built-in template, and those with pleats and another waist.
pub(crate) fn guarded_designs() -> Vec<(String, Engine)> {
    let mut out: Vec<(String, Engine)> = crate::template::templates()
        .iter()
        .map(|t| (t.id.clone(), template(&t.id)))
        .collect();
    for pleats in ["pleats-knife-skirt", "pleats-box-skirt"] {
        let mut engine = template("a-line-skirt");
        let design = engine.project.as_ref().unwrap().designs[0].id;
        engine
            .apply(Command::SetDesignDetail {
                design,
                attach: "waist".into(),
                detail: Some(pleats.into()),
                names: BTreeMap::new(),
            })
            .unwrap();
        assert!(engine.pieces().any(|p| !p.pleats().is_empty()), "{pleats}");
        out.push((pleats.into(), engine));
    }
    let mut engine = template("a-line-skirt");
    let design = engine.project.as_ref().unwrap().designs[0].id;
    engine
        .apply(Command::SetDesignOption {
            design,
            option: "waistFinish".into(),
            value: Some(crate::template::OptionValue::Choice("elastic".into())),
            names: BTreeMap::new(),
        })
        .unwrap();
    out.push(("elastic".into(), engine));
    out
}

/// The guard: cuts every piece of the designs on a grid of lines (a coarse one in a debug build,
/// which is slow), joins the two parts again, and each time the file opens to the same project.
#[test]
fn any_cut_and_join_of_a_template_piece_saves_and_opens() {
    let (mut cuts, mut joins, mut refused) = (0, 0, BTreeMap::new());
    let grid: &[f64] = if cfg!(debug_assertions) {
        &[0.2, 0.5, 0.9]
    } else {
        &[0.02, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 0.98]
    };
    for (name, mut engine) in guarded_designs() {
        let pieces: Vec<PieceId> = engine.pieces().map(Piece::id).collect();
        for id in pieces {
            let bounds = engine.piece(id).unwrap().path().bounds();
            let at = |x: f64, y: f64| {
                p(
                    bounds.min.x + x * (bounds.max.x - bounds.min.x),
                    bounds.min.y + y * (bounds.max.y - bounds.min.y),
                )
            };
            let mut lines = Vec::new();
            for &k in grid {
                lines.push((at(0.0, k), p(1.0, 0.0)));
                lines.push((at(k, 0.0), p(0.0, 1.0)));
                lines.push((at(k, 0.5), p(0.6, 0.8)));
                lines.push((at(0.5, k), p(0.8, -0.6)));
            }
            for (a, d) in lines {
                let found = chords(engine.piece(id).unwrap(), a, d);
                for points in found {
                    let cut = Command::CutPiece {
                        piece: id,
                        points: points.to_vec(),
                    };
                    let before: Vec<SeamId> = engine.seams().iter().map(|s| s.id).collect();
                    if let Err(error) = engine.apply(cut.clone()) {
                        *refused.entry(format!("{error:?}")).or_insert(0) += 1;
                        continue;
                    }
                    cuts += 1;
                    // Seen when a later step fails.
                    println!("{name} {cut:?}");
                    assert_reopens(&engine);
                    let new = last_seam(&engine);
                    assert!(!before.contains(&new));
                    match engine.apply(Command::JoinSeam { seam: new }) {
                        Ok(_) => {
                            joins += 1;
                            assert_reopens(&engine);
                            engine.apply(Command::Undo).unwrap();
                        }
                        Err(error) => {
                            *refused.entry(format!("join {error:?}")).or_insert(0) += 1;
                        }
                    }
                    engine.apply(Command::Undo).unwrap();
                }
            }
        }
    }
    println!("{cuts} cuts, {joins} joins, refused: {refused:#?}");
    assert!(cuts > 200 && joins > 200);
}
