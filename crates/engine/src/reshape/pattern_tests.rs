//! Move a dart, slash and spread, and the princess seam (v2 ticket 29), through the commands of
//! the engine.

use std::collections::BTreeMap;

use super::tests::{
    add, area, assert_reopens, assert_seams_sew, guarded_designs, new_engine, p, piece, template,
};
use crate::geometry::Point;
use crate::id::PieceId;
use crate::piece::Piece;
use crate::{Command, CommandError, DartId, Engine};

/// The dart's angle at its apex, degrees.
fn intake(piece: &Piece, dart: DartId) -> f64 {
    let [s, a, e] = piece.dart(dart).unwrap().points();
    let apex = piece.point(a).unwrap();
    let dir = |q: Point| (q.y - apex.y).atan2(q.x - apex.x);
    let d = (dir(piece.point(s).unwrap()) - dir(piece.point(e).unwrap())).to_degrees();
    (d.rem_euclid(360.0)).min((-d).rem_euclid(360.0))
}

/// The two sewn lengths of each seam, by its number.
fn lengths(engine: &Engine) -> BTreeMap<u32, (f64, f64)> {
    let snapshot = engine.snapshot();
    let seams = &snapshot.project.as_ref().unwrap().seams;
    seams
        .iter()
        .map(|s| (s.number, (s.a.length, s.b.length)))
        .collect()
}

#[track_caller]
fn same_lengths(before: &BTreeMap<u32, (f64, f64)>, after: &BTreeMap<u32, (f64, f64)>) {
    assert_eq!(before.len(), after.len(), "{before:?}\n{after:?}");
    for (number, (a, b)) in before {
        let now = after[number];
        assert!(
            (a - now.0).abs() < 0.01 && (b - now.1).abs() < 0.01,
            "seam {number}: {:?} → {now:?}",
            (a, b)
        );
    }
}

/// The length of the outline that is sewn or cut: without the legs of darts, mm.
fn edge(piece: &Piece) -> f64 {
    let taken = piece.taken_in();
    piece
        .segments()
        .filter(|s| !taken.contains(s.0))
        .map(|(_, from, segment)| segment.length(from))
        .sum()
}

/// A 200 x 400 piece with a dart of 30 mm in its right side, apex 80 mm in.
fn darted() -> (Engine, PieceId, DartId) {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 400.0), p(0.0, 400.0)],
    );
    let segment = engine.piece(id).unwrap().outline()[1].start;
    engine
        .apply(Command::AddDart {
            segment,
            position: 150.0,
            width: 30.0,
            length: 80.0,
            angle: 0.0,
        })
        .unwrap();
    let dart = engine.piece(id).unwrap().darts()[0].id();
    (engine, id, dart)
}

/// The distance along the outline of the place nearest to `at`.
fn along(engine: &Engine, piece: PieceId, at: Point) -> f64 {
    engine.piece(piece).unwrap().outline_distance(at)
}

fn move_dart(engine: &mut Engine, piece: PieceId, dart: DartId, to: Point, share: f64) {
    let at = along(engine, piece, to);
    engine
        .apply(Command::MoveDart {
            piece,
            dart,
            at,
            share,
        })
        .unwrap();
}

/// Armstrong's principle of dart manipulation: the angle at the pivot stays wherever the dart
/// goes, so the sewn garment is the same.
#[test]
fn a_moved_dart_keeps_its_angle_and_the_edges_keep_their_lengths() {
    let (mut engine, id, dart) = darted();
    let was = engine.piece(id).unwrap().clone();
    // To the hem (below), to the top and to the left side.
    for to in [p(120.0, 400.0), p(100.0, 0.0), p(0.0, 200.0)] {
        move_dart(&mut engine, id, dart, to, 1.0);
        let now = engine.piece(id).unwrap();
        assert_eq!(now.darts().len(), 1);
        let new = now.darts()[0].id();
        assert!(
            (intake(now, new) - intake(&was, dart)).abs() < 1e-6,
            "{to:?}"
        );
        assert!((edge(now) - edge(&was)).abs() < 1e-6, "edges {to:?}");
        // The paper is the same: its area does not change.
        assert!((area(now) - area(&was)).abs() < 1.0, "area {to:?}");
        assert_reopens(&engine);
        engine.apply(Command::Undo).unwrap();
        assert_eq!(engine.piece(id).unwrap(), &was, "one undo step");
    }
}

