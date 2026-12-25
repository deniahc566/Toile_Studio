//! Trims (v2 ticket 17): buttons, zips and topstitch on the edges of pieces.
//!
//! A trim ([`Trim`]) is a part of the garment that the solver does not see: a row of buttons, a
//! zip or rows of topstitch on one or more **places** (an edge of a piece, [`EdgeSpan`]). A zip
//! on an edge that a seam sews is the zip of that seam (a tape on each side). A closed zip is a
//! sewn seam and a buttoned front is sewn where it overlaps, as before: a trim changes nothing
//! in the simulation.
//!
//! Where a trim is on the cloth comes from its place and its values ([`Engine::trim_lines`]):
//! positions in the pattern, mm. The 3D view finds the triangle of the cloth's mesh at each
//! position, so a trim follows the cloth, and survives a new mesh.
//!
//! Lengths along an edge are measured from its **top**: the end that is higher in the pattern
//! (the smaller y), or for a level edge the left end.
//!
//! A template or a detail declares trims (`template/trim.rs`, by a key); a design has them by its
//! recipe (`"trims": { "frontButtons": true }`, else the template's `start`). The trim object
//! keeps the values the user set; when the design makes its pieces again, its places follow the
//! new pieces (`design.rs`). A trim does not detach a design.
//!
//! Commands (one undo step each): [`Command::AddTrim`], [`Command::SetTrim`],
//! [`Command::DeleteTrims`], [`Command::SetDesignTrim`]. After every change,
//! [`Project::tidy_trims`] drops the places that are no edge any more.
//!
//! File (version 18): `"trims": [{ "id", "spec": { "kind": "buttons", "size": 12, "row":
//! { "count": 5 }, "first": 30, "last": 80, "offset": 0 }, "places": [{ "piece", "from", "to" }],
//! "color": "#202020", "key": "frontButtons" }]` (written only when there is one; `color` and
//! `key` only when set), and `"trims"` in a recipe (only when set).

use serde::{Deserialize, Serialize};

use crate::Engine;
use crate::command::Command;
use crate::error::CommandError;
use crate::fabric::color_bytes;
use crate::geometry::Point;
use crate::id::{DesignId, IdSource, PieceId, TrimId};
use crate::piece::Piece;
use crate::project::Project;
use crate::seam::EdgeSpan;

/// The diameter of a button, mm.
pub const BUTTON_SIZE_RANGE: (f64, f64) = (6.0, 40.0);
/// The number of buttons of a row.
pub const BUTTON_COUNT_RANGE: (u32, u32) = (1, 40);
/// The distance between two buttons of a row, mm.
pub const BUTTON_SPACING_RANGE: (f64, f64) = (10.0, 500.0);
/// From an end of the edge to the first or the last button, mm.
pub const BUTTON_MARGIN_RANGE: (f64, f64) = (0.0, 1000.0);
/// From the edge to the buttons, mm (into the piece).
pub const BUTTON_OFFSET_RANGE: (f64, f64) = (0.0, 200.0);
/// The length of a zip, mm. A zip longer than its edge ends at the end of the edge.
pub const ZIP_LENGTH_RANGE: (f64, f64) = (30.0, 1500.0);
/// From the edge to the first row of topstitch, mm.
pub const STITCH_OFFSET_RANGE: (f64, f64) = (1.0, 50.0);
/// The distance between the two rows of a double topstitch, mm.
pub const STITCH_ROW_GAP: f64 = 6.0;
/// How wide a line of thread is, mm, and the length of a stitch and of the gap to the next.
pub const STITCH_WIDTH: f64 = 0.8;
pub const STITCH_DASH: f64 = 3.0;
pub const STITCH_GAP: f64 = 1.0;
/// Half the width of the tape of a zip, mm, and of the dark line of an invisible zip.
pub const ZIP_HALF_WIDTH: f64 = 7.0;
pub const INVISIBLE_ZIP_HALF_WIDTH: f64 = 0.8;
/// The color of a button without a color (ivory).
pub const BUTTON_COLOR: [u8; 3] = [0xec, 0xe6, 0xd8];

