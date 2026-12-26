//! The fold line of a symmetric piece (ticket 09): the user draws half a piece and names one
//! straight outline segment as the fold line. The piece is that half and its mirror image across
//! the line of the fold segment, joined at the two ends of the fold segment; the fold segment
//! itself is inside the full piece (a fold of the fabric, not a cut edge).
//!
//! Only the half is stored (its points, segments, internal lines and notches); the mirrored half
//! is derived, so an edit on one half changes the other. Everything that uses the shape of a
//! piece must use the full piece: [`Piece::geometry`] (the full outline with a map back to the
//! real segments and points, the internal lines, notches, darts and pleats of both halves, the
//! fold line) or
//! [`Piece::full_path`] (the full outline only). [`Piece::path`] stays the stored half: the edit
//! rules (area, internal lines inside, notch normals) work on it.
//!
//! The rules (kept by [`Piece::check`] and the commands in `crate::fold`):
//! - The fold segment is a straight line of the outline. An edit that makes it a curve, splits it
//!   (a point added on it) or deletes one of its two points clears the fold in the same command
//!   ([`Piece::settle_fold`]); the app tells the user.
//! - The half stays on one side of the fold line ([`CommandError::AcrossFold`]), so the full
//!   outline does not cross itself at the fold.
//! - No notch is on the fold segment, and no seam side covers it, on either half (it is not an
//!   edge of the full piece). Seams that end at a fold point are valid. A seam side can be on the
//!   mirrored half (ticket 36, `EdgeSpan::mirrored`, see `seam.rs`).
//! - The grainline is drawn on the half only (see `piece/grain.rs`). The simulation and the export
//!   mirror it on the mirrored half (ticket 36; [`Piece::image_mirror`] says which half is which).

use std::collections::BTreeMap;

use super::{Curve, InternalLine, Notch, OutlineSegment, Piece, PleatLine, SegmentAt};
use crate::error::CommandError;
use crate::geometry::{Path, Point, Segment};
use crate::id::{DartId, IdSource, InternalLineId, NotchId, PleatId, PointId};

/// A point farther than this across the fold line (mm) is on the other side.
const SIDE_TOLERANCE: f64 = 1e-6;
/// The flattening tolerance of the side test, mm.
const SIDE_FLATTEN: f64 = 0.01;

/// The reflection across a line: the line of a fold segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mirror {
    /// A point on the line: the start of the fold segment.
    origin: Point,
    /// The unit direction of the line.
    direction: Point,
}

impl Mirror {
    /// The reflection across the line through `a` and `b`, or `None` if they are the same point.
    pub fn through(a: Point, b: Point) -> Option<Mirror> {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let length = dx.hypot(dy);
        (length > 0.0 && length.is_finite() && a.is_finite()).then(|| Mirror {
            origin: a,
            direction: Point::new(dx / length, dy / length),
        })
    }

    /// The signed distance of `p` from the line, mm: positive on the right of the line's direction
    /// on the screen (y is down).
    pub fn side(&self, p: Point) -> f64 {
        let (vx, vy) = (p.x - self.origin.x, p.y - self.origin.y);
        self.direction.x * vy - self.direction.y * vx
    }

    /// The image of a point. A point on the line (to rounding) is its own image exactly, so the
    /// two halves of a full piece meet at the same positions.
    pub fn point(&self, p: Point) -> Point {
        let across = self.side(p);
        if across.abs() <= 1e-9 * (1.0 + p.x.abs().max(p.y.abs())) {
            return p;
        }
        // The unit normal on the right of the direction: side(p) = dot(p - origin, normal).
        let normal = Point::new(-self.direction.y, self.direction.x);
        Point::new(p.x - 2.0 * across * normal.x, p.y - 2.0 * across * normal.y)
    }

    /// The image of a vector (a direction or an offset): the linear part of the reflection.
    pub fn vector(&self, v: Point) -> Point {
        let normal = Point::new(-self.direction.y, self.direction.x);
        let across = v.x * normal.x + v.y * normal.y;
        Point::new(v.x - 2.0 * across * normal.x, v.y - 2.0 * across * normal.y)
    }

    /// The image of a segment that starts at `from`, in the same direction (from the image of
    /// `from` to the image of its end), so a parameter `t` is the same on both.
    pub fn segment(&self, from: Point, segment: Segment) -> (Point, Segment) {
        let image = match segment {
            Segment::Line { to } => Segment::Line { to: self.point(to) },
            Segment::Cubic { ctrl1, ctrl2, to } => Segment::Cubic {
                ctrl1: self.point(ctrl1),
                ctrl2: self.point(ctrl2),
                to: self.point(to),
            },
        };
        (self.point(from), image)
    }