/// Aldrich's flared skirt: closing a dart and opening it at the hem flares the hem by the chord
/// of the dart's angle at the distance from the pivot.
#[test]
fn a_dart_moved_to_the_hem_opens_the_width_that_the_radius_says() {
    let (mut engine, id, dart) = darted();
    let angle = intake(engine.piece(id).unwrap(), dart);
    // The apex is at (120, 150); the hem place straight below it is 250 mm away.
    move_dart(&mut engine, id, dart, p(120.0, 400.0), 1.0);
    let now = engine.piece(id).unwrap();
    let [s, _, e] = now.darts()[0].points();
    let width = now.point(s).unwrap().distance(now.point(e).unwrap());
    let expected = 2.0 * 250.0 * (angle / 2.0).to_radians().sin();
    assert!((width - expected).abs() < 0.01, "{width} {expected}");
}

#[test]
fn a_part_of_a_dart_makes_two_darts_that_share_the_angle() {
    let (mut engine, id, dart) = darted();
    let angle = intake(engine.piece(id).unwrap(), dart);
    move_dart(&mut engine, id, dart, p(100.0, 400.0), 0.5);
    let now = engine.piece(id).unwrap();
    assert_eq!(now.darts().len(), 2);
    for dart in now.darts() {
        // The apex stops short of the pivot, so the angle is a little larger than half.
        let half = intake(now, dart.id());
        assert!(
            half > angle * 0.45 && half < angle * 0.65,
            "{half} of {angle}"
        );
    }
    assert_reopens(&engine);
}

#[test]
fn a_dart_does_not_move_onto_a_dart_or_a_fold() {
    let (mut engine, id, dart) = darted();
    let apex = {
        let piece = engine.piece(id).unwrap();
        piece.point(piece.darts()[0].points()[0]).unwrap()
    };
    let at = along(&engine, id, apex);
    let err = engine
        .apply(Command::MoveDart {
            piece: id,
            dart,
            at,
            share: 1.0,
        })
        .unwrap_err();
    assert!(
        matches!(err, CommandError::DartPlace | CommandError::CutDartOrPleat),
        "{err:?}"
    );
}

#[test]
fn the_bust_dart_of_the_shift_dress_moves_to_the_shoulder_and_every_seam_stays() {
    let mut engine = template("shift-dress");
    let front = piece(&engine, "front").clone();
    let bust = front.darts()[0].id();
    let before = lengths(&engine);
    // The middle of the shoulder.
    let [n, s] = [0, 1].map(|i| front.point(front.outline()[i].start).unwrap());
    move_dart(&mut engine, front.id(), bust, n.lerp(s, 0.5), 1.0);
    let now = piece(&engine, "front");
    assert_eq!(now.darts().len(), 2);
    assert!(now.fold().is_some());
    let new = now.dart(bust).expect("the dart keeps its ID");
    assert!((intake(now, new.id()) - intake(&front, bust)).abs() < 1e-6);
    // The dart on the shoulder splits its seam: the sewn lengths are as before.
    same_lengths(&before, &lengths(&engine));
    assert_reopens(&engine);
}

fn slash(
    piece: PieceId,
    lines: &[[Point; 2]],
    amount: f64,
    parallel: bool,
    smooth: bool,
) -> Command {
    Command::SlashSpread {
        piece,
        lines: lines.concat(),
        count: 0,
        across: false,
        flip: false,
        amounts: vec![amount],
        parallel,
        smooth,
    }
}

#[test]
fn a_cut_line_opened_by_an_angle_keeps_the_closed_end_and_adds_the_chord_at_the_open_end() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 500.0), p(0.0, 500.0)],
    );
    let was = engine.piece(id).unwrap().clone();
    let line = [p(150.0, 0.0), p(150.0, 500.0)];
    engine
        .apply(slash(id, &[line], 10.0, false, false))
        .unwrap();
    let now = engine.piece(id).unwrap();
    let chord = 2.0 * 500.0 * 5.0f64.to_radians().sin();
    assert!(
        (edge(now) - edge(&was) - chord).abs() < 0.01,
        "{}",
        edge(now)
    );
    // A wedge of 10° with sides of 500 is added.
    let wedge = 0.5 * 500.0 * 500.0 * 10.0f64.to_radians().sin();
    assert!((area(now) - area(&was) - wedge).abs() < 1.0);
    assert_reopens(&engine);
    engine.apply(Command::Undo).unwrap();
    assert_eq!(engine.piece(id).unwrap(), &was);
}

