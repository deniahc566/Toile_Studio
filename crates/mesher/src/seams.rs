//! Matching vertices along seams (ticket 16): the two sides of a seam get the same number of mesh
//! edges, so the simulation sews them vertex to vertex.
//!
//! A seam side is a span of outline segments (`toile_engine::EdgeSpan`). [`mesh_inputs`] gives
//! every piece's [`MeshInput`] with `segment_edges` set on the segments of its seams: for each
//! seam, in the order the seams were made, the count `n` of the side that needs more edges (each
//! segment at about its piece's mesh edge length, as [`auto_edge_count`] gives it), shared
//! out on each side over its segments by their length. So the k-th vertex of one side is at about
//! the same fraction of its length as the k-th vertex of the other side (exactly when each side
//! is one segment), and a length difference is spread along the whole seam.
//!
//! A segment in two seams (seams can be M:N) keeps the count of the first seam; a later seam
//! shares its count out over its other segments. If a seam cannot match (both sides are already
//! fixed with different counts), its sides keep their counts and the simulation sews it by the
//! fraction of length instead (`toile_sim`). Counts are derived data: nothing is saved.
//!
//! While the pattern is edited (ticket 19), a seam keeps the count it had ([`mesh_inputs_keeping`],
//! [`SeamCounts`]) while it stays within [`KEEP_RATIO`] of the count a fresh mesh would get: an
//! edit that makes one side a little longer or shorter re-meshes only the edited piece, not the
//! piece on the other side of the seam too (the simulation then keeps that piece's state as it
//! is). A fresh [`mesh_inputs`] (a project opened, the tests) does not depend on what came before.
//!
//! Darts and pleats (ticket 47): the seams of `Engine::sewn_seams` whose origin is a dart or a
//! pleat are seams of a piece with itself (the legs of a dart, the folded top of a pleat); their
//! counts come first, fresh (they re-mesh only their own piece). A seam of the project over a
//! dart or a pleat skips the segments they take in: its side has a gap there ([`side_runs`]).
//!
//! Folded pieces (ticket 09): seams name the real points of the drawn half; in the mesh of the
//! full piece the edges of a real segment are those of the full outline segment `k` whose
//! `PieceGeometry::segments[k]` is that segment, not mirrored ([`edge_segments`]). A side on the
//! mirrored half (ticket 36, `EdgeSpan::mirrored`) has the images of its segments, which run the
//! other way in the full outline ([`side_vertices`] gives its vertices from the image of `from`
//! to the image of `to`). A count is per real segment: a segment and its image get the same
//! count, whichever half the seam is on, so the mesh stays symmetric, and the mirror of a seam
//! between two folded pieces (`Engine::mirror_seams`) matches when the seam does.

use std::collections::BTreeMap;

use toile_engine::{
    EdgeSpan, Engine, Piece, PieceGeometry, PieceId, PointId, SeamId, SeamOrigin, SewnEdge,
    SewnSeam, TakenIn,
};

use toile_engine::geometry::{Path, Point};

use crate::sample::{MAX_SEGMENT_EDGES, auto_edge_count};
use crate::{Mesh, MeshInput};

/// The edge count of each seam (both sides), as [`mesh_inputs_keeping`] chose it last.
pub type SeamCounts = BTreeMap<SeamId, u32>;

/// A seam keeps its last edge count while the count a fresh mesh would give it is at most this
/// many times more, or less (ticket 19): its edges stay within 25 % of the fresh edge length.
pub const KEEP_RATIO: f64 = 1.25;

/// The mesh input of every piece of the open project, in piece order: [`MeshInput::from_piece`]
/// with the edge counts that its seams need (see the module docs).
pub fn mesh_inputs(engine: &Engine) -> Vec<(PieceId, MeshInput)> {
    mesh_inputs_keeping(engine, &mut SeamCounts::new())
}

/// [`mesh_inputs`], but a seam keeps its count in `kept` (the counts of the last call; updated)
/// while the count of a fresh mesh is within [`KEEP_RATIO`] of it (ticket 19). The app keeps
/// `kept` next to its mesh cache.
pub fn mesh_inputs_keeping(engine: &Engine, kept: &mut SeamCounts) -> Vec<(PieceId, MeshInput)> {
    mesh_inputs_scaled(engine, kept, 1.0)
}

