//! Plane geometry of the flats (v2 ticket 13), in cm, x to the right and y down.

use crate::geometry::{Point, cubic_length};

/// A segment from `a` to `b`: a line, or a cubic Bézier curve with its two handles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Seg {
    pub a: Point,
    pub b: Point,
    pub handles: Option<(Point, Point)>,
}

pub(crate) fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

pub(crate) fn add(a: Point, b: Point) -> Point {
    pt(a.x + b.x, a.y + b.y)
}

pub(crate) fn sub(a: Point, b: Point) -> Point {
    pt(a.x - b.x, a.y - b.y)
}

pub(crate) fn scale(a: Point, k: f64) -> Point {
    pt(a.x * k, a.y * k)
}

pub(crate) fn lerp(a: Point, b: Point, t: f64) -> Point {
    add(a, scale(sub(b, a), t))
}

pub(crate) fn len(a: Point) -> f64 {
    a.x.hypot(a.y)
}

pub(crate) fn unit(a: Point) -> Point {
    let l = len(a);
    if l > 1e-12 {
        scale(a, 1.0 / l)
    } else {
        pt(0.0, 0.0)
    }
}

/// The mirror image in the line x = 0.
pub(crate) fn flip(p: Point) -> Point {
    pt(-p.x, p.y)
}

impl Seg {
    pub fn line(a: Point, b: Point) -> Self {
        Self {
            a,
            b,
            handles: None,
        }
    }

    pub fn map(self, f: impl Fn(Point) -> Point) -> Self {
        Self {
            a: f(self.a),
            b: f(self.b),
            handles: self.handles.map(|(c, d)| (f(c), f(d))),
        }
    }

    pub fn reversed(self) -> Self {
        Self {
            a: self.b,
            b: self.a,
            handles: self.handles.map(|(c, d)| (d, c)),
        }
    }

    pub fn length(&self) -> f64 {
        match self.handles {
            None => self.a.distance(self.b),
            Some((c, d)) => cubic_length(self.a, c, d, self.b),
        }
    }

    pub fn at(&self, t: f64) -> Point {
        match self.handles {
            None => lerp(self.a, self.b, t),
            Some((c, d)) => {
                let (p, q, r) = (lerp(self.a, c, t), lerp(c, d, t), lerp(d, self.b, t));
                lerp(lerp(p, q, t), lerp(q, r, t), t)
            }
        }
    }
}

pub(crate) fn reverse(segments: &[Seg]) -> Vec<Seg> {
    segments.iter().rev().map(|s| s.reversed()).collect()
}

pub(crate) fn map(segments: &[Seg], f: impl Fn(Point) -> Point + Copy) -> Vec<Seg> {
    segments.iter().map(|s| s.map(f)).collect()
}

pub(crate) fn mirrored(segments: &[Seg]) -> Vec<Seg> {
    map(segments, flip)
}

/// Points along the segments: the ends of each line, and many along each curve.
pub(crate) fn flatten(segments: &[Seg]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    for s in segments {
        let n = if s.handles.is_some() { 24 } else { 1 };
        if out.last().is_none_or(|p| p.distance(s.a) > 1e-6) {
            out.push(s.a);
        }
        for k in 1..=n {
            out.push(s.at(f64::from(k) / f64::from(n)));
        }
    }
    out
}

/// The point at the fraction `t` of the length of a polyline.
pub(crate) fn along(points: &[Point], t: f64) -> Point {
    let total: f64 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut want = total * t.clamp(0.0, 1.0);
    for w in points.windows(2) {
        let l = w[0].distance(w[1]);
        if want <= l {
            return lerp(w[0], w[1], if l > 0.0 { want / l } else { 0.0 });
        }
        want -= l;
    }
    points.last().copied().unwrap_or(pt(0.0, 0.0))
}

/// The unit normal at each point of a polyline, on the right of the direction of travel as the
/// screen shows it (y down): into a piece whose outline goes clockwise. At a corner the normal
/// is longer (a miter), so that both lines stay at their distance.
pub(crate) fn normals(points: &[Point]) -> Vec<Point> {
    let edge = |i: usize| {
        let d = unit(sub(points[i + 1], points[i]));
        pt(-d.y, d.x)
    };
    let n = points.len();
    (0..n)
        .map(|i| {
            if n < 2 {
                return pt(0.0, 0.0);
            }
            let before = edge(i.saturating_sub(1).min(n - 2));
            let after = edge(i.min(n - 2));
            let middle = unit(add(before, after));
            let cos = middle.x * after.x + middle.y * after.y;
            scale(middle, 1.0 / cos.max(0.5))
        })
        .collect()
}

