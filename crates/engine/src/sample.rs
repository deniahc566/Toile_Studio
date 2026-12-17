//! Sample projects (ticket 16): small projects that the app opens from the File menu ("Open
//! sample") and that the tests use. A sample is made with commands, as a person would make it,
//! so it is always a valid project of the current file version; [`sample`] gives it as a project
//! file (no undo history).
//!
//! - `"bodice"`: a sleeveless bodice, a front and a back (mirror images of each other, the front
//!   neckline lower; the back drawn to the right of the front), with a shoulder seam and a side
//!   seam on each side, the front on the front torso and the back on the back torso. Simulate sews it into a garment on the avatar.
//! - `"folded-bodice"` (ticket 36; the tests use it, the File menu does not show it): the same
//!   bodice drawn as two halves on a fold line (the centre front and the centre back), the same
//!   full pieces. Its two seams sew the front's drawn half to the back's mirrored half at the
//!   shoulder and the side; their mirrors sew the other side.
//! - `"t-shirt"` (ticket 41; the tests use it, the File menu does not show it): a T-shirt with
//!   short sleeves cut in one with the body (kimono sleeves), a front and a back sewn along the
//!   shoulders and the top of the sleeves, and under the sleeves and down the sides. The browser
//!   checks and the native tests time the solver on it (about 2 400 vertices at 20 mm).
//! - `"darted-bodice"` (ticket 47; the tests use it, the File menu does not show it): the bodice
//!   with two waist darts in the front and two in the back, [`WAIST_DART_WIDTH`] wide and
//!   [`WAIST_DART_LENGTH`] long, square to the hem at [`WAIST_DART_X`] mm each side of the centre.
//!   Simulate closes them: the garment is narrower at the hem.

use serde::Deserialize;

use crate::geometry::Point;
use crate::{Command, EdgeSpan, Engine, HandleEnd, PieceId, PointId, SegmentKind};

/// The keys of the samples.
pub const SAMPLES: [&str; 4] = ["bodice", "folded-bodice", "t-shirt", "darted-bodice"];

/// The names in a sample project, in the language of the user (ticket 39: the app gives them).
/// Wire format: `{ "project": "Sample bodice", "front": "Front", "back": "Back" }`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SampleNames {
    pub project: String,
    pub front: String,
    pub back: String,
}

impl SampleNames {
    pub fn new(project: &str, front: &str, back: &str) -> Self {
        Self {
            project: project.to_owned(),
            front: front.to_owned(),
            back: back.to_owned(),
        }
    }
}

/// The project file of a sample with these names, or `None` if there is no sample with this key.
pub fn sample(key: &str, names: &SampleNames) -> Option<Vec<u8>> {
    let mut engine = Engine::new();
    match key {
        "bodice" => bodice(&mut engine, names),
        "folded-bodice" => folded_bodice(&mut engine, names),
        "t-shirt" => t_shirt(&mut engine, names),
        "darted-bodice" => darted_bodice(&mut engine, names),
        _ => return None,
    }
    engine.save()
}

/// A point of the pattern, mm (y down).
type Xy = (f64, f64);

/// The bodice's outline, mm (y down), clockwise on the screen, from the neck point on the right:
/// shoulder, armhole (a curve), side, hem, side, armhole, shoulder, then the neckline (a curve)
/// back to the start. The pattern's right is the body's left on the front and its right on the
/// back (each piece is seen from outside), so the front's right shoulder sews to the back's left.
const OUTLINE: [Xy; 8] = [
    (100.0, 0.0),
    (195.0, 35.0),
    (250.0, 280.0),
    (260.0, 540.0),
    (-260.0, 540.0),
    (-250.0, 280.0),
    (-195.0, 35.0),
    (-100.0, 0.0),
];
/// The outline segments that are curves (by their start point) and their two handles.
const ARMHOLES: [(usize, Xy, Xy); 2] = [
    (1, (178.0, 150.0), (195.0, 275.0)),
    (5, (-195.0, 275.0), (-178.0, 150.0)),
];
/// The neckline (from point 7 to point 0): the handles' depth below the neck points, mm.
const FRONT_NECK: f64 = 95.0;
const BACK_NECK: f64 = 25.0;
/// The back is drawn this far to the right of the front, mm (the pattern pieces do not overlap;
/// the placement on the avatar does not depend on it).
const BACK_SHIFT: f64 = 560.0;

