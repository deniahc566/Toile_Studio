//! Geometry checks before the triangulation: a simple outline (no crossing, no touching, no
//! folding back), internal lines that stay inside the piece and do not cross. The orientation
//! test is exact (`robust`, the predicate that spade uses too), so the checks and the
//! triangulation agree.
//!
//! [`EdgeGrid`] puts line pieces into square cells, so a check looks only at the pieces near a
//! place: about linear time for an outline of n points, not n².

use std::collections::HashMap;

use robust::{Coord, orient2d};
use toile_engine::geometry::{Point, distance_to_segment};

/// The sign of the turn a → b → c: positive if counterclockwise in a y-up frame (clockwise on
/// the screen), zero if the three points are on one line. Exact.
pub(crate) fn orient(a: Point, b: Point, c: Point) -> f64 {
    let coord = |p: Point| Coord { x: p.x, y: p.y };
    orient2d(coord(a), coord(b), coord(c))
}

/// True if `p`, on the line through `a` and `b`, is on the closed segment from `a` to `b`.
fn within(a: Point, b: Point, p: Point) -> bool {
    a.x.min(b.x) <= p.x && p.x <= a.x.max(b.x) && a.y.min(b.y) <= p.y && p.y <= a.y.max(b.y)
}

/// True if the closed segments ab and cd have a point in common.
pub(crate) fn segments_touch(a: Point, b: Point, c: Point, d: Point) -> bool {
    let (o1, o2) = (orient(a, b, c), orient(a, b, d));
    let (o3, o4) = (orient(c, d, a), orient(c, d, b));
    let opposite = |u: f64, v: f64| (u > 0.0 && v < 0.0) || (u < 0.0 && v > 0.0);
    if opposite(o1, o2) && opposite(o3, o4) {
        return true;
    }
    (o1 == 0.0 && within(a, b, c))
        || (o2 == 0.0 && within(a, b, d))
        || (o3 == 0.0 && within(c, d, a))
        || (o4 == 0.0 && within(c, d, b))
}

/// Line pieces in square cells. A piece is in every cell that its bounding box, grown by `pad`,
/// touches.
#[derive(Debug)]
pub(crate) struct EdgeGrid {
    cell: f64,
    cells: HashMap<(i64, i64), Vec<u32>>,
    edges: Vec<(Point, Point)>,
}

impl EdgeGrid {
    pub(crate) fn new(cell: f64) -> Self {
        Self {
            cell,
            cells: HashMap::new(),
            edges: Vec::new(),
        }
    }

    fn key(&self, v: f64) -> i64 {
        (v / self.cell).floor() as i64
    }

    /// Adds the piece from `a` to `b`. Returns its index.
    pub(crate) fn add(&mut self, a: Point, b: Point, pad: f64) -> u32 {
        let index = self.edges.len() as u32;
        self.edges.push((a, b));
        let (x0, x1) = (self.key(a.x.min(b.x) - pad), self.key(a.x.max(b.x) + pad));
        let (y0, y1) = (self.key(a.y.min(b.y) - pad), self.key(a.y.max(b.y) + pad));
        for x in x0..=x1 {
            for y in y0..=y1 {
                self.cells.entry((x, y)).or_default().push(index);
            }
        }
        index
    }

    pub(crate) fn edge(&self, index: u32) -> (Point, Point) {
        self.edges[index as usize]
    }

    /// The pieces in the cell of `point` (the pieces within `pad` of it are there, with the
    /// `pad` given to [`EdgeGrid::add`]).
    pub(crate) fn near(&self, point: Point) -> &[u32] {
        self.cells
            .get(&(self.key(point.x), self.key(point.y)))
            .map_or(&[], Vec::as_slice)
    }

    /// True if a piece is closer than `distance` to `point`. `distance` must not be larger than
    /// the `pad` of the pieces.
    pub(crate) fn any_within(&self, point: Point, distance: f64) -> bool {
        self.near(point).iter().any(|&i| {
            let (a, b) = self.edges[i as usize];
            distance_to_segment(point, a, b) < distance
        })
    }

    /// The nearest piece within the `pad`, and its distance.
    pub(crate) fn nearest(&self, point: Point) -> Option<(u32, f64)> {
        self.near(point)
            .iter()
            .map(|&i| {
                let (a, b) = self.edges[i as usize];
                (i, distance_to_segment(point, a, b))
            })
            .min_by(|x, y| x.1.total_cmp(&y.1))
    }

    /// Each pair of pieces that share a cell, once per cell (a pair can come again from another
    /// cell), with the smaller index first.
    pub(crate) fn pairs(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.cells.values().flat_map(|list| {
            list.iter().enumerate().flat_map(move |(k, &i)| {
                list[k + 1..]
                    .iter()
                    .map(move |&j| if i < j { (i, j) } else { (j, i) })
            })
        })
    }
}

