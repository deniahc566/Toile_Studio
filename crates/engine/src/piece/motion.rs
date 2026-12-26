//! Rigid moves and the mirror image of a piece (v2 ticket 28): every point, handle and mark of
//! the piece goes with it.

use super::cut::rename;
use super::{Curve, GrainPlacement, OutlineSegment, Piece, PleatKind, normalize_angle};
use crate::geometry::Point;

/// A rigid move of the pattern plane: a turn (degrees, clockwise on the screen), then a shift.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Motion {
    pub(crate) degrees: f64,
    cos: f64,
    sin: f64,
    shift: Point,
}

impl Motion {
    pub(crate) fn shift(shift: Point) -> Motion {
        Motion {
            degrees: 0.0,
            cos: 1.0,
            sin: 0.0,
            shift,
        }
    }

    /// The turn of `degrees` about `center`, which then goes to `to`.
    pub(crate) fn turn(degrees: f64, center: Point, to: Point) -> Motion {
        // The quarter turns are exact.
        let (sin, cos) = match degrees.rem_euclid(360.0) {
            0.0 => (0.0, 1.0),
            90.0 => (1.0, 0.0),
            180.0 => (0.0, -1.0),
            270.0 => (-1.0, 0.0),
            d => d.to_radians().sin_cos(),
        };
        let turn = Motion {
            degrees,
            cos,
            sin,
            shift: Point::default(),
        };
        let at = turn.vector(center);
        Motion {
            shift: Point::new(to.x - at.x, to.y - at.y),
            ..turn
        }
    }

    pub(crate) fn vector(&self, v: Point) -> Point {
        Point::new(
            self.cos * v.x - self.sin * v.y,
            self.sin * v.x + self.cos * v.y,
        )
    }

    pub(crate) fn point(&self, p: Point) -> Point {
        let v = self.vector(p);
        Point::new(v.x + self.shift.x, v.y + self.shift.y)
    }

    /// The point that goes to `p`.
    pub(crate) fn back(&self, p: Point) -> Point {
        let v = Point::new(p.x - self.shift.x, p.y - self.shift.y);
        Point::new(
            self.cos * v.x + self.sin * v.y,
            -self.sin * v.x + self.cos * v.y,
        )
    }
}

impl Piece {
    /// Moves the whole piece: its points and handles, and its grain (the paper turns, so the
    /// grain turns with it).
    pub(crate) fn move_by(&mut self, motion: Motion) {
        for p in self.points.values_mut() {
            *p = motion.point(*p);
        }
        let curves = self
            .outline
            .iter_mut()
            .map(|s| &mut s.curve)
            .chain(self.internal_lines.iter_mut().flat_map(|l| l.curves_mut()));
        for curve in curves {
            if let Curve::Cubic { ctrl1, ctrl2 } = curve {
                *ctrl1 = motion.vector(*ctrl1);
                *ctrl2 = motion.vector(*ctrl2);
            }
        }
        self.map_steps(&|v| motion.vector(v));
        let placement = self.grainline.placement().map(|p| GrainPlacement {
            center: motion.point(p.center),
            ..p
        });
        let angle = normalize_angle(self.grainline.angle() + motion.degrees).unwrap_or(0.0);
        self.grainline.set(angle, placement);
    }

    /// The piece turned over across the vertical line at `x`: the opposite piece (its right side
    /// still up, so a fold angle keeps its sign). The outline still goes clockwise: each segment
    /// now starts where it ended, so a span `from → to` of the old piece is `to → from` now.
    pub(crate) fn turn_over(&mut self, x: f64) {
        let point = |p: Point| Point::new(2.0 * x - p.x, p.y);
        let vector = |v: Point| Point::new(-v.x, v.y);
        for p in self.points.values_mut() {
            *p = point(*p);
        }
        let old = std::mem::take(&mut self.outline);
        let n = old.len();
        // The new start of the old segment that started at `start`: its old end.
        let ends: Vec<_> = (0..n)
            .map(|i| (old[i].start, old[(i + 1) % n].start))
            .collect();
        let end = |start| rename(&ends, start);
        let reversed = |curve: Curve| match curve.reversed() {
            Curve::Line => Curve::Line,
            Curve::Cubic { ctrl1, ctrl2 } => Curve::Cubic {
                ctrl1: vector(ctrl1),
                ctrl2: vector(ctrl2),
            },
        };
        self.outline = (0..n)
            .map(|k| OutlineSegment {
                start: old[(n - k) % n].start,
                curve: reversed(old[(2 * n - k - 1) % n].curve),
            })
            .collect();
        for line in &mut self.internal_lines {
            for curve in line.curves_mut() {
                if let Curve::Cubic { ctrl1, ctrl2 } = curve {
                    *ctrl1 = vector(*ctrl1);
                    *ctrl2 = vector(*ctrl2);
                }
            }
        }
        self.fold = self.fold.map(end);
        // A strip from one point to another goes the other way round now.
        for strip in &mut self.interfaced_edges {
            (strip.from, strip.to) = (strip.to, strip.from);
        }
        self.allowance.rekey(end);
        // A segment now starts where it ended, and its handles changed places.
        for (p, mut bend) in std::mem::take(&mut self.bends) {
            bend.chunks_exact_mut(2).for_each(|b| b.swap(0, 1));
            self.bends.insert(end(p), bend);
        }
        self.map_steps(&vector);
        for notch in &mut self.notches {
            notch.put(end(notch.segment()), 1.0 - notch.fraction());
        }
        for dart in &mut self.darts {
            dart.reverse_points();
        }
        for pleat in &mut self.pleats {
            let kind = pleat.kind();
            pleat.turn_over(kind == PleatKind::Knife);
        }
        let placement = self.grainline.placement().map(|p| GrainPlacement {
            center: point(p.center),
            ..p
        });
        let angle = normalize_angle(-self.grainline.angle()).unwrap_or(0.0);
        self.grainline.set(angle, placement);
    }

    /// The middle of the bounding box of the full piece: where its placement puts it on the
    /// avatar.
    pub(crate) fn center(&self) -> Point {
        self.full_path().bounds().center()
    }
}