    /// The image of a path, in the same direction.
    pub fn path(&self, path: &Path) -> Path {
        Path {
            start: self.point(path.start),
            segments: path
                .segments_from()
                .take(path.segments.len())
                .map(|(from, segment)| self.segment(from, segment).1)
                .collect(),
            closed: path.closed,
        }
    }
}

/// One segment of the full outline of a piece ([`PieceGeometry::segments`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullSegment {
    /// The real point where this segment of the full outline starts: the start of `segment`, or
    /// its end for a mirrored segment (the fold ends are their own images).
    pub point: PointId,
    /// The real outline segment (by its start point) that this segment is, or is the image of.
    pub segment: PointId,
    /// True for the mirrored half: the image of `segment`, in the other direction (from the
    /// image of its end point to the image of its start point).
    pub mirrored: bool,
}

/// One internal line of the full piece: a real line, or the mirror image of one.
#[derive(Debug, Clone, PartialEq)]
pub struct FullLine {
    pub line: InternalLineId,
    /// The real line's points (v2 ticket 26: a seam side on the line names them).
    pub points: Vec<PointId>,
    pub mirrored: bool,
    /// Open, mm; an image goes in the same direction as its line.
    pub path: Path,
}

/// One notch of the full piece: a real notch, or the mirror image of one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FullNotch {
    pub notch: NotchId,
    pub mirrored: bool,
    /// The position on the outline and the unit normal into the piece, mm.
    pub at: Point,
    pub inward: Point,
}

/// A dart of the full piece (ticket 47): a real dart (whose points are in order), or the mirror
/// image of one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FullDart {
    pub dart: DartId,
    pub mirrored: bool,
    /// The middle of its opening on the edge line and its apex (its centre line), and the ends of
    /// its legs on the edge, mm.
    pub middle: Point,
    pub apex: Point,
    pub start: Point,
    pub end: Point,
}

/// A pleat of the full piece (ticket 47): a real pleat (whose points are in order), or the mirror
/// image of one.
#[derive(Debug, Clone, PartialEq)]
pub struct FullPleat {
    pub pleat: PleatId,
    pub mirrored: bool,
    /// Its fold and placement lines and its direction marks, as in `PleatShape`, mm.
    pub lines: Vec<PleatLine>,
    pub arrows: Vec<(Point, Point)>,
}

/// The shape of a whole piece: what every consumer of a piece's geometry uses (the canvas, the
/// sizes in the inspector, the hit tests, the mesher, and later the 3D view and the export). For
/// a piece without a fold line it is the stored outline, internal lines and notches; for a folded
/// piece it adds the mirrored half.
#[derive(Debug, Clone, PartialEq)]
pub struct PieceGeometry {
    /// The closed full outline, mm. It turns the same way as the stored outline. A folded piece:
    /// from the end of the fold segment along the real half to its start, then back along the
    /// mirrored half; the fold segment is not in it.
    pub outline: Path,
    /// For each segment of `outline`, in order: where it comes from.
    pub segments: Vec<FullSegment>,
    /// The real internal lines, then their images.
    pub internal_lines: Vec<FullLine>,
    /// The real notches, then their images.
    pub notches: Vec<FullNotch>,
    /// The real darts, then their images (ticket 47).
    pub darts: Vec<FullDart>,
    /// The real pleats, then their images (ticket 47).
    pub pleats: Vec<FullPleat>,
    /// The fold line (the two ends of the fold segment), mm, or `None`.
    pub fold: Option<(Point, Point)>,
}

impl Piece {
    /// The fold segment (by its start point), or `None` if the piece is not folded.
    pub fn fold(&self) -> Option<PointId> {
        self.fold
    }

    /// The outline index of the fold segment.
    pub(crate) fn fold_index(&self) -> Option<usize> {
        self.segment_index(self.fold?)
    }

    /// The start and end points of the fold segment (they are their own images).
    pub fn fold_ends(&self) -> Option<(PointId, PointId)> {
        let index = self.fold_index()?;
        let n = self.outline.len();
        Some((
            self.outline[index].start,
            self.outline[(index + 1) % n].start,
        ))
    }

    /// The fold line: the positions of the two ends of the fold segment, mm.
    pub fn fold_line(&self) -> Option<(Point, Point)> {
        let (a, b) = self.fold_ends()?;
        Some((self.points[&a], self.points[&b]))
    }