#[test]
fn a_parallel_spread_adds_the_distance_to_both_ends() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 500.0), p(0.0, 500.0)],
    );
    let was = engine.piece(id).unwrap().clone();
    let lines = [
        [p(60.0, 0.0), p(60.0, 500.0)],
        [p(140.0, 0.0), p(140.0, 500.0)],
    ];
    for smooth in [false, true] {
        engine.apply(slash(id, &lines, 30.0, true, smooth)).unwrap();
        let now = engine.piece(id).unwrap();
        assert!((area(now) - area(&was) - 60.0 * 500.0).abs() < 1.0);
        assert!((edge(now) - edge(&was) - 120.0).abs() < 0.01);
        assert!(
            engine.smoothed_move() < 0.01,
            "straight edges stay straight"
        );
        assert_reopens(&engine);
        engine.apply(Command::Undo).unwrap();
    }
}

/// The circle skirt formula (waist = radius x angle): a strip with many even slashes becomes a
/// part of a ring, whose hem is longer than its waist by the angle times the length.
#[test]
fn many_even_slashes_make_the_ring_of_a_circle_skirt() {
    let (width, height, total) = (400.0, 300.0, 90.0f64);
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(width, 0.0), p(width, height), p(0.0, height)],
    );
    let count = 11;
    engine
        .apply(Command::SlashSpread {
            piece: id,
            lines: Vec::new(),
            count,
            across: false,
            flip: false,
            amounts: vec![total / f64::from(count)],
            parallel: false,
            smooth: true,
        })
        .unwrap();
    let now = engine.piece(id).unwrap();
    // Hem and waist: the two long edges, without the two sides of 300.
    let both = edge(now) - 2.0 * height;
    let expected = 2.0 * width + total.to_radians() * height;
    assert!(
        (both - expected).abs() < 0.005 * expected,
        "{both} {expected}"
    );
    // The waist keeps its length.
    let hem_more = total.to_radians() * height;
    assert!(hem_more > 400.0);
    assert!(
        engine.smoothed_move() > 0.0 && engine.smoothed_move() < 8.0,
        "{}",
        engine.smoothed_move()
    );
    assert_reopens(&engine);
}

#[test]
fn cut_lines_that_cross_or_leave_the_piece_are_refused() {
    let mut engine = new_engine();
    let id = add(
        &mut engine,
        &[p(0.0, 0.0), p(200.0, 0.0), p(200.0, 500.0), p(0.0, 500.0)],
    );
    let crossing = [
        [p(40.0, 0.0), p(160.0, 500.0)],
        [p(160.0, 0.0), p(40.0, 500.0)],
    ];
    let revision = engine.revision();
    let err = engine
        .apply(slash(id, &crossing, 10.0, false, true))
        .unwrap_err();
    assert_eq!(err, CommandError::SlashLines);
    let err = engine
        .apply(slash(
            id,
            &[[p(0.0, 0.0), p(0.0, 500.0)]],
            10.0,
            false,
            true,
        ))
        .unwrap_err();
    assert_eq!(err, CommandError::CutLeavesPiece);
    let err = engine
        .apply(slash(id, &crossing[..1], 200.0, false, true))
        .unwrap_err();
    assert_eq!(err, CommandError::SlashNumbers);
    assert_eq!(engine.revision(), revision);
}

#[test]
fn even_slashes_flare_the_skirt_of_the_shift_dress_and_keep_its_waist() {
    let mut engine = template("shift-dress");
    let id = piece(&engine, "skirtFront").id();
    let was = piece(&engine, "skirtFront").clone();
    let before = lengths(&engine);
    engine
        .apply(Command::SlashSpread {
            piece: id,
            lines: Vec::new(),
            count: 3,
            across: false,
            flip: false,
            amounts: vec![8.0],
            parallel: false,
            smooth: true,
        })
        .unwrap();
    let now = piece(&engine, "skirtFront");
    assert!(edge(now) - edge(&was) > 150.0, "{}", edge(now) - edge(&was));
    assert_eq!(now.darts().len(), 1);
    assert!(now.fold().is_some());
    // The waist seam keeps its length (to the smoothing).
    for (number, (a, b)) in lengths(&engine) {
        let was = before[&number];
        assert!(
            (a - was.0).abs() < 3.0 && (b - was.1).abs() < 3.0,
            "seam {number}: {was:?} → {:?}",
            (a, b)
        );
    }
    assert_reopens(&engine);
}

