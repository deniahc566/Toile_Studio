//! Trace a new piece (v2 ticket 30), through the commands of the engine.

use crate::id::{PieceId, PointId};
use crate::piece::Piece;
use crate::reshape::tests::{
    add, assert_reopens, assert_seams_sew, guarded_designs, new_engine, p, piece, template,
};
use crate::{Command, CommandError, Engine, TracePart};

/// Each seam to a source sews every point of the new piece to the point that it was traced
/// from: between two darts, side B lies on side A by a turn and a shift only. The turn is small
/// unless `turned` (a second piece laid beside the first, a closed dart).
fn assert_sewn_point_to_point(engine: &Engine, id: PieceId, turned: bool) {
    let mut checked = 0;
    for seam in engine.seams() {
        if (seam.a.piece == id) == (seam.b.piece == id) {
            continue;
        }
        let edge = |span: &crate::seam::EdgeSpan| {
            let piece = engine.piece(span.piece).unwrap();
            piece.sewn_edge(span).unwrap()
        };
        let (a, b) = (edge(&seam.a), edge(&seam.b));
        // As `Seam::reversed`: false sews the start of A to the end of B.
        let across = |f: f64| if seam.reversed { f } else { 1.0 - f };
        let mut breaks = vec![0.0, 1.0];
        for (side, is_b) in [(&a, false), (&b, true)] {
            let mut at = 0.0;
            for run in &side.runs[..side.runs.len() - 1] {
                at += run.length;
                let f = at / side.length;
                breaks.push(if is_b { across(f) } else { f });
            }
        }
        breaks.sort_by(f64::total_cmp);
        for part in breaks.windows(2).filter(|w| w[1] - w[0] > 0.02) {
            let shares =
                (0..=8).map(|i| part[0] + 0.001 + (part[1] - part[0] - 0.002) * f64::from(i) / 8.0);
            let (u, v): (Vec<_>, Vec<_>) = shares
                .map(|f| {
                    (
                        a.at_length(f * a.length).0,
                        b.at_length(across(f) * b.length).0,
                    )
                })
                .unzip();
            let chord = |q: &[crate::geometry::Point]| (q[8].y - q[0].y).atan2(q[8].x - q[0].x);
            let angle = chord(&u) - chord(&v);
            let (sin, cos) = angle.sin_cos();
            let start = u[0];
            let residual = (u.iter().zip(&v))
                .map(|(u, q)| {
                    let (x, y) = (q.x - v[0].x, q.y - v[0].y);
                    let (x, y) = (x * cos - y * sin, x * sin + y * cos);
                    u.distance(p(start.x + x, start.y + y))
                })
                .fold(0.0, f64::max);
            // The truing at a closed dart moves the line by up to 2 mm.
            assert!(residual < 2.0, "{}: {residual} mm apart", seam.tag());
            assert!(
                turned || cos > 0.7,
                "{}: twisted by {} degrees",
                seam.tag(),
                angle.to_degrees()
            );
            checked += 1;
        }
    }
    assert!(checked > 0);
}

/// The edge of the piece that starts at its `n`th outline point.
fn nth(engine: &Engine, name: &str, n: usize) -> TracePart {
    let piece = piece(engine, name);
    TracePart {
        piece: piece.id(),
        edge: Some(piece.outline()[n].start),
        line: None,
        offset: 0.0,
    }
}

fn trace(
    engine: &mut Engine,
    parts: &[TracePart],
    width: f64,
    sew: bool,
) -> Result<PieceId, CommandError> {
    let before: Vec<PieceId> = engine.pieces().map(Piece::id).collect();
    engine.apply(Command::TracePiece {
        parts: parts.to_vec(),
        width,
        sew,
        name: "Traced".into(),
    })?;
    let id = engine
        .pieces()
        .map(Piece::id)
        .find(|id| !before.contains(id))
        .expect("a new piece");
    Ok(id)
}

fn lengths(engine: &Engine, id: PieceId) -> Vec<f64> {
    engine
        .piece(id)
        .unwrap()
        .segments()
        .map(|(_, f, s)| s.length(f))
        .collect()
}