/// How far apart the positions of a flattened edge are at most, mm.
const STEP: f64 = 4.0;

/// How the buttons of a row are placed. Wire and file format: `{ "count": 5 }` or
/// `{ "spacing": 80 }`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ButtonRow {
    /// This many, evenly from `first` to `last`.
    Count(u32),
    /// One each this many mm from `first`, as many as fit before `last`.
    Spacing(f64),
}

/// The kind of a trim and its values, mm. Wire and file format: `{ "kind": "zip", … }`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TrimSpec {
    Buttons {
        /// The diameter.
        size: f64,
        row: ButtonRow,
        /// From the top of the edge to the first button, and from its bottom to the last.
        first: f64,
        last: f64,
        /// From the edge into the piece.
        offset: f64,
    },
    Zip {
        /// From the top of the edge.
        length: f64,
        #[serde(default)]
        invisible: bool,
    },
    Topstitch {
        /// From the edge into the piece to the first row.
        offset: f64,
        /// 1 or 2 rows, [`STITCH_ROW_GAP`] apart.
        rows: u8,
    },
}

/// One value of a trim (for an error message).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimValue {
    Size,
    Count,
    Spacing,
    Margin,
    ButtonOffset,
    Length,
    StitchOffset,
    Rows,
}

/// The keys of the names of the values ([`TrimValue::key`]).
pub const VALUE_KEYS: &[&str] = &[
    "trimValue.size",
    "trimValue.count",
    "trimValue.spacing",
    "trimValue.margin",
    "trimValue.buttonOffset",
    "trimValue.length",
    "trimValue.stitchOffset",
    "trimValue.rows",
];

impl TrimValue {
    pub fn key(self) -> &'static str {
        match self {
            Self::Size => "trimValue.size",
            Self::Count => "trimValue.count",
            Self::Spacing => "trimValue.spacing",
            Self::Margin => "trimValue.margin",
            Self::ButtonOffset => "trimValue.buttonOffset",
            Self::Length => "trimValue.length",
            Self::StitchOffset => "trimValue.stitchOffset",
            Self::Rows => "trimValue.rows",
        }
    }

    /// The range and the unit.
    pub fn range(self) -> ([f64; 2], &'static str) {
        let mm = |(a, b): (f64, f64)| ([a, b], " mm");
        match self {
            Self::Size => mm(BUTTON_SIZE_RANGE),
            Self::Count => (
                [
                    f64::from(BUTTON_COUNT_RANGE.0),
                    f64::from(BUTTON_COUNT_RANGE.1),
                ],
                "",
            ),
            Self::Spacing => mm(BUTTON_SPACING_RANGE),
            Self::Margin => mm(BUTTON_MARGIN_RANGE),
            Self::ButtonOffset => mm(BUTTON_OFFSET_RANGE),
            Self::Length => mm(ZIP_LENGTH_RANGE),
            Self::StitchOffset => mm(STITCH_OFFSET_RANGE),
            Self::Rows => ([1.0, 2.0], ""),
        }
    }
}

impl TrimSpec {
    /// "buttons", "zip" or "topstitch".
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Buttons { .. } => "buttons",
            Self::Zip { .. } => "zip",
            Self::Topstitch { .. } => "topstitch",
        }
    }

    /// The values are in their ranges.
    pub fn check(&self) -> Result<(), TrimValue> {
        let within = |v: f64, (min, max): (f64, f64), value: TrimValue| {
            if v.is_finite() && min - 1e-9 <= v && v <= max + 1e-9 {
                Ok(())
            } else {
                Err(value)
            }
        };
        match *self {
            Self::Buttons {
                size,
                row,
                first,
                last,
                offset,
            } => {
                within(size, BUTTON_SIZE_RANGE, TrimValue::Size)?;
                match row {
                    ButtonRow::Count(n) => {
                        if !(BUTTON_COUNT_RANGE.0..=BUTTON_COUNT_RANGE.1).contains(&n) {
                            return Err(TrimValue::Count);
                        }
                    }
                    ButtonRow::Spacing(s) => {
                        within(s, BUTTON_SPACING_RANGE, TrimValue::Spacing)?;
                    }
                }
                within(first, BUTTON_MARGIN_RANGE, TrimValue::Margin)?;
                within(last, BUTTON_MARGIN_RANGE, TrimValue::Margin)?;
                within(offset, BUTTON_OFFSET_RANGE, TrimValue::ButtonOffset)
            }
            Self::Zip { length, .. } => within(length, ZIP_LENGTH_RANGE, TrimValue::Length),
            Self::Topstitch { offset, rows } => {
                within(offset, STITCH_OFFSET_RANGE, TrimValue::StitchOffset)?;
                if (1..=2).contains(&rows) {
                    Ok(())
                } else {
                    Err(TrimValue::Rows)
                }
            }
        }
    }
}