fn bodice(engine: &mut Engine, names: &SampleNames) {
    apply(
        engine,
        Command::NewProject {
            name: names.project.clone(),
        },
    );
    let mut pieces = Vec::new();
    for (name, neck, shift) in [
        (&names.front, FRONT_NECK, 0.0),
        (&names.back, BACK_NECK, BACK_SHIFT),
    ] {
        apply(
            engine,
            Command::AddPiece {
                points: OUTLINE
                    .iter()
                    .map(|&(x, y)| Point::new(x + shift, y))
                    .collect(),
                name: name.clone(),
            },
        );
        let (id, points) = last_piece(engine);
        apply(
            engine,
            Command::RenamePiece {
                piece: id,
                name: name.clone(),
            },
        );
        let curves = ARMHOLES
            .iter()
            .copied()
            .chain([(7, (-90.0, neck), (90.0, neck))]);
        for (start, ctrl1, ctrl2) in curves {
            let segment = points[start];
            apply(
                engine,
                Command::ConvertSegment {
                    segment,
                    kind: SegmentKind::Cubic,
                },
            );
            for (handle, (x, y)) in [(HandleEnd::Start, ctrl1), (HandleEnd::End, ctrl2)] {
                apply(
                    engine,
                    Command::MoveHandle {
                        segment,
                        handle,
                        position: Point::new(x + shift, y),
                    },
                );
            }
        }
        pieces.push((id, points));
    }
    let [(front, f), (back, k)] = [pieces[0].clone(), pieces[1].clone()];
    let span = |piece: PieceId, points: &[PointId], from: usize, to: usize| {
        EdgeSpan::new(piece, points[from], points[to])
    };
    // Shoulders and sides: the front's right side (the body's left) with the back's left side,
    // and the other way round. `AddSeam` sews them like a zip (neck to neck, hem to hem).
    for (a, b) in [
        ((0, 1), (6, 7)),
        ((6, 7), (0, 1)),
        ((2, 3), (4, 5)),
        ((4, 5), (2, 3)),
    ] {
        apply(
            engine,
            Command::AddSeam {
                a: span(front, &f, a.0, a.1),
                b: span(back, &k, b.0, b.1),
            },
        );
    }
    // Each piece on the placement point of its name: the front torso and the back torso.
    apply(
        engine,
        Command::PlacePieces {
            pieces: vec![front, back],
            point: None,
        },
    );
}

/// The darted bodice's waist darts (ticket 47): mm between the legs on the hem, mm from the hem
/// to the apex, and mm from the centre of the piece to each dart.
pub const WAIST_DART_WIDTH: f64 = 24.0;
pub const WAIST_DART_LENGTH: f64 = 150.0;
pub const WAIST_DART_X: f64 = 95.0;

/// The darted bodice (see the module docs): the bodice, then two waist darts on each hem. The hem
/// runs from the right (point 3, x = 260) to the left (point 4, x = −260): the left dart goes on
/// first, then the right one on the hem's part between point 3 and the left dart.
fn darted_bodice(engine: &mut Engine, names: &SampleNames) {
    bodice(engine, names);
    let pieces: Vec<(PieceId, Vec<PointId>)> = engine
        .pieces()
        .map(|p| (p.id(), p.outline().iter().map(|s| s.start).collect()))
        .collect();
    for (_, points) in pieces {
        let hem = points[3];
        let right = OUTLINE[3].0;
        for x in [-WAIST_DART_X, WAIST_DART_X] {
            apply(
                engine,
                Command::AddDart {
                    segment: hem,
                    position: right - x,
                    width: WAIST_DART_WIDTH,
                    length: WAIST_DART_LENGTH,
                    angle: 0.0,
                },
            );
        }
    }
}

