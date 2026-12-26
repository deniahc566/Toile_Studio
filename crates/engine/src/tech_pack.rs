//! The data of a tech pack (v2 ticket 13): what a sample room needs to make a design. The app
//! lays it out as a PDF (`app/src/tech-pack/`).
//!
//! [`Engine::tech_pack`] reads the project and changes nothing. It is for a live design (its
//! pieces still equal what its template makes): a detached design has no formulas, so it has no
//! flats and no points of measure.
//!
//! The flats ([`crate::flat`]) are drawn at the size of the design. The measurement chart has a
//! column for each size of the design's size chart (and one for the person's own measurements,
//! for a design drafted for a body): the garment is drafted at that size and measured on its
//! pieces, so no number here comes from a second formula. The chart has no tolerances: there is
//! no source for them.
//!
//! The area of a fabric is the area of the cutting lines (with the seam allowances) of the pieces
//! times their number. It is not a length of fabric to buy: that needs a marker.
//!
//! Lengths are in mm, but the values of the chart are in cm, as a size chart is.

use serde::Serialize;

use crate::Engine;
use crate::allowance::EXPORT_TOLERANCE;
use crate::design::{Design, DesignSize};
use crate::error::CommandError;
use crate::flat::{FlatInput, FlatLogo, FlatMeasure, FlatTrim, FlatView, build, flats_of};
use crate::geometry::Point;
use crate::id::{DesignId, IdSource, PieceId};
use crate::message::Message;
use crate::offset::AllowanceError;
use crate::piece::Piece;
use crate::project::Project;
use crate::template::{
    Drafted, DraftedPiece, DraftedPlace, DraftedSide, PieceDef, ResolvedOptionKind, Template,
    detail, size_chart, template,
};
use crate::trim::TrimSpec;

/// The keys of the messages of the tech pack ([`TechPackError::message`]).
pub(crate) const TECH_PACK_KEYS: &[&str] = &["techPack.detached", "techPack.failed"];

/// The names of the points of measure that the flat files can use: the app has the text of each
/// (`pom.<name>`). A new flat file with a new point adds its key here.
pub(crate) const POINT_KEYS: &[&str] = &[
    "pom.chestWidth",
    "pom.shoulderWidth",
    "pom.neckWidth",
    "pom.frontNeckDrop",
    "pom.backNeckDrop",
    "pom.armhole",
    "pom.bodyLength",
    "pom.hemWidth",
    "pom.yokeHeight",
    "pom.frontRise",
    "pom.sideLength",
    "pom.thighWidth",
    "pom.ankleOpening",
    "pom.waistWidth",
    "pom.waistRelaxed",
    "pom.waistStretched",
    "pom.waistbandHeight",
    "pom.hipWidth",
    "pom.hipDrop",
    "pom.skirtLength",
    "pom.sleeveLength",
    "pom.upperSleeve",
    "pom.sleeveOpening",
    "pom.cuffHeight",
    "pom.turnUp",
    "pom.cuffLength",
    "pom.bandWidth",
    "pom.collarHeight",
    "pom.standHeight",
    "pom.collarWidth",
    "pom.collarPoint",
    "pom.neckRuffleHeight",
    "pom.sleeveLengthRuffle",
    "pom.sleeveRuffleSeam",
    "pom.sleeveRuffleHeight",
    "pom.skirtLengthRuffle",
    "pom.ruffleSeamWidth",
    "pom.hemRuffleHeight",
    "pom.bodyLengthRuffle",
    "pom.slitLength",
    "pom.pocketWidth",
    "pom.pocketHeight",
    "pom.pocketFromWaist",
    "pom.pocketFromShoulder",
    "pom.pocketFromCenter",
    "pom.pocketOpening",
    "pom.pocketBelowWaist",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPack {
    /// The design's name.
    pub name: String,
    pub template: String,
    /// The ids of the details on the design.
    pub details: Vec<String>,
    /// The options of the template and of the details, as the design has them.
    pub options: Vec<TechPackOption>,
    /// The columns of the chart: the sizes of the size chart, and `None` for the measurements of
    /// a person.
    pub sizes: Vec<Option<String>>,
    /// The column of the design's own size. The flats and the quantities are of this size.
    pub size: usize,
    /// The front and the back.
    pub views: Vec<FlatView>,
    pub measures: Vec<TechPackMeasure>,
    pub pieces: Vec<TechPackPiece>,
    pub fabrics: Vec<TechPackFabric>,
    pub prints: Vec<TechPackPrint>,
    pub logos: Vec<TechPackLogo>,
    pub colorways: Vec<TechPackColorway>,
    pub trims: Vec<TechPackTrim>,
    pub seams: Vec<TechPackSeam>,
    /// The elastics to cut (v2 ticket 37).
    pub elastics: Vec<TechPackElastic>,
    /// The pockets that are in no seam: stitched on along the outline marked for them.
    pub stitched_on: Vec<String>,
    /// The bags of in-seam pockets: in no seam of the list, sewn into the side seam.
    pub in_seam: Vec<String>,
}

/// The elastic of an edge of a piece to cut (v2 ticket 37).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPackElastic {
    /// The names of the pieces cut from that template piece.
    pub names: Vec<String>,
    /// The template edge's name.
    pub edge: String,
    /// The elastic's length as a share of the edge's.
    pub ratio: f64,
    /// The length of elastic for all the cut pieces at each column, mm.
    pub lengths: Vec<Option<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPackOption {
    pub name: String,
    /// A number option, in `unit`.
    pub number: Option<f64>,
    /// "cm" or "%".
    pub unit: &'static str,
    /// A choice option.
    pub choice: Option<String>,
}

/// A point of measure.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPackMeasure {
    /// "A", "B" … as on the flat.
    pub letter: String,
    /// The text key is `pom.<name>`.
    pub name: String,
    pub view: &'static str,
    /// [x0, y0, x1, y1] on the view, cm.
    pub line: [f64; 4],
    pub label: [f64; 2],
    /// cm, one for each column; `None`: that size does not have it.
    pub values: Vec<Option<f64>>,
}