/// Why a closed polygon is not simple.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoopProblem {
    /// Two points that follow each other are at the same position.
    RepeatedPoint,
    /// Two edges cross or touch, or an edge goes back over the edge before it.
    Crossing,
}

/// Checks that the closed polygon through `points` is simple: no two points that follow each
/// other are equal, edges that do not follow each other have no point in common, and an edge
/// does not go back over the edge before it. `cell` is the grid cell size (about the edge
/// length).
pub(crate) fn check_simple_loop(points: &[Point], cell: f64) -> Result<EdgeGrid, LoopProblem> {
    let n = points.len();
    let mut grid = EdgeGrid::new(cell);
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        if a == b {
            return Err(LoopProblem::RepeatedPoint);
        }
        grid.add(a, b, 0.0);
    }
    let adjacent = |i: usize, j: usize| j == i + 1 || (i == 0 && j == n - 1);
    for (i, j) in grid.pairs() {
        let (i, j) = (i as usize, j as usize);
        if adjacent(i, j) {
            // The shared point, and the far ends of the two edges.
            let (before, shared, after) = if j == i + 1 {
                (points[i], points[j], points[(j + 1) % n])
            } else {
                (points[j], points[0], points[1])
            };
            // Folds back: the next edge goes back along the same line.
            let back = (before.x - shared.x) * (after.x - shared.x)
                + (before.y - shared.y) * (after.y - shared.y);
            if orient(before, shared, after) == 0.0 && back > 0.0 {
                return Err(LoopProblem::Crossing);
            }
            continue;
        }
        let (a, b) = (points[i], points[(i + 1) % n]);
        let (c, d) = (points[j], points[(j + 1) % n]);
        if segments_touch(a, b, c, d) {
            return Err(LoopProblem::Crossing);
        }
    }
    Ok(grid)
}

/// The signed area of the polygon (shoelace), positive if clockwise on the screen (y down).
pub(crate) fn polygon_area(points: &[Point]) -> f64 {
    let n = points.len();
    0.5 * (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f64>()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn segments_touch_finds_crossings_and_contacts() {
        let (a, b) = (p(0.0, 0.0), p(10.0, 0.0));
        assert!(segments_touch(a, b, p(5.0, -1.0), p(5.0, 1.0)), "cross");
        assert!(segments_touch(a, b, p(5.0, 0.0), p(5.0, 1.0)), "T contact");
        assert!(
            segments_touch(a, b, p(10.0, 0.0), p(12.0, 1.0)),
            "shared end"
        );
        assert!(segments_touch(a, b, p(2.0, 0.0), p(20.0, 0.0)), "overlap");
        assert!(
            !segments_touch(a, b, p(11.0, 0.0), p(20.0, 0.0)),
            "same line, apart"
        );
        assert!(!segments_touch(a, b, p(5.0, 0.1), p(5.0, 1.0)), "apart");
    }

    #[test]
    fn simple_and_not_simple_loops() {
        let square = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)];
        assert!(check_simple_loop(&square, 5.0).is_ok());
        let bow_tie = [p(0.0, 0.0), p(10.0, 10.0), p(10.0, 0.0), p(0.0, 10.0)];
        assert_eq!(
            check_simple_loop(&bow_tie, 5.0).unwrap_err(),
            LoopProblem::Crossing
        );
        // A point of the outline on another edge (touching).
        let touching = [
            p(0.0, 0.0),
            p(10.0, 0.0),
            p(10.0, 10.0),
            p(5.0, 0.0),
            p(0.0, 10.0),
        ];
        assert_eq!(
            check_simple_loop(&touching, 5.0).unwrap_err(),
            LoopProblem::Crossing
        );
        // An edge that goes back over the one before it.
        let spike = [p(0.0, 0.0), p(10.0, 0.0), p(5.0, 0.0), p(0.0, 10.0)];
        assert_eq!(
            check_simple_loop(&spike, 5.0).unwrap_err(),
            LoopProblem::Crossing
        );
        let repeated = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 0.0), p(0.0, 10.0)];
        assert_eq!(
            check_simple_loop(&repeated, 5.0).unwrap_err(),
            LoopProblem::RepeatedPoint
        );
        // Three points on one line that go on (not back) are a valid part of an outline.
        let straight = [p(0.0, 0.0), p(5.0, 0.0), p(10.0, 0.0), p(5.0, 8.0)];
        assert!(check_simple_loop(&straight, 5.0).is_ok());
        assert_eq!(polygon_area(&square), 100.0);
    }

    #[test]
    fn the_grid_finds_near_pieces() {
        let mut grid = EdgeGrid::new(10.0);
        grid.add(p(0.0, 0.0), p(100.0, 0.0), 5.0);
        assert!(grid.any_within(p(50.0, 4.0), 5.0));
        assert!(!grid.any_within(p(50.0, 6.0), 5.0));
        assert_eq!(grid.nearest(p(30.0, -2.0)), Some((0, 2.0)));
        assert_eq!(grid.nearest(p(30.0, 40.0)), None);
    }
}
