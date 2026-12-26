//! The pattern for printing (v2 ticket 09): the pieces of the project as flat outlines, cutting
//! lines and marks, in mm, for the PDF that the app makes (`app/src/pattern-pdf/`).
//!
//! [`Engine::pattern`] reads the project and changes nothing (no command, no undo step, no ID
//! given to the project). Each live design (its pieces still equal what its template makes) is
//! drafted from its recipe: for the size it has now, or, to grade it, for each size of a size
//! chart ("the template at each size's measurements"). The pieces are throwaway: the project, its
//! mannequin and its design do not change. A piece that is not in a live design (a detached design,
//! a piece drawn by hand) is taken as it is, once.
//!
//! Template pieces that come in a pair (a left and a right sleeve) are one entry with `cut: 2` and
//! the drawing of the first of the pair. A piece on a fold is the half that is stored, with its
//! fold line and `on_fold`; its cutting line is the cutting line of the whole piece cut at the
//! fold (the fold is not an edge, so it has no seam allowance).
//!
//! The sizes of one piece of a design share an anchor at (0, 0), so the outlines nest: the fold
//! line (or the middle of the grainline) and the top of the piece (`anchor_at_origin`). A piece
//! that is not in a design has the coordinates of the project.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::Engine;
use crate::allowance::EXPORT_TOLERANCE;
use crate::design::{DesignSize, Recipe};
use crate::error::CommandError;
use crate::geometry::Point;
use crate::id::IdSource;
use crate::message::Message;
use crate::offset::AllowanceError;
use crate::piece::{Mirror, Piece};
use crate::seam::EdgeSpan;
use crate::template::Drafted;
use crate::template::DraftedPiece;
use crate::trim::{TrimSpec, edge_line};

/// How far a flattened outline may be from the true curve, mm. As the cutting line's.
const OUTLINE_TOLERANCE: f64 = EXPORT_TOLERANCE;
/// A notch on an edge without a seam allowance is a tick this long into the piece, mm.
const NOTCH_LENGTH: f64 = 5.0;

/// The keys of the messages of the pattern ([`PatternError::message`]).
pub(crate) const PATTERN_KEYS: &[&str] = &["pattern.outlineCrosses", "pattern.failed"];

/// What `Engine::pattern` makes: the pieces to print.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pattern {
    /// The sizes drawn, as asked, from small to large; empty when each piece is drawn at the size
    /// that it has now.
    pub sizes: Vec<String>,
    pub pieces: Vec<PatternPiece>,
}

/// A piece to cut, with its drawing at each size.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternPiece {
    /// The template piece's key (`"sleeve"`) for a piece of a design; null for another piece.
    pub key: Option<String>,
    /// The piece's name (the first of a pair).
    pub name: String,
    /// The names of all the copies that make `cut` (one name for a single piece; a left and a
    /// right sleeve have two).
    pub names: Vec<String>,
    /// How many to cut: 2 for a pair.
    pub cut: u32,
    /// The pair is a piece and its mirror image (the second one is turned over).
    pub mirrored: bool,
    /// Cut on the fold of the fabric: the drawing is half of the piece.
    pub on_fold: bool,
    /// One drawing for each size (at least one); the sizes grow outward, in the order asked.
    pub variants: Vec<PatternVariant>,
    /// The interfacing of the whole piece and of strips along its edges (v2 ticket 27); the
    /// strips' inner sides are among the drawings' `lines`.
    pub interfacing: Option<crate::interfacing::Weight>,
    pub strips: Vec<PatternStrip>,
}

/// An interfaced strip of a piece: its width (mm) and weight.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PatternStrip {
    pub width: f64,
    pub weight: crate::interfacing::Weight,
}

/// The strips of a piece, for its labels.
pub(crate) fn strips_of(piece: &Piece) -> Vec<PatternStrip> {
    piece
        .interfaced_edges()
        .map(|s| PatternStrip {
            width: s.width,
            weight: s.weight,
        })
        .collect()
}