fn new_seams(engine: &Engine, id: PieceId) -> Vec<(f64, f64)> {
    let snapshot = engine.snapshot();
    (snapshot.project.unwrap().seams.iter())
        .filter(|s| s.a.piece == id || s.b.piece == id)
        .map(|s| (s.a.length, s.b.length))
        .collect()
}

#[test]
fn a_front_neck_facing_of_the_t_shirt_is_a_band_on_the_fold_sewn_to_the_neck() {
    let mut engine = template("t-shirt");
    let neck = nth(&engine, "front", 6);
    let source_neck = {
        let (from, s) = piece(&engine, "front").segment(neck.edge.unwrap()).unwrap();
        s.length(from)
    };
    let before = engine.project.clone().unwrap();
    let id = trace(&mut engine, &[neck], 50.0, true).unwrap();
    let new = engine.piece(id).unwrap();
    assert!(new.fold().is_some(), "on the fold: {:?}", new.path());
    assert_eq!(new.traced_from(), ["front"]);
    // v2 ticket 26: put inside the front, the contacts between the two keep it there.
    let front = piece(&engine, "front").placement().unwrap().clone();
    let place = new.placement().expect("in 3D, inside the front");
    assert_eq!(place.point, front.point);
    assert!(place.offset < front.offset, "{place:?}");
    // Neck, shoulder end, inner line, fold.
    let all = lengths(&engine, id);
    assert!(
        (all.iter().sum::<f64>() - 2.0 * source_neck) > 50.0,
        "{all:?}"
    );
    let seams = new_seams(&engine, id);
    assert_eq!(seams.len(), 1, "{seams:?}");
    assert!((seams[0].0 - seams[0].1).abs() < 0.5, "{seams:?}");
    assert!((seams[0].0 - source_neck).abs() < 0.5, "{seams:?}");
    assert_reopens(&engine);
    assert_sewn_point_to_point(&engine, id, false);
    // Where it came from is in the file (version 21 and later); a file of version 20 has no such field.
    let file = String::from_utf8(engine.save().unwrap()).unwrap();
    assert!(file.contains("\"tracedFrom\""));
    assert_seams_sew(&engine);
    engine.apply(Command::Undo).unwrap();
    assert_eq!(
        engine.project.as_ref().unwrap().pieces,
        before.pieces,
        "one undo step"
    );
}

#[test]
fn a_facing_across_the_shoulder_seam_lays_the_two_pieces_together() {
    let mut engine = template("t-shirt");
    let front = nth(&engine, "front", 6);
    let back = nth(&engine, "back", 6);
    let neck = |engine: &Engine, part: TracePart, name: &str| {
        let (from, s) = piece(engine, name).segment(part.edge.unwrap()).unwrap();
        s.length(from)
    };
    let (a, b) = (neck(&engine, front, "front"), neck(&engine, back, "back"));
    let id = trace(&mut engine, &[front, back], 40.0, true).unwrap();
    let new = engine.piece(id).unwrap();
    assert!(new.fold().is_some());
    assert_eq!(new.traced_from(), ["front", "back"]);
    assert_sewn_point_to_point(&engine, id, true);
    assert!(new.placement().is_none());
    let seams = new_seams(&engine, id);
    // The front neck, the back neck, and the two halves at the center back.
    assert_eq!(seams.len(), 3, "{seams:?}");
    let sewn: f64 = seams.iter().take(2).map(|s| s.0).sum();
    assert!((sewn - a - b).abs() < 1.0, "{sewn} {a} {b}");
    assert_reopens(&engine);
}

#[test]
fn a_waist_facing_of_the_skirt_closes_its_dart() {
    let mut engine = template("a-line-skirt");
    let waist = nth(&engine, "skirtFront", 0);
    let id = trace(&mut engine, &[waist], 60.0, true).unwrap();
    let new = engine.piece(id).unwrap();
    assert!(new.darts().is_empty());
    assert!(new.placement().is_none(), "one seam: not on the body");
    assert!(new.fold().is_some());
    // As long as the sewn waist: the dart is out of it.
    let seams = new_seams(&engine, id);
    assert_eq!(seams.len(), 1, "{seams:?}");
    assert!((seams[0].0 - seams[0].1).abs() < 0.5, "{seams:?}");
    assert_reopens(&engine);
    assert_sewn_point_to_point(&engine, id, true);
}

