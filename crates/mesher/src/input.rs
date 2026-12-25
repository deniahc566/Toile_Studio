//! What the mesher needs from a piece ([`MeshInput`]), its key (a hash: same input, same mesh),
//! and its numbers: the app sends the input of a mesh job to the mesh worker as one
//! `Float64Array`.

use toile_engine::geometry::{Path, Point, Segment};
use toile_engine::{Piece, PleatLineKind};

use crate::sample::MAX_SEGMENT_EDGES;

/// The input of one mesh: the closed outline, the internal lines and the edge length.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshInput {
    /// The outline segments in order, each with the point where it starts. Each segment ends
    /// where the next starts; the last one ends at the start of the first.
    pub outline: Vec<(Point, Segment)>,
    /// Open paths inside the piece that the mesh edges follow (internal lines, ticket 08). An end
    /// near the outline joins the nearest outline vertex.
    pub internal_lines: Vec<Path>,
    /// The target edge length, mm.
    pub edge_length: f64,
    /// The number of mesh edges along each outline segment (same order as `outline`), or
    /// `None` for the automatic number (about its length / `edge_length`). A seam (ticket 16)
    /// gives its two sides the same number, so they have matching vertices. Missing entries are
    /// `None`.
    pub segment_edges: Vec<Option<u32>>,
    /// Places on the outline that have a mesh vertex: the ends of the pressed fold lines of
    /// pleats (v2 ticket 24), so that they end straight and not at the nearest vertex.
    pub pins: Vec<Point>,
    /// The same along each segment of each internal line (by line, then segment), for the lines
    /// that a seam sews (v2 ticket 26). Missing entries are `None`.
    pub line_edges: Vec<Vec<Option<u32>>>,
}

impl MeshInput {
    /// The input for a closed outline with the automatic number of edges on each segment.
    pub fn new(outline: Vec<(Point, Segment)>, edge_length: f64) -> Self {
        Self {
            outline,
            internal_lines: Vec::new(),
            edge_length,
            segment_edges: Vec::new(),
            pins: Vec::new(),
            line_edges: Vec::new(),
        }
    }

    /// The input for a piece: its outline, its internal lines and its mesh edge length. A folded
    /// piece (ticket 09) is meshed whole: the full outline and the mirrored lines of
    /// `Piece::geometry` (its `segments` map each outline segment here back to a real one). The
    /// fold lines of its pleats (ticket 47) are internal lines too. The edge counts are automatic: [`crate::mesh_inputs`] adds those of the seams (ticket 16),
    /// which need the other pieces.
    pub fn from_piece(piece: &Piece) -> Self {
        let geometry = piece.geometry();
        let outline = geometry.outline.segments_from().collect();
        let mut input = Self::new(outline, piece.mesh_edge_length());
        // The internal lines (ticket 08) as their exact paths, not `Piece::internal_polylines`:
        // the mesher samples each path at the edge length, and a flattened curve would give a
        // vertex at each of its many short pieces.
        input.internal_lines = geometry
            .internal_lines
            .into_iter()
            .map(|line| line.path)
            .collect();
        // The lines of the pleats (ticket 47), so the cloth folds along mesh edges there.
        let pleat_lines = geometry.pleats.iter().flat_map(|pleat| &pleat.lines);
        input
            .internal_lines
            .extend(pleat_lines.map(|line| line.path()));
        for full in &geometry.pleats {
            if piece.pleat(full.pleat).is_some_and(|p| p.pressed()) {
                let folds = full
                    .lines
                    .iter()
                    .filter(|l| l.kind != PleatLineKind::Placement);
                input.pins.extend(folds.map(|line| line.to));
            }
        }
        input
    }

