//! Changes of a pattern that has a seam onto an inner line (v2 ticket 26): the seam stays, with
//! its lengths, or the change is refused.

use super::tests::{add, new_engine, p};
use crate::geometry::Point;
use crate::id::{PieceId, PointId};
use crate::{Command, CommandError, EdgeSpan, Engine, MirrorAxis, TrimSpec};

fn span(piece: PieceId, from: PointId, to: PointId) -> EdgeSpan {
    EdgeSpan {
        piece,
        from,
        to,
        mirrored: false,
    }
}

fn start(engine: &Engine, id: PieceId, k: usize) -> PointId {
    engine.piece(id).unwrap().outline()[k].start
}

/// A U of 40 wide and 50 deep from `(x, y)` in `piece`, and a 40 x 50 pocket sewn onto it, with
/// a row of stitches along the line.
fn pocket(engine: &mut Engine, piece: PieceId, x: f64, y: f64) -> Vec<PointId> {
    engine
        .apply(Command::AddInternalLine {
            piece,
            points: vec![
                p(x, y),
                p(x, y + 50.0),
                p(x + 40.0, y + 50.0),
                p(x + 40.0, y),
            ],
        })
        .unwrap();
    let line = engine
        .piece(piece)
        .unwrap()
        .internal_lines()
        .last()
        .unwrap()
        .points()
        .to_vec();
    let flap = add(
        engine,
        &[p(500.0, 0.0), p(540.0, 0.0), p(540.0, 50.0), p(500.0, 50.0)],
    );
    let (a, b) = (start(engine, flap, 1), start(engine, flap, 0));
    engine
        .apply(Command::AddSeam {
            a: span(flap, a, b),
            b: span(piece, line[0], line[3]),
        })
        .unwrap();
    line
}

/// The lengths of the two sides of each seam onto a line.
fn line_seams(engine: &Engine) -> Vec<(f64, f64)> {
    engine
        .snapshot()
        .project
        .unwrap()
        .seams
        .iter()
        .filter(|s| {
            [&s.a, &s.b].iter().any(|h| {
                (engine.piece(h.piece)).is_some_and(|piece| piece.line_of_point(h.from).is_some())
            })
        })
        .map(|s| (s.a.length, s.b.length))
        .collect()
}

#[track_caller]
fn whole(engine: &Engine) {
    let seams = line_seams(engine);
    let total: (f64, f64) = seams.iter().fold((0.0, 0.0), |t, s| (t.0 + s.0, t.1 + s.1));
    assert!(
        (total.0 - 140.0).abs() < 0.05 && (total.1 - 140.0).abs() < 0.05,
        "{seams:?}"
    );
    let mut again = Engine::new();
    again.load(&engine.save().unwrap()).unwrap();
}

fn front() -> (Engine, PieceId) {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 400.0), p(0.0, 400.0)],
    );
    (engine, id)
}

#[test]
fn a_mirrored_front_keeps_its_pocket_seam_and_the_stitches_on_the_line() {
    for axis in [MirrorAxis::Horizontal, MirrorAxis::Vertical] {
        let (mut engine, id) = front();
        let line = pocket(&mut engine, id, 40.0, 100.0);
        engine
            .apply(Command::AddTrim {
                places: vec![span(id, line[0], line[3])],
                spec: TrimSpec::Topstitch {
                    offset: 2.0,
                    rows: 1,
                },
                color: None,
            })
            .unwrap();
        let trims = engine.snapshot().project.unwrap().trims.len();
        let seam = engine.seams()[0].clone();
        // The point of the pocket that is sewn to the first point of the line stays so.
        let pair = (seam.a.from, seam.b_start());
        engine
            .apply(Command::MirrorPieces {
                pieces: vec![id],
                axis,
            })
            .unwrap();
        whole(&engine);
        assert_eq!(engine.snapshot().project.unwrap().trims.len(), trims);
        let now = &engine.seams()[0];
        assert_eq!((now.a.from, now.b_start()), pair);
    }
}

#[test]
fn a_cut_beside_a_sewn_line_keeps_its_seam_and_a_cut_across_it_is_refused() {
    let (mut engine, id) = front();
    pocket(&mut engine, id, 40.0, 100.0);
    // Below the line, which stays on the upper part; then above it, which moves it.
    for y in [300.0, 50.0] {
        engine
            .apply(Command::CutPiece {
                piece: id,
                points: vec![p(-1.0, y), p(201.0, y)],
            })
            .or_else(|_| {
                engine.apply(Command::CutPiece {
                    piece: id,
                    points: vec![p(0.0, y), p(200.0, y)],
                })
            })
            .unwrap();
        whole(&engine);
        engine.apply(Command::Undo).unwrap();
    }
    let before = engine.snapshot().project;
    assert_eq!(
        engine.apply(Command::CutPiece {
            piece: id,
            points: vec![p(0.0, 125.0), p(200.0, 125.0)],
        }),
        Err(CommandError::SewnLine)
    );
    assert_eq!(engine.snapshot().project, before);
}