/// A trim of the project. File format: see the module documentation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trim {
    pub id: TrimId,
    pub spec: TrimSpec,
    /// The edges it is on.
    pub places: Vec<EdgeSpan>,
    /// `#rrggbb`, or `None`: the color that goes with the fabric ([`Engine::trim_color`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The key of the template's or the detail's declaration it comes from, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// An edge of a trim as positions on the pattern, from its top: the line of the edge, the unit
/// normal into the piece at each position, and the length from the top to each position (mm).
#[derive(Debug, Clone, PartialEq)]
pub struct TrimLine {
    pub piece: PieceId,
    pub points: Vec<Point>,
    pub inward: Vec<Point>,
    pub at: Vec<f64>,
}

impl TrimLine {
    pub fn length(&self) -> f64 {
        self.at.last().copied().unwrap_or(0.0)
    }

    /// The distance from the top of the place of the line nearest to `p`, mm.
    pub(crate) fn along(&self, p: Point) -> f64 {
        let nearest = (1..self.points.len()).map(|i| {
            let (a, b) = (self.points[i - 1], self.points[i]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy).max(f64::EPSILON))
                .clamp(0.0, 1.0);
            let s = self.at[i - 1] + (self.at[i] - self.at[i - 1]) * t;
            (a.lerp(b, t).distance(p), s)
        });
        nearest
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(0.0, |n| n.1)
    }

    /// At `s` mm from the top (clamped to the line): the position, the unit direction down the
    /// line, and the unit normal into the piece.
    pub fn sample(&self, s: f64) -> (Point, Point, Point) {
        let s = s.clamp(0.0, self.length());
        let i = self
            .at
            .partition_point(|&a| a < s)
            .clamp(1, self.points.len() - 1);
        let (a, b) = (self.points[i - 1], self.points[i]);
        let span = self.at[i] - self.at[i - 1];
        let t = if span > 0.0 {
            (s - self.at[i - 1]) / span
        } else {
            0.0
        };
        let lerp = |a: Point, b: Point| Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        let direction = unit(Point::new(b.x - a.x, b.y - a.y));
        let n = unit(lerp(self.inward[i - 1], self.inward[i]));
        (lerp(a, b), direction, n)
    }

    /// The same line `offset` mm into the piece.
    pub fn offset(&self, offset: f64) -> TrimLine {
        let points: Vec<Point> = self
            .points
            .iter()
            .zip(&self.inward)
            .map(|(p, n)| Point::new(p.x + n.x * offset, p.y + n.y * offset))
            .collect();
        TrimLine {
            piece: self.piece,
            at: lengths(&points),
            points,
            inward: self.inward.clone(),
        }
    }

    /// The positions of the buttons of a row on this line, mm from the top.
    pub fn buttons(&self, row: ButtonRow, first: f64, last: f64) -> Vec<f64> {
        let length = self.length();
        let end = length - last;
        if end < first {
            // No room between the margins: one in the middle.
            return vec![length / 2.0];
        }
        match row {
            ButtonRow::Count(1) => vec![first],
            ButtonRow::Count(n) => {
                let step = (end - first) / f64::from(n - 1);
                (0..n).map(|i| first + step * f64::from(i)).collect()
            }
            ButtonRow::Spacing(spacing) => {
                let n = ((end - first) / spacing + 1e-6).floor() as u32 + 1;
                (0..n.min(BUTTON_COUNT_RANGE.1))
                    .map(|i| first + spacing * f64::from(i))
                    .collect()
            }
        }
    }
}