/// [`mesh_inputs_keeping`] with every piece's mesh edge length times `scale` (v2 ticket 04: a
/// coarse mesh while a slider moves, `scale` 2: about a quarter of the vertices). The seams'
/// counts follow (a count 2 × off is out of [`KEEP_RATIO`], so it is made again).
pub fn mesh_inputs_scaled(
    engine: &Engine,
    kept: &mut SeamCounts,
    scale: f64,
) -> Vec<(PieceId, MeshInput)> {
    let (mut counts, fixed) = seam_edge_counts_scaled(engine, kept, scale);
    engine
        .pieces()
        .map(|piece| {
            let mut input = MeshInput::from_piece(piece);
            input.edge_length *= scale;
            if let Some(edges) = counts.remove(&piece.id()) {
                input.segment_edges = edges;
            }
            input.line_edges = line_edge_counts(piece, &fixed);
            (piece.id(), input)
        })
        .collect()
}

/// The full outline segments of each run of what a seam sews on its side `span` (`edge`,
/// `SewnSeam::edge`), in outline order: indices into `geometry.segments` (the piece's
/// [`PieceGeometry`]), which are the mesh's outline segments ([`Mesh::segment_vertices`]). A side
/// on the mirrored half has the images of its segments; in the full outline they run from the
/// image of `to` to the image of `from`, so its runs come in the other order and each reversed.
/// `None` if a segment is not in the geometry.
pub fn edge_segments(
    geometry: &PieceGeometry,
    span: &EdgeSpan,
    edge: &SewnEdge,
) -> Option<Vec<Vec<usize>>> {
    let mut runs = edge
        .runs
        .iter()
        .map(|run| {
            run.segments
                .iter()
                .map(|&(start, ..)| {
                    geometry
                        .segments
                        .iter()
                        .position(|s| s.mirrored == span.mirrored && s.segment == start)
                })
                .collect::<Option<Vec<usize>>>()
        })
        .collect::<Option<Vec<Vec<usize>>>>()?;
    if span.mirrored {
        runs.reverse();
        for run in &mut runs {
            run.reverse();
        }
    }
    Some(runs)
}

/// The inner line of the geometry that a side is on (v2 ticket 26), an index into
/// [`PieceGeometry::internal_lines`] (and the mesh's constraints), or `None` for a side on the
/// outline. A line on the fold of a piece is its own image, so a mirrored side on it finds it too.
fn line_of(geometry: &PieceGeometry, span: &EdgeSpan, edge: &SewnEdge) -> Option<usize> {
    let &(start, ..) = edge.runs.first()?.segments.first()?;
    if geometry.segments.iter().any(|s| s.segment == start) {
        return None;
    }
    let has = |mirrored: bool| {
        (geometry.internal_lines.iter())
            .position(|line| line.mirrored == mirrored && line.points.contains(&start))
    };
    has(span.mirrored).or_else(|| has(false))
}

/// Two positions of the pattern are one, mm.
const SAME: f64 = 1e-6;

/// The mesh vertices of a side along the inner line `line` (`path`), from its start to its end.
/// The mesher joins a line's end near the outline to a vertex there, and leaves out other points
/// that near: then the line's first or last vertex, or the one nearest to the point, stands for it.
fn line_vertices(mesh: &Mesh, line: usize, path: &Path, edge: &SewnEdge) -> Option<Vec<u32>> {
    let list = mesh.constraints.get(line)?;
    let run = edge.runs.first()?;
    let &(_, start, _) = run.segments.first()?;
    let &(_, _, segment) = run.segments.last()?;
    let distance = |v: u32, p: Point| mesh.positions[v as usize].distance(p);
    let at = |p: Point| {
        if let Some(i) = list.iter().position(|&v| distance(v, p) < SAME) {
            Some(i)
        } else if p.distance(path.start) < SAME {
            Some(0)
        } else if path
            .segments
            .last()
            .is_some_and(|s| p.distance(s.end()) < SAME)
        {
            list.len().checked_sub(1)
        } else {
            (0..list.len()).min_by(|&i, &k| distance(list[i], p).total_cmp(&distance(list[k], p)))
        }
    };
    let (i, j) = (at(start)?, at(segment.end())?);
    (i < j).then(|| list[i..=j].to_vec())
}

