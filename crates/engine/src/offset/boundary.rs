//! The outer boundary of a union of closed polylines (they can cross themselves and each
//! other): the cutting line of a piece is the outer boundary of the piece, its bands and its
//! corner pieces (ticket 07, `offset.rs`).
//!
//! Every edge is cut at every point where another edge crosses, touches or overlaps it. That gives
//! a plane graph (points closer than [`SNAP`] are one vertex); the walk around its outer face,
//! always on the rightmost edge, is the boundary. Crossings are found with a sweep over x
//! (sort and sweep), so n edges take about n log n plus the candidate pairs.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

use crate::geometry::Point;

/// Edges closer than this touch, mm.
const EPS: f64 = 1e-7;
/// Points closer than this are one vertex of the graph, mm.
const SNAP: f64 = 1e-6;

/// True if the closed polyline does not cross or touch itself: two edges meet only where one
/// ends and the next starts.
pub(crate) fn is_simple(points: &[Point]) -> bool {
    let mut simple = true;
    crossings(&Edges::new(&[points], &[]), &mut |_| {
        simple = false;
        false
    });
    simple
}

/// The outer boundary of the union of the closed polylines `rings`: a closed polyline with a
/// positive area (clockwise on the screen, y down), without the first point again at the end.
/// It can touch itself at a point (two parts of the union that meet at one point), but it does
/// not cross itself. `None` if it has no area.
pub(crate) fn outer_boundary(rings: &[Vec<Point>], open: &[Vec<Point>]) -> Option<Vec<Point>> {
    let rings: Vec<&[Point]> = rings.iter().map(Vec::as_slice).collect();
    let open: Vec<&[Point]> = open.iter().map(Vec::as_slice).collect();
    let edges = Edges::new(&rings, &open);
    if edges.ends.is_empty() {
        return None;
    }
    // Each edge's cuts: (edge, parameter, point), its two ends included.
    let mut cuts: Vec<(usize, f64, Point)> = Vec::with_capacity(4 * edges.ends.len());
    for (edge, &(a, b)) in edges.ends.iter().enumerate() {
        cuts.push((edge, 0.0, a));
        cuts.push((edge, 1.0, b));
    }
    crossings(&edges, &mut |hit| {
        cuts.push((hit.edge, hit.t, hit.point));
        true
    });
    cuts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut graph = Graph::default();
    let mut previous: Option<(usize, usize)> = None;
    for &(edge, _, point) in &cuts {
        let vertex = graph.vertex(point);
        if let Some((previous_edge, previous_vertex)) = previous
            && previous_edge == edge
        {
            graph.edge(previous_vertex, vertex);
        }
        previous = Some((edge, vertex));
    }
    let ring = graph.outer_face()?;
    let polygon: Vec<Point> = ring.iter().map(|&v| graph.points[v]).collect();
    (polygon.len() >= 3 && area(&polygon) > 0.0).then_some(polygon)
}

/// The edges of polylines, and which ones follow each other.
struct Edges {
    /// The two ends of each edge.
    ends: Vec<(Point, Point)>,
    /// For each edge, the edge after it in its polyline (`usize::MAX` after the last edge of an
    /// open polyline).
    next: Vec<usize>,
}

impl Edges {
    /// The edges of closed polylines (`rings`, 3 or more points) and open ones (2 or more).
    fn new(rings: &[&[Point]], open: &[&[Point]]) -> Edges {
        let mut ends = Vec::new();
        let mut next = Vec::new();
        for ring in rings.iter().filter(|ring| ring.len() >= 3) {
            let first = ends.len();
            let m = ring.len();
            for k in 0..m {
                ends.push((ring[k], ring[(k + 1) % m]));
                next.push(first + (k + 1) % m);
            }
        }
        for line in open {
            let first = ends.len();
            for k in 1..line.len() {
                ends.push((line[k - 1], line[k]));
                next.push(if k + 1 < line.len() {
                    first + k
                } else {
                    usize::MAX
                });
            }
        }
        Edges { ends, next }
    }
}

/// One cut of an edge where another edge crosses, touches or overlaps it.
struct Hit {
    edge: usize,
    t: f64,
    point: Point,
}