fn unit(v: Point) -> Point {
    let length = (v.x * v.x + v.y * v.y).sqrt();
    if length > 0.0 {
        Point::new(v.x / length, v.y / length)
    } else {
        Point::new(0.0, 0.0)
    }
}

/// The length from the start of a polyline to each of its points.
fn lengths(points: &[Point]) -> Vec<f64> {
    let mut at = Vec::with_capacity(points.len());
    let mut total = 0.0;
    for (i, p) in points.iter().enumerate() {
        if i > 0 {
            total += p.distance(points[i - 1]);
        }
        at.push(total);
    }
    at
}

/// The line of an edge of a piece, from the edge's `from` point. `None` if it is no edge.
fn span_line(piece: &Piece, span: &EdgeSpan) -> Option<TrimLine> {
    let geometry = piece.edge(span)?;
    let mut points: Vec<Point> = Vec::new();
    for (&(_, from, segment), &length) in geometry.segments.iter().zip(&geometry.lengths) {
        let n = (length / STEP).ceil().max(1.0) as usize;
        let first = usize::from(!points.is_empty());
        for k in first..=n {
            let t = segment.t_at_length(from, length * k as f64 / n as f64);
            points.push(segment.point_at(from, t));
        }
    }
    if points.len() < 2 {
        return None;
    }
    // Into the piece: on the right of the direction of travel for an outline that goes clockwise
    // on the screen (y down).
    let side = if piece.turns_clockwise(span) {
        1.0
    } else {
        -1.0
    };
    let normal = |a: Point, b: Point| {
        let d = unit(Point::new(b.x - a.x, b.y - a.y));
        Point::new(-d.y * side, d.x * side)
    };
    let inward: Vec<Point> = (0..points.len())
        .map(|i| {
            let before = normal(points[i.saturating_sub(1)], points[i.max(1)]);
            let after = normal(
                points[i.min(points.len() - 2)],
                points[(i + 1).min(points.len() - 1)],
            );
            unit(Point::new(before.x + after.x, before.y + after.y))
        })
        .collect();
    Some(TrimLine {
        piece: piece.id(),
        at: lengths(&points),
        points,
        inward,
    })
}

impl TrimLine {
    fn reverse(&mut self) {
        self.points.reverse();
        self.inward.reverse();
        self.at = lengths(&self.points);
    }

    /// True if the line's end is its top (see the module documentation).
    fn starts_at_bottom(&self) -> bool {
        let (a, b) = (self.points[0], self.points[self.points.len() - 1]);
        let level = (a.y - b.y).abs() <= 0.2 * (a.x - b.x).abs();
        if level { b.x < a.x } else { b.y < a.y }
    }
}

/// The line of an edge of a piece, from its top ([`TrimLine`]). `None` if it is no edge.
pub fn edge_line(piece: &Piece, span: &EdgeSpan) -> Option<TrimLine> {
    let mut line = span_line(piece, span)?;
    if line.starts_at_bottom() {
        line.reverse();
    }
    Some(line)
}

/// True if the edge is the fold line of its piece.
fn is_fold(piece: &Piece, span: &EdgeSpan) -> bool {
    piece.fold() == Some(span.from)
        && piece
            .span_segments(span.from, span.to)
            .is_some_and(|segments| segments.len() == 1)
}

impl Engine {
    /// The trims of the open project, in the order they were made (v2 ticket 17).
    pub fn trims(&self) -> &[Trim] {
        self.project.as_ref().map_or(&[], |p| p.trims.as_slice())
    }