/// The mesh vertices of a seam side, from its start to its end: from `span.from` to `span.to`,
/// or on the mirrored half from the image of `from` to the image of `to` ([`side_runs`], one
/// after the other: over a dart, the vertex where the edge comes back follows the one where it
/// leaves). `None` if the edge does not resolve on the geometry or the mesh.
pub fn side_vertices(
    geometry: &PieceGeometry,
    mesh: &Mesh,
    span: &EdgeSpan,
    edge: &SewnEdge,
) -> Option<Vec<u32>> {
    Some(side_runs(geometry, mesh, span, edge)?.concat())
}

/// The mesh vertices of a seam side in its runs (one for each run of `edge`), from the side's start
/// to its end. `None` if the edge does not resolve on the geometry or the mesh, or it has no run.
pub fn side_runs(
    geometry: &PieceGeometry,
    mesh: &Mesh,
    span: &EdgeSpan,
    edge: &SewnEdge,
) -> Option<Vec<Vec<u32>>> {
    if let Some(line) = line_of(geometry, span, edge) {
        let path = &geometry.internal_lines[line].path;
        return Some(vec![line_vertices(mesh, line, path, edge)?]);
    }
    let mut runs = edge_segments(geometry, span, edge)?
        .iter()
        .map(|run| run_vertices(mesh, run))
        .collect::<Option<Vec<Vec<u32>>>>()?;
    if runs.is_empty() {
        return None;
    }
    if span.mirrored {
        runs.reverse();
        for run in &mut runs {
            run.reverse();
        }
    }
    Some(runs)
}

/// The mesh vertices along the outline segments `segments` (they follow each other, in outline
/// order), from the start of the first to the end of the last. `None` if a segment is not in the
/// mesh, the segments do not follow each other, or there are none.
fn run_vertices(mesh: &Mesh, segments: &[usize]) -> Option<Vec<u32>> {
    let mut vertices: Vec<u32> = Vec::new();
    for &k in segments {
        let list = mesh.segment_vertices(k);
        if list.len() < 2 {
            return None;
        }
        match vertices.last() {
            None => vertices.extend(list),
            Some(&last) if last == list[0] => vertices.extend(&list[1..]),
            Some(_) => return None,
        }
    }
    (vertices.len() >= 2).then_some(vertices)
}

/// One side of a seam: its piece, its real segments (the start point of each, on the drawn half:
/// a count is per real segment), their lengths (mm) and their automatic edge counts.
struct Side {
    piece: PieceId,
    segments: Vec<PointId>,
    lengths: Vec<f64>,
    automatic: Vec<u32>,
}

/// The edge count of each full outline segment of each piece that a seam needs (`None`: the
/// automatic count), by piece; a piece without seams is not in the map.
pub fn seam_edge_counts(engine: &Engine) -> BTreeMap<PieceId, Vec<Option<u32>>> {
    seam_edge_counts_keeping(engine, &mut SeamCounts::new())
}

/// [`seam_edge_counts`], keeping the counts of `kept` within [`KEEP_RATIO`] (see
/// [`mesh_inputs_keeping`]); `kept` gets the count of every seam now.
pub fn seam_edge_counts_keeping(
    engine: &Engine,
    kept: &mut SeamCounts,
) -> BTreeMap<PieceId, Vec<Option<u32>>> {
    seam_edge_counts_scaled(engine, kept, 1.0).0
}