/// The drawing of a piece at one size. Lists of points are `[x0, y0, x1, y1, …]`, mm, x to the
/// right and y down, as the pattern canvas.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternVariant {
    /// The size of the chart, or null (the piece as it is, or a design drafted for a body).
    pub size: Option<String>,
    /// The stitching line: the outline (the half of a piece on a fold, closed by its fold).
    pub stitch: Vec<f64>,
    /// The cutting line (the outline with its seam allowance); null with no allowance.
    pub cutting: Option<Vec<f64>>,
    /// The fold line `[x0, y0, x1, y1]` of a piece on a fold.
    pub fold: Option<[f64; 4]>,
    /// The notches: `[x, y, nx, ny, length]`: the place on the stitching line, the unit normal into
    /// the piece, and how far the tick goes out of it (to the cutting line).
    pub notches: Vec<[f64; 5]>,
    /// The grainline `[x0, y0, x1, y1]`.
    pub grain: [f64; 4],
    /// The lines inside the piece (internal lines with no fold angle, the fold lines of pleats).
    pub lines: Vec<Vec<f64>>,
    /// The internal lines with a fold angle (v2 ticket 23).
    pub folds: Vec<PatternFold>,
    /// The elastics of its edges and lines (v2 ticket 37).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub elastics: Vec<PatternElastic>,
    /// The places of the buttons (and of their buttonholes on the other side of the opening):
    /// `[x, y, diameter]`, of the buttons that the design has on (v2 ticket 07).
    pub buttons: Vec<[f64; 3]>,
}

/// An internal line that the cloth is folded on.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PatternFold {
    /// The line, `[x0, y0, x1, y1, …]`.
    pub points: Vec<f64>,
    /// Degrees from -180 to 180, positive toward the right side; not 0.
    pub angle: f64,
}

/// An edge or a line of the drawn piece with an elastic (v2 ticket 37).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PatternElastic {
    /// The edge or line, `[x0, y0, x1, y1, …]`.
    pub points: Vec<f64>,
    /// The elastic's length as a share of the edge's.
    pub ratio: f64,
    /// The elastic to cut for it on one cut piece, mm: both halves of a piece on a fold.
    pub length: f64,
}

/// Why there is no pattern.
#[derive(Debug, Clone, PartialEq)]
pub enum PatternError {
    /// No project is open, or a size that the chart does not have.
    Command(CommandError),
    /// A piece has no cutting line.
    Cutting {
        piece: String,
        error: AllowanceError,
    },
    /// A design could not be drafted at this size.
    Failed { piece: String },
}

impl PatternError {
    /// The message for the user (the app has its text in both languages).
    pub fn message(&self) -> Message {
        match self {
            Self::Command(error) => error.message(),
            Self::Cutting { piece, error } => match error {
                AllowanceError::OutlineCrosses => {
                    Message::new("pattern.outlineCrosses").text("piece", piece.clone())
                }
                AllowanceError::Failed => {
                    Message::new("pattern.failed").text("piece", piece.clone())
                }
            },
            Self::Failed { piece } => Message::new("pattern.failed").text("piece", piece.clone()),
        }
    }
}