#[test]
fn a_yoke_from_a_drawn_line_of_the_skirt() {
    let mut engine = template("a-line-skirt");
    let skirt = piece(&engine, "skirtFront").id();
    engine
        .apply(Command::AddInternalLine {
            piece: skirt,
            points: vec![p(285.0, 130.0), p(514.0, 120.0)],
        })
        .unwrap();
    let line = TracePart {
        piece: skirt,
        edge: None,
        line: Some(piece(&engine, "skirtFront").internal_lines()[0].id()),
        offset: 0.0,
    };
    let waist = nth(&engine, "skirtFront", 0);
    let side = nth(&engine, "skirtFront", 4);
    let id = trace(&mut engine, &[waist, side, line], 0.0, true).unwrap();
    let new = engine.piece(id).unwrap();
    assert!(new.fold().is_some(), "{:?}", new.path());
    assert!(new.darts().is_empty());
    let size = new.path().bounds();
    assert!(size.height() < 160.0, "{size:?}");
    let seams = new_seams(&engine, id);
    assert_eq!(seams.len(), 2, "{seams:?}");
    assert_reopens(&engine);
    assert_sewn_point_to_point(&engine, id, true);
    // Held by two seams: on the body, just inside its source.
    assert!(engine.piece(id).unwrap().placement().is_some());
}

#[test]
fn a_pocket_bag_from_a_line_and_the_side_of_a_piece() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(300.0, 0.0), p(300.0, 500.0), p(0.0, 500.0)],
    );
    // From the top edge round to the right side; both ends a little past them.
    engine
        .apply(Command::AddInternalLine {
            piece: id,
            points: vec![
                p(150.0, 0.0),
                p(150.0, 200.0),
                p(230.0, 260.0),
                p(300.0, 260.0),
            ],
        })
        .unwrap();
    let line = TracePart {
        piece: id,
        edge: None,
        line: Some(engine.piece(id).unwrap().internal_lines()[0].id()),
        offset: 0.0,
    };
    let top = nth(&engine, "Piece 1", 0);
    let right = nth(&engine, "Piece 1", 1);
    let bag = trace(&mut engine, &[top, right, line], 0.0, false).unwrap();
    let new = engine.piece(bag).unwrap();
    let b = new.path().bounds();
    assert!(
        (b.width() - 150.0).abs() < 0.1 && (b.height() - 260.0).abs() < 0.1,
        "{b:?}"
    );
    assert!(new.placement().is_none() && new.fold().is_none());
    // Sewn: the two edges, with points on the source.
    let mut engine2 = engine;
    engine2.apply(Command::Undo).unwrap();
    let bag = trace(&mut engine2, &[top, right, line], 0.0, true).unwrap();
    let seams = new_seams(&engine2, bag);
    assert_eq!(seams.len(), 2, "{seams:?}");
    assert_sewn_point_to_point(&engine2, bag, false);
    assert!((seams[0].0 - seams[0].1).abs() < 0.5, "{seams:?}");
    assert!((seams[1].0 - seams[1].1).abs() < 0.5, "{seams:?}");
    assert_reopens(&engine2);
}