/// [`seam_edge_counts_keeping`] at the pieces' mesh edge lengths times `scale` (see
/// [`mesh_inputs_scaled`]).
fn seam_edge_counts_scaled(
    engine: &Engine,
    kept: &mut SeamCounts,
    scale: f64,
) -> (BTreeMap<PieceId, Vec<Option<u32>>>, Fixed) {
    let previous = std::mem::take(kept);
    // The geometry and the taken-in segments of each piece, once.
    let mut pieces: BTreeMap<PieceId, (PieceGeometry, TakenIn)> = BTreeMap::new();
    let mut fixed = Fixed::new();
    let mut side = |seam: &SewnSeam, span: &EdgeSpan| -> Option<Side> {
        let piece = engine.piece(span.piece)?;
        let (geometry, taken) = pieces
            .entry(span.piece)
            .or_insert_with(|| (piece.geometry(), piece.taken_in()));
        let edge = seam.edge(piece, span, taken)?;
        let h = piece.mesh_edge_length() * scale;
        // A side on an inner line (v2 ticket 26): its own segments.
        if piece.is_on_line(span) {
            let run = edge.runs.first()?;
            return Some(Side {
                piece: span.piece,
                segments: run.segments.iter().map(|s| s.0).collect(),
                lengths: run.lengths.clone(),
                automatic: run
                    .segments
                    .iter()
                    .map(|&(_, from, segment)| auto_edge_count(from, &segment, h))
                    .collect(),
            });
        }
        let full: Vec<usize> = edge_segments(geometry, span, &edge)?.concat();
        let all: Vec<_> = geometry.outline.segments_from().collect();
        let (lengths, automatic) = full
            .iter()
            .map(|&k| {
                let (from, segment) = all[k];
                (segment.length(from), auto_edge_count(from, &segment, h))
            })
            .unzip();
        Some(Side {
            piece: span.piece,
            segments: full.iter().map(|&k| geometry.segments[k].segment).collect(),
            lengths,
            automatic,
        })
    };
    let mut seams = Vec::new();
    // The darts and pleats first (no kept count), then the seams of the project. A mirror needs no
    // count: a count is per real segment, its image gets it too.
    let sewn = engine.sewn_seams();
    let runs = sewn.iter().filter(|seam| seam.is_run());
    let project = sewn.iter().filter_map(|seam| match seam.origin {
        SeamOrigin::Project(id) => Some((seam, id)),
        _ => None,
    });
    for (seam, keep) in runs
        .map(|seam| (seam, None))
        .chain(project.map(|(s, id)| (s, Some(id))))
    {
        if let (Some(a), Some(b)) = (side(seam, &seam.a), side(seam, &seam.b)) {
            seams.push((keep, a, b));
        }
    }
    for (keep, a, b) in &seams {
        // The fixed edges of each side, its free segments, and the count it would like.
        let split = |side: &Side| {
            let mut sum = 0;
            let mut want = 0;
            let mut free = Vec::new();
            for (i, &k) in side.segments.iter().enumerate() {
                match fixed.get(&(side.piece, k)) {
                    Some(&n) => {
                        sum += n;
                        want += n;
                    }
                    None => {
                        want += side.automatic[i];
                        free.push(i);
                    }
                }
            }
            (sum, free, want)
        };
        let (fixed_a, free_a, want_a) = split(a);
        let (fixed_b, free_b, want_b) = split(b);
        let least = (fixed_a + free_a.len() as u32).max(fixed_b + free_b.len() as u32);
        let count = match (free_a.is_empty(), free_b.is_empty()) {
            (true, true) => continue,
            (true, false) => fixed_a,
            (false, true) => fixed_b,
            (false, false) => {
                let fresh = want_a.max(want_b).max(least);
                match keep.and_then(|id| previous.get(&id)) {
                    Some(&last) if last >= least && keeps(last, fresh) => last,
                    _ => fresh,
                }
            }
        };
        if count < least {
            // One side is fixed with fewer edges than the other side's segments need.
            continue;
        }
        if let Some(id) = keep {
            kept.insert(*id, count);
        }
        for (side, free, already) in [(a, &free_a, fixed_a), (b, &free_b, fixed_b)] {
            let lengths: Vec<f64> = free.iter().map(|&i| side.lengths[i]).collect();
            for (&i, n) in free.iter().zip(share(count - already, &lengths)) {
                fixed.insert((side.piece, side.segments[i]), n);
            }
        }
    }
    // Per piece, the counts of the real segments and of their mirror images.
    let mut counts: BTreeMap<PieceId, Vec<Option<u32>>> = BTreeMap::new();
    for (&(piece, real), &n) in &fixed {
        let geometry = &pieces[&piece].0;
        // A segment of an inner line has no count on the outline ([`line_edge_counts`]).
        if !geometry.segments.iter().any(|s| s.segment == real) {
            continue;
        }
        let edges = counts
            .entry(piece)
            .or_insert_with(|| vec![None; geometry.segments.len()]);
        for (j, segment) in geometry.segments.iter().enumerate() {
            if segment.segment == real {
                edges[j] = Some(n.min(MAX_SEGMENT_EDGES));
            }
        }
    }
    (counts, fixed)
}