impl Engine {
    /// The pattern of the open project for printing. `sizes`: the sizes of a size chart to draw
    /// each live design at (`["S", "M", "L", "XL"]`); `None`: the size it has now. Pieces that
    /// are not in a live design come once, as they are. Nothing in the project changes.
    pub fn pattern(&self, sizes: Option<&[String]>) -> Result<Pattern, PatternError> {
        let project = self
            .project
            .as_ref()
            .ok_or(PatternError::Command(CommandError::NoProject))?;
        let mut pieces: Vec<PatternPiece> = Vec::new();
        let mut in_design = BTreeSet::new();
        let mut ids = IdSource::default();
        for design in &project.designs {
            if !design.pieces.iter().any(|p| project.is_shown(p.piece)) {
                continue;
            }
            let Some(recipe) = design.recipe.as_ref().filter(|_| design.is_live()) else {
                continue;
            };
            in_design.extend(design.pieces.iter().map(|p| p.piece));
            // The design at each size asked, or at its own size.
            let mut at_sizes: Vec<(Option<String>, DesignSize)> = Vec::new();
            match sizes {
                None => at_sizes.push((
                    match &recipe.size {
                        DesignSize::Chart { size, .. } => Some(size.clone()),
                        DesignSize::Body { .. } => None,
                    },
                    recipe.size.clone(),
                )),
                Some(sizes) => {
                    let chart = match &recipe.size {
                        DesignSize::Chart { chart, .. } => chart.clone(),
                        // A person's own measurements: the chart of the body's kind.
                        DesignSize::Body { measurements } => {
                            crate::body::chart_of(measurements.kind).id.clone()
                        }
                    };
                    for size in sizes {
                        at_sizes.push((
                            Some(size.clone()),
                            DesignSize::Chart {
                                chart: chart.clone(),
                                size: size.clone(),
                            },
                        ));
                    }
                }
            }
            let mut groups: Vec<PatternPiece> = Vec::new();
            for (label, size) in &at_sizes {
                // The interfacing is the project's pieces': the user may have changed it.
                let own = |key: &str| {
                    (design.pieces.iter())
                        .find(|p| p.key.as_deref() == Some(key))
                        .and_then(|p| project.piece(p.piece))
                };
                for (index, group) in draft(recipe, size, &mut ids, &own)?.into_iter().enumerate() {
                    let mut variant = group.variant;
                    variant.size = label.clone();
                    match groups.get_mut(index) {
                        Some(piece) => piece.variants.push(variant),
                        None => {
                            // The names as the project has them (the user may have renamed one).
                            let names: Vec<String> = group
                                .copies
                                .iter()
                                .map(|key| {
                                    design
                                        .pieces
                                        .iter()
                                        .find(|p| p.key.as_deref() == Some(key.as_str()))
                                        .and_then(|p| project.piece(p.piece))
                                        .map_or(key.clone(), |p| p.name().to_owned())
                                })
                                .collect();
                            groups.push(PatternPiece {
                                key: Some(group.template_piece),
                                name: names[0].clone(),
                                names,
                                cut: group.cut,
                                mirrored: group.mirrored,
                                on_fold: group.on_fold,
                                variants: vec![variant],
                                interfacing: group.interfacing,
                                strips: group.strips,
                            });
                        }
                    }
                }
            }
            pieces.extend(groups);
        }
        // The pieces that are not in a live design: in the sizes of their garment's table (v2
        // ticket 33), else as they are.
        for piece in project
            .pieces
            .iter()
            .filter(|p| !in_design.contains(&p.id()) && project.is_shown(p.id()))
        {
            let of = |piece: &Piece, size| {
                variant_of(piece, size).map_err(|error| PatternError::Cutting {
                    piece: piece.name().to_owned(),
                    error,
                })
            };
            let variants = match project.grading_of(piece.id()) {
                None => vec![of(piece, None)?],
                Some(table) => {
                    let at = |name: &String| table.sizes.iter().position(|s| s == name);
                    let asked: Vec<usize> = match sizes {
                        Some(sizes) => sizes.iter().filter_map(at).collect(),
                        None => Vec::new(),
                    };
                    let asked = match asked.is_empty() {
                        true => vec![table.shown],
                        false => asked,
                    };
                    let mut variants = Vec::with_capacity(asked.len());
                    for size in asked {
                        variants.push(of(&piece.sized(size), Some(table.sizes[size].clone()))?);
                    }
                    variants
                }
            };
            pieces.push(PatternPiece {
                key: None,
                name: piece.name().to_owned(),
                names: vec![piece.name().to_owned()],
                cut: 1,
                mirrored: false,
                on_fold: piece.fold().is_some(),
                variants,
                interfacing: piece.interfacing(),
                strips: strips_of(piece),
            });
        }
        Ok(Pattern {
            sizes: sizes.map(<[String]>::to_vec).unwrap_or_default(),
            pieces,
        })
    }
}

/// One template piece drafted for one size: a pair of copies is one group.
struct Group {
    template_piece: String,
    /// The keys of its copies (the design's pieces have them).
    copies: Vec<String>,
    cut: u32,
    mirrored: bool,
    on_fold: bool,
    variant: PatternVariant,
    interfacing: Option<crate::interfacing::Weight>,
    strips: Vec<PatternStrip>,
}