#[test]
fn an_open_line_is_closed_and_an_offset_moves_a_part_into_the_piece() {
    let mut engine = new_engine();
    add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 100.0), p(0.0, 100.0)],
    );
    // Top and bottom only: closed with two lines.
    let top = nth(&engine, "Piece 1", 0);
    let bottom = nth(&engine, "Piece 1", 2);
    let new = trace(&mut engine, &[top, bottom], 0.0, false).unwrap();
    let area = |engine: &Engine, id| engine.piece(id).unwrap().path().signed_area();
    assert!((area(&engine, new) - 20_000.0).abs() < 1.0);
    // The top moved 30 mm in; the sides are cut where they meet it.
    let moved = TracePart {
        offset: 30.0,
        ..top
    };
    let parts = [
        moved,
        nth(&engine, "Piece 1", 1),
        bottom,
        nth(&engine, "Piece 1", 3),
    ];
    let new = trace(&mut engine, &parts, 0.0, false).unwrap();
    assert!(
        (area(&engine, new) - 14_000.0).abs() < 1.0,
        "{}",
        area(&engine, new)
    );
}

#[test]
fn faults_are_refused_with_a_reason() {
    let mut engine = template("t-shirt");
    let neck = nth(&engine, "front", 6);
    let refused = |engine: &mut Engine, parts: &[TracePart], width: f64| {
        let before = engine
            .project
            .as_ref()
            .map(|p| p.pieces.len() + p.seams.len());
        let error = trace(engine, parts, width, false).unwrap_err();
        assert_eq!(
            engine
                .project
                .as_ref()
                .map(|p| (&p.pieces, &p.seams))
                .map(|p| p.0.len() + p.1.len()),
            before,
            "nothing changes"
        );
        error.message().key
    };
    assert_eq!(refused(&mut engine, &[], 0.0), "error.traceChoose");
    let shoulder = nth(&engine, "front", 0);
    assert_eq!(refused(&mut engine, &[shoulder], 0.0), "error.traceEmpty");
    // Wider than the piece.
    assert_eq!(refused(&mut engine, &[neck], 900.0), "error.traceTooWide");
}

#[test]
fn an_offset_tighter_than_the_line_is_refused() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(300.0, 0.0), p(300.0, 300.0), p(0.0, 300.0)],
    );
    // A tight bend of an inner line.
    engine
        .apply(Command::AddInternalLine {
            piece: id,
            points: vec![
                p(50.0, 100.0),
                p(150.0, 100.0),
                p(155.0, 105.0),
                p(150.0, 110.0),
                p(50.0, 110.0),
            ],
        })
        .unwrap();
    let line = TracePart {
        piece: id,
        edge: None,
        line: Some(engine.piece(id).unwrap().internal_lines()[0].id()),
        offset: 40.0,
    };
    let error = trace(&mut engine, &[line], 0.0, false).unwrap_err();
    assert_eq!(error.message().key, "error.traceTight");
}

#[test]
fn a_corner_is_rounded_with_a_radius_and_its_seams_stay() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 100.0), p(0.0, 100.0)],
    );
    let corner: PointId = engine.piece(id).unwrap().outline()[2].start;
    let area = |engine: &Engine| engine.piece(id).unwrap().path().signed_area();
    engine
        .apply(Command::RoundCorner {
            point: corner,
            radius: 30.0,
            sewn: false,
        })
        .unwrap();
    // The square corner less the quarter circle.
    let gone = 900.0 * (1.0 - std::f64::consts::FRAC_PI_4);
    assert!(
        (area(&engine) - (20_000.0 - gone)).abs() < 1.0,
        "{}",
        area(&engine)
    );
    // The point is on the arc, 30 mm from its center.
    let at = engine.piece(id).unwrap().point(corner).unwrap();
    assert!((at.distance(p(170.0, 70.0)) - 30.0).abs() < 0.01, "{at:?}");
    assert_reopens(&engine);
    engine.apply(Command::Undo).unwrap();
    assert_eq!(area(&engine), 20_000.0);
    let error = engine
        .apply(Command::RoundCorner {
            point: corner,
            radius: 150.0,
            sewn: false,
        })
        .unwrap_err();
    assert_eq!(error.message().key, "error.roundTooLarge");
}