/// Calls `found` for each cut of an edge by another edge (both edges get one). Two edges that
/// follow each other in a polyline and only share their common point do not count. Stops when
/// `found` returns false.
fn crossings(edges: &Edges, found: &mut dyn FnMut(Hit) -> bool) {
    let m = edges.ends.len();
    let bounds: Vec<(f64, f64, f64, f64)> = edges
        .ends
        .iter()
        .map(|&(a, b)| (a.x.min(b.x), a.x.max(b.x), a.y.min(b.y), a.y.max(b.y)))
        .collect();
    let mut order: Vec<usize> = (0..m).collect();
    order.sort_by(|&a, &b| bounds[a].0.total_cmp(&bounds[b].0));
    for (i, &a) in order.iter().enumerate() {
        for &b in &order[i + 1..] {
            if bounds[b].0 > bounds[a].1 + EPS {
                break;
            }
            if bounds[b].2 > bounds[a].3 + EPS || bounds[a].2 > bounds[b].3 + EPS {
                continue;
            }
            // The common point of two edges that follow each other.
            let shared = if edges.next[a] == b {
                Some(edges.ends[b].0)
            } else if edges.next[b] == a {
                Some(edges.ends[a].0)
            } else {
                None
            };
            let (p1, p2) = edges.ends[a];
            let (q1, q2) = edges.ends[b];
            for (on_a, t, point) in intersect(p1, p2, q1, q2) {
                if shared.is_some_and(|s| s.distance(point) <= EPS) {
                    continue;
                }
                let hit = Hit {
                    edge: if on_a { a } else { b },
                    t,
                    point,
                };
                if !found(hit) {
                    return;
                }
            }
        }
    }
}

/// The cuts where the segments p1–p2 and q1–q2 meet: (true for p, parameter, point). A crossing
/// gives a cut on each; collinear segments that overlap give the ends of the overlap.
fn intersect(p1: Point, p2: Point, q1: Point, q2: Point) -> Vec<(bool, f64, Point)> {
    let r = sub(p2, p1);
    let s = sub(q2, q1);
    let (rr, ss) = (dot(r, r), dot(s, s));
    if rr <= EPS * EPS || ss <= EPS * EPS {
        return Vec::new();
    }
    let (lr, ls) = (rr.sqrt(), ss.sqrt());
    let (et, eu) = (EPS / lr, EPS / ls);
    let qp = sub(q1, p1);
    let denom = cross(r, s);
    if denom.abs() > 1e-12 * lr * ls {
        let t = cross(qp, s) / denom;
        let u = cross(qp, r) / denom;
        if t < -et || t > 1.0 + et || u < -eu || u > 1.0 + eu {
            return Vec::new();
        }
        let (t, u) = (t.clamp(0.0, 1.0), u.clamp(0.0, 1.0));
        // At an end of a segment, its own point exactly, so the vertices are the same.
        let point = if t <= et {
            p1
        } else if t >= 1.0 - et {
            p2
        } else if u <= eu {
            q1
        } else if u >= 1.0 - eu {
            q2
        } else {
            add(p1, scale(r, t))
        };
        return vec![(true, t, point), (false, u, point)];
    }
    // Parallel: they meet only if they are on one line.
    if cross(qp, r).abs() / lr > EPS {
        return Vec::new();
    }
    let mut cuts = Vec::new();
    for q in [q1, q2] {
        let t = dot(sub(q, p1), r) / rr;
        if t > -et && t < 1.0 + et {
            cuts.push((true, t.clamp(0.0, 1.0), q));
        }
    }
    for p in [p1, p2] {
        let u = dot(sub(p, q1), s) / ss;
        if u > -eu && u < 1.0 + eu {
            cuts.push((false, u.clamp(0.0, 1.0), p));
        }
    }
    cuts
}

/// The 8 cells around a cell of the graph's grid.
const NEIGHBOUR_CELLS: [(i64, i64); 8] = [
    (-1, -1),
    (-1, 0),
    (-1, 1),
    (0, -1),
    (0, 1),
    (1, -1),
    (1, 0),
    (1, 1),
];

/// A plane graph: vertices (points snapped together) and undirected edges.
#[derive(Default)]
struct Graph {
    points: Vec<Point>,
    neighbours: Vec<Vec<usize>>,
    cells: HashMap<(i64, i64), Vec<usize>, FastHash>,
    edges: HashSet<(usize, usize), FastHash>,
}

