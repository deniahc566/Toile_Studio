//! Sample projects (ticket 16): small projects that the app opens from the File menu ("Open
//! sample") and that the tests use. A sample is made with commands, as a person would make it,
//! so it is always a valid project of the current file version; [`sample`] gives it as a project
//! file (no undo history).
//!
//! - `"bodice"`: a sleeveless bodice, a front and a back (mirror images of each other, the front
//!   neckline lower; the back drawn to the right of the front), with a shoulder seam and a side
//!   seam on each side, the front on the front torso and the back on the back torso. Simulate sews it into a garment on the avatar.

use crate::geometry::Point;
use crate::{Command, EdgeSpan, Engine, HandleEnd, PieceId, PointId, SegmentKind};

/// The keys of the samples.
pub const SAMPLES: [&str; 1] = ["bodice"];

/// The project file of a sample, or `None` if there is no sample with this key.
pub fn sample(key: &str) -> Option<Vec<u8>> {
    let mut engine = Engine::new();
    match key {
        "bodice" => bodice(&mut engine),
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

fn bodice(engine: &mut Engine) {
    apply(engine, Command::NewProject);
    apply(
        engine,
        Command::RenameProject {
            name: "Sample bodice".to_owned(),
        },
    );
    let mut pieces = Vec::new();
    for (name, neck, shift) in [("Front", FRONT_NECK, 0.0), ("Back", BACK_NECK, BACK_SHIFT)] {
        apply(
            engine,
            Command::AddPiece {
                points: OUTLINE
                    .iter()
                    .map(|&(x, y)| Point::new(x + shift, y))
                    .collect(),
            },
        );
        let (id, points) = last_piece(engine);
        apply(
            engine,
            Command::RenamePiece {
                piece: id,
                name: name.to_owned(),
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
    let span = |piece: PieceId, points: &[PointId], from: usize, to: usize| EdgeSpan {
        piece,
        from: points[from],
        to: points[to],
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

    #[test]
    fn the_bodice_is_a_front_and_a_back_sewn_at_the_shoulders_and_the_sides() {
        assert_eq!(sample("nothing"), None);
        let mut engine = Engine::new();
        engine.load(&sample("bodice").unwrap()).unwrap();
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
}