/// Traces many edges of every template, round every corner: each result saves and opens again,
/// or is refused with a message.
#[test]
fn guard_every_result_saves_and_opens() {
    let (mut made, mut refused, mut rounded) = (0, 0, 0);
    let step = if cfg!(debug_assertions) { 4 } else { 1 };
    for (_, mut engine) in guarded_designs() {
        let pieces: Vec<Piece> = engine.pieces().cloned().collect();
        let mut at = 0;
        for piece in &pieces {
            let n = piece.outline().len();
            for i in 0..n {
                at += 1;
                if at % step != 0 {
                    continue;
                }
                let part = |i: usize| TracePart {
                    piece: piece.id(),
                    edge: Some(piece.outline()[i % n].start),
                    line: None,
                    offset: 0.0,
                };
                let inset = TracePart {
                    offset: 40.0,
                    ..part(i)
                };
                let tries: [(Vec<TracePart>, f64); 5] = [
                    (vec![part(i)], 30.0),
                    (vec![part(i), part(i + 1)], 70.0),
                    (vec![part(i)], 0.0),
                    (vec![part(i), part(i + 1), part(i + 2)], 0.0),
                    (vec![inset, part(i + 1), part(i + n - 1)], 0.0),
                ];
                for (parts, width) in tries {
                    match trace(&mut engine, &parts, width, true) {
                        Ok(_) => {
                            made += 1;
                            assert_reopens(&engine);
                            assert_seams_sew(&engine);
                            engine.apply(Command::Undo).unwrap();
                        }
                        Err(_) => refused += 1,
                    }
                }
                let point = piece.outline()[i].start;
                let command = Command::RoundCorner {
                    point,
                    radius: 15.0,
                    sewn: true,
                };
                if engine.apply(command).is_ok() {
                    rounded += 1;
                    assert_reopens(&engine);
                    engine.apply(Command::Undo).unwrap();
                }
            }
        }
    }
    println!("{made} traced, {refused} refused, {rounded} rounded");
    assert!(made > 50 && rounded > 10, "{made} {rounded}");
}

#[test]
fn a_file_of_version_20_opens_with_no_piece_traced() {
    let mut engine = new_engine();
    add(&mut engine, &[p(0.0, 0.0), p(30.0, 0.0), p(0.0, 40.0)]);
    let file = String::from_utf8(engine.save().unwrap()).unwrap();
    let now = format!("\"version\": {}", crate::FILE_VERSION);
    let old = file.replace(&now, "\"version\": 20");
    assert_ne!(old, file);
    let mut again = Engine::new();
    again.load(old.as_bytes()).unwrap();
    assert!(again.pieces().all(|p| p.traced_from().is_empty()));
}

#[test]
fn a_pocket_bag_at_the_side_of_a_piece_on_the_fold_does_not_reach_the_fold() {
    let mut engine = template("a-line-skirt");
    let id = piece(&engine, "skirtFront").id();
    let points = vec![
        p(425.0, 5.0),
        p(425.0, 140.0),
        p(465.0, 180.0),
        p(524.0, 182.0),
    ];
    engine
        .apply(Command::AddInternalLine { piece: id, points })
        .unwrap();
    let line = TracePart {
        piece: id,
        edge: None,
        line: Some(engine.piece(id).unwrap().internal_lines()[0].id()),
        offset: 0.0,
    };
    let parts = [
        line,
        nth(&engine, "skirtFront", 3),
        nth(&engine, "skirtFront", 4),
    ];
    let bag = trace(&mut engine, &parts, 0.0, true).unwrap();
    let new = engine.piece(bag).unwrap();
    let b = new.path().bounds();
    assert!(new.fold().is_none() && b.width() < 110.0, "{b:?}");
    assert_reopens(&engine);
    assert_sewn_point_to_point(&engine, bag, false);
    // Held by two seams: on the body, just inside its source.
    assert!(engine.piece(bag).unwrap().placement().is_some());
}

#[test]
fn an_unsewn_traced_piece_stays_when_its_design_is_made_again() {
    let mut engine = template("t-shirt");
    let neck = nth(&engine, "front", 6);
    let id = trace(&mut engine, &[neck], 50.0, false).unwrap();
    let design = engine.project.as_ref().unwrap().designs[0].id;
    engine
        .apply(Command::SetDesignOption {
            design,
            option: "fit".into(),
            value: Some(crate::template::OptionValue::Choice("loose".into())),
            names: Default::default(),
        })
        .unwrap();
    assert!(engine.piece(id).is_some(), "the traced piece is gone");
    assert_reopens(&engine);
}