    /// The reflection across the fold line, or `None` if the piece is not folded.
    pub fn mirror(&self) -> Option<Mirror> {
        let (a, b) = self.fold_line()?;
        Mirror::through(a, b)
    }

    /// The reflection across the fold line with [`Mirror::side`] positive on the mirrored half
    /// and negative on the drawn half, or `None` if the piece is not folded (ticket 36: the
    /// simulation and the export find the mirrored half with it).
    pub fn image_mirror(&self) -> Option<Mirror> {
        let (a, b) = self.fold_line()?;
        let mirror = Mirror::through(a, b)?;
        // The drawn half is on one side of the line (the rules): its farthest point says which.
        let far = self
            .outline
            .iter()
            .filter_map(|s| self.points.get(&s.start))
            .map(|&p| mirror.side(p))
            .max_by(|x, y| x.abs().total_cmp(&y.abs()))?;
        if far <= 0.0 {
            Some(mirror)
        } else {
            Mirror::through(b, a)
        }
    }

    /// The full outline as a closed path, mm: [`Piece::path`] for a piece without a fold line.
    /// See [`PieceGeometry::outline`].
    pub fn full_path(&self) -> Path {
        self.full_outline()
            .map_or_else(|| self.path(), |(path, _)| path)
    }

    /// The full outline with where each of its segments comes from (see [`PieceGeometry`]).
    pub(super) fn full_outline_segments(&self) -> (Path, Vec<FullSegment>) {
        self.full_outline().unwrap_or_else(|| {
            let segments = self
                .outline
                .iter()
                .map(|s| FullSegment {
                    point: s.start,
                    segment: s.start,
                    mirrored: false,
                })
                .collect();
            (self.path(), segments)
        })
    }

    /// The shape of the whole piece (see [`PieceGeometry`]).
    pub fn geometry(&self) -> PieceGeometry {
        let (outline, segments) = self.full_outline_segments();
        let internal_lines = self
            .line_images()
            .into_iter()
            .map(|(line, path, mirrored)| FullLine {
                line,
                points: self
                    .internal_line(line)
                    .map_or_else(Vec::new, |l| l.points().to_vec()),
                mirrored,
                path,
            })
            .collect();
        let notches = self
            .notch_images()
            .into_iter()
            .map(|(notch, at, inward, mirrored)| FullNotch {
                notch,
                mirrored,
                at,
                inward,
            })
            .collect();
        PieceGeometry {
            outline,
            segments,
            internal_lines,
            notches,
            darts: self.dart_images(),
            pleats: self.pleat_images(),
            fold: self.mirror().and(self.fold_line()),
        }
    }

    /// The full outline of a folded piece and where each segment comes from.
    fn full_outline(&self) -> Option<(Path, Vec<FullSegment>)> {
        let index = self.fold_index()?;
        let mirror = self.mirror()?;
        let n = self.outline.len();
        let end = self.outline[(index + 1) % n].start;
        let mut segments = Vec::with_capacity(2 * (n - 1));
        let mut sources = Vec::with_capacity(2 * (n - 1));
        // The real half: from the end of the fold segment to its start.
        for step in 1..n {
            let i = (index + step) % n;
            segments.push(self.segment_geometry(SegmentAt::Outline(i)).1);
            let start = self.outline[i].start;
            sources.push(FullSegment {
                point: start,
                segment: start,
                mirrored: false,
            });
        }
        // The mirrored half: back from the start of the fold segment to its end, each real
        // segment reversed.
        for step in (1..n).rev() {
            let i = (index + step) % n;
            let (from, segment) = self.segment_geometry(SegmentAt::Outline(i));
            let start = self.outline[i].start;
            let to = if start == end {
                self.points[&end]
            } else {
                mirror.point(from)
            };
            segments.push(match segment {
                Segment::Line { .. } => Segment::Line { to },
                Segment::Cubic { ctrl1, ctrl2, .. } => Segment::Cubic {
                    ctrl1: mirror.point(ctrl2),
                    ctrl2: mirror.point(ctrl1),
                    to,
                },
            });
            sources.push(FullSegment {
                point: self.outline[(i + 1) % n].start,
                segment: start,
                mirrored: true,
            });
        }
        Some((Path::closed(self.points[&end], segments), sources))
    }