/// The right half of the bodice's outline (from the neck point, as [`OUTLINE`]), then the centre
/// line from the hem up to the neckline: the fold segment is the one from point 4.
const HALF: [Xy; 6] = [
    (100.0, 0.0),
    (195.0, 35.0),
    (250.0, 280.0),
    (260.0, 540.0),
    (0.0, 540.0),
    (0.0, 0.0),
];
/// The index of the fold segment's start in [`HALF`].
const HALF_FOLD: usize = 4;

/// The folded bodice (see the module docs). The half neckline is the right half of the bodice's
/// (split at its middle: from `(0, 3 n / 4)` with the handles `(47.5, 3 n / 4)` and
/// `(95, n / 2)`, `n` the neck depth), so the full pieces are the bodice's.
fn folded_bodice(engine: &mut Engine, names: &SampleNames) {
    apply(
        engine,
        Command::NewProject {
            name: names.project.clone(),
        },
    );
    let mut pieces = Vec::new();
    for (name, neck, shift) in [
        (&names.front, FRONT_NECK, 0.0),
        (&names.back, BACK_NECK, BACK_SHIFT),
    ] {
        let middle = 0.75 * neck;
        apply(
            engine,
            Command::AddPiece {
                points: HALF
                    .iter()
                    .enumerate()
                    .map(|(i, &(x, y))| Point::new(x + shift, if i == 5 { middle } else { y }))
                    .collect(),
                name: name.clone(),
            },
        );
        let (id, points) = last_piece(engine);
        apply(
            engine,
            Command::RenamePiece {
                piece: id,
                name: name.clone(),
            },
        );
        let curves = [ARMHOLES[0], (5, (47.5, middle), (95.0, 0.5 * neck))];
        for (start, ctrl1, ctrl2) in curves {
            let segment = points[start];
            apply(
                engine,
                Command::ConvertSegment {
                    segment,
                    kind: SegmentKind::Cubic,
                },
            );
            for (handle, (x, y)) in [(HandleEnd::Start, ctrl1), (HandleEnd::End, ctrl2)] {
                apply(
                    engine,
                    Command::MoveHandle {
                        segment,
                        handle,
                        position: Point::new(x + shift, y),
                    },
                );
            }
        }
        apply(
            engine,
            Command::SetFold {
                segment: points[HALF_FOLD],
            },
        );
        pieces.push((id, points));
    }
    let [(front, f), (back, k)] = [pieces[0].clone(), pieces[1].clone()];
    // The front's drawn half is the body's left; the back's mirrored half is too. The shoulder
    // and the side seam of the body's left; their mirrors are those of its right.
    for (from, to) in [(0, 1), (2, 3)] {
        apply(
            engine,
            Command::AddSeam {
                a: EdgeSpan::new(front, f[from], f[to]),
                b: EdgeSpan::new(back, k[from], k[to]).mirror(),
            },
        );
    }
    apply(
        engine,
        Command::PlacePieces {
            pieces: vec![front, back],
            point: None,
        },
    );
}

/// The T-shirt's outline, mm (y down), clockwise on the screen from the neck point on the right,
/// as [`OUTLINE`]: shoulder, sleeve end (top, bottom), underarm, side, hem, and back up the other
/// side; the neckline (a curve) from the last point to the first.
const T_SHIRT: [Xy; 12] = [
    (100.0, 0.0),
    (205.0, 40.0),
    (400.0, 140.0),
    (350.0, 300.0),
    (255.0, 250.0),
    (270.0, 680.0),
    (-270.0, 680.0),
    (-255.0, 250.0),
    (-350.0, 300.0),
    (-400.0, 140.0),
    (-205.0, 40.0),
    (-100.0, 0.0),
];
/// The back is drawn this far to the right of the front, mm.
const T_SHIRT_SHIFT: f64 = 900.0;