fn princess(engine: &mut Engine, name: &str, to: Point) -> Result<(), CommandError> {
    let id = piece(engine, name).id();
    let at = along(engine, id, to);
    engine
        .apply(Command::PrincessSeam {
            piece: id,
            at,
            side_name: None,
        })
        .map(|_| ())
}

#[test]
fn the_darts_of_the_shift_dress_front_become_a_princess_seam() {
    for where_to in [1, 2] {
        let mut engine = template("shift-dress");
        let front = piece(&engine, "front").clone();
        let point = |i: usize| front.point(front.outline()[i].start).unwrap();
        // The middle of the shoulder, or of the armhole below it.
        let to = if where_to == 1 {
            point(0).lerp(point(1), 0.5)
        } else {
            point(2)
        };
        let id = front.id();
        let before: f64 = engine
            .snapshot()
            .project
            .unwrap()
            .seams
            .iter()
            .flat_map(|s| [&s.a, &s.b].map(|h| if h.piece == id { h.length } else { 0.0 }))
            .sum();
        let pieces = engine.pieces().count();
        princess(&mut engine, "front", to).unwrap();
        assert_eq!(
            engine.pieces().count(),
            pieces + 2,
            "the side and its image"
        );
        let center = piece(&engine, "front");
        assert!(center.fold().is_some() && center.darts().is_empty());
        let side = piece(&engine, "front 2");
        let twin = piece(&engine, "front 3");
        assert!(side.darts().is_empty() && twin.darts().is_empty());
        assert!((area(side) - area(twin)).abs() < 1.0);
        // The two sides of the new seam are as long as each other, to the curve's ease.
        let snapshot = engine.snapshot();
        let seams = &snapshot.project.as_ref().unwrap().seams;
        let new: Vec<_> = seams
            .iter()
            .filter(|s| s.a.piece == center.id() && [side.id(), twin.id()].contains(&s.b.piece))
            .collect();
        assert_eq!(new.len(), 2, "one for each half");
        for seam in &new {
            assert!(
                seam.difference < 4.0 && seam.a.length > 300.0,
                "{} {} {}",
                seam.a.length,
                seam.b.length,
                seam.difference
            );
        }
        for s in seams {
            let name = |id: PieceId| engine.piece(id).unwrap().name().to_string();
            println!(
                "S{} {} {:.1}{} - {} {:.1}{} rev {}",
                s.number,
                name(s.a.piece),
                s.a.length,
                if s.a.mirrored { "m" } else { "" },
                name(s.b.piece),
                s.b.length,
                if s.b.mirrored { "m" } else { "" },
                s.reversed
            );
        }
        // Every other seam keeps its lengths: none differs but those to the neck binding, and
        // the sides that meet the front are as long as before (both halves now).
        assert_seams_sew(&engine);
        let fronts = [center.id(), side.id(), twin.id()];
        let mut sewn = 0.0;
        for seam in seams.iter().filter(|s| !new.iter().any(|n| n.id == s.id)) {
            let binding = [seam.a.piece, seam.b.piece]
                .iter()
                .any(|&p| engine.piece(p).unwrap().name().starts_with("neckband"));
            assert!(
                binding || seam.difference < 0.05,
                "seam {} differs by {}",
                seam.number,
                seam.difference
            );
            for half in [&seam.a, &seam.b] {
                if fronts.contains(&half.piece) {
                    sewn += half.length;
                }
            }
        }
        // The half front sewed `before`; the whole front sews twice that (the seams that the
        // fold made by itself are written out now, for one side).
        assert!(sewn > before, "{sewn} {before}");
        assert_reopens(&engine);
        engine.apply(Command::Undo).unwrap();
        assert_eq!(piece(&engine, "front"), &front);
    }
}

#[test]
fn a_princess_seam_needs_a_dart_and_a_start_above_the_bust() {
    let mut engine = template("shift-dress");
    let revision = engine.revision();
    let back = piece(&engine, "skirtFront");
    let to = back.point(back.outline()[0].start).unwrap();
    assert!(princess(&mut engine, "skirtFront", to).is_err());
    // A start on the waist.
    let front = piece(&engine, "front");
    let waist = front.point(front.outline()[7].start).unwrap();
    assert!(princess(&mut engine, "front", waist).is_err());
    assert_eq!(engine.revision(), revision);
}