impl Graph {
    /// The vertex at `point`: an existing one within [`SNAP`], or a new one.
    fn vertex(&mut self, point: Point) -> usize {
        let cell = |v: f64| (v / SNAP).floor() as i64;
        let (cx, cy) = (cell(point.x), cell(point.y));
        // Its own cell first: most points are the same point again.
        for (dx, dy) in std::iter::once((0, 0)).chain(NEIGHBOUR_CELLS) {
            if let Some(ids) = self.cells.get(&(cx + dx, cy + dy))
                && let Some(&id) = ids
                    .iter()
                    .find(|&&id| self.points[id].distance(point) <= SNAP)
            {
                return id;
            }
        }
        let id = self.points.len();
        self.points.push(point);
        self.neighbours.push(Vec::new());
        self.cells.entry((cx, cy)).or_default().push(id);
        id
    }

    fn edge(&mut self, a: usize, b: usize) {
        if a != b && self.edges.insert((a.min(b), a.max(b))) {
            self.neighbours[a].push(b);
            self.neighbours[b].push(a);
        }
    }

    /// The vertices around the outer face, in the positive direction (the face on the right of
    /// the walk in y-down screen terms… simply: the area of the result is positive). Spikes (an
    /// edge out and back) are left out. `None` if the walk does not close.
    fn outer_face(&mut self) -> Option<Vec<usize>> {
        let points = &self.points;
        let angle = |from: usize, to: usize| {
            let (a, b) = (points[from], points[to]);
            let angle = (b.y - a.y).atan2(b.x - a.x);
            if angle < 0.0 {
                angle + std::f64::consts::TAU
            } else {
                angle
            }
        };
        // Each vertex's neighbours in the order of their angle.
        for (v, list) in self.neighbours.iter_mut().enumerate() {
            list.sort_by(|&a, &b| angle(v, a).total_cmp(&angle(v, b)));
        }
        // The leftmost vertex (then the lowest y) is on the outer face; nothing is to its left.
        let start = (0..points.len())
            .filter(|&v| !self.neighbours[v].is_empty())
            .min_by(|&a, &b| {
                (points[a].x, points[a].y)
                    .partial_cmp(&(points[b].x, points[b].y))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })?;
        // As if the walk came from the left: the first edge after the angle π.
        let list = &self.neighbours[start];
        let first = list
            .iter()
            .copied()
            .find(|&w| angle(start, w) > std::f64::consts::PI)
            .unwrap_or(list[0]);
        let mut ring = vec![start];
        let (mut previous, mut current) = (start, first);
        let limit = 2 * self.edges.len() + 2;
        for _ in 0..limit {
            if current == start && ring.len() > 1 {
                // Back at the start: done if the next edge is the first one again.
                let next = self.next_edge(previous, current);
                if next == first {
                    return Some(without_spikes(ring));
                }
            }
            ring.push(current);
            let next = self.next_edge(previous, current);
            previous = current;
            current = next;
        }
        None
    }

    /// Arrived at `at` from `from`: the next edge counterclockwise (in y-up terms) after the
    /// edge back to `from`, which is the rightmost turn.
    fn next_edge(&self, from: usize, at: usize) -> usize {
        let list = &self.neighbours[at];
        let index = list.iter().position(|&w| w == from).unwrap_or(0);
        list[(index + 1) % list.len()]
    }
}

/// A fast hash for small integer keys (the multiply-rotate hash of rustc, "FxHash"): the
/// standard SipHash made the graph slow. The keys come from geometry, not from an attacker.
type FastHash = BuildHasherDefault<FxHasher>;

#[derive(Default)]
struct FxHasher(u64);