/// The T-shirt (see the module docs): sewn like the bodice, neck to neck and hem to hem.
fn t_shirt(engine: &mut Engine, names: &SampleNames) {
    apply(
        engine,
        Command::NewProject {
            name: names.project.clone(),
        },
    );
    let mut pieces = Vec::new();
    for (name, neck, shift) in [
        (&names.front, FRONT_NECK, 0.0),
        (&names.back, BACK_NECK, T_SHIRT_SHIFT),
    ] {
        apply(
            engine,
            Command::AddPiece {
                points: T_SHIRT
                    .iter()
                    .map(|&(x, y)| Point::new(x + shift, y))
                    .collect(),
                name: name.clone(),
            },
        );
        let (id, points) = last_piece(engine);
        apply(
            engine,
            Command::RenamePiece {
                piece: id,
                name: name.clone(),
            },
        );
        let segment = points[11];
        apply(
            engine,
            Command::ConvertSegment {
                segment,
                kind: SegmentKind::Cubic,
            },
        );
        for (handle, (x, y)) in [
            (HandleEnd::Start, (-90.0, neck)),
            (HandleEnd::End, (90.0, neck)),
        ] {
            apply(
                engine,
                Command::MoveHandle {
                    segment,
                    handle,
                    position: Point::new(x + shift, y),
                },
            );
        }
        pieces.push((id, points));
    }
    let [(front, f), (back, k)] = [pieces[0].clone(), pieces[1].clone()];
    // The shoulder and the top of the sleeve, then under the sleeve and the side: the front's
    // right (the body's left) with the back's left, and the other way round.
    for (a, b) in [
        ((0, 2), (9, 11)),
        ((9, 11), (0, 2)),
        ((3, 5), (6, 8)),
        ((6, 8), (3, 5)),
    ] {
        apply(
            engine,
            Command::AddSeam {
                a: EdgeSpan::new(front, f[a.0], f[a.1]),
                b: EdgeSpan::new(back, k[b.0], k[b.1]),
            },
        );
    }
    apply(
        engine,
        Command::PlacePieces {
            pieces: vec![front, back],
            point: None,
        },
    );
}

fn apply(engine: &mut Engine, command: Command) {
    engine
        .apply(command)
        .expect("the sample's commands are valid");
}