    /// Each point of the outline and the internal lines with its position (as
    /// [`Piece::path_points`]), then for a folded piece the image of each one (not of the two
    /// fold ends: they are their own images). The flag is true for an image. Hit tests use it, so
    /// a click on a mirrored point gives its real point.
    pub fn point_images(&self) -> Vec<(PointId, Point, bool)> {
        let mut out: Vec<(PointId, Point, bool)> = self
            .path_points()
            .filter_map(|id| Some((id, self.point(id)?, false)))
            .collect();
        if let (Some(mirror), Some((a, b))) = (self.mirror(), self.fold_ends()) {
            let images: Vec<_> = out
                .iter()
                .filter(|(id, ..)| *id != a && *id != b)
                .map(|&(id, at, _)| (id, mirror.point(at), true))
                .collect();
            out.extend(images);
        }
        out
    }

    /// Each segment of the outline and the internal lines (as [`Piece::all_segments`]: its ID,
    /// start position and geometry), then for a folded piece the image of each one but the fold
    /// segment, in the same direction (a parameter `t` and a fraction of the length are the same
    /// on a segment and its image). The flag is true for an image.
    pub fn segment_images(&self) -> Vec<(PointId, Point, Segment, bool)> {
        let real = self
            .all_segments()
            .map(|(id, from, s)| (id, from, s, false));
        self.with_images(real.collect())
    }

    /// The segments of the full outline (not the fold segment: it is inside the full piece) in the
    /// form of [`Piece::segment_images`]: the real outline segments, then their images.
    pub fn outline_segment_images(&self) -> Vec<(PointId, Point, Segment, bool)> {
        let fold = self.fold_index().and(self.fold);
        let real = self
            .segments()
            .filter(|(id, ..)| Some(*id) != fold)
            .map(|(id, from, s)| (id, from, s, false));
        self.with_images(real.collect())
    }

    fn with_images(
        &self,
        mut segments: Vec<(PointId, Point, Segment, bool)>,
    ) -> Vec<(PointId, Point, Segment, bool)> {
        if let (Some(mirror), Some(fold)) = (self.mirror(), self.fold) {
            let images: Vec<_> = segments
                .iter()
                .filter(|(id, ..)| *id != fold)
                .map(|&(id, from, segment, _)| {
                    let (from, segment) = mirror.segment(from, segment);
                    (id, from, segment, true)
                })
                .collect();
            segments.extend(images);
        }
        segments
    }

    /// Each notch (its ID, position and unit normal into the piece), then for a folded piece the
    /// image of each one. The flag is true for an image.
    pub fn notch_images(&self) -> Vec<(NotchId, Point, Point, bool)> {
        let mut out: Vec<(NotchId, Point, Point, bool)> = self
            .notches
            .iter()
            .filter_map(|notch| {
                let (at, inward) = self.notch_frame(notch)?;
                Some((notch.id(), at, inward, false))
            })
            .collect();
        if let Some(mirror) = self.mirror() {
            let images: Vec<_> = out
                .iter()
                .map(|&(id, at, inward, _)| (id, mirror.point(at), mirror.vector(inward), true))
                .collect();
            out.extend(images);
        }
        out
    }

    /// Each internal line as an open path (mm), then for a folded piece the image of each one
    /// (not of a line on the fold line: it is its own image). The flag is true for an image.
    pub fn line_images(&self) -> Vec<(InternalLineId, Path, bool)> {
        let mut out: Vec<(InternalLineId, Path, bool)> = self
            .internal_lines
            .iter()
            .map(|line| (line.id(), self.line_path(line), false))
            .collect();
        if let Some(mirror) = self.mirror() {
            let images: Vec<_> = out
                .iter()
                .map(|(id, path, _)| (*id, mirror.path(path), path))
                .filter(|(_, image, path)| image != *path)
                .map(|(id, image, _)| (id, image, true))
                .collect();
            out.extend(images);
        }
        out
    }

    /// Each dart whose points are in order, then for a folded piece the image of each one
    /// (ticket 47).
    pub fn dart_images(&self) -> Vec<FullDart> {
        let mut out: Vec<FullDart> = self
            .dart_shapes()
            .map(|(dart, shape)| FullDart {
                dart: dart.id(),
                mirrored: false,
                middle: shape.middle,
                apex: shape.apex,
                start: shape.start,
                end: shape.end,
            })
            .collect();
        if let Some(mirror) = self.mirror() {
            let images: Vec<_> = out
                .iter()
                .map(|dart| FullDart {
                    dart: dart.dart,
                    mirrored: true,
                    middle: mirror.point(dart.middle),
                    apex: mirror.point(dart.apex),
                    start: mirror.point(dart.start),
                    end: mirror.point(dart.end),
                })
                .collect();
            out.extend(images);
        }
        out
    }

