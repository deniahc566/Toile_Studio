//! Lines on the canvas as GPU instances: one instance per straight piece of a polyline.
//!
//! Why this design (and not a CPU tessellator such as lyon, or MSAA):
//! - Positions stay in millimetres. The vertex shader maps them to device pixels and makes a
//!   quad around each piece, as wide as the style's width in CSS pixels. So zoom and pan only
//!   change one uniform: no new geometry while the user zooms (important on iPad).
//! - The fragment shader computes the distance to the segment and gives analytic
//!   anti-aliasing at any device pixel ratio, without a multisampled target.
//! - Where two pieces meet, the bisector of the angle splits the round join between them, so
//!   each pixel is drawn once: translucent lines (seam bands, ticket 10) have no dark beads.
//! - Curves are flattened on the CPU with a tolerance in device pixels; the polyline is made
//!   again only when the zoom changes by a factor of two (see [`flatten_tolerance`]).
//! - Point handles are instances too: a zero-length piece with the [`MARKER`] flag is a square
//!   (its side is the style's width), so handles need no second pipeline. With [`MARKER`] |
//!   [`ROUND`] it is a circle (curve handles).
//! - Seam bands (ticket 10) are lines moved half their width to one side ([`SHIFT`]); seam
//!   directions are arrow markers ([`ARROW`]).
//! - Later: dashes (seam allowance, fold line) need the distance along the path per instance;
//!   the mesh overlay (ticket 11) is more instances of the same kind.

use bytemuck::{Pod, Zeroable};
use toile_engine::geometry::{Path, Point};

use crate::palette::StrokeStyle;

/// The flattening tolerance, in device pixels.
const TOLERANCE_PX: f64 = 0.2;

/// Flags of [`SegmentInstance::flags`].
pub const JOIN_START: u32 = 1;
pub const JOIN_END: u32 = 2;
/// A square marker at `start`, as wide as the style's width; `end`, `before` and `after` are
/// not used.
pub const MARKER: u32 = 4;
/// With [`MARKER`]: a round marker (a curve handle), as wide as the style's width.
pub const ROUND: u32 = 8;
/// A line moved half its width to the right of its direction on the screen: one edge of the line
/// is on the path (a seam band inside a piece, ticket 10).
pub const SHIFT: u32 = 16;
/// With [`MARKER`]: an arrow head at `start` that points toward `end`, as long as the style's
/// width (a seam direction, ticket 10).
pub const ARROW: u32 = 32;
/// A filled triangle with the corners `start`, `end` and `before`: a part of a filled shape.
pub const FILL: u32 = 64;

/// One straight piece of a line, as the stroke shader reads it (vertex buffer, step mode
/// instance). Positions are in mm.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SegmentInstance {
    pub start: [f32; 2],
    pub end: [f32; 2],
    /// The point before `start`, if [`JOIN_START`] is set.
    pub before: [f32; 2],
    /// The point after `end`, if [`JOIN_END`] is set.
    pub after: [f32; 2],
    /// A [`StrokeStyle`].
    pub style: u32,
    pub flags: u32,
}

/// A flattening tolerance in mm, and a key that changes only when the zoom changes by a factor
/// of two. `device_px_per_mm` is the larger of the two axes.
pub fn flatten_tolerance(device_px_per_mm: f64) -> (f64, i32) {
    let key = device_px_per_mm.max(1e-9).log2().ceil() as i32;
    (TOLERANCE_PX / 2f64.powi(key), key)
}

/// Collects the instances of one layer of the canvas, in drawing order (later on top).
#[derive(Debug)]
pub struct Strokes<'a> {
    out: &'a mut Vec<SegmentInstance>,
    tolerance: f64,
}

impl<'a> Strokes<'a> {
    /// `tolerance` is the flattening tolerance in mm (see [`flatten_tolerance`]).
    pub fn new(out: &'a mut Vec<SegmentInstance>, tolerance: f64) -> Self {
        Self { out, tolerance }
    }

    pub fn path(&mut self, path: &Path, style: StrokeStyle) {
        add_path(self.out, path, style, self.tolerance);
    }

    /// Fills a closed path that does not cross itself.
    pub fn fill(&mut self, path: &Path, style: StrokeStyle) {
        let f = |p: Point| [p.x as f32, p.y as f32];
        for [a, b, c] in triangles(flatten_points(path, self.tolerance)) {
            self.out.push(SegmentInstance {
                start: f(a),
                end: f(b),
                before: f(c),
                after: f(c),
                style: style as u32,
                flags: FILL,
            });
        }
    }

    /// One straight line, with free ends.
    pub fn line(&mut self, from: Point, to: Point, style: StrokeStyle) {
        add_polyline(self.out, &[from, to], false, style);
    }