/// A cut through the pocket itself: its seam onto the line stays whole in parts, or the cut is
/// refused.
#[test]
fn a_cut_through_the_sewn_on_piece_does_not_lose_its_seam() {
    let (mut engine, id) = front();
    pocket(&mut engine, id, 40.0, 100.0);
    let flap = engine.pieces().last().unwrap().id();
    let cut = engine.apply(Command::CutPiece {
        piece: flap,
        points: vec![p(520.0, 0.0), p(520.0, 50.0)],
    });
    match cut {
        Ok(_) => whole(&engine),
        Err(error) => assert_eq!(error, CommandError::SewnLine),
    }
}

#[test]
fn a_princess_seam_takes_the_pocket_line_to_the_side_part() {
    let (mut engine, id) = front();
    let segment = start(&engine, id, 1);
    engine
        .apply(Command::AddDart {
            segment,
            position: 150.0,
            width: 30.0,
            length: 80.0,
            angle: 0.0,
        })
        .unwrap();
    pocket(&mut engine, id, 140.0, 250.0);
    let at = engine.piece(id).unwrap().outline_distance(p(100.0, 0.0));
    engine
        .apply(Command::PrincessSeam {
            piece: id,
            at,
            side_name: None,
        })
        .unwrap();
    whole(&engine);
    let side = engine.seams().iter().find(|s| {
        engine
            .piece(s.b.piece)
            .is_some_and(|p| p.line_of_point(s.b.from).is_some())
    });
    assert_ne!(side.expect("the pocket seam").b.piece, id);
}

#[test]
fn a_join_keeps_a_seam_onto_a_line_whose_halves_become_one() {
    let (mut engine, id) = front();
    // A line across the place of the cut, its two halves sewn after the cut.
    engine
        .apply(Command::AddInternalLine {
            piece: id,
            points: vec![p(50.0, 350.0), p(50.0, 250.0)],
        })
        .unwrap();
    let whole_line = engine.piece(id).unwrap().internal_lines()[0].points()[0];
    let cut = engine
        .apply(Command::CutPiece {
            piece: id,
            points: vec![p(0.0, 300.0), p(200.0, 300.0)],
        })
        .unwrap();
    let _ = (whole_line, cut);
    let strip = add(
        &mut engine,
        &[p(500.0, 0.0), p(550.0, 0.0), p(550.0, 20.0), p(500.0, 20.0)],
    );
    let parts: Vec<PieceId> = engine
        .pieces()
        .map(|p| p.id())
        .filter(|&p| p != strip)
        .collect();
    let (a, b) = (start(&engine, strip, 0), start(&engine, strip, 1));
    // One strip sewn to each half.
    for (k, &part) in parts.iter().enumerate() {
        let points = engine.piece(part).unwrap().internal_lines()[0]
            .points()
            .to_vec();
        let other = add(
            &mut engine,
            &[
                p(600.0, 100.0 * k as f64),
                p(650.0, 100.0 * k as f64),
                p(650.0, 100.0 * k as f64 + 20.0),
                p(600.0, 100.0 * k as f64 + 20.0),
            ],
        );
        let _ = (a, b);
        let (c, d) = (start(&engine, other, 0), start(&engine, other, 1));
        engine
            .apply(Command::AddSeam {
                a: span(other, c, d),
                b: span(part, points[0], points[1]),
            })
            .unwrap();
    }
    let join = engine
        .seams()
        .iter()
        .find(|s| parts.contains(&s.a.piece) && parts.contains(&s.b.piece))
        .unwrap()
        .id;
    let ends = |engine: &Engine| -> Vec<(Point, Point)> {
        engine
            .seams()
            .iter()
            .filter(|s| !parts.contains(&s.a.piece))
            .map(|s| {
                let at = |id| engine.piece(s.b.piece).unwrap().point(id).unwrap();
                let other = if s.b_start() == s.b.from {
                    s.b.to
                } else {
                    s.b.from
                };
                (at(s.b_start()), at(other))
            })
            .collect()
    };
    let before = ends(&engine);
    engine.apply(Command::JoinSeam { seam: join }).unwrap();
    assert_eq!(engine.seams().len(), 2, "both strips are still sewn on");
    let after = ends(&engine);
    for (was, now) in before.iter().zip(&after) {
        assert!(
            ((was.1.y - was.0.y) - (now.1.y - now.0.y)).abs() < 0.1,
            "{before:?} {after:?}"
        );
    }
}

#[test]
fn a_moved_dart_and_a_slash_beside_a_sewn_line_keep_its_seam() {
    let (mut engine, id) = front();
    let segment = start(&engine, id, 1);
    engine
        .apply(Command::AddDart {
            segment,
            position: 150.0,
            width: 30.0,
            length: 80.0,
            angle: 0.0,
        })
        .unwrap();
    pocket(&mut engine, id, 30.0, 250.0);
    let dart = engine.piece(id).unwrap().darts()[0].id();
    let at = engine.piece(id).unwrap().outline_distance(p(100.0, 0.0));
    engine
        .apply(Command::MoveDart {
            piece: id,
            dart,
            at,
            share: 1.0,
        })
        .unwrap();
    whole(&engine);
    engine
        .apply(Command::SlashSpread {
            piece: id,
            lines: vec![p(170.0, 400.0), p(170.0, 0.0)],
            count: 0,
            across: false,
            flip: false,
            amounts: vec![20.0],
            parallel: true,
            smooth: false,
        })
        .unwrap();
    whole(&engine);
}