/// The last piece and its outline points in outline order.
fn last_piece(engine: &Engine) -> (PieceId, Vec<PointId>) {
    let piece = engine.pieces().last().expect("a piece was added");
    (
        piece.id(),
        piece.outline().iter().map(|s| s.start).collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(project: &str) -> SampleNames {
        SampleNames::new(project, "Front", "Back")
    }

    #[test]
    fn the_bodice_is_a_front_and_a_back_sewn_at_the_shoulders_and_the_sides() {
        assert_eq!(sample("nothing", &names("Nothing")), None);
        let mut engine = Engine::new();
        engine
            .load(&sample("bodice", &names("Sample bodice")).unwrap())
            .unwrap();
        let snapshot = engine.snapshot();
        let project = snapshot.project.unwrap();
        assert_eq!(project.name, "Sample bodice");
        let names: Vec<&str> = project.pieces.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Front", "Back"]);
        let points: Vec<_> = project
            .pieces
            .iter()
            .map(|p| p.placement.as_ref().unwrap().point.as_str())
            .collect();
        assert_eq!(points, ["torso-front", "torso-back"]);
        // Four seams of equal sides (no length difference), sewn like a zip.
        assert_eq!(project.seams.len(), 4);
        for seam in &project.seams {
            assert!(!seam.unequal && seam.difference < 1e-9, "{seam:?}");
            assert!(!seam.reversed);
        }
        // Opened from the file: nothing to undo.
        assert_eq!(snapshot.undo, None);
    }

    #[test]
    fn the_darted_bodice_is_the_bodice_with_two_waist_darts_in_each_piece() {
        let open = |key, project| {
            let mut engine = Engine::new();
            engine.load(&sample(key, &names(project)).unwrap()).unwrap();
            engine
        };
        let (bodice, darted) = (
            open("bodice", "Sample bodice"),
            open("darted-bodice", "Sample bodice with darts"),
        );
        let project = darted.snapshot().project.unwrap();
        let whole = bodice.snapshot().project.unwrap();
        for (piece, plain) in project.pieces.iter().zip(&whole.pieces) {
            assert_eq!(piece.darts.len(), 2, "{}", piece.name);
            assert_eq!(piece.point_count, plain.point_count + 6);
            for dart in &piece.darts {
                assert!((dart.width - WAIST_DART_WIDTH).abs() < 1e-9);
                assert!((dart.length - WAIST_DART_LENGTH).abs() < 1e-9);
                assert!(dart.angle.abs() < 1e-9);
            }
            // The two darts take in the area of two triangles.
            let taken = 2.0 * 0.5 * WAIST_DART_WIDTH * WAIST_DART_LENGTH;
            assert!((plain.area - piece.area - taken).abs() < 1e-6);
            assert_eq!(piece.placement, plain.placement);
        }
        // The same four seams, and the four darts sewn as seams of their pieces.
        assert_eq!(project.seams.len(), 4);
        for seam in &project.seams {
            assert!(!seam.unequal && seam.difference < 1e-9, "{seam:?}");
        }
        assert_eq!(darted.dart_seams().len(), 4);
    }

    #[test]
    fn the_t_shirt_is_a_front_and_a_back_with_sleeves_sewn_at_four_seams() {
        let mut engine = Engine::new();
        engine
            .load(&sample("t-shirt", &names("Sample T-shirt")).unwrap())
            .unwrap();
        let project = engine.snapshot().project.unwrap();
        assert_eq!(project.name, "Sample T-shirt");
        let names: Vec<&str> = project.pieces.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Front", "Back"]);
        for piece in &project.pieces {
            let point = &piece.placement.as_ref().unwrap().point;
            assert!(point.starts_with("torso-"), "{point}");
            // 800 mm across the sleeves, 680 mm long.
            assert!((piece.width - 800.0).abs() < 1e-9, "{}", piece.width);
            assert!((piece.height - 680.0).abs() < 1e-9, "{}", piece.height);
        }
        assert_eq!(project.seams.len(), 4);
        for seam in &project.seams {
            assert!(!seam.unequal && seam.difference < 1e-9, "{seam:?}");
        }
    }

    #[test]
    fn the_folded_bodice_is_the_bodice_on_two_fold_lines() {
        let open = |key, project| {
            let mut engine = Engine::new();
            engine.load(&sample(key, &names(project)).unwrap()).unwrap();
            engine
        };
        let (bodice, folded) = (
            open("bodice", "Sample bodice"),
            open("folded-bodice", "Sample folded bodice"),
        );
        let project = folded.snapshot().project.unwrap();
        assert_eq!(project.name, "Sample folded bodice");
        // The same full pieces: the same size, area and perimeter, on the same placement points.
        for (whole, half) in bodice
            .snapshot()
            .project
            .unwrap()
            .pieces
            .iter()
            .zip(&project.pieces)
        {
            assert_eq!(half.name, whole.name);
            assert!(half.fold.is_some());
            for (a, b) in [
                (half.width, whole.width),
                (half.height, whole.height),
                (half.area, whole.area),
                (half.perimeter, whole.perimeter),
            ] {
                assert!(
                    (a - b).abs() < 1e-6 * b.max(1.0),
                    "{}: {a} vs {b}",
                    half.name
                );
            }
            assert_eq!(half.placement, whole.placement);
        }
        // Two seams of equal sides, from the front's drawn half to the back's mirrored half, and
        // their two mirrors: the four seams of the bodice.
        assert_eq!(project.seams.len(), 2);
        for seam in &project.seams {
            assert!(!seam.a.mirrored && seam.b.mirrored && seam.mirror_sewn);
            assert!(!seam.unequal && seam.difference < 1e-9, "{seam:?}");
        }
        assert_eq!(folded.mirror_seams().len(), 2);
        let ends = |engine: &Engine| {
            let mut all: Vec<_> = engine
                .seams()
                .iter()
                .chain(&engine.mirror_seams())
                .flat_map(|seam| {
                    let a = engine.span(&seam.a).unwrap().path();
                    let b = engine.span(&seam.b).unwrap().path();
                    let end = |path: &crate::geometry::Path| path.segments.last().unwrap().end();
                    let (b0, b1) = if seam.reversed {
                        (b.start, end(&b))
                    } else {
                        (end(&b), b.start)
                    };
                    [(a.start, b0), (end(&a), b1)]
                })
                .map(|(p, q)| [p.x, p.y, q.x, q.y].map(|v| (v * 1000.0).round() as i64))
                .collect();
            all.sort();
            all
        };
        assert_eq!(ends(&folded), ends(&bodice), "the same ends sewn together");
    }
}