    /// A point handle: a square with a border, filled with the canvas background. `large` is the
    /// handle of a point that a click would close the outline on.
    pub fn handle(&mut self, at: Point, large: bool) {
        let (border, fill) = if large {
            (StrokeStyle::Target, StrokeStyle::TargetFill)
        } else {
            (StrokeStyle::Handle, StrokeStyle::HandleFill)
        };
        add_marker(self.out, at, border);
        add_marker(self.out, at, fill);
    }

    /// A point of a selected piece (Select tool): hollow, or full when the point is selected.
    pub fn point_handle(&mut self, at: Point, selected: bool) {
        if selected {
            add_marker(self.out, at, StrokeStyle::PointSelected);
        } else {
            add_marker(self.out, at, StrokeStyle::PointHandle);
            add_marker(self.out, at, StrokeStyle::HandleFill);
        }
    }

    /// A point of a highlighted drafting step (v2 ticket 14): a large full square.
    pub fn highlight_point(&mut self, at: Point) {
        add_marker(self.out, at, StrokeStyle::HighlightPoint);
    }

    /// A curve handle at `at`, with the line from its point `owner`.
    pub fn curve_handle(&mut self, owner: Point, at: Point) {
        if owner != at {
            self.line(owner, at, StrokeStyle::HandleLine);
        }
        for style in [StrokeStyle::CurveHandle, StrokeStyle::CurveHandleFill] {
            add_marker(self.out, at, style);
            if let Some(last) = self.out.last_mut() {
                last.flags |= ROUND;
            }
        }
    }

    /// A band beside `path`: a line moved half its width to the right of the direction of travel
    /// on the screen (y is down), or to the left if `right` is false. One edge of the band is on
    /// the path. For a clockwise outline the inside is on the right.
    pub fn band(&mut self, path: &Path, style: StrokeStyle, right: bool) {
        let mut points = flatten_points(path, self.tolerance);
        if !right {
            points.reverse();
        }
        let first = self.out.len();
        add_polyline(self.out, &points, path.closed, style);
        for instance in &mut self.out[first..] {
            instance.flags |= SHIFT;
        }
    }

    /// An arrow head at `at` that points in `direction` (a vector in mm, not zero).
    pub fn arrow(&mut self, at: Point, direction: Point, style: StrokeStyle) {
        let length = direction.x.hypot(direction.y);
        if !(length > 0.0 && length.is_finite()) {
            return;
        }
        let tip = Point::new(at.x + direction.x / length, at.y + direction.y / length);
        let p = [at.x as f32, at.y as f32];
        self.out.push(SegmentInstance {
            start: p,
            end: [tip.x as f32, tip.y as f32],
            before: p,
            after: p,
            style: style as u32,
            flags: MARKER | ARROW,
        });
    }

    /// The outline of a rectangle with corners `a` and `b`.
    pub fn rectangle(&mut self, a: Point, b: Point, style: StrokeStyle) {
        let corners = [a, Point::new(b.x, a.y), b, Point::new(a.x, b.y)];
        if a.x != b.x && a.y != b.y {
            add_polyline(self.out, &corners, true, style);
        }
    }
}

/// Adds a square marker at `at`; its side is the width of `style`.
pub fn add_marker(out: &mut Vec<SegmentInstance>, at: Point, style: StrokeStyle) {
    let p = [at.x as f32, at.y as f32];
    out.push(SegmentInstance {
        start: p,
        end: p,
        before: p,
        after: p,
        style: style as u32,
        flags: MARKER,
    });
}

/// Adds the instances of a path. Points closer than `tolerance` to the point before are
/// skipped, so no instance has a zero length.
pub fn add_path(out: &mut Vec<SegmentInstance>, path: &Path, style: StrokeStyle, tolerance: f64) {
    let points = flatten_points(path, tolerance);
    add_polyline(out, &points, path.closed, style);
}

/// The triangles of a polygon that does not cross itself: ears are cut off one by one.
fn triangles(mut polygon: Vec<Point>) -> Vec<[Point; 3]> {
    let cross =
        |a: Point, b: Point, c: Point| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let n = polygon.len();
    let area: f64 = (0..n)
        .map(|i| cross(Point::default(), polygon[i], polygon[(i + 1) % n]))
        .sum();
    if area < 0.0 {
        polygon.reverse();
    }
    let mut out = Vec::with_capacity(n.saturating_sub(2));
    let mut i = 0;
    // `tried` corners in a row gave no ear: stop (a polygon that crosses itself).
    let mut tried = 0;
    while polygon.len() > 2 && tried < polygon.len() {
        let n = polygon.len();
        let [a, b, c] = [
            polygon[(i + n - 1) % n],
            polygon[i % n],
            polygon[(i + 1) % n],
        ];
        let turn = cross(a, b, c);
        let inside = |p: Point| {
            p != a
                && p != b
                && p != c
                && cross(a, b, p) >= 0.0
                && cross(b, c, p) >= 0.0
                && cross(c, a, p) >= 0.0
        };
        if turn.abs() < 1e-9 || turn > 0.0 && !polygon.iter().any(|&p| inside(p)) {
            if turn > 1e-9 {
                out.push([a, b, c]);
            }
            polygon.remove(i % n);
            tried = 0;
        } else {
            i = (i + 1) % n;
            tried += 1;
        }
    }
    out
}