/// A piece to cut (a pair is one entry).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPackPiece {
    /// The template piece's key.
    pub key: String,
    /// The names of the copies, as the project has them.
    pub names: Vec<String>,
    pub cut: u32,
    /// The second one of a pair is turned over.
    pub mirrored: bool,
    pub on_fold: bool,
    /// An index into [`TechPack::fabrics`].
    pub fabric: usize,
    /// The darts of one cut piece.
    pub darts: usize,
    /// The seam allowance of each edge, mm, in the order of the outline. The fold has none.
    pub edges: Vec<TechPackEdge>,
    /// The interfacing of the piece and of strips along its edges (v2 ticket 27).
    pub interfacing: Option<crate::interfacing::Weight>,
    pub strips: Vec<crate::pattern::PatternStrip>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPackEdge {
    /// The text key is `designEdge.<edge>`.
    pub edge: String,
    pub allowance: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPackFabric {
    /// `None`: the default fabric.
    pub name: Option<String>,
    pub preset: Option<String>,
    /// `#rrggbb`.
    pub color: Option<String>,
    /// m², the cutting lines of its pieces times their number, one for each column.
    pub area: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPackPrint {
    pub name: String,
    /// One repeat, mm.
    pub width: f64,
    pub height: f64,
    /// Degrees from the grain.
    pub angle: f64,
    /// The names of the pieces with it.
    pub pieces: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPackLogo {
    /// The piece's name.
    pub piece: String,
    /// The image's name.
    pub image: String,
    /// mm.
    pub width: f64,
    pub height: f64,
    /// Its middle: mm right of and below the top middle of the piece.
    pub x: f64,
    pub y: f64,
    pub angle: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPackColorway {
    pub name: String,
    pub active: bool,
    pub pieces: Vec<TechPackLook>,
}

/// The fabric and the print of one piece in a colorway.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPackLook {
    pub piece: String,
    /// `None`: the default fabric.
    pub fabric: Option<String>,
    pub color: Option<String>,
    pub print: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPackTrim {
    /// "buttons", "zip" or "topstitch".
    pub kind: &'static str,
    /// The template's or detail's key: the text key is `designTrim.<key>`.
    pub key: Option<String>,
    /// Buttons: the diameter; zip: its length on the garment; topstitch: its distance from the
    /// edge. mm.
    pub size: f64,
    /// Buttons and zips: how many; topstitch: rows.
    pub count: u32,
    /// Zip: its tape; topstitch: its thread lines. mm.
    pub length: f64,
    pub color: String,
    pub pieces: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPackSide {
    pub piece: String,
    /// The text keys are `designEdge.<edge>`.
    pub edges: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TechPackSeam {
    pub a: TechPackSide,
    pub b: TechPackSide,
    /// The length of side A, mm.
    pub length: f64,
    /// The planned ease, side A minus side B, mm.
    pub ease: Option<[f64; 2]>,
    /// The sides are buttoned together, not sewn.
    pub closure: bool,
}

/// Why there is no tech pack.
#[derive(Debug, Clone, PartialEq)]
pub enum TechPackError {
    /// No project is open, or no such design.
    Command(CommandError),
    /// The design left its template.
    Detached { design: String },
    /// A piece has no cutting line.
    Cutting {
        piece: String,
        error: AllowanceError,
    },
    /// The design could not be drafted or drawn.
    Failed { design: String },
}

impl TechPackError {
    /// The message for the user (the app has its text in both languages).
    pub fn message(&self) -> Message {
        match self {
            Self::Command(error) => error.message(),
            Self::Detached { design } => {
                Message::new("techPack.detached").text("design", design.clone())
            }
            Self::Cutting { piece, error } => match error {
                AllowanceError::OutlineCrosses => {
                    Message::new("pattern.outlineCrosses").text("piece", piece.clone())
                }
                AllowanceError::Failed => {
                    Message::new("pattern.failed").text("piece", piece.clone())
                }
            },
            Self::Failed { design } => {
                Message::new("techPack.failed").text("design", design.clone())
            }
        }
    }
}

/// The garment at one column of the chart.
struct Sized_ {
    drafted: Drafted,
}

impl Engine {
    /// The tech pack of a design of the open project. Nothing in the project changes.
    pub fn tech_pack(&self, id: DesignId) -> Result<TechPack, TechPackError> {
        let project = self
            .project
            .as_ref()
            .ok_or(TechPackError::Command(CommandError::NoProject))?;
        let design = project
            .designs
            .iter()
            .find(|d| d.id == id)
            .ok_or(TechPackError::Command(CommandError::DesignNotFound(id)))?;
        let Some(recipe) = design.recipe.as_ref().filter(|_| design.is_live()) else {
            return Err(TechPackError::Detached {
                design: design.name.clone(),
            });
        };
        let failed = || TechPackError::Failed {
            design: design.name.clone(),
        };

        // The columns: the chart of the design, and the person it is drafted for.
        let (chart, own) = match &recipe.size {
            DesignSize::Chart { chart, size } => {
                (size_chart(chart).ok_or_else(failed)?, Some(size.as_str()))
            }
            DesignSize::Body { measurements } => (crate::body::chart_of(measurements.kind), None),
        };
        let mut columns: Vec<(Option<String>, DesignSize)> = chart
            .sizes
            .iter()
            .map(|size| {
                let of_chart = DesignSize::Chart {
                    chart: chart.id.clone(),
                    size: size.clone(),
                };
                (Some(size.clone()), of_chart)
            })
            .collect();
        let size = match own {
            Some(own) => columns
                .iter()
                .position(|c| c.0.as_deref() == Some(own))
                .ok_or_else(failed)?,
            None => {
                columns.push((None, recipe.size.clone()));
                columns.len() - 1
            }
        };

        // The garment at each column. A size of the chart that does not draft has no values.
        let mut sized: Vec<Option<Sized_>> = Vec::new();
        for (index, (_, of)) in columns.iter().enumerate() {
            let drafted = of
                .measurements()
                .and_then(|m| crate::design::draft_recipe(recipe, &m));
            match drafted {
                Ok(drafted) => sized.push(Some(Sized_ { drafted })),
                Err(_) if index != size => sized.push(None),
                Err(error) => return Err(TechPackError::Command(error)),
            }
        }
        let own = &sized[size].as_ref().ok_or_else(failed)?.drafted;

        let base = template(&recipe.template).ok_or_else(failed)?;
        let merged =
            crate::design::merged_template(base, recipe).map_err(TechPackError::Command)?;
        let open = base.attach.iter().any(|a| a.opening);
        let flats = flats_of(&base.id, recipe.details.iter().map(|d| d.id.as_str()))
            .map_err(|_| failed())?;

        let pieces = DesignPieces::new(project, design);
        let trims = flat_trims(project, &pieces, own);
        let logos = flat_logos(project, &pieces, own);
        let draw = |drafted: &Drafted| {
            build(&FlatInput {
                template: &merged,
                drafted,
                flats: flats.clone(),
                open,
                trims: trims.clone(),
                logos: logos.clone(),
            })
        };
        let (views, at_size) = draw(own).map_err(|_| failed())?;
        let measured: Vec<Vec<FlatMeasure>> = sized
            .iter()
            .map(|sized| {
                sized
                    .as_ref()
                    .and_then(|s| draw(&s.drafted).ok())
                    .map_or_else(Vec::new, |(_, measures)| measures)
            })
            .collect();
        let measures = at_size
            .iter()
            .enumerate()
            .map(|(index, measure)| TechPackMeasure {
                letter: letter(index),
                name: measure.name.clone(),
                view: measure.view,
                line: measure.line,
                label: measure.label,
                values: measured
                    .iter()
                    .map(|of| {
                        of.iter()
                            .find(|m| m.name == measure.name && m.view == measure.view)
                            .map(|m| m.value)
                    })
                    .collect(),
            })
            .collect();

        let (tech_pieces, fabrics) = piece_list(project, &pieces, &merged, &sized, size)?;
        let elastics = elastic_list(&pieces, &merged, &sized, size)?;
        let names = |ids: &[PieceId]| -> Vec<String> {
            ids.iter()
                .filter_map(|&id| project.piece(id))
                .map(|p| p.name().to_owned())
                .collect()
        };
        // The pockets that are in no seam of the list: stitched on along the marked outline, or
        // (an in-seam pocket) sewn into the side between the notches.
        let (mut stitched_on, mut in_seam) = (Vec::new(), Vec::new());
        for of in recipe.details.iter().filter_map(|d| detail(&d.id)) {
            if of.stitched_marks().is_none() {
                continue;
            }
            for (i, p) in own.pieces.iter().enumerate() {
                let sewn = own.seams.iter().any(|s| s.a.piece == i || s.b.piece == i);
                if of.piece_keys.contains(&p.piece) && !sewn {
                    match of.marks_outline() {
                        true => stitched_on.push(pieces.name(&p.key)),
                        false => in_seam.push(pieces.name(&p.key)),
                    }
                }
            }
        }

        Ok(TechPack {
            name: design.name.clone(),
            template: recipe.template.clone(),
            details: recipe.details.iter().map(|d| d.id.clone()).collect(),
            options: options(own),
            sizes: columns.into_iter().map(|c| c.0).collect(),
            size,
            views,
            measures,
            pieces: tech_pieces,
            fabrics,
            prints: prints(project, design),
            logos: logos_of(project, design),
            colorways: colorways(project, design),
            trims: self
                .trim_list(Some(id))
                .into_iter()
                .map(|t| TechPackTrim {
                    kind: match t.spec {
                        TrimSpec::Buttons { .. } => "buttons",
                        TrimSpec::Zip { .. } => "zip",
                        TrimSpec::Topstitch { .. } => "topstitch",
                    },
                    key: t.key,
                    size: t.size,
                    count: t.count,
                    length: t.length,
                    color: t.color,
                    pieces: names(&t.pieces),
                })
                .collect(),
            seams: seams(&pieces, &merged, own),
            elastics,
            stitched_on,
            in_seam,
        })
    }
}

/// "A" … "Z", then "AA" …
fn letter(index: usize) -> String {
    let last = char::from(b'A' + (index % 26) as u8);
    match index / 26 {
        0 => last.to_string(),
        n => format!("{}{last}", letter(n - 1)),
    }
}

fn options(drafted: &Drafted) -> Vec<TechPackOption> {
    drafted
        .options
        .iter()
        .map(|o| {
            let (number, choice) = match &o.kind {
                ResolvedOptionKind::Number { value, .. } => (Some(*value), None),
                ResolvedOptionKind::Choice { value, .. } => (None, Some(value.clone())),
            };
            let unit = match o.kind {
                ResolvedOptionKind::Number { unit, .. } => unit,
                ResolvedOptionKind::Choice { .. } => "cm",
            };
            TechPackOption {
                name: o.name.clone(),
                number,
                unit,
                choice,
            }
        })
        .collect()
}

/// The project's pieces of a design, by their template keys.
struct DesignPieces<'a> {
    list: Vec<(&'a str, &'a Piece)>,
}

impl<'a> DesignPieces<'a> {
    fn new(project: &'a Project, design: &'a Design) -> Self {
        let list = design
            .pieces
            .iter()
            .filter_map(|p| Some((p.key.as_deref()?, project.piece(p.piece)?)))
            .collect();
        Self { list }
    }

    fn get(&self, key: &str) -> Option<&'a Piece> {
        self.list.iter().find(|p| p.0 == key).map(|p| p.1)
    }

    fn name(&self, key: &str) -> String {
        self.get(key).map_or(key, Piece::name).to_owned()
    }

    fn key_of(&self, id: PieceId) -> Option<&'a str> {
        self.list.iter().find(|p| p.1.id() == id).map(|p| p.0)
    }
}

/// The trims of the project on the design's pieces, as places of the drafted pieces.
fn flat_trims(project: &Project, pieces: &DesignPieces, drafted: &Drafted) -> Vec<FlatTrim> {
    project
        .trims
        .iter()
        .filter_map(|trim| {
            let places: Vec<DraftedPlace> = trim
                .places
                .iter()
                .filter_map(|span| {
                    let key = pieces.key_of(span.piece)?;
                    let index = drafted.pieces.iter().position(|p| p.key == key)?;
                    let outline = pieces.get(key)?.outline();
                    let at = |id| outline.iter().position(|s| s.start == id);
                    Some(DraftedPlace {
                        piece: index,
                        from: at(span.from)?,
                        to: at(span.to)?,
                        mirrored: span.mirrored,
                    })
                })
                .collect();
            (!places.is_empty()).then(|| FlatTrim {
                key: trim.key.clone(),
                spec: trim.spec,
                places,
            })
        })
        .collect()
}

fn flat_logos(project: &Project, pieces: &DesignPieces, drafted: &Drafted) -> Vec<FlatLogo> {
    project
        .logos
        .iter()
        .filter_map(|logo| {
            let key = pieces.key_of(logo.piece)?;
            let image = project.images.iter().find(|i| i.id == logo.image)?;
            Some(FlatLogo {
                piece: drafted.pieces.iter().position(|p| p.key == key)?,
                x: logo.x,
                y: logo.y,
                width: logo.width,
                height: logo.width * f64::from(image.height) / f64::from(image.width.max(1)),
                angle: logo.angle,
            })
        })
        .collect()
}

/// The area inside the cutting line (the outline with no allowance), mm².
fn area(piece: &Piece) -> Result<f64, AllowanceError> {
    let points = if piece.has_allowance() {
        piece.cutting_line(EXPORT_TOLERANCE)?
    } else {
        let mut points = Vec::new();
        piece
            .full_path()
            .flatten(EXPORT_TOLERANCE, |p| points.push(p));
        points
    };
    Ok(polygon_area(&points))
}

fn polygon_area(points: &[Point]) -> f64 {
    let n = points.len();
    let twice: f64 = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    twice.abs() / 2.0
}

/// The pieces to cut and the fabrics with their use at each column.
fn piece_list(
    project: &Project,
    pieces: &DesignPieces,
    merged: &Template,
    sized: &[Option<Sized_>],
    size: usize,
) -> Result<(Vec<TechPackPiece>, Vec<TechPackFabric>), TechPackError> {
    let mut list: Vec<TechPackPiece> = Vec::new();
    let mut fabrics: Vec<(Option<crate::id::FabricId>, TechPackFabric)> = Vec::new();
    let mut fabric_of = |key: &str| {
        let id = pieces.get(key).and_then(Piece::fabric);
        if let Some(index) = fabrics.iter().position(|f| f.0 == id) {
            return index;
        }
        let fabric = id.and_then(|id| project.fabric(id));
        fabrics.push((
            id,
            TechPackFabric {
                name: fabric.map(|f| f.name.clone()),
                preset: fabric.and_then(|f| f.preset.clone()),
                color: fabric.map(|f| f.color.clone()),
                area: vec![0.0; sized.len()],
            },
        ));
        fabrics.len() - 1
    };
    let own = sized[size].as_ref().expect("the design's own size drafts");
    for dp in &own.drafted.pieces {
        let fabric = fabric_of(&dp.key);
        match list.iter_mut().find(|p| p.key == dp.piece) {
            Some(group) => {
                group.cut += dp.cut;
                group.mirrored |= dp.mirror;
                group.names.push(pieces.name(&dp.key));
                // The second copy's own interfacing is on the list too.
                if let Some(piece) = pieces.get(&dp.key) {
                    group.interfacing = group.interfacing.max(piece.interfacing());
                    for strip in crate::pattern::strips_of(piece) {
                        if !group.strips.contains(&strip) {
                            group.strips.push(strip);
                        }
                    }
                }
            }
            None => list.push(TechPackPiece {
                key: dp.piece.clone(),
                names: vec![pieces.name(&dp.key)],
                cut: dp.cut,
                mirrored: false,
                on_fold: dp.fold.is_some(),
                fabric,
                // A piece on the fold has the darts of its half twice.
                darts: dp.darts.len() * if dp.fold.is_some() { 2 } else { 1 },
                edges: edges_of(merged, dp),
                interfacing: pieces.get(&dp.key).and_then(Piece::interfacing),
                strips: pieces
                    .get(&dp.key)
                    .map_or_else(Vec::new, crate::pattern::strips_of),
            }),
        }
    }
    // The areas, each column from its own pieces.
    let mut ids = IdSource::default();
    let mut areas: Vec<(usize, usize, f64)> = Vec::new();
    for (column, sized) in sized.iter().enumerate() {
        let Some(sized) = sized else {
            continue;
        };
        for dp in &sized.drafted.pieces {
            let (piece, _) = Piece::drafted(ids.piece(), dp.key.clone(), dp, &mut ids)
                .map_err(TechPackError::Command)?;
            let area = area(&piece).map_err(|error| TechPackError::Cutting {
                piece: pieces.name(&dp.key),
                error,
            })?;
            areas.push((fabric_of(&dp.key), column, area * f64::from(dp.cut)));
        }
    }
    for (fabric, column, area) in areas {
        fabrics[fabric].1.area[column] += area / 1.0e6;
    }
    Ok((list, fabrics.into_iter().map(|f| f.1).collect()))
}

/// The elastic of each edge that has one, at each column.
fn elastic_list(
    pieces: &DesignPieces,
    merged: &Template,
    sized: &[Option<Sized_>],
    size: usize,
) -> Result<Vec<TechPackElastic>, TechPackError> {
    let own = sized[size].as_ref().expect("the design's own size drafts");
    let mut list: Vec<(String, TechPackElastic)> = Vec::new();
    for dp in &own.drafted.pieces {
        let Some(def) = piece_def(merged, dp) else {
            continue;
        };
        for (edge, segments) in edge_segments(def, dp) {
            let Some(&(_, ratio)) = dp
                .segment_elastics
                .iter()
                .find(|(s, _)| segments.contains(s))
            else {
                continue;
            };
            let at = list
                .iter()
                .position(|(piece, e)| *piece == dp.piece && e.edge == edge);
            let entry = match at {
                Some(at) => &mut list[at].1,
                None => {
                    list.push((
                        dp.piece.clone(),
                        TechPackElastic {
                            names: Vec::new(),
                            edge: edge.to_owned(),
                            ratio,
                            lengths: vec![Some(0.0); sized.len()],
                        },
                    ));
                    &mut list.last_mut().expect("just added").1
                }
            };
            entry.names.push(pieces.name(&dp.key));
        }
    }
    let mut ids = IdSource::default();
    for (column, sized) in sized.iter().enumerate() {
        for (piece_key, entry) in &mut list {
            let Some(sized) = sized else {
                entry.lengths[column] = None;
                continue;
            };
            for dp in sized
                .drafted
                .pieces
                .iter()
                .filter(|p| p.piece == *piece_key)
            {
                let Some(def) = piece_def(merged, dp) else {
                    continue;
                };
                let (piece, points) = Piece::drafted(ids.piece(), dp.key.clone(), dp, &mut ids)
                    .map_err(TechPackError::Command)?;
                let Some((_, segments)) = edge_segments(def, dp)
                    .into_iter()
                    .find(|(name, _)| *name == entry.edge)
                else {
                    continue;
                };
                let starts: Vec<_> = segments.iter().map(|&s| points[s]).collect();
                let length: f64 = piece
                    .elastic_runs()
                    .iter()
                    .filter(|run| run.segment.is_some_and(|s| starts.contains(&s)))
                    .map(|run| run.length * run.ratio)
                    .sum();
                if let Some(total) = &mut entry.lengths[column] {
                    *total += length * f64::from(dp.cut);
                }
            }
        }
    }
    Ok(list.into_iter().map(|(_, e)| e).collect())
}

/// The edges of a drafted piece: their names and the segments of each, in outline order.
fn edge_segments<'a>(def: &'a PieceDef, piece: &DraftedPiece) -> Vec<(&'a str, Vec<usize>)> {
    let n = piece.points.len();
    let index_of = |name: &str| piece.points.iter().position(|p| p.0 == name);
    let mut out: Vec<(&str, Vec<usize>)> = def
        .edges
        .iter()
        .filter_map(|edge| {
            let (mut a, mut b) = (&def.outline[edge.from].point, &def.outline[edge.to].point);
            if piece.mirror {
                std::mem::swap(&mut a, &mut b);
            }
            let (from, to) = (index_of(a)?, index_of(b)?);
            let mut segments = Vec::new();
            let mut i = from;
            while i != to {
                segments.push(i);
                i = (i + 1) % n;
            }
            Some((edge.name.as_str(), segments))
        })
        .collect();
    out.sort_by_key(|e| e.1.first().copied());
    out
}

fn piece_def<'a>(merged: &'a Template, piece: &DraftedPiece) -> Option<&'a PieceDef> {
    // A lining piece has its piece's edges.
    let key = match piece.lines_piece {
        Some(_) => piece.piece.strip_suffix(crate::lining::LINING_SUFFIX)?,
        None => &piece.piece,
    };
    merged.pieces.iter().find(|p| p.key == key)
}