    /// The edges of a trim as lines on the pattern, from their tops.
    pub fn trim_lines(&self, trim: &Trim) -> Vec<TrimLine> {
        self.project
            .as_ref()
            .map_or_else(Vec::new, |p| p.trim_lines(trim))
    }

    /// The two sides of each place of a zip: the edge, and the edge that a seam sews to it (or,
    /// for the fold line, the other half of the piece; else none). The two lines of a place run
    /// together from the top of the edge.
    pub fn zip_sides(&self, trim: &Trim) -> Vec<(TrimLine, Option<TrimLine>)> {
        let Some(project) = self.project.as_ref() else {
            return Vec::new();
        };
        let seams = project.sewn_seams();
        trim.places
            .iter()
            .filter_map(|place| {
                let piece = project.piece(place.piece)?;
                let mut line = span_line(piece, place)?;
                let turn = line.starts_at_bottom();
                if turn {
                    line.reverse();
                }
                let partner = seams
                    .iter()
                    .filter(|s| !s.is_run())
                    .find_map(|s| {
                        let other = if s.a == *place {
                            s.b
                        } else if s.b == *place {
                            s.a
                        } else {
                            return None;
                        };
                        let mut other_line = span_line(project.piece(other.piece)?, &other)?;
                        // `a.from` is sewn to `b.from` or to `b.to`.
                        if (s.b_start() != s.b.from) != turn {
                            other_line.reverse();
                        }
                        Some(other_line)
                    })
                    .or_else(|| {
                        is_fold(piece, place).then(|| {
                            let mut other = line.clone();
                            for n in &mut other.inward {
                                *n = Point::new(-n.x, -n.y);
                            }
                            other
                        })
                    });
                Some((line, partner))
            })
            .collect()
    }

    /// The color of a trim: the one set, else ivory for buttons, and for a zip or topstitch a
    /// shade of its fabric's color that shows (darker on a light fabric, lighter on a dark one).
    pub fn trim_color(&self, trim: &Trim) -> [u8; 3] {
        self.project
            .as_ref()
            .map_or(BUTTON_COLOR, |p| p.trim_color(trim))
    }

    /// The trims of a design (or of the whole project), for the tech pack: each with its kind,
    /// size, count and color.
    pub fn trim_list(&self, design: Option<DesignId>) -> Vec<TrimItem> {
        let Some(project) = self.project.as_ref() else {
            return Vec::new();
        };
        let pieces = design.and_then(|id| {
            project
                .designs
                .iter()
                .find(|d| d.id == id)
                .map(|d| d.pieces.iter().map(|p| p.piece).collect::<Vec<_>>())
        });
        if design.is_some() && pieces.is_none() {
            return Vec::new();
        }
        project
            .trims
            .iter()
            .filter(|trim| {
                pieces
                    .as_ref()
                    .is_none_or(|p| trim.places.iter().any(|place| p.contains(&place.piece)))
            })
            .map(|trim| {
                let (size, count, length) = project.trim_measures(trim);
                TrimItem {
                    id: trim.id,
                    spec: trim.spec,
                    size,
                    count,
                    length,
                    color: hex(project.trim_color(trim)),
                    pieces: trim_pieces(trim),
                    key: trim.key.clone(),
                }
            })
            .collect()
    }
}

/// One trim in the list for the tech pack. Wire format (camelCase).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrimItem {
    pub id: TrimId,
    pub spec: TrimSpec,
    /// Buttons: the diameter; zip: its length on the garment; topstitch: the offset. mm.
    pub size: f64,
    /// Buttons: how many; zip: how many; topstitch: rows.
    pub count: u32,
    /// Buttons: 0; zip: the length of its tape; topstitch: the length of its thread lines. mm.
    pub length: f64,
    /// `#rrggbb`.
    pub color: String,
    /// The pieces it is on, in the order of its places.
    pub pieces: Vec<PieceId>,
    pub key: Option<String>,
}