#[test]
fn two_segments_of_one_darted_edge_are_one_edge() {
    let mut engine = template("a-line-skirt");
    let (left, right) = (nth(&engine, "skirtFront", 0), nth(&engine, "skirtFront", 3));
    let one = trace(&mut engine, &[left], 60.0, false).unwrap();
    let both = trace(&mut engine, &[left, right], 60.0, false).unwrap();
    assert_eq!(lengths(&engine, one).len(), lengths(&engine, both).len());
    let sum = |id| lengths(&engine, id).iter().sum::<f64>();
    assert!((sum(one) - sum(both)).abs() < 0.1);
}

/// A 200 × 300 rectangle with a dart near the left end of its top edge.
fn darted_rectangle() -> (Engine, [PointId; 4]) {
    let mut engine = new_engine();
    let corners = [p(0.0, 0.0), p(200.0, 0.0), p(200.0, 300.0), p(0.0, 300.0)];
    let id = add(&mut engine, &corners);
    let at: Vec<PointId> = (engine.piece(id).unwrap().outline().iter())
        .map(|s| s.start)
        .collect();
    engine
        .apply(Command::AddDart {
            segment: at[0],
            position: 50.0,
            width: 30.0,
            length: 90.0,
            angle: 0.0,
        })
        .unwrap();
    (engine, [at[0], at[1], at[2], at[3]])
}

/// The segments of the piece that are square to the grain's lengthwise direction, or along it.
fn upright(engine: &Engine, id: PieceId) -> usize {
    (engine.piece(id).unwrap().segments())
        .filter(|(_, from, s)| (s.end().x - from.x).abs() < 0.01 && s.length(*from) > 50.0)
        .count()
}

#[test]
fn a_closed_dart_turns_the_half_without_the_fold_or_the_grain() {
    let (mut engine, at) = darted_rectangle();
    let name = |engine: &Engine| engine.pieces().next().unwrap().name().to_owned();
    let source = name(&engine);
    // No fold: the wide half has the grain and stays; the narrow one turns.
    let part = |engine: &Engine, id: PointId| TracePart {
        piece: piece(engine, &source).id(),
        edge: Some(id),
        line: None,
        offset: 0.0,
    };
    let parts = [part(&engine, at[0]), part(&engine, at[1])];
    let band = trace(&mut engine, &parts[..1], 60.0, false).unwrap();
    assert!(
        upright(&engine, band) >= 1,
        "{:?}",
        engine.piece(band).unwrap().path()
    );
    let both = trace(&mut engine, &parts, 0.0, false).unwrap();
    assert!(
        upright(&engine, both) >= 1,
        "{:?}",
        engine.piece(both).unwrap().path()
    );
    // The fold on the side that the run ends on.
    engine.apply(Command::SetFold { segment: at[1] }).unwrap();
    let top = part(&engine, at[0]);
    let folded = trace(&mut engine, &[top], 60.0, false).unwrap();
    let new = engine.piece(folded).unwrap();
    let (from, fold) = new.segment(new.fold().expect("on the fold")).unwrap();
    assert!((fold.end().x - from.x).abs() < 0.01, "{:?}", new.path());
}

#[test]
fn no_point_is_made_in_a_dart_leg_of_a_source() {
    let (mut engine, at) = darted_rectangle();
    let id = engine.pieces().next().unwrap().id();
    let (mut ids, project) = (engine.ids.clone(), engine.project.as_mut().unwrap());
    // Half way down the first leg: a file with a point there does not open again.
    let result = project.points_at(id, (at[0], 0.5), (at[1], 0.0), &mut ids);
    assert!(
        result.is_ok(),
        "the top edge beside the dart takes a point: {result:?}"
    );
    let leg = project.piece(id).unwrap().darts()[0].start();
    let result = project.points_at(id, (leg, 0.5), (at[1], 0.0), &mut ids);
    assert!(result.is_err(), "{result:?}");
}