/// The edge count that the seams give each segment (by its start point) they sew.
type Fixed = BTreeMap<(PieceId, PointId), u32>;

/// The counts along the piece's inner lines ([`MeshInput::line_edges`], v2 ticket 26): empty if
/// no seam sews one.
fn line_edge_counts(piece: &Piece, fixed: &Fixed) -> Vec<Vec<Option<u32>>> {
    let id = piece.id();
    let sewn = |start: &PointId| fixed.contains_key(&(id, *start));
    if !(piece.internal_lines().iter()).any(|line| line.points().iter().any(sewn)) {
        return Vec::new();
    }
    let lines = piece.geometry().internal_lines;
    lines
        .iter()
        .map(|full| {
            (full.points.iter())
                .take(full.points.len().saturating_sub(1))
                .map(|&start| fixed.get(&(id, start)).copied())
                .collect()
        })
        .collect()
}

/// True if a seam can keep `last` edges where a fresh mesh would give it `fresh`.
fn keeps(last: u32, fresh: u32) -> bool {
    let ratio = f64::from(last) / f64::from(fresh.max(1));
    (1.0 / KEEP_RATIO..=KEEP_RATIO).contains(&ratio)
}

/// `total` edges (at least one per segment) over segments of these lengths, in proportion to
/// their lengths (the largest remainders get the rest; ties to the first).
fn share(total: u32, lengths: &[f64]) -> Vec<u32> {
    let sum: f64 = lengths.iter().sum();
    let ideal: Vec<f64> = lengths
        .iter()
        .map(|&l| {
            if sum > 0.0 {
                f64::from(total) * l / sum
            } else {
                f64::from(total) / lengths.len() as f64
            }
        })
        .collect();
    let mut counts: Vec<u32> = ideal.iter().map(|&x| (x.floor() as u32).max(1)).collect();
    let mut given: u32 = counts.iter().sum();
    while given < total {
        let i = (0..counts.len())
            .max_by(|&i, &j| {
                (ideal[i] - f64::from(counts[i]))
                    .total_cmp(&(ideal[j] - f64::from(counts[j])))
                    .then(j.cmp(&i))
            })
            .expect("one segment or more");
        counts[i] += 1;
        given += 1;
    }
    while given > total {
        let Some(i) = (0..counts.len())
            .filter(|&i| counts[i] > 1)
            .min_by(|&i, &j| {
                (ideal[i] - f64::from(counts[i]))
                    .total_cmp(&(ideal[j] - f64::from(counts[j])))
                    .then(i.cmp(&j))
            })
        else {
            break;
        };
        counts[i] -= 1;
        given -= 1;
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seam_keeps_its_count_within_a_quarter() {
        assert!(keeps(13, 14));
        assert!(keeps(13, 11));
        assert!(keeps(4, 5));
        assert!(!keeps(3, 4));
        assert!(!keeps(13, 17));
        assert!(!keeps(13, 10));
    }

    #[test]
    fn a_total_is_shared_by_length_with_one_edge_or_more_each() {
        assert_eq!(share(10, &[100.0]), [10]);
        assert_eq!(share(10, &[50.0, 50.0]), [5, 5]);
        assert_eq!(share(10, &[30.0, 70.0]), [3, 7]);
        // A very short segment still gets one edge.
        assert_eq!(share(10, &[1.0, 99.0]), [1, 9]);
        assert_eq!(share(3, &[1.0, 1.0, 1.0]), [1, 1, 1]);
        let counts = share(7, &[10.0, 20.0, 15.0]);
        assert_eq!(counts.iter().sum::<u32>(), 7);
        assert_eq!(counts, [2, 3, 2]);
    }
}