/// A polyline `distance` to the right of `points` (negative: to the left).
pub(crate) fn offset(points: &[Point], distance: f64) -> Vec<Point> {
    points
        .iter()
        .zip(normals(points))
        .map(|(&p, n)| add(p, scale(n, distance)))
        .collect()
}

/// A polyline that starts near the line x = 0 and runs to the right: cut or made longer at its
/// start so that it starts at x = `x`.
pub(crate) fn start_at_x(points: &mut Vec<Point>, x: f64) {
    if points.len() < 2 {
        return;
    }
    // Points left of the line go; the first piece that crosses it is cut there.
    if let Some(first) = points.iter().position(|p| p.x > x + 1e-9) {
        if first > 0 {
            let (a, b) = (points[first - 1], points[first]);
            let at = lerp(a, b, (x - a.x) / (b.x - a.x));
            points.drain(..first);
            points.insert(0, at);
        } else {
            let (a, b) = (points[0], points[1]);
            let d = unit(sub(b, a));
            if d.x > 0.2 {
                points[0] = add(a, scale(d, (x - a.x) / d.x));
            } else {
                points.insert(0, pt(x, a.y));
            }
        }
    }
}

fn write_point(out: &mut String, p: Point) {
    let number = |v: f64| {
        let v = (v * 100.0).round() / 100.0;
        // No "-0".
        format!("{}", v + 0.0)
    };
    out.push(' ');
    out.push_str(&number(p.x));
    out.push(' ');
    out.push_str(&number(p.y));
}

/// The segments as the `d` of an SVG path: only `M`, `L`, `C` and `Z`, absolute.
pub(crate) fn svg(segments: &[Seg], closed: bool) -> String {
    let mut out = String::new();
    let mut at: Option<Point> = None;
    for s in segments {
        if at.is_none_or(|p| p.distance(s.a) > 1e-3) {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push('M');
            write_point(&mut out, s.a);
        }
        match s.handles {
            None => {
                out.push_str(" L");
                write_point(&mut out, s.b);
            }
            Some((c, d)) => {
                out.push_str(" C");
                write_point(&mut out, c);
                write_point(&mut out, d);
                write_point(&mut out, s.b);
            }
        }
        at = Some(s.b);
    }
    if closed {
        out.push_str(" Z");
    }
    out
}

/// The `d` of a polyline.
pub(crate) fn svg_line(points: &[Point], closed: bool) -> String {
    let segments: Vec<Seg> = points.windows(2).map(|w| Seg::line(w[0], w[1])).collect();
    svg(&segments, closed)
}

/// A circle as four curves.
pub(crate) fn circle(c: Point, r: f64) -> String {
    let k = 0.552_284_75 * r;
    let (e, s, w, n) = (
        pt(c.x + r, c.y),
        pt(c.x, c.y + r),
        pt(c.x - r, c.y),
        pt(c.x, c.y - r),
    );
    let curve = |a: Point, a1: Point, b1: Point, b: Point| Seg {
        a,
        b,
        handles: Some((a1, b1)),
    };
    svg(
        &[
            curve(e, pt(e.x, e.y + k), pt(s.x + k, s.y), s),
            curve(s, pt(s.x - k, s.y), pt(w.x, w.y + k), w),
            curve(w, pt(w.x, w.y - k), pt(n.x - k, n.y), n),
            curve(n, pt(n.x + k, n.y), pt(e.x, e.y - k), e),
        ],
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offset_of_a_corner_keeps_both_distances() {
        let line = [pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0)];
        // Clockwise on the screen: the inside is down and left of the first corner.
        let inside = offset(&line, 1.0);
        assert!((inside[0].y - 1.0).abs() < 1e-9);
        assert!((inside[1].x - 9.0).abs() < 1e-9 && (inside[1].y - 1.0).abs() < 1e-9);
        assert!((inside[2].x - 9.0).abs() < 1e-9);
    }

    #[test]
    fn a_line_starts_at_the_axis() {
        let mut short = vec![pt(0.5, 2.0), pt(5.0, 2.0)];
        start_at_x(&mut short, 0.0);
        assert!(short[0].x.abs() < 1e-9 && (short[0].y - 2.0).abs() < 1e-9);
        let mut long = vec![pt(-1.0, 0.0), pt(1.0, 2.0), pt(3.0, 2.0)];
        start_at_x(&mut long, 0.0);
        assert_eq!(long.len(), 3);
        assert!(long[0].x.abs() < 1e-9 && (long[0].y - 1.0).abs() < 1e-9);
    }
}