fn edges_of(merged: &Template, piece: &DraftedPiece) -> Vec<TechPackEdge> {
    let Some(def) = piece_def(merged, piece) else {
        return Vec::new();
    };
    edge_segments(def, piece)
        .into_iter()
        .filter_map(|(name, segments)| {
            let first = *segments.iter().find(|&&s| Some(s) != piece.fold)?;
            let allowance = piece
                .segment_allowances
                .iter()
                .find(|&&(s, _)| s == first)
                .map_or(piece.allowance, |&(_, w)| w);
            Some(TechPackEdge {
                edge: name.to_owned(),
                allowance,
            })
        })
        .collect()
}

/// The side of a seam: the names of its edges and its length (mm), without the legs of darts.
fn side(
    pieces: &DesignPieces,
    merged: &Template,
    drafted: &Drafted,
    side: &DraftedSide,
) -> (TechPackSide, f64) {
    let piece = &drafted.pieces[side.piece];
    // A named line inside the piece (v2 ticket 26).
    if let Some(line) = side.line {
        // Its name is the named mark of the template piece (one per piece).
        let edges = merged
            .marks
            .iter()
            .filter(|m| merged.pieces[m.piece].key == piece.piece)
            .find_map(|m| m.name.clone())
            .into_iter()
            .collect();
        let length = piece.lines.get(line).map_or(0.0, |points| {
            points.windows(2).map(|w| w[0].distance(w[1])).sum()
        });
        let of = TechPackSide {
            piece: pieces.name(&piece.key),
            edges,
        };
        return (of, length);
    }
    let n = piece.points.len();
    let mut segments = Vec::new();
    let mut i = side.from;
    loop {
        segments.push(i);
        i = (i + 1) % n;
        if i == side.to {
            break;
        }
    }
    let edges = piece_def(merged, piece)
        .map(|def| {
            let mut found = edge_segments(def, piece);
            // One name for the whole side (the sides and bottom of a pocket) says it all.
            let whole = |of: &[usize]| {
                of.len() == segments.len() && of.iter().all(|s| segments.contains(s))
            };
            if let Some(&(name, _)) = found.iter().find(|(_, of)| whole(of)) {
                return vec![name.to_owned()];
            }
            found.retain(|(_, of)| of.iter().any(|s| segments.contains(s)));
            // With a slit, the whole side is also an edge: if the edges that lie in the seam
            // make it up, one that only partly lies in it is not named.
            let inside = |of: &[usize]| of.iter().all(|s| segments.contains(s));
            let made_up = segments
                .iter()
                .all(|s| found.iter().any(|(_, of)| inside(of) && of.contains(s)));
            if made_up {
                found.retain(|(_, of)| inside(of));
            }
            found.into_iter().map(|(name, _)| name.to_owned()).collect()
        })
        .unwrap_or_default();
    let length = segments
        .iter()
        .filter(|&&s| {
            !piece
                .darts
                .iter()
                .any(|&[start, apex, _]| s == start || s == apex)
        })
        .map(|&s| {
            let seg = crate::flat::Seg {
                a: piece.points[s].1,
                b: piece.points[(s + 1) % n].1,
                handles: piece.curves[s],
            };
            seg.length()
        })
        .sum();
    let of = TechPackSide {
        piece: pieces.name(&piece.key),
        edges,
    };
    (of, length)
}