/// The pieces of a design's template for a size, as throwaway pieces.
fn draft<'a>(
    recipe: &Recipe,
    size: &DesignSize,
    ids: &mut IdSource,
    own: &dyn Fn(&str) -> Option<&'a Piece>,
) -> Result<Vec<Group>, PatternError> {
    let measurements = size.measurements().map_err(PatternError::Command)?;
    let drafted =
        crate::design::draft_recipe(recipe, &measurements).map_err(PatternError::Command)?;
    let mut of_copy = |dp: &DraftedPiece| -> Result<Piece, PatternError> {
        let (mut piece, _) =
            Piece::drafted(ids.piece(), dp.key.clone(), dp, ids).map_err(PatternError::Command)?;
        if let Some(own) = own(&dp.key) {
            piece.keep_interfacing(own);
        }
        Ok(piece)
    };
    // Each template piece once, with the interfacing of all its copies: the drawing is one for
    // the pair.
    let mut firsts: Vec<(usize, Piece, Vec<String>, u32, bool)> = Vec::new();
    for (index, dp) in drafted.pieces.iter().enumerate() {
        let mut piece = of_copy(dp)?;
        let same = firsts
            .iter_mut()
            .find(|(first, ..)| drafted.pieces[*first].piece == dp.piece);
        let Some((first, group, copies, cut, mirrored)) = same else {
            firsts.push((index, piece, vec![dp.key.clone()], dp.cut, false));
            continue;
        };
        let first = &drafted.pieces[*first];
        *cut += dp.cut;
        *mirrored |= dp.mirror;
        copies.push(dp.key.clone());
        let turned = dp.mirror != first.mirror;
        let to = |id| {
            let name = &dp.points.get(piece.segment_index(id)?)?.0;
            let at = first.points.iter().position(|(n, _)| n == name)?;
            group.outline().get(at).map(|s| s.start)
        };
        let mut theirs = group.clone();
        theirs.take_interfacing(&piece, to, turned);
        std::mem::swap(&mut piece, &mut theirs);
        group.add_interfacing(&piece);
    }
    let mut out: Vec<Group> = Vec::new();
    for (index, piece, copies, cut, mirrored) in firsts {
        let dp = &drafted.pieces[index];
        let mut variant = variant_of(&piece, None).map_err(|error| PatternError::Cutting {
            piece: dp.key.clone(),
            error,
        })?;
        variant.buttons = buttons_of(recipe, &drafted, index, &piece);
        variant.anchor_at_origin();
        out.push(Group {
            template_piece: dp.piece.clone(),
            copies,
            cut,
            mirrored,
            on_fold: piece.fold().is_some(),
            variant,
            interfacing: piece.interfacing(),
            strips: strips_of(&piece),
        });
    }
    Ok(out)
}

/// The button places on the drafted piece `index`, for the buttons that the design has on. The
/// half of a piece on a fold that is drawn has them, also for a button on the other half.
fn buttons_of(recipe: &Recipe, drafted: &Drafted, index: usize, piece: &Piece) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = Vec::new();
    for trim in &drafted.trims {
        let TrimSpec::Buttons {
            size,
            row,
            first,
            last,
            offset,
        } = trim.spec
        else {
            continue;
        };
        if !recipe.trims.get(&trim.key).copied().unwrap_or(trim.start) {
            continue;
        }
        for place in trim.places.iter().filter(|p| p.piece == index) {
            let outline = piece.outline();
            let (Some(from), Some(to)) = (outline.get(place.from), outline.get(place.to)) else {
                continue;
            };
            let span = EdgeSpan {
                piece: piece.id(),
                from: from.start,
                to: to.start,
                mirrored: false,
            };
            let Some(line) = edge_line(piece, &span) else {
                continue;
            };
            let at = line.offset(offset);
            // The distances are along the edge: the same fraction of the offset line.
            let scale = at.length() / line.length().max(f64::EPSILON);
            for s in line.buttons(row, first, last) {
                let (p, ..) = at.sample(s * scale);
                out.push([p.x, p.y, size]);
            }
        }
    }
    out
}