impl FxHasher {
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

impl Hasher for FxHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.add(u64::from(byte));
        }
    }

    fn write_u64(&mut self, word: u64) {
        self.add(word);
    }

    fn write_i64(&mut self, word: i64) {
        self.add(word as u64);
    }

    fn write_usize(&mut self, word: usize) {
        self.add(word as u64);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// The ring without the parts that go out along an edge and back (u, v, u).
fn without_spikes(mut ring: Vec<usize>) -> Vec<usize> {
    // A ring that starts at `start` and comes back to it: the last vertex is not repeated.
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    let mut changed = true;
    while changed && ring.len() >= 3 {
        changed = false;
        let n = ring.len();
        for i in 0..n {
            if ring[(i + n - 1) % n] == ring[(i + 1) % n] {
                // Remove the tip and one of the two equal vertices.
                let (tip, after) = (i, (i + 1) % n);
                let (high, low) = (tip.max(after), tip.min(after));
                ring.remove(high);
                ring.remove(low);
                changed = true;
                break;
            }
        }
    }
    ring
}

/// The signed area of a closed polygon (shoelace), positive if clockwise on the screen.
pub(super) fn area(points: &[Point]) -> f64 {
    let n = points.len();
    0.5 * (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f64>()
}

fn add(a: Point, b: Point) -> Point {
    Point::new(a.x + b.x, a.y + b.y)
}

fn sub(a: Point, b: Point) -> Point {
    Point::new(a.x - b.x, a.y - b.y)
}

fn scale(v: Point, factor: f64) -> Point {
    Point::new(v.x * factor, v.y * factor)
}

fn dot(a: Point, b: Point) -> f64 {
    a.x * b.x + a.y * b.y
}

fn cross(a: Point, b: Point) -> f64 {
    a.x * b.y - a.y * b.x
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn a_square_is_simple_and_its_own_boundary() {
        let square = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)];
        assert!(is_simple(&square));
        let boundary = outer_boundary(&[square.to_vec()], &[]).unwrap();
        assert_eq!(boundary.len(), 4);
        assert!(area(&boundary) > 0.0);
        // The other direction gives the same positive boundary.
        let mut reversed = square.to_vec();
        reversed.reverse();
        assert_eq!(area(&outer_boundary(&[reversed], &[]).unwrap()), 100.0);
    }

    #[test]
    fn a_figure_eight_is_not_simple_and_its_boundary_is_the_two_lobes() {
        // A bow tie: the boundary goes around both triangles through the crossing.
        let bow = [p(0.0, 0.0), p(10.0, 10.0), p(10.0, 0.0), p(0.0, 10.0)];
        assert!(!is_simple(&bow));
        let boundary = outer_boundary(&[bow.to_vec()], &[]).unwrap();
        assert_eq!(boundary.len(), 6, "{boundary:?}");
        assert!((area(&boundary) - 50.0).abs() < 1e-9);
    }

    #[test]
    fn a_small_loop_inside_is_removed() {
        // A square whose top edge makes a small loop downward (inside), like an inner corner.
        let looped = [
            p(0.0, 0.0),
            p(6.0, 0.0),
            p(6.0, 2.0),
            p(4.0, 2.0),
            p(4.0, 0.0),
            p(10.0, 0.0),
            p(10.0, 10.0),
            p(0.0, 10.0),
        ];
        assert!(!is_simple(&looped));
        let boundary = outer_boundary(&[looped.to_vec()], &[]).unwrap();
        assert!((area(&boundary) - 100.0).abs() < 1e-9, "{boundary:?}");
        assert!(is_simple(&boundary));
    }

    #[test]
    fn touching_and_overlapping_edges_are_not_simple() {
        // A vertex on another edge.
        let touch = [
            p(0.0, 0.0),
            p(10.0, 0.0),
            p(5.0, 10.0),
            p(5.0, 0.0),
            p(2.0, 5.0),
        ];
        assert!(!is_simple(&touch));
        // An edge that goes back over the one before (a spike).
        let spike = [p(0.0, 0.0), p(10.0, 0.0), p(5.0, 0.0), p(5.0, 5.0)];
        assert!(!is_simple(&spike));
        let boundary = outer_boundary(&[spike.to_vec()], &[]).unwrap();
        assert!((area(&boundary) - 12.5).abs() < 1e-9, "{boundary:?}");
        // Points on one line in a row are simple.
        let straight = [p(0.0, 0.0), p(5.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)];
        assert!(is_simple(&straight));
    }

    #[test]
    fn no_area_gives_none() {
        assert_eq!(outer_boundary(&[vec![p(0.0, 0.0), p(1.0, 0.0)]], &[]), None);
        assert_eq!(
            outer_boundary(&[vec![p(0.0, 0.0), p(1.0, 0.0), p(2.0, 0.0)]], &[]),
            None
        );
    }
}