fn seams(pieces: &DesignPieces, merged: &Template, drafted: &Drafted) -> Vec<TechPackSeam> {
    let mut out: Vec<TechPackSeam> = Vec::new();
    for seam in &drafted.seams {
        let (a, length) = side(pieces, merged, drafted, &seam.a);
        let (b, _) = side(pieces, merged, drafted, &seam.b);
        // The two halves of pieces on a fold are one line of the list.
        if out.iter().any(|s| s.a == a && s.b == b) {
            continue;
        }
        out.push(TechPackSeam {
            a,
            b,
            length,
            ease: seam.ease.map(|(min, max)| [min, max]),
            closure: seam.closure,
        });
    }
    out
}

fn prints(project: &Project, design: &Design) -> Vec<TechPackPrint> {
    project
        .prints
        .iter()
        .filter_map(|print| {
            let pieces: Vec<String> = design
                .pieces
                .iter()
                .filter_map(|p| project.piece(p.piece))
                .filter(|p| p.print() == Some(print.id))
                .map(|p| p.name().to_owned())
                .collect();
            // A print that only another colorway has is in the list too.
            let in_colorway = design
                .looks
                .list
                .iter()
                .any(|c| c.pieces.iter().any(|e| e.print == Some(print.id)));
            if pieces.is_empty() && !in_colorway {
                return None;
            }
            let image = project.images.iter().find(|i| i.id == print.image)?;
            Some(TechPackPrint {
                name: print.name.clone(),
                width: print.repeat,
                height: print.repeat * f64::from(image.height) / f64::from(image.width.max(1)),
                angle: print.angle,
                pieces,
            })
        })
        .collect()
}