    /// A hash of the input: two inputs with the same key give the same mesh. The mesh cache
    /// compares keys to find meshes that are out of date.
    pub fn key(&self) -> u64 {
        // FNV-1a of the numbers: stable, and the same in the worker and on the main thread.
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for value in self.to_numbers() {
            for byte in value.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash
    }

    /// The input as numbers (see [`MeshInput::from_numbers`]):
    /// `[1, edge length, segment count, line count]`, then per outline segment
    /// `kind (0 line, 1 cubic), from.x, from.y, ctrl1.x, ctrl1.y, ctrl2.x, ctrl2.y, edges (0 =
    /// automatic)`, then per internal line `segment count, start.x, start.y` and per segment
    /// `kind, ctrl1.x, ctrl1.y, ctrl2.x, ctrl2.y, to.x, to.y, edges`. Control points are absolute (0 for
    /// a line).
    pub fn to_numbers(&self) -> Vec<f64> {
        let mut out = vec![
            FORMAT,
            self.edge_length,
            self.outline.len() as f64,
            self.internal_lines.len() as f64,
        ];
        for (i, (from, segment)) in self.outline.iter().enumerate() {
            let (kind, c1, c2) = controls(segment);
            let edges = self.segment_edges.get(i).copied().flatten().unwrap_or(0);
            out.extend([
                kind,
                from.x,
                from.y,
                c1.x,
                c1.y,
                c2.x,
                c2.y,
                f64::from(edges),
            ]);
        }
        for (l, path) in self.internal_lines.iter().enumerate() {
            out.extend([path.segments.len() as f64, path.start.x, path.start.y]);
            for (i, segment) in path.segments.iter().enumerate() {
                let (kind, c1, c2) = controls(segment);
                let to = segment.end();
                let edges = self.line_edges.get(l).and_then(|line| *line.get(i)?);
                out.extend([kind, c1.x, c1.y, c2.x, c2.y, to.x, to.y]);
                out.push(f64::from(edges.unwrap_or(0)));
            }
        }
        // The pins last, and nothing without them.
        out.extend(self.pins.iter().flat_map(|p| [p.x, p.y]));
        out
    }

    /// Reads [`MeshInput::to_numbers`]. The error says what is wrong (for the console).
    pub fn from_numbers(numbers: &[f64]) -> Result<Self, String> {
        let mut at = 0;
        let mut next = || -> Result<f64, String> {
            let value = *numbers.get(at).ok_or("the mesh input is cut")?;
            at += 1;
            if value.is_finite() {
                Ok(value)
            } else {
                Err("a mesh input value is not a number".into())
            }
        };
        if next()? != FORMAT {
            return Err("not a mesh input".into());
        }
        let edge_length = next()?;
        let count = |value: f64, max: usize| -> Result<usize, String> {
            if value >= 0.0 && value.fract() == 0.0 && value <= max as f64 {
                Ok(value as usize)
            } else {
                Err(format!("a count in the mesh input is not valid: {value}"))
            }
        };
        let left = numbers.len();
        let segments = count(next()?, left / 8)?;
        let lines = count(next()?, left / 3)?;
        let mut outline = Vec::with_capacity(segments);
        let mut froms_and_curves = Vec::with_capacity(segments);
        let mut segment_edges = Vec::with_capacity(segments);
        for _ in 0..segments {
            let kind = next()?;
            let from = Point::new(next()?, next()?);
            let c1 = Point::new(next()?, next()?);
            let c2 = Point::new(next()?, next()?);
            let edges = count(next()?, MAX_SEGMENT_EDGES as usize)? as u32;
            froms_and_curves.push((from, kind, c1, c2));
            segment_edges.push((edges > 0).then_some(edges));
        }
        for (i, &(from, kind, c1, c2)) in froms_and_curves.iter().enumerate() {
            let to = froms_and_curves[(i + 1) % segments].0;
            outline.push((from, segment(kind, c1, c2, to)?));
        }
        let mut internal_lines = Vec::with_capacity(lines);
        let mut line_edges = Vec::with_capacity(lines);
        for _ in 0..lines {
            let length = count(next()?, left / 8)?;
            let start = Point::new(next()?, next()?);
            let mut path = Path {
                start,
                segments: Vec::with_capacity(length),
                closed: false,
            };
            let mut edges = Vec::with_capacity(length);
            for _ in 0..length {
                let kind = next()?;
                let c1 = Point::new(next()?, next()?);
                let c2 = Point::new(next()?, next()?);
                let to = Point::new(next()?, next()?);
                path.segments.push(segment(kind, c1, c2, to)?);
                let n = count(next()?, MAX_SEGMENT_EDGES as usize)? as u32;
                edges.push((n > 0).then_some(n));
            }
            internal_lines.push(path);
            line_edges.push(edges);
        }
        let rest = numbers.get(at..).unwrap_or_default();
        if rest.len() % 2 != 0 || !rest.iter().all(|v| v.is_finite()) {
            return Err("numbers after the mesh input".into());
        }
        let pins = rest.chunks(2).map(|p| Point::new(p[0], p[1])).collect();
        if segment_edges.iter().all(Option::is_none) {
            segment_edges.clear();
        }
        if line_edges.iter().flatten().all(Option::is_none) {
            line_edges.clear();
        }
        Ok(Self {
            outline,
            internal_lines,
            edge_length,
            segment_edges,
            pins,
            line_edges,
        })
    }
}

/// The first number of [`MeshInput::to_numbers`]: the version of the layout.
const FORMAT: f64 = 2.0;

fn controls(segment: &Segment) -> (f64, Point, Point) {
    match *segment {
        Segment::Line { .. } => (0.0, Point::default(), Point::default()),
        Segment::Cubic { ctrl1, ctrl2, .. } => (1.0, ctrl1, ctrl2),
    }
}

fn segment(kind: f64, ctrl1: Point, ctrl2: Point, to: Point) -> Result<Segment, String> {
    match kind {
        0.0 => Ok(Segment::Line { to }),
        1.0 => Ok(Segment::Cubic { ctrl1, ctrl2, to }),
        _ => Err(format!("unknown segment kind {kind}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    fn sample() -> MeshInput {
        let mut input = MeshInput::new(
            vec![
                (p(0.0, 0.0), Segment::Line { to: p(100.0, 0.0) }),
                (
                    p(100.0, 0.0),
                    Segment::Cubic {
                        ctrl1: p(120.0, 20.0),
                        ctrl2: p(120.0, 40.0),
                        to: p(100.0, 60.0),
                    },
                ),
                (p(100.0, 60.0), Segment::Line { to: p(0.0, 0.0) }),
            ],
            15.0,
        );
        input.segment_edges = vec![None, Some(7), None];
        input.internal_lines.push(Path {
            start: p(20.0, 10.0),
            segments: vec![Segment::Line { to: p(60.0, 20.0) }],
            closed: false,
        });
        input
    }

    #[test]
    fn numbers_go_and_come_back() {
        let input = sample();
        let numbers = input.to_numbers();
        assert_eq!(numbers.len(), 4 + 3 * 8 + 3 + 8);
        assert_eq!(MeshInput::from_numbers(&numbers), Ok(input));
        let plain = MeshInput::new(sample().outline, 20.0);
        assert_eq!(MeshInput::from_numbers(&plain.to_numbers()), Ok(plain));
    }

    #[test]
    fn the_key_changes_with_the_geometry_and_the_edge_length() {
        let input = sample();
        assert_eq!(input.key(), sample().key());
        let mut moved = sample();
        moved.outline[0].0.x += 0.001;
        assert_ne!(moved.key(), input.key());
        let mut finer = sample();
        finer.edge_length = 10.0;
        assert_ne!(finer.key(), input.key());
        let mut forced = sample();
        forced.segment_edges[0] = Some(3);
        assert_ne!(forced.key(), input.key());
    }

    #[test]
    fn damaged_numbers_give_an_error() {
        let numbers = sample().to_numbers();
        for end in 0..numbers.len() {
            assert!(MeshInput::from_numbers(&numbers[..end]).is_err(), "{end}");
        }
        for (i, bad) in [
            (0, 1.0),
            (2, 1e9),
            (2, 2.5),
            (4, 7.0),
            (11, -1.0),
            (1, f64::NAN),
        ] {
            let mut changed = numbers.clone();
            changed[i] = bad;
            assert!(MeshInput::from_numbers(&changed).is_err(), "{i}: {bad}");
        }
        let mut longer = numbers;
        longer.push(0.0);
        assert!(MeshInput::from_numbers(&longer).is_err());
    }
}