    /// Each pleat whose points are in order, then for a folded piece the image of each one
    /// (ticket 47).
    pub fn pleat_images(&self) -> Vec<FullPleat> {
        let mut out: Vec<FullPleat> = self
            .pleat_shapes()
            .map(|(pleat, shape)| FullPleat {
                pleat: pleat.id(),
                mirrored: false,
                lines: shape.lines,
                arrows: shape.arrows,
            })
            .collect();
        if let Some(mirror) = self.mirror() {
            let images: Vec<_> = out
                .iter()
                .map(|pleat| FullPleat {
                    pleat: pleat.pleat,
                    mirrored: true,
                    lines: pleat
                        .lines
                        .iter()
                        .map(|line| PleatLine {
                            from: mirror.point(line.from),
                            to: mirror.point(line.to),
                            ..*line
                        })
                        .collect(),
                    arrows: pleat
                        .arrows
                        .iter()
                        .map(|&(a, b)| (mirror.point(a), mirror.point(b)))
                        .collect(),
                })
                .collect();
            out.extend(images);
        }
        out
    }
}

/// The edits of the fold (the commands are in `crate::fold`).
impl Piece {
    /// Makes the outline segment that starts at `segment` the fold line (the caller found it on
    /// the outline). True if the fold changed. [`Piece::check`] then checks the other rules.
    pub(crate) fn set_fold(&mut self, segment: PointId) -> Result<bool, CommandError> {
        let index = self
            .segment_index(segment)
            .ok_or(CommandError::FoldNotValid)?;
        // Not a leg of a dart or a fold of a pleat either (ticket 47).
        if self.outline[index].curve != Curve::Line || self.run_segments().contains(&segment) {
            return Err(CommandError::FoldNotValid);
        }
        if self.fold == Some(segment) {
            return Ok(false);
        }
        self.fold = Some(segment);
        Ok(true)
    }

    /// The piece has no fold line again. True if it had one.
    pub(crate) fn clear_fold(&mut self) -> bool {
        self.fold.take().is_some()
    }

    /// After an edit: clears the fold if its segment, which went from `before.0` to `before.1`,
    /// is no longer one straight segment between these two points (a curve now, a point added on
    /// it, or one of its points deleted). True if it cleared the fold.
    pub(crate) fn settle_fold(&mut self, before: Option<(PointId, PointId)>) -> bool {
        let Some((start, end)) = before else {
            return false;
        };
        if self.fold != Some(start) {
            return false;
        }
        let n = self.outline.len();
        let valid = self.segment_index(start).is_some_and(|i| {
            self.outline[i].curve == Curve::Line && self.outline[(i + 1) % n].start == end
        });
        if !valid {
            self.fold = None;
        }
        !valid
    }

    /// The rule of a folded piece after an edit: the half is on one side of the fold line.
    pub(crate) fn check_fold(&self) -> Result<(), CommandError> {
        let Some(mirror) = self.mirror() else {
            return Ok(());
        };
        let (mut low, mut high) = (0.0_f64, 0.0_f64);
        self.path().flatten(SIDE_FLATTEN, |p| {
            let side = mirror.side(p);
            low = low.min(side);
            high = high.max(side);
        });
        if low < -SIDE_TOLERANCE && high > SIDE_TOLERANCE {
            return Err(CommandError::AcrossFold);
        }
        Ok(())
    }

    /// Checks the fold of a piece read from a file: a straight outline segment with a length, no
    /// notch on it, and the half on one side of it.
    pub(crate) fn check_loaded_fold(&self) -> Result<(), String> {
        let Some(fold) = self.fold else {
            return Ok(());
        };
        let index = self.segment_index(fold).ok_or_else(|| {
            format!(
                "the fold segment {} is not a segment of the outline",
                fold.0
            )
        })?;
        if self.outline[index].curve != Curve::Line {
            return Err(format!("the fold segment {} is not a line", fold.0));
        }
        if self.run_segments().contains(&fold) {
            return Err(format!(
                "the fold segment {} is in a dart or a pleat",
                fold.0
            ));
        }
        if self.mirror().is_none() {
            return Err(format!("the fold segment {} has no length", fold.0));
        }
        if self.notches.iter().any(|n| n.segment() == fold) {
            return Err(format!("a notch is on the fold segment {}", fold.0));
        }
        self.check_fold()
            .map_err(|error| format!("fold segment {}: {error}", fold.0))
    }

