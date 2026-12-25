//! The nest view (v2 ticket 33): every size of the pattern drawn over each other, the size on the
//! avatar strong, with a handle on each size of the selected points.

use toile_engine::geometry::Point;
use toile_engine::{Engine, PointId};
use toile_render::{StrokeStyle, Strokes};

/// True if the canvas draws the nest in place of the cutting lines: asked for, and the pattern on
/// screen has a size table.
pub(crate) fn shows(engine: &Engine, asked: bool) -> bool {
    asked && engine.size_table().is_some()
}

/// The other sizes thin, the size on the avatar in the selection color.
pub(crate) fn draw_nest(strokes: &mut Strokes, engine: &Engine, selected: &[PointId]) {
    let Some((_, base, shown)) = engine.size_table() else {
        return;
    };
    let nest = engine.nest();
    for (size, piece) in &nest {
        if *size != shown && *size != base {
            strokes.path(&piece.full_path(), StrokeStyle::Allowance);
        }
    }
    for (size, piece) in &nest {
        if *size == shown && *size != base {
            strokes.path(&piece.full_path(), StrokeStyle::PreviewOutline);
        }
        for &point in selected.iter().filter(|_| *size != base) {
            if let Some(at) = piece.point(point) {
                strokes.point_handle(at, *size == shown);
            }
        }
    }
}

/// The handle of a selected point in another size than the base, within `tolerance` mm of `at`:
/// the point and the size. The size on the avatar wins, also on the point itself, so a first step
/// can be dragged; a handle of another size counts only when it is clear of the point.
pub(crate) fn hit_nest(
    engine: &Engine,
    selected: &[PointId],
    at: Point,
    tolerance: f64,
) -> Option<(PointId, usize)> {
    let (_, base, shown) = engine.size_table()?;
    let table: Vec<_> = (selected.iter())
        .filter_map(|&p| Some((p, engine.steps_of(p)?)))
        .collect();
    let mut best: Option<(f64, bool, PointId, usize)> = None;
    for (point, steps) in table {
        let Some(from) = engine.pieces().find_map(|piece| piece.point(point)) else {
            continue;
        };
        for (size, step) in steps.iter().enumerate().filter(|&(s, _)| s != base) {
            let distance = at.distance(Point::new(from.x + step.x, from.y + step.y));
            let better = best.is_none_or(|(d, was_shown, ..)| {
                (size == shown) & !was_shown || (size == shown) == was_shown && distance <= d
            });
            let clear = size == shown || step.x.hypot(step.y) > tolerance;
            if distance <= tolerance && better && clear {
                best = Some((distance, size == shown, point, size));
            }
        }
    }
    best.map(|(.., point, size)| (point, size))
}

#[cfg(test)]
mod tests {
    use toile_engine::{Command, SizeEntry};

    use super::*;

    fn apply(engine: &mut Engine, command: Command) {
        engine.apply(command).unwrap();
    }

    #[test]
    fn a_pattern_without_sizes_keeps_its_cutting_lines() {
        let mut engine = Engine::default();
        apply(&mut engine, Command::NewProject { name: "p".into() });
        assert!(!shows(&engine, true));
    }

    #[test]
    fn the_current_size_is_grabbed_on_the_point_and_another_size_only_beside_it() {
        let mut engine = Engine::default();
        apply(&mut engine, Command::NewProject { name: "p".into() });
        let square = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];
        apply(
            &mut engine,
            Command::AddPiece {
                name: "Piece".into(),
                points: square.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            },
        );
        let point = engine.pieces().next().unwrap().outline()[1].start;
        let sizes = ["S", "M", "L"].map(|name| SizeEntry {
            name: name.into(),
            from: None,
        });
        apply(
            &mut engine,
            Command::SetSizes {
                sizes: sizes.to_vec(),
                base: 1,
            },
        );
        let at = Point::new(100.0, 0.0);
        // No step yet: the handles lie on the point. Only the current size takes the press.
        assert_eq!(hit_nest(&engine, &[point], at, 5.0), None);
        apply(&mut engine, Command::ShowSize { size: 2 });
        assert_eq!(hit_nest(&engine, &[point], at, 5.0), Some((point, 2)));
        apply(
            &mut engine,
            Command::SetSteps {
                points: vec![point],
                x: Some(10.0),
                y: Some(0.0),
                row: None,
            },
        );
        assert_eq!(hit_nest(&engine, &[point], at, 5.0), None);
        assert_eq!(
            hit_nest(&engine, &[point], Point::new(90.0, 0.0), 5.0),
            Some((point, 0))
        );
        assert_eq!(
            hit_nest(&engine, &[], Point::new(90.0, 0.0), 5.0),
            None,
            "only selected points have handles"
        );
    }
}