/// One trim as the toolbar shows it. Wire format (camelCase).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrimSnapshot {
    pub id: TrimId,
    pub spec: TrimSpec,
    /// The color the user set, or `None`.
    pub color: Option<String>,
    /// The color it shows (`#rrggbb`).
    pub shown_color: String,
    pub key: Option<String>,
    pub pieces: Vec<PieceId>,
    /// Buttons: how many; zip: how many; topstitch: rows.
    pub count: u32,
}

fn trim_pieces(trim: &Trim) -> Vec<PieceId> {
    let mut out = Vec::new();
    for place in &trim.places {
        if !out.contains(&place.piece) {
            out.push(place.piece);
        }
    }
    out
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// A shade of `color` that shows on it: darker on a light color, lighter on a dark one.
fn shade(color: [u8; 3], by: f64) -> [u8; 3] {
    let light =
        0.2126 * f64::from(color[0]) + 0.7152 * f64::from(color[1]) + 0.0722 * f64::from(color[2]);
    let to = if light > 110.0 { 0.0 } else { 255.0 };
    color.map(|c| (f64::from(c) + (to - f64::from(c)) * by).round() as u8)
}

impl Project {
    pub(crate) fn trim_lines(&self, trim: &Trim) -> Vec<TrimLine> {
        trim.places
            .iter()
            .filter_map(|place| edge_line(self.piece(place.piece)?, place))
            .collect()
    }

    pub(crate) fn trim_color(&self, trim: &Trim) -> [u8; 3] {
        if let Some(color) = trim.color.as_deref().and_then(color_bytes) {
            return color;
        }
        if let TrimSpec::Buttons { .. } = trim.spec {
            return BUTTON_COLOR;
        }
        let piece = trim.places.first().and_then(|p| self.piece(p.piece));
        let fabric = self.fabric_bytes(piece);
        match trim.spec {
            TrimSpec::Zip { .. } => shade(fabric, 0.18),
            _ => shade(fabric, 0.4),
        }
    }

    /// The color of a thread on a piece that no trim gives (v2 ticket 18): as a topstitch's.
    pub(crate) fn thread_color(&self, piece: &Piece) -> [u8; 3] {
        shade(self.fabric_bytes(Some(piece)), 0.4)
    }

    fn fabric_bytes(&self, piece: Option<&Piece>) -> [u8; 3] {
        let fabric = piece.and_then(|piece| {
            let (_, color) = crate::fabric::piece_fabric(&self.fabrics, piece.fabric());
            color.and_then(color_bytes).or_else(|| {
                crate::fabric::preset(crate::DEFAULT_PRESET).and_then(|p| color_bytes(p.color))
            })
        });
        fabric.unwrap_or(BUTTON_COLOR)
    }

    /// (size, count, length) of a trim: see [`TrimItem`].
    fn trim_measures(&self, trim: &Trim) -> (f64, u32, f64) {
        let lines = self.trim_lines(trim);
        match trim.spec {
            TrimSpec::Buttons {
                size,
                row,
                first,
                last,
                ..
            } => {
                let count = lines
                    .iter()
                    .map(|l| l.buttons(row, first, last).len() as u32)
                    .sum();
                (size, count, 0.0)
            }
            TrimSpec::Zip { length, .. } => {
                let longest = lines
                    .iter()
                    .map(|l| l.length().min(length))
                    .fold(0.0, f64::max);
                let total = lines.iter().map(|l| l.length().min(length)).sum();
                (longest, lines.len() as u32, total)
            }
            TrimSpec::Topstitch { offset, rows } => {
                let total = (0..rows)
                    .flat_map(|r| {
                        let at = offset + f64::from(r) * STITCH_ROW_GAP;
                        lines.iter().map(move |l| l.offset(at).length())
                    })
                    .sum();
                (offset, u32::from(rows), total)
            }
        }
    }

    pub(crate) fn trim_snapshots(&self) -> Vec<TrimSnapshot> {
        self.trims
            .iter()
            .map(|trim| TrimSnapshot {
                id: trim.id,
                spec: trim.spec,
                color: trim.color.clone(),
                shown_color: hex(self.trim_color(trim)),
                key: trim.key.clone(),
                pieces: trim_pieces(trim),
                count: self.trim_measures(trim).1,
            })
            .collect()
    }

    fn is_edge(&self, span: &EdgeSpan) -> bool {
        self.piece(span.piece)
            .is_some_and(|piece| piece.edge(span).is_some())
    }

    fn trim_index(&self, id: TrimId) -> Result<usize, CommandError> {
        self.trims
            .iter()
            .position(|t| t.id == id)
            .ok_or(CommandError::TrimNotFound(id))
    }

    /// The commands of trims. Returns the label of the undo step, or `None` if nothing changed.
    pub(crate) fn apply_trim(
        &mut self,
        command: Command,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::AddTrim {
                places,
                spec,
                color,
            } => {
                spec.check().map_err(CommandError::TrimValueNotValid)?;
                let color = check_color(color)?;
                if places.is_empty() || places.iter().any(|p| !self.is_edge(p)) {
                    return Err(CommandError::SpanNotValid);
                }
                self.trims.push(Trim {
                    id: ids.trim(),
                    spec,
                    places,
                    color,
                    key: None,
                });
                Ok(Some("undo.addTrim"))
            }
            Command::SetTrim { trim, spec, color } => {
                let index = self.trim_index(trim)?;
                spec.check().map_err(CommandError::TrimValueNotValid)?;
                let color = check_color(color)?;
                let current = &mut self.trims[index];
                if current.spec.kind() != spec.kind() {
                    return Err(CommandError::TrimNotFound(trim));
                }
                if current.spec == spec && current.color == color {
                    return Ok(None);
                }
                current.spec = spec;
                current.color = color;
                Ok(Some("undo.changeTrim"))
            }
            Command::DeleteTrims { trims } => {
                for &id in &trims {
                    let index = self.trim_index(id)?;
                    // A declared trim of a live design stays off when the design makes its
                    // pieces again.
                    let trim = self.trims.remove(index);
                    if let Some(key) = trim.key {
                        let piece = trim.places.first().map(|p| p.piece);
                        for design in self.designs.iter_mut().filter(|d| d.is_live()) {
                            if design.pieces.iter().any(|p| Some(p.piece) == piece)
                                && let Some(recipe) = &mut design.recipe
                            {
                                recipe.trims.insert(key.clone(), false);
                            }
                        }
                    }
                }
                Ok((!trims.is_empty()).then_some("undo.removeTrim"))
            }
            other => unreachable!("not a trim command: {other:?}"),
        }
    }

    /// After every change: the places that are no edge of a piece go, and a trim without places.
    pub(crate) fn tidy_trims(&mut self) {
        if self.trims.is_empty() {
            return;
        }
        let pieces = &self.pieces;
        for trim in &mut self.trims {
            trim.places.retain(|place| {
                pieces
                    .iter()
                    .find(|p| p.id() == place.piece)
                    .is_some_and(|p| p.edge(place).is_some())
            });
        }
        self.trims.retain(|t| !t.places.is_empty());
    }

    /// Checks the trims of a project file. Returns their IDs.
    pub(crate) fn check_trims(&self) -> Result<Vec<u64>, String> {
        for trim in &self.trims {
            let id = trim.id.0;
            trim.spec
                .check()
                .map_err(|v| format!("trim {id}: {} is out of range", v.key()))?;
            if trim.places.is_empty() || trim.places.iter().any(|p| !self.is_edge(p)) {
                return Err(format!("trim {id}: a place is not an edge"));
            }
            if let Some(color) = &trim.color
                && color_bytes(color).is_none()
            {
                return Err(format!("trim {id}: \"{color}\" is not a color"));
            }
        }
        Ok(self.trims.iter().map(|t| t.id.0).collect())
    }
}

/// A color of a command as `#rrggbb` in lower case.
fn check_color(color: Option<String>) -> Result<Option<String>, CommandError> {
    color
        .map(|c| color_bytes(&c).map(hex).ok_or(CommandError::ColorNotValid))
        .transpose()
}

#[cfg(test)]
mod tests;