/// The polyline of a path, without points closer than `tolerance` to the point before (and
/// without the start again at the end of a closed path).
fn flatten_points(path: &Path, tolerance: f64) -> Vec<Point> {
    let mut points: Vec<Point> = Vec::new();
    path.flatten(tolerance, |point| {
        if points
            .last()
            .is_none_or(|last| last.distance(point) > tolerance * 0.01)
        {
            points.push(point);
        }
    });
    if path.closed
        && points.len() > 1
        && points[0].distance(points[points.len() - 1]) <= tolerance * 0.01
    {
        points.pop();
    }
    points
}

fn add_polyline(
    out: &mut Vec<SegmentInstance>,
    points: &[Point],
    closed: bool,
    style: StrokeStyle,
) {
    let n = points.len();
    if n < 2 {
        return;
    }
    let f = |p: Point| [p.x as f32, p.y as f32];
    let count = if closed && n > 2 { n } else { n - 1 };
    let closed = count == n;
    for i in 0..count {
        let has_before = closed || i > 0;
        let has_after = closed || i + 2 < n;
        let before = if has_before {
            points[(i + n - 1) % n]
        } else {
            points[i]
        };
        let after = if has_after {
            points[(i + 2) % n]
        } else {
            points[(i + 1) % n]
        };
        out.push(SegmentInstance {
            start: f(points[i]),
            end: f(points[(i + 1) % n]),
            before: f(before),
            after: f(after),
            style: style as u32,
            flags: if has_before { JOIN_START } else { 0 } | if has_after { JOIN_END } else { 0 },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use toile_engine::geometry::Segment;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn triangle(closed: bool) -> Path {
        Path {
            start: p(0.0, 0.0),
            segments: vec![
                Segment::Line { to: p(10.0, 0.0) },
                Segment::Line { to: p(10.0, 10.0) },
            ],
            closed,
        }
    }

    #[test]
    fn a_closed_path_joins_every_piece_with_its_neighbors() {
        let mut out = Vec::new();
        add_path(&mut out, &triangle(true), StrokeStyle::Outline, 0.1);
        assert_eq!(out.len(), 3);
        assert!(out.iter().all(|s| s.flags == JOIN_START | JOIN_END));
        // Each piece starts where the one before ends, and knows its neighbors' far ends.
        for i in 0..3 {
            let (this, next) = (out[i], out[(i + 1) % 3]);
            assert_eq!(this.end, next.start);
            assert_eq!(this.after, next.end);
            assert_eq!(next.before, this.start);
        }
        assert_eq!(out[2].end, [0.0, 0.0], "the closing piece");
    }

    #[test]
    fn an_open_path_has_free_ends() {
        let mut out = Vec::new();
        add_path(&mut out, &triangle(false), StrokeStyle::Outline, 0.1);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].flags, JOIN_END);
        assert_eq!(out[1].flags, JOIN_START);
    }

    #[test]
    fn repeated_points_make_no_empty_pieces() {
        let path = Path {
            start: p(0.0, 0.0),
            segments: vec![
                Segment::Line { to: p(0.0, 0.0) },
                Segment::Line { to: p(5.0, 0.0) },
                Segment::Line { to: p(5.0, 0.0) },
                Segment::Line { to: p(5.0, 5.0) },
                Segment::Line { to: p(0.0, 0.0) },
            ],
            closed: true,
        };
        let mut out = Vec::new();
        add_path(&mut out, &path, StrokeStyle::Outline, 0.1);
        assert_eq!(out.len(), 3);
        assert!(out.iter().all(|s| s.start != s.end));
    }

    #[test]
    fn one_point_draws_nothing() {
        let mut out = Vec::new();
        let path = Path::closed(p(1.0, 1.0), vec![]);
        add_path(&mut out, &path, StrokeStyle::Outline, 0.1);
        assert!(out.is_empty());
    }

    #[test]
    fn a_marker_is_one_instance_without_joins() {
        let mut out = Vec::new();
        let mut strokes = Strokes::new(&mut out, 0.1);
        strokes.handle(p(3.0, 4.0), false);
        strokes.handle(p(5.0, 6.0), true);
        strokes.line(p(0.0, 0.0), p(1.0, 0.0), StrokeStyle::Draft);
        let styles: Vec<u32> = out.iter().map(|s| s.style).collect();
        assert_eq!(
            styles,
            [
                StrokeStyle::Handle as u32,
                StrokeStyle::HandleFill as u32,
                StrokeStyle::Target as u32,
                StrokeStyle::TargetFill as u32,
                StrokeStyle::Draft as u32
            ]
        );
        assert!(out[..4].iter().all(|s| s.flags == MARKER));
        assert_eq!((out[0].start, out[0].end), ([3.0, 4.0], [3.0, 4.0]));
        assert_eq!(out[4].flags, 0, "a single line has free ends");
    }

    #[test]
    fn curves_get_finer_when_the_zoom_doubles() {
        let path = Path {
            start: p(0.0, 80.0),
            segments: vec![
                Segment::Cubic {
                    ctrl1: p(42.0, 80.0),
                    ctrl2: p(70.0, 42.0),
                    to: p(75.0, 0.0),
                },
                Segment::Line { to: p(190.0, 45.0) },
            ],
            closed: true,
        };
        let count = |scale: f64| {
            let mut out = Vec::new();
            add_path(
                &mut out,
                &path,
                StrokeStyle::Outline,
                flatten_tolerance(scale).0,
            );
            out.len()
        };
        assert!(count(1.0) < count(8.0));
        assert!(count(8.0) < count(64.0));
    }

    #[test]
    fn the_tolerance_key_changes_at_powers_of_two() {
        assert_eq!(flatten_tolerance(3.0).1, flatten_tolerance(4.0).1);
        assert_ne!(flatten_tolerance(4.0).1, flatten_tolerance(4.1).1);
        // The tolerance is at most TOLERANCE_PX device pixels at every scale in the bucket.
        for scale in [0.3, 1.0, 3.0, 4.0, 100.0] {
            let (tolerance, _) = flatten_tolerance(scale);
            assert!(tolerance * scale <= TOLERANCE_PX + 1e-12);
            assert!(tolerance * scale > TOLERANCE_PX / 2.0);
        }
    }

    #[test]
    fn select_tool_marks() {
        let mut out = Vec::new();
        let mut strokes = Strokes::new(&mut out, 0.1);
        strokes.point_handle(p(1.0, 1.0), false);
        strokes.point_handle(p(2.0, 2.0), true);
        strokes.curve_handle(p(0.0, 0.0), p(5.0, 0.0));
        strokes.rectangle(p(0.0, 0.0), p(4.0, 3.0), StrokeStyle::Marquee);
        strokes.rectangle(p(0.0, 0.0), p(0.0, 3.0), StrokeStyle::Marquee);
        let styles: Vec<(u32, u32)> = out.iter().map(|s| (s.style, s.flags)).collect();
        use StrokeStyle as S;
        assert_eq!(
            styles[..6],
            [
                (S::PointHandle as u32, MARKER),
                (S::HandleFill as u32, MARKER),
                (S::PointSelected as u32, MARKER),
                (S::HandleLine as u32, 0),
                (S::CurveHandle as u32, MARKER | ROUND),
                (S::CurveHandleFill as u32, MARKER | ROUND),
            ]
        );
        assert_eq!(out.len(), 10, "a closed rectangle; nothing for a flat one");
        assert!(out[6..].iter().all(|s| s.style == S::Marquee as u32));
    }

    #[test]
    fn a_band_is_moved_to_one_side_and_an_arrow_has_a_direction() {
        let mut out = Vec::new();
        let mut strokes = Strokes::new(&mut out, 0.1);
        let path = triangle(false);
        strokes.band(&path, StrokeStyle::SeamBand2, true);
        strokes.band(&path, StrokeStyle::SeamBand2, false);
        strokes.arrow(p(5.0, 0.0), p(-3.0, 0.0), StrokeStyle::SeamMark2);
        strokes.arrow(p(5.0, 0.0), p(0.0, 0.0), StrokeStyle::SeamMark2);
        assert_eq!(
            out.len(),
            5,
            "two pieces per band, one arrow, no arrow without a direction"
        );
        assert!(out[..4].iter().all(|s| s.flags & SHIFT != 0));
        assert!(
            out[..4]
                .iter()
                .all(|s| s.style == StrokeStyle::SeamBand2 as u32)
        );
        // To the left: the same polyline the other way round.
        assert_eq!((out[0].start, out[1].end), ([0.0, 0.0], [10.0, 10.0]));
        assert_eq!((out[2].start, out[3].end), ([10.0, 10.0], [0.0, 0.0]));
        let arrow = out[4];
        assert_eq!(arrow.flags, MARKER | ARROW);
        assert_eq!((arrow.start, arrow.end), ([5.0, 0.0], [4.0, 0.0]));
    }

    #[test]
    fn the_instance_layout_is_40_bytes() {
        assert_eq!(std::mem::size_of::<SegmentInstance>(), 40);
    }
}