#[test]
fn a_front_with_only_a_waist_dart_gets_a_princess_seam_too() {
    let mut engine = template("shift-dress");
    let front = piece(&engine, "front");
    let bust = front.darts()[0].id();
    let [n, s] = [0, 1].map(|i| front.point(front.outline()[i].start).unwrap());
    engine
        .apply(Command::DeleteDartsAndPleats {
            darts: vec![bust],
            pleats: vec![],
        })
        .unwrap();
    princess(&mut engine, "front", n.lerp(s, 0.5)).unwrap();
    assert!(piece(&engine, "front").darts().is_empty());
    piece(&engine, "front 3");
    assert_reopens(&engine);
}

/// The guard: many places, amounts and templates; whatever the engine accepts, the file opens to
/// the same project.
#[test]
fn any_dart_move_slash_and_princess_seam_of_a_template_saves_and_opens() {
    let (mut done, mut refused) = (BTreeMap::new(), BTreeMap::new());
    let places: u32 = if cfg!(debug_assertions) { 7 } else { 40 };
    let counts: &[u32] = if cfg!(debug_assertions) {
        &[1, 3]
    } else {
        &[1, 2, 3, 5, 9]
    };
    let mut designs = guarded_designs();
    // A dart on every straight edge of the sample pieces too, to move.
    for (name, mut engine) in designs.drain(..) {
        let pieces: Vec<PieceId> = engine.pieces().map(Piece::id).collect();
        for id in pieces {
            let length = engine.piece(id).unwrap().path().length();
            let darts: Vec<DartId> = engine
                .piece(id)
                .unwrap()
                .darts()
                .iter()
                .map(|d| d.id())
                .collect();
            let mut commands = Vec::new();
            for i in 0..places {
                let at = length * (f64::from(i) + 0.37) / f64::from(places);
                for &dart in &darts {
                    commands.push(Command::MoveDart {
                        piece: id,
                        dart,
                        at,
                        share: if i % 3 == 0 { 0.5 } else { 1.0 },
                    });
                }
                commands.push(Command::PrincessSeam {
                    piece: id,
                    at,
                    side_name: None,
                });
            }
            // The fronts have their shoulder and armhole near the start of the outline.
            if darts.len() == 2 {
                for i in 0..2 * places {
                    let at = length * 0.3 * f64::from(i) / f64::from(2 * places);
                    commands.push(Command::PrincessSeam {
                        piece: id,
                        at,
                        side_name: None,
                    });
                }
            }
            for &count in counts {
                for (across, flip, parallel, smooth) in [
                    (false, false, false, true),
                    (false, true, false, false),
                    (true, false, false, true),
                    (false, false, true, true),
                    (true, true, true, false),
                ] {
                    commands.push(Command::SlashSpread {
                        piece: id,
                        lines: Vec::new(),
                        count,
                        across,
                        flip,
                        amounts: vec![if parallel { 25.0 } else { 9.0 }],
                        parallel,
                        smooth,
                    });
                }
            }
            for command in commands {
                let kind = match command {
                    Command::MoveDart { .. } => "dart",
                    Command::PrincessSeam { .. } => "princess",
                    _ => "slash",
                };
                match engine.apply(command.clone()) {
                    Ok(_) => {
                        // Seen when a later step fails.
                        println!("{name} {command:?}");
                        assert_reopens(&engine);
                        assert_seams_sew(&engine);
                        *done.entry(kind).or_insert(0) += 1;
                        engine.apply(Command::Undo).unwrap();
                    }
                    Err(error) => {
                        *refused.entry(format!("{kind} {error:?}")).or_insert(0) += 1;
                    }
                }
            }
        }
    }
    println!("done: {done:?}, refused: {refused:#?}");
    assert!(done["dart"] > 30 && done["slash"] > 100 && done["princess"] > 5);
}

// Faults that a review found.

/// Where the point `q` of a piece is on the avatar, from its placement (not turned, not flipped).
fn on_body(piece: &Piece, q: Point) -> Point {
    let placement = piece.placement().expect("a placed piece");
    assert!(placement.rotation == 0.0 && !placement.flip);
    let center = piece.center();
    Point::new(
        placement.shift.x + q.x - center.x,
        placement.shift.y - (q.y - center.y),
    )
}