/// A 300 × 400 rectangle with these inner lines, each a part to trace.
fn with_lines(lines: &[&[(f64, f64)]]) -> (Engine, Vec<TracePart>) {
    let mut engine = new_engine();
    let corners = [p(0.0, 0.0), p(300.0, 0.0), p(300.0, 400.0), p(0.0, 400.0)];
    let id = add(&mut engine, &corners);
    for line in lines {
        let points = line.iter().map(|&(x, y)| p(x, y)).collect();
        engine
            .apply(Command::AddInternalLine { piece: id, points })
            .unwrap();
    }
    let parts = (engine.piece(id).unwrap().internal_lines().iter())
        .map(|l| TracePart {
            piece: id,
            edge: None,
            line: Some(l.id()),
            offset: 0.0,
        })
        .collect();
    (engine, parts)
}

#[test]
fn lines_that_cross_lose_their_tails() {
    let (mut engine, parts) = with_lines(&[
        &[(50.0, 50.0), (50.0, 200.0)],
        &[(30.0, 180.0), (200.0, 180.0)],
    ]);
    let id = trace(&mut engine, &parts, 0.0, false).unwrap();
    let b = engine.piece(id).unwrap().path().bounds();
    assert!(
        (b.width() - 150.0).abs() < 0.1 && (b.height() - 130.0).abs() < 0.1,
        "{b:?}"
    );
}

#[test]
fn a_moved_line_stops_at_the_first_line_that_it_meets() {
    // A short line moved down by 30 mm, and a U with a hook: the line, made longer, crosses the
    // hook behind the U's left side too.
    let (mut engine, mut parts) = with_lines(&[
        &[(100.0, 100.0), (150.0, 100.0)],
        &[
            (40.0, 160.0),
            (40.0, 60.0),
            (90.0, 60.0),
            (90.0, 200.0),
            (200.0, 200.0),
            (200.0, 60.0),
        ],
    ]);
    parts[0].offset = 30.0;
    let id = trace(&mut engine, &parts, 0.0, false).unwrap();
    let b = engine.piece(id).unwrap().path().bounds();
    assert!(
        (b.width() - 110.0).abs() < 0.1 && (b.height() - 70.0).abs() < 0.1,
        "{b:?}"
    );
}

#[test]
fn a_line_that_stops_short_is_named_with_its_gap() {
    let mut engine = template("a-line-skirt");
    let id = piece(&engine, "skirtFront").id();
    let points = vec![
        p(425.0, 5.0),
        p(425.0, 140.0),
        p(465.0, 180.0),
        p(515.0, 182.0),
    ];
    engine
        .apply(Command::AddInternalLine { piece: id, points })
        .unwrap();
    let line = TracePart {
        piece: id,
        edge: None,
        line: Some(engine.piece(id).unwrap().internal_lines()[0].id()),
        offset: 0.0,
    };
    let parts = [line, nth(&engine, "skirtFront", 0)];
    let error = trace(&mut engine, &parts, 0.0, false).unwrap_err();
    let CommandError::TraceLineShort { line, gap } = error else {
        panic!("{error:?}");
    };
    assert!(line == 1 && (8.0..20.0).contains(&gap), "{line} {gap}");
}

#[test]
fn the_sewn_corner_is_rounded_too_and_the_seam_stays_equal() {
    let mut engine = template("t-shirt");
    // The bottom corner of the side seam, at the hem.
    let corner = piece(&engine, "front").outline()[4].start;
    engine
        .apply(Command::RoundCorner {
            point: corner,
            radius: 30.0,
            sewn: true,
        })
        .unwrap();
    let seams = engine.snapshot().project.unwrap().seams;
    for seam in seams {
        assert!(
            (seam.a.length - seam.b.length).abs() < 0.5 || seam.ease.is_some(),
            "{seam:?}"
        );
    }
    assert_reopens(&engine);
    engine.apply(Command::Undo).unwrap();
}