/// The drawing of one piece.
fn variant_of(piece: &Piece, size: Option<String>) -> Result<PatternVariant, AllowanceError> {
    let flat = |path: &crate::geometry::Path, tolerance: f64| -> Vec<f64> {
        let mut out = Vec::new();
        path.flatten(tolerance, |p| {
            out.push(p.x);
            out.push(p.y);
        });
        out
    };
    let stitch = flat(&piece.path(), OUTLINE_TOLERANCE);
    let mirror = piece.mirror();
    let cutting = if piece.has_allowance() {
        let line = piece.cutting_line(EXPORT_TOLERANCE)?;
        let line = match (mirror, piece.fold().is_some()) {
            (Some(mirror), true) => cut_at_fold(&line, mirror, real_side(piece, mirror)),
            _ => line,
        };
        Some(line.iter().flat_map(|p| [p.x, p.y]).collect())
    } else {
        None
    };
    let notches = piece
        .notch_images()
        .into_iter()
        .filter(|&(.., image)| !image)
        .map(|(id, at, inward, _)| {
            let width = piece
                .notch(id)
                .map_or(0.0, |n| piece.segment_allowance(n.segment()));
            // Out of the piece to the cutting line; with no allowance, a tick into the piece.
            let length = if width > 0.0 { width } else { -NOTCH_LENGTH };
            [at.x, at.y, inward.x, inward.y, length]
        })
        .collect();
    let grain = {
        let placement = piece.grainline_placement();
        let direction = piece.grain_direction();
        let half = placement.length / 2.0;
        [
            placement.center.x - direction.x * half,
            placement.center.y - direction.y * half,
            placement.center.x + direction.x * half,
            placement.center.y + direction.y * half,
        ]
    };
    let mut lines = Vec::new();
    let mut folds = Vec::new();
    for (id, path, image) in piece.line_images() {
        if image {
            continue;
        }
        let points = flat(&path, OUTLINE_TOLERANCE);
        match piece.fold_angle(id) {
            angle if angle != 0.0 => folds.push(PatternFold { points, angle }),
            _ => lines.push(points),
        }
    }
    lines.extend(
        piece
            .pleat_images()
            .into_iter()
            .filter(|pleat| !pleat.mirrored)
            .flat_map(|pleat| pleat.lines)
            .map(|line| vec![line.from.x, line.from.y, line.to.x, line.to.y]),
    );
    lines.extend(
        (piece.strip_inner_lines(OUTLINE_TOLERANCE).iter())
            .map(|line| line.iter().flat_map(|p| [p.x, p.y]).collect()),
    );
    Ok(PatternVariant {
        size,
        stitch,
        cutting,
        fold: piece
            .fold_line()
            .filter(|_| mirror.is_some())
            .map(|(a, b)| [a.x, a.y, b.x, b.y]),
        notches,
        grain,
        lines,
        folds,
        elastics: piece
            .elastic_runs()
            .into_iter()
            .map(|run| PatternElastic {
                points: run.drawn.iter().flat_map(|p| [p.x, p.y]).collect(),
                ratio: run.ratio,
                length: run.length * run.ratio,
            })
            .collect(),
        buttons: Vec::new(),
    })
}

impl PatternVariant {
    /// Moves the drawing so that its anchor is at (0, 0): the fold line, or else the middle of the
    /// grainline, for x; the top of the stitching line for y. The template lays its pieces out
    /// side by side with a gap that depends on the size, so the sizes of one piece only nest once
    /// they are put on the same anchor (the pieces grow outward from the fold, or the middle of
    /// the grain, and from the top line).
    fn anchor_at_origin(&mut self) {
        let x = self
            .fold
            .map_or((self.grain[0] + self.grain[2]) / 2.0, |fold| fold[0]);
        let y = self
            .stitch
            .iter()
            .skip(1)
            .step_by(2)
            .fold(f64::INFINITY, |low, &y| low.min(y));
        self.translate(-x, -y);
    }

    fn translate(&mut self, dx: f64, dy: f64) {
        let shift = |points: &mut [f64]| {
            for pair in points.chunks_exact_mut(2) {
                pair[0] += dx;
                pair[1] += dy;
            }
        };
        shift(&mut self.stitch);
        if let Some(cutting) = &mut self.cutting {
            shift(cutting);
        }
        if let Some(fold) = &mut self.fold {
            shift(fold);
        }
        shift(&mut self.grain);
        for notch in &mut self.notches {
            notch[0] += dx;
            notch[1] += dy;
        }
        for button in &mut self.buttons {
            button[0] += dx;
            button[1] += dy;
        }
        for line in &mut self.lines {
            shift(line);
        }
        for fold in &mut self.folds {
            shift(&mut fold.points);
        }
        for elastic in &mut self.elastics {
            shift(&mut elastic.points);
        }
    }
}

/// +1 or -1: the sign of `Mirror::side` on the stored half of a folded piece.
fn real_side(piece: &Piece, mirror: Mirror) -> f64 {
    let sum: f64 = piece
        .path()
        .segments_from()
        .map(|(from, _)| mirror.side(from))
        .sum();
    if sum >= 0.0 { 1.0 } else { -1.0 }
}

/// The part of a closed polyline on the real side of the fold line, closed along the line
/// (Sutherland-Hodgman against one half-plane).
fn cut_at_fold(line: &[Point], mirror: Mirror, sign: f64) -> Vec<Point> {
    let side = |p: Point| sign * mirror.side(p);
    let mut out: Vec<Point> = Vec::with_capacity(line.len() / 2 + 2);
    let n = line.len();
    for i in 0..n {
        let (a, b) = (line[i], line[(i + 1) % n]);
        let (sa, sb) = (side(a), side(b));
        if sa >= 0.0 {
            out.push(a);
        }
        if (sa >= 0.0) != (sb >= 0.0) {
            let t = sa / (sa - sb);
            let on_line = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
            // On the line, to the last bit.
            out.push(mirror.point(on_line));
        }
    }
    out
}

#[cfg(test)]
mod tests;