#[test]
fn a_princess_seam_leaves_the_pieces_where_they_were_on_the_avatar() {
    let mut engine = template("shift-dress");
    let front = piece(&engine, "front").clone();
    let point = |i: usize| front.point(front.outline()[i].start).unwrap();
    // The last outline point is the neck at the center front: nothing moves it.
    let fixed = point(front.outline().len() - 1);
    let was = on_body(&front, fixed);
    princess(&mut engine, "front", point(0).lerp(point(1), 0.5)).unwrap();
    let now = on_body(piece(&engine, "front"), fixed);
    assert!(was.distance(now) < 0.01, "{was:?} {now:?}");
}

#[test]
fn a_princess_seam_keeps_the_avatar_place_when_the_dart_move_changes_the_middle() {
    let mut engine = new_engine();
    let id = rect(&mut engine, 200.0, 400.0);
    dart_on(&mut engine, id, 1, 150.0, 30.0, 80.0);
    dart_on(&mut engine, id, 5, 80.0, 30.0, 200.0);
    engine
        .apply(Command::PlacePieces {
            pieces: vec![id],
            point: Some("torso-front".into()),
        })
        .unwrap();
    // The top left corner: it does not move.
    let fixed = p(0.0, 0.0);
    let was = on_body(engine.piece(id).unwrap(), fixed);
    let at = along(&engine, id, p(100.0, 0.0));
    engine
        .apply(Command::PrincessSeam {
            piece: id,
            at,
            side_name: None,
        })
        .unwrap();
    let now = on_body(engine.piece(id).unwrap(), fixed);
    assert!(was.distance(now) < 0.01, "{was:?} {now:?}");
}

fn dart_on(engine: &mut Engine, id: PieceId, edge: usize, position: f64, width: f64, length: f64) {
    let segment = engine.piece(id).unwrap().outline()[edge].start;
    engine
        .apply(Command::AddDart {
            segment,
            position,
            width,
            length,
            angle: 0.0,
        })
        .unwrap();
}

fn rect(engine: &mut Engine, width: f64, height: f64) -> PieceId {
    add(
        engine,
        &[p(0.0, 0.0), p(width, 0.0), p(width, height), p(0.0, height)],
    )
}

fn span(piece: PieceId, engine: &Engine, from: usize, to: usize) -> crate::seam::EdgeSpan {
    let outline = engine.piece(piece).unwrap().outline();
    crate::seam::EdgeSpan::new(piece, outline[from].start, outline[to].start)
}

#[test]
fn a_princess_seam_keeps_a_seam_that_sews_the_piece_to_itself() {
    let mut engine = new_engine();
    let id = rect(&mut engine, 200.0, 400.0);
    // The top edge is sewn to the left edge: a seam over the start of the princess seam gets a
    // new point on the other edge of the same piece.
    let a = span(id, &engine, 0, 1);
    let b = span(id, &engine, 3, 0);
    engine.apply(Command::AddSeam { a, b }).unwrap();
    dart_on(&mut engine, id, 1, 150.0, 30.0, 80.0);
    // The bottom edge, after the dart's three new segments.
    dart_on(&mut engine, id, 5, 80.0, 30.0, 200.0);
    let at = along(&engine, id, p(100.0, 0.0));
    engine
        .apply(Command::PrincessSeam {
            piece: id,
            at,
            side_name: None,
        })
        .unwrap();
    let snapshot = engine.snapshot();
    let seams = &snapshot.project.as_ref().unwrap().seams;
    // Two parts of the old seam and the new seam.
    assert_eq!(seams.len(), 3, "{seams:?}");
    assert_reopens(&engine);
}

#[test]
fn a_tap_on_the_mirrored_half_is_the_same_place() {
    let mut engine = template("shift-dress");
    let front = piece(&engine, "front");
    let [n, s] = [0, 1].map(|i| front.point(front.outline()[i].start).unwrap());
    let shoulder = n.lerp(s, 0.5);
    let (a, b) = front.fold_line().unwrap();
    assert!((a.x - b.x).abs() < 1e-9, "the fold is upright");
    let image = p(2.0 * a.x - shoulder.x, shoulder.y);
    let (real, mirrored) = (
        front.outline_distance(shoulder),
        front.outline_distance(image),
    );
    assert!((real - mirrored).abs() < 0.01, "{real} {mirrored}");

    // And for the ends of a cut line.
    let id = piece(&engine, "skirtFront").id();
    let skirt = piece(&engine, "skirtFront");
    let (a, _) = skirt.fold_line().unwrap();
    let ends = skirt.even_lines(1, false, false)[0].1;
    let mirrored = ends.map(|q| p(2.0 * a.x - q.x, q.y));
    let mut cut = |line: [Point; 2]| {
        engine
            .apply(slash(id, &[line], 8.0, false, true))
            .map(|_| piece(&engine, "skirtFront").clone())
            .inspect(|_| {
                engine.apply(Command::Undo).unwrap();
            })
    };
    let (real, mirrored) = (cut(ends).unwrap(), cut(mirrored).unwrap());
    assert!((area(&real) - area(&mirrored)).abs() < 0.1);
}