    /// The piece unfolded: a normal piece with the full outline. The real points, segments,
    /// internal lines and notches keep their IDs; the mirrored half gets new points, and copies of
    /// the internal lines and notches with new IDs (from `ids`, in outline order, then the images
    /// of the darts and pleats, then notches, then lines). The name, grainline and mesh edge length stay. A piece without a fold comes
    /// back unchanged. Also the new point of each outline point's image (the two fold ends are
    /// their own images), for the seams on the mirrored half (ticket 36).
    pub(crate) fn unfolded(&self, ids: &mut IdSource) -> (Piece, BTreeMap<PointId, PointId>) {
        let (Some(index), Some(mirror), Some((fold_start, fold_end))) =
            (self.fold_index(), self.mirror(), self.fold_ends())
        else {
            return (self.clone(), BTreeMap::new());
        };
        let n = self.outline.len();
        let mut piece = self.clone();
        piece.keep_steps_on_fold();
        piece.fold = None;
        // The image of each outline point but the fold ends: a new point.
        let mut images: BTreeMap<PointId, PointId> = BTreeMap::new();
        images.insert(fold_start, fold_start);
        images.insert(fold_end, fold_end);
        // The mirrored chain goes from the fold start back to the fold end: the images of the
        // segments before the fold segment, reversed, in place of the fold segment.
        let mut chain = Vec::with_capacity(n - 1);
        for step in 1..n {
            let i = (index + n - step) % n;
            let segment = self.outline[i];
            let end = self.outline[(i + 1) % n].start;
            let start = *images.entry(end).or_insert_with(|| ids.point());
            piece.points.insert(start, mirror.point(self.points[&end]));
            let curve = match segment.curve {
                Curve::Line => Curve::Line,
                // Reversed: the handle of the end point comes first. Offsets mirror as vectors.
                Curve::Cubic { ctrl1, ctrl2 } => Curve::Cubic {
                    ctrl1: mirror.vector(ctrl2),
                    ctrl2: mirror.vector(ctrl1),
                },
            };
            chain.push(OutlineSegment { start, curve });
            piece.copy_step(end, start, &|v| mirror.vector(v));
            piece.mirror_bend(segment.start, start, &|v| mirror.vector(v));
            // The image has the seam allowance of its segment (ticket 07).
            piece.copy_allowance(segment.start, start);
        }
        piece.points.insert(fold_start, self.points[&fold_start]);
        piece.outline.splice(index..=index, chain);
        piece.prune_allowance();
        // The interfaced strips of the half get their images (v2 ticket 27).
        for strip in &self.interfaced_edges {
            if let (Some(&from), Some(&to)) = (images.get(&strip.to), images.get(&strip.from)) {
                piece.set_strip(from, to, Some((strip.width, strip.weight)));
            }
        }
        // The darts and pleats of the half get their images (ticket 47).
        piece.mirror_runs(&images, ids);
        // Each notch on a real segment gets an image on the reversed image of that segment.
        for notch in &self.notches {
            let Some(at) = self
                .segment_index(notch.segment())
                .filter(|&at| at != index)
            else {
                continue;
            };
            let end = self.outline[(at + 1) % n].start;
            piece.notches.push(Notch::new(
                ids.notch(),
                images[&end],
                1.0 - notch.fraction(),
            ));
        }
        // Each internal line gets an image with new points, in the same direction (not a line on
        // the fold line: it is its own image, as in `line_images`).
        for line in &self.internal_lines {
            let path = self.line_path(line);
            if mirror.path(&path) == path {
                continue;
            }
            let id = ids.line();
            let points: Vec<PointId> = line
                .points()
                .iter()
                .map(|real| {
                    let point = ids.point();
                    piece.points.insert(point, mirror.point(self.points[real]));
                    images.insert(*real, point);
                    piece.copy_step(*real, point, &|v| mirror.vector(v));
                    point
                })
                .collect();
            let curves = line
                .curves()
                .iter()
                .map(|curve| match *curve {
                    Curve::Line => Curve::Line,
                    Curve::Cubic { ctrl1, ctrl2 } => Curve::Cubic {
                        ctrl1: mirror.vector(ctrl1),
                        ctrl2: mirror.vector(ctrl2),
                    },
                })
                .collect();
            piece
                .internal_lines
                .push(InternalLine::new(id, points, curves).folding_as(line));
        }
        (piece, images)
    }
}