fn logos_of(project: &Project, design: &Design) -> Vec<TechPackLogo> {
    project
        .logos
        .iter()
        .filter(|logo| design.pieces.iter().any(|p| p.piece == logo.piece))
        .filter_map(|logo| {
            let image = project.images.iter().find(|i| i.id == logo.image)?;
            Some(TechPackLogo {
                piece: project.piece(logo.piece)?.name().to_owned(),
                image: image.name.clone(),
                width: logo.width,
                height: logo.width * f64::from(image.height) / f64::from(image.width.max(1)),
                x: logo.x,
                y: logo.y,
                angle: logo.angle,
            })
        })
        .collect()
}

fn colorways(project: &Project, design: &Design) -> Vec<TechPackColorway> {
    design
        .looks
        .list
        .iter()
        .map(|colorway| TechPackColorway {
            name: colorway.name.clone(),
            active: design.looks.active == Some(colorway.id),
            pieces: colorway
                .pieces
                .iter()
                .filter(|e| design.pieces.iter().any(|p| p.piece == e.piece))
                .filter_map(|e| {
                    let fabric = e.fabric.and_then(|id| project.fabric(id));
                    Some(TechPackLook {
                        piece: project.piece(e.piece)?.name().to_owned(),
                        fabric: fabric.map(|f| f.name.clone()),
                        color: fabric.map(|f| f.color.clone()),
                        print: e
                            .print
                            .and_then(|id| project.prints.iter().find(|p| p.id == id))
                            .map(|p| p.name.clone()),
                    })
                })
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests;