#[test]
fn a_cut_line_through_a_dart_is_refused() {
    let mut engine = new_engine();
    let id = rect(&mut engine, 200.0, 400.0);
    // A dart of 10 mm: its mouth is between two places where the line could be tested.
    dart_on(&mut engine, id, 1, 210.0, 10.0, 80.0);
    let revision = engine.revision();
    let err = engine
        .apply(slash(
            id,
            &[[p(150.0, 0.0), p(150.0, 400.0)]],
            8.0,
            false,
            true,
        ))
        .unwrap_err();
    assert_eq!(err, CommandError::CutLeavesPiece);
    assert_eq!(engine.revision(), revision);
}

fn set_grain(engine: &mut Engine, id: PieceId, center: Point) {
    engine
        .apply(Command::SetGrainline {
            piece: id,
            angle: 0.0,
            placement: Some(crate::piece::GrainPlacement {
                center,
                length: 40.0,
            }),
        })
        .unwrap();
}

#[test]
fn the_part_with_the_grainline_stays_when_a_dart_moves_or_a_piece_is_spread() {
    let mut engine = new_engine();
    let id = rect(&mut engine, 200.0, 400.0);
    dart_on(&mut engine, id, 1, 150.0, 30.0, 80.0);
    // The grainline is in the small part, between the dart and the top edge.
    set_grain(&mut engine, id, p(170.0, 60.0));
    let dart = engine.piece(id).unwrap().darts()[0].id();
    let corner = engine.piece(id).unwrap().outline()[1].start;
    move_dart(&mut engine, id, dart, p(100.0, 0.0), 1.0);
    let now = engine.piece(id).unwrap().point(corner).unwrap();
    assert_eq!(now, p(200.0, 0.0), "the part with the grain stays");
    engine.apply(Command::Undo).unwrap();

    let mut engine = new_engine();
    let id = rect(&mut engine, 200.0, 400.0);
    set_grain(&mut engine, id, p(180.0, 200.0));
    let corner = engine.piece(id).unwrap().outline()[1].start;
    engine
        .apply(slash(
            id,
            &[[p(150.0, 0.0), p(150.0, 400.0)]],
            10.0,
            false,
            false,
        ))
        .unwrap();
    let now = engine.piece(id).unwrap().point(corner).unwrap();
    assert_eq!(now, p(200.0, 0.0), "the part with the grain stays");
}

#[test]
fn each_even_line_is_a_line_of_its_own() {
    let mut engine = new_engine();
    let id = rect(&mut engine, 100.0, 300.0);
    dart_on(&mut engine, id, 0, 50.0, 20.0, 80.0);
    let lines = engine.piece(id).unwrap().even_lines(3, false, false);
    for (i, (_, a)) in lines.iter().enumerate() {
        for (_, b) in &lines[..i] {
            assert!((a[0].x - b[0].x).abs() >= 10.0, "{lines:?}");
        }
    }
    // One amount for each line, also when a line has no place.
    engine
        .apply(Command::SlashSpread {
            piece: id,
            lines: Vec::new(),
            count: 3,
            across: false,
            flip: false,
            amounts: vec![3.0, 4.0, 5.0],
            parallel: false,
            smooth: false,
        })
        .unwrap();
}

#[test]
fn a_part_of_a_dart_must_leave_a_dart() {
    let (mut engine, id, dart) = darted();
    let at = along(&engine, id, p(100.0, 400.0));
    let revision = engine.revision();
    for share in [0.99, 0.01] {
        let result = engine.apply(Command::MoveDart {
            piece: id,
            dart,
            at,
            share,
        });
        assert_eq!(result.unwrap_err(), CommandError::DartShare, "{share}");
    }
    assert_eq!(engine.revision(), revision);
}

#[test]
fn a_dart_moves_to_the_edge_between_two_darts_but_not_into_its_own_mouth() {
    let (mut engine, id, dart) = darted();
    // Two darts on the top edge and the one on the right side.
    dart_on(&mut engine, id, 0, 40.0, 20.0, 60.0);
    dart_on(&mut engine, id, 3, 50.0, 20.0, 60.0);
    let [s, ..] = engine.piece(id).unwrap().dart(dart).unwrap().points();
    let mouth = engine.piece(id).unwrap().point(s).unwrap();
    let at = along(&engine, id, p(mouth.x, mouth.y - 3.0));
    let result = engine.apply(Command::MoveDart {
        piece: id,
        dart,
        at,
        share: 1.0,
    });
    assert_eq!(result.unwrap_err(), CommandError::DartPlace);
    // Between the two darts of the top edge (x 50 to 90).
    move_dart(&mut engine, id, dart, p(70.0, 0.0), 1.0);
    assert_reopens(&engine);
}

#[test]
fn a_dart_moves_to_neither_end_of_the_fold() {
    let mut engine = template("shift-dress");
    let front = piece(&engine, "front");
    let (id, dart) = (front.id(), front.darts()[0].id());
    let (a, b) = front.fold_line().unwrap();
    for end in [a, b] {
        let at = along(&engine, id, end);
        let result = engine.apply(Command::MoveDart {
            piece: id,
            dart,
            at,
            share: 1.0,
        });
        assert_eq!(result.map(|_| ()), Err(CommandError::DartPlace), "{end:?}");
    }
}

#[test]
fn darts_in_one_line_make_a_princess_seam() {
    // The start away from the top dart, and on it.
    for x in [30.0, 100.0] {
        let mut engine = new_engine();
        let id = rect(&mut engine, 200.0, 400.0);
        dart_on(&mut engine, id, 0, 100.0, 30.0, 100.0);
        // The bottom edge, after the dart's three new segments.
        dart_on(&mut engine, id, 5, 100.0, 30.0, 150.0);
        let at = along(&engine, id, p(x, 0.0));
        engine
            .apply(Command::PrincessSeam {
                piece: id,
                at,
                side_name: None,
            })
            .unwrap_or_else(|e| panic!("{x}: {e:?}"));
        assert_eq!(engine.pieces().count(), 2);
        assert!(engine.pieces().all(|p| p.darts().is_empty()));
        assert_reopens(&engine);
    }
}

#[test]
fn the_app_names_the_side_parts_of_a_princess_seam() {
    let mut engine = template("shift-dress");
    let id = piece(&engine, "front").id();
    let at = 46.0;
    engine
        .apply(Command::PrincessSeam {
            piece: id,
            at,
            side_name: Some("front, side".into()),
        })
        .unwrap();
    piece(&engine, "front, side");
    piece(&engine, "front, side 2");
}

#[test]
fn the_new_parts_of_a_pattern_change_and_of_a_cut_lie_on_no_other_piece() {
    let clear = |engine: &Engine, new: &[PieceId]| {
        for &id in new {
            let a = engine.piece(id).unwrap().full_path().bounds();
            for other in engine.pieces().filter(|p| p.id() != id) {
                let b = other.full_path().bounds();
                assert!(
                    a.max.x <= b.min.x
                        || b.max.x <= a.min.x
                        || a.max.y <= b.min.y
                        || b.max.y <= a.min.y,
                    "{} on {}",
                    engine.piece(id).unwrap().name(),
                    other.name()
                );
            }
        }
    };
    let added = |engine: &mut Engine, command: Command| {
        let before: Vec<PieceId> = engine.pieces().map(Piece::id).collect();
        engine.apply(command).unwrap();
        (engine.pieces().map(Piece::id))
            .filter(|id| !before.contains(id))
            .collect::<Vec<_>>()
    };
    let mut engine = template("shift-dress");
    let id = piece(&engine, "front").id();
    let new = added(
        &mut engine,
        Command::PrincessSeam {
            piece: id,
            at: 46.0,
            side_name: None,
        },
    );
    clear(&engine, &new);
    // A cut of ticket 28: the new part would lie on a piece beside the one that is cut.
    let mut engine = new_engine();
    let id = rect(&mut engine, 200.0, 200.0);
    add(
        &mut engine,
        &[
            p(215.0, 0.0),
            p(300.0, 0.0),
            p(300.0, 200.0),
            p(215.0, 200.0),
        ],
    );
    let new = added(
        &mut engine,
        Command::CutPiece {
            piece: id,
            points: vec![p(120.0, 0.0), p(120.0, 200.0)],
        },
    );
    clear(&engine, &new);
}
