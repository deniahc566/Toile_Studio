//! Garment templates (v2 ticket 01): a garment as data, not code. A template file holds named
//! measurements and options, formulas for points and curves, the pieces drawn from those points,
//! the seams between their edges, the placement on the avatar, the grain, the fold, the seam
//! allowance and the notches, and a source for each formula. [`Template::draft`] turns a template,
//! option values and body measurements into pieces and seams ([`Drafted`]); `design.rs` makes them
//! the pieces of a design in the project.
//!
//! The format is documented in the README ("Garment templates"). In short (all lengths in cm,
//! angles in degrees, the pattern's x to the right and y down):
//!
//! ```json
//! {
//!   "format": "toile-template", "formatVersion": 1, "id": "t-shirt", "version": 1,
//!   "fabric": "cotton-jersey",
//!   "sources": { "book": { "title": "…", "url": "…", "reached": "…" } },
//!   "measurements": ["bust", "neck", "shoulder"],
//!   "options": [
//!     { "name": "fit", "choices": ["fitted", "regular", "loose"], "default": "regular" },
//!     { "name": "length", "min": 40, "max": 80, "default": "backLength + 23" }
//!   ],
//!   "values": [
//!     { "name": "ease", "value": { "by": "fit", "fitted": 1, "regular": 2, "loose": 4 }, "source": "book" },
//!     { "name": "chestWidth", "value": "bust / 4 + ease", "source": { "ref": "book", "note": "p. 12" } }
//!   ],
//!   "points": [{ "name": "U", "x": "chestWidth", "y": "bust / 4", "source": "book" }],
//!   "pieces": [{
//!     "key": "back", "source": "assumed", "fold": ["Hc", "Cb"],
//!     "outline": ["N", { "point": "S", "curve": { "start": 90, "end": 0, "source": "assumed" } }, "U", "Hs", "Hc", "Cb"],
//!     "edges": { "shoulder": ["N", "S"], "armhole": ["S", "U"] },
//!     "placement": { "point": "torso-back" }, "allowance": 1, "edgeAllowances": { "hem": 2 },
//!     "notches": [{ "edge": "armhole", "at": "8" }], "grain": 0, "copies": [{ "key": "…", "mirror": true }],
//!     "darts": [["DS", "DA", "DE"]], "when": { "waistFinish": "zip" }
//!   }],
//!   "seams": [{ "a": "front.shoulder", "b": { "edge": "back.shoulder", "mirrored": true, "reverse": false } }]
//! }
//! ```
//!
//! Three fields came with the waistcoat (v2 ticket 35). A choice option can give another start
//! for a man's size chart (`"maleDefault": "plain"`). A piece with `"ownFabric": true` is cut from
//! its own `fabric` in a design, not from the design's. A template with
//! `"remakeFromPlacement": true` drapes a remade design from its placement and does not carry the
//! old cloth over (a deep armhole stays caught under the shoulder when it is carried). A template
//! whose garment takes no lining can say why with `"noLining"`, the key of the app's message.
//!
//! A seam with `"closure": true` is closed with buttons, not sewn (a button front): the cloth joins
//! its sides, the tech pack lists it apart from the seams.
//!
//! A dart (v2 ticket 06, `piece/darts.rs`) names three points that follow each other in the
//! outline: its start and end on a straight edge and its apex inside the piece. The engine sews its
//! two legs; an edge and a seam over it are without them. A piece with `when` is cut only for that
//! choice of an option, and a seam goes with its pieces.
//!
//! A number field takes a number, a formula (a text, see `expr.rs`) or a table by a choice option
//! (`{ "by": "fit", "fitted": 1, "regular": "bust / 20" }`; an entry can be `{ "value": …,
//! "source": … }` with its own source). Formulas can use the template's measurements, its number
//! options, its values, the coordinates of its points (`S.x`, `S.y`) and the lengths of the edges
//! of its pieces (`front.armhole`), in any order: the template is checked when it loads (every
//! name known, no cycle), and evaluated in the order of the dependencies. Every value, point,
//! curve and piece has a source: a key of `sources`, or `"assumed"` when no source could be read.
//!
//! The texts of a template are keys of the app's catalogs, by convention: the template's name
//! `template.<id>`, an option `designOption.<name>`, a choice `designChoice.<option>.<choice>`, a
//! piece `designPiece.<key>`, a measurement `measurement.<name>` ([`Template::text_keys`]).

mod detail;
mod eval;
pub mod expr;
mod handle;
mod sizes;
mod trim;

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::OnceLock;

use serde_json::{Map, Value};
use toile_avatar::Measurement;

pub use detail::{DETAIL_FORMAT, DETAIL_FORMAT_VERSION, Detail, detail, details, offered};
pub(crate) use eval::reflect;
pub use eval::{
    Drafted, DraftedPiece, DraftedPlace, DraftedSeam, DraftedSide, DraftedTrim, OptionValue,
    ResolvedOption, ResolvedOptionKind, Step, StepValue,
};
pub use expr::{Expr, MathError, SyntaxError};
pub use handle::HandleDef;
pub use sizes::{SIZE_CHART_FORMAT, SizeChart, SizeValue, size_chart, size_charts};
pub use trim::{TrimDef, TrimDefKind};

/// The `format` of a template file.
pub const TEMPLATE_FORMAT: &str = "toile-template";
/// The template format that this engine reads.
pub const TEMPLATE_FORMAT_VERSION: u64 = 1;

/// The templates that come with Toile: their files (`crates/engine/templates/`). A new template
/// is a new file and one line here.
const BUILT_IN: &[(&str, &str)] = &[
    ("t-shirt", built_in!("/templates/t-shirt.json")),
    ("a-line-skirt", built_in!("/templates/a-line-skirt.json")),
    ("shift-dress", built_in!("/templates/shift-dress.json")),
    ("shirt", built_in!("/templates/shirt.json")),
    ("leggings", built_in!("/templates/leggings.json")),
    ("waistcoat", built_in!("/templates/waistcoat.json")),
    ("jacket", built_in!("/templates/jacket.json")),
];

/// The built-in templates, parsed and checked once.
pub fn templates() -> &'static [Template] {
    static PARSED: OnceLock<Vec<Template>> = OnceLock::new();
    PARSED.get_or_init(|| {
        BUILT_IN
            .iter()
            .map(|(id, text)| {
                let template = Template::parse(text)
                    .unwrap_or_else(|error| panic!("the built-in template {id}: {error}"));
                assert_eq!(&template.id, id, "the built-in template's id");
                template
            })
            .collect()
    })
}

/// The built-in template with this id.
pub fn template(id: &str) -> Option<&'static Template> {
    templates().iter().find(|t| t.id == id)
}

/// Why a template does not load or does not draft: where (`values.chestWidth`, `points.S.x`,
/// `pieces.front.outline`) and what is wrong.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateError {
    pub at: String,
    pub kind: TemplateErrorKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TemplateErrorKind {
    /// The file is not JSON, or a field has the wrong type or is missing.
    Format(String),
    /// A formula does not parse.
    Syntax(SyntaxError),
    /// A formula uses a name that the template does not have.
    UnknownName(String),
    /// Values depend on each other in a circle: the names in order, the first again at the end.
    Cycle(Vec<String>),
    /// A choice option is used as a number.
    ChoiceAsNumber(String),
    /// A formula has no value for these measurements and options.
    Math(MathError),
    /// The template's structure is wrong (an outline, an edge, a seam, a source).
    Invalid(String),
    /// An option value that the template does not take.
    OptionNotValid(String),
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ", self.at)?;
        match &self.kind {
            TemplateErrorKind::Format(text)
            | TemplateErrorKind::Invalid(text)
            | TemplateErrorKind::OptionNotValid(text) => f.write_str(text),
            TemplateErrorKind::Syntax(error) => write!(f, "{error}"),
            TemplateErrorKind::UnknownName(name) => write!(
                f,
                "unknown name '{name}' (not a measurement of the template, an option, a value, a point coordinate like S.x or an edge like front.armhole)"
            ),
            TemplateErrorKind::Cycle(names) => {
                write!(
                    f,
                    "a cycle: {} (a value cannot depend on itself)",
                    names.join(" → ")
                )
            }
            TemplateErrorKind::ChoiceAsNumber(name) => write!(
                f,
                "'{name}' is a choice, not a number: use it as \"by\" of a table"
            ),
            TemplateErrorKind::Math(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for TemplateError {}

pub(crate) fn error(at: impl Into<String>, kind: TemplateErrorKind) -> TemplateError {
    TemplateError {
        at: at.into(),
        kind,
    }
}

pub(crate) fn invalid(at: impl Into<String>, text: impl Into<String>) -> TemplateError {
    error(at, TemplateErrorKind::Invalid(text.into()))
}

pub(crate) fn format_error(at: impl Into<String>, text: impl Into<String>) -> TemplateError {
    error(at, TemplateErrorKind::Format(text.into()))
}

/// A source of a template or a size chart, as the file gives it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub title: String,
    /// Author, site or publisher, and the date.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// How the source was read: the page, or what could not be read (for the review).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reached: Option<String>,
}

/// Where a formula comes from: a key of the template's `sources` (with a note: the page, the
/// formula as the source writes it), or assumed (no source could be read; for review).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SourceRef {
    Assumed {
        #[serde(skip_serializing_if = "Option::is_none")]
        note: Option<String>,
    },
    Source {
        key: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        note: Option<String>,
    },
}

impl SourceRef {
    pub fn is_assumed(&self) -> bool {
        matches!(self, SourceRef::Assumed { .. })
    }
}

/// A number field: a formula, or a table by a choice option.
#[derive(Debug, Clone, PartialEq)]
pub enum Quantity {
    Formula {
        expr: Expr,
        /// The formula as written (a number as its JSON text).
        text: String,
    },
    Table {
        /// The choice option.
        by: String,
        /// One entry per choice, in the order of the option's choices: its formula and text,
        /// and its own source (if not the table's).
        entries: Vec<TableEntry>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableEntry {
    pub choice: String,
    pub expr: Expr,
    pub text: String,
    pub source: Option<SourceRef>,
}

impl Quantity {
    /// The names that the field uses (the table's choice option too).
    fn names(&self) -> Vec<&str> {
        match self {
            Quantity::Formula { expr, .. } => expr.names(),
            Quantity::Table { by, entries } => std::iter::once(by.as_str())
                .chain(entries.iter().flat_map(|e| e.expr.names()))
                .collect(),
        }
    }

    /// The formula's text, or the table as `by fit: fitted 1, regular 2`.
    pub fn text(&self) -> String {
        match self {
            Quantity::Formula { text, .. } => text.clone(),
            Quantity::Table { by, entries } => {
                let entries: Vec<String> = entries
                    .iter()
                    .map(|e| format!("{} {}", e.choice, e.text))
                    .collect();
                format!("by {by}: {}", entries.join(", "))
            }
        }
    }
}

/// An option of a template: a choice or a number (cm).
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateOption {
    pub name: String,
    pub kind: OptionKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OptionKind {
    Choice {
        choices: Vec<String>,
        default: String,
    },
    Number {
        min: Quantity,
        max: Quantity,
        default: Quantity,
        /// The step of the field, cm.
        step: f64,
        /// A share in % (the file's `"unit": "%"`), not a length in cm (v2 ticket 37).
        percent: bool,
    },
}

/// A named value: a formula or a table.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueDef {
    pub name: String,
    pub value: Quantity,
    pub source: SourceRef,
}

/// A named point: its x and y.
#[derive(Debug, Clone, PartialEq)]
pub struct PointDef {
    pub name: String,
    pub x: Quantity,
    pub y: Quantity,
    pub source: SourceRef,
}

/// A curve from an outline point to the next: a cubic Bézier curve with the directions at its two
/// ends (degrees: 0 is +x, 90 is +y) and its handle lengths (cm; by default a third of the chord).
#[derive(Debug, Clone, PartialEq)]
pub struct CurveDef {
    pub start: Quantity,
    pub end: Quantity,
    pub start_length: Option<Quantity>,
    pub end_length: Option<Quantity>,
    pub source: SourceRef,
}

/// A point of an outline and the segment from it to the next point.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineEntry {
    pub point: String,
    /// The index of the point in [`Template::points`].
    pub(crate) index: usize,
    pub curve: Option<CurveDef>,
}

/// A mark inside a piece (v2 ticket 18), for where a pocket goes: an internal line of the piece,
/// or notches, or both.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkDef {
    /// Indices into [`Template::pieces`] and the piece's `copies`.
    pub piece: usize,
    pub copy: usize,
    pub line: MarkLine,
    /// The name by which a seam sews onto the line (v2 ticket 26): `"piece.name"`. Only a line
    /// through points can have one.
    pub name: Option<String>,
    /// The fold angle of the line, degrees (v2 ticket 25, `"fold"`: a turned hem, a roll line);
    /// 0 without one.
    pub fold: f64,
    /// The fold turns a part of the piece back onto it (`"turned"`, a turned hem).
    pub turned: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MarkLine {
    /// A line through these points (indices into [`Template::points`]).
    Through(Vec<usize>),
    /// Along an edge, from `from` to `to` cm from the edge's start: a line `inset` cm inside
    /// the piece, and notches on the edge at the two ends.
    Edge {
        edge: usize,
        from: Quantity,
        to: Quantity,
        inset: Option<Quantity>,
        notches: bool,
    },
}

/// A pleat of a piece (v2 ticket 18): `{ "kind": "knife", "points": ["Q", "F", "M", "P"],
/// "length": 10 }` (`piece/pleats.rs`: seven points for a box pleat, `reverse` the other way).
#[derive(Debug, Clone, PartialEq)]
pub struct PleatDef {
    pub kind: PleatKind,
    /// Outline indices, in order.
    pub points: Vec<usize>,
    pub reverse: bool,
    /// The length of the fold lines, cm.
    pub length: Quantity,
    /// Pressed to the far side of the piece (v2 ticket 24).
    pub pressed: bool,
}

impl PleatDef {
    /// The outline segments (by start index) of the pleat's two layers underneath, which a seam
    /// along the edge does not take: for a knife pleat two of its three segments, for a box
    /// pleat four of its six.
    pub fn intake(&self) -> Vec<usize> {
        let knife = |p: &[usize], forward: bool| match forward {
            true => [p[1], p[2]],
            false => [p[0], p[1]],
        };
        match self.kind {
            PleatKind::Knife => knife(&self.points, !self.reverse).to_vec(),
            PleatKind::Box => [
                knife(&self.points[..4], self.reverse),
                knife(&self.points[3..], !self.reverse),
            ]
            .concat(),
        }
    }
}

/// A named span of an outline: from the point at `from` to the point at `to` (outline indices),
/// in outline order.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeDef {
    pub name: String,
    pub from: usize,
    pub to: usize,
}

/// Where a piece goes on the avatar: an arrangement point, the distance from its cylinder and a
/// shift on it (cm).
#[derive(Debug, Clone, PartialEq)]
pub struct PlacementDef {
    pub point: String,
    pub offset: Option<f64>,
    /// x around the cylinder and y up, cm: numbers or formulas (a detail piece goes where the
    /// template's points are: a neckband at the neck).
    pub shift: [Quantity; 2],
}

/// A notch on an edge, `at` cm from the edge's start along it.
#[derive(Debug, Clone, PartialEq)]
pub struct NotchDef {
    pub edge: usize,
    pub at: Quantity,
}

/// One cut piece of a template piece: its key (the seams name it), whether it is the mirror image
/// (the other one of a pair), and its placement.
#[derive(Debug, Clone, PartialEq)]
pub struct CopyDef {
    pub key: String,
    pub mirror: bool,
    pub placement: Option<PlacementDef>,
}

/// A piece of a template.
#[derive(Debug, Clone, PartialEq)]
pub struct PieceDef {
    pub key: String,
    pub outline: Vec<OutlineEntry>,
    pub edges: Vec<EdgeDef>,
    /// The fold segment: the index of its start point in the outline.
    pub fold: Option<usize>,
    pub allowance: f64,
    /// Edge index and seam allowance, cm (a number or a formula: a band's free edge folds back
    /// its width).
    pub edge_allowances: Vec<(usize, Quantity)>,
    /// Edge index and the elastic along it (v2 ticket 37): its length as a share of the edge's,
    /// 0.6 to 1 (1: none).
    pub edge_elastics: Vec<(usize, Quantity)>,
    /// The interfacing of the whole piece (v2 ticket 27).
    pub interfacing: Option<crate::interfacing::Weight>,
    /// Interfaced strips: edge index, width (cm) and weight.
    pub strips: Vec<(usize, Quantity, crate::interfacing::Weight)>,
    /// `"interfacingNotDraped": true`: the pattern has the interfacing, the 3D view does not.
    pub interfacing_not_draped: bool,
    /// The piece takes a lining (v2 ticket 27): the edges it is sewn on, and its hem edge.
    pub lining: Option<(Vec<usize>, Option<usize>)>,
    pub notches: Vec<NotchDef>,
    pub grain: f64,
    /// A library fabric (its key) for this piece; else the template's.
    pub fabric: Option<String>,
    /// The piece is cut from this fabric and not from the design's ("ownFabric").
    pub own_fabric: bool,
    /// The pieces that are cut: one (the piece itself, with its key) or more (a pair of sleeves).
    pub copies: Vec<CopyDef>,
    /// Darts (v2 ticket 06): each the outline indices of its start, apex and end, which follow
    /// each other. The engine sews the two legs to each other (ticket 47).
    pub darts: Vec<[usize; 3]>,
    pub pleats: Vec<PleatDef>,
    /// The piece is cut only if the choice option has this choice (v2 ticket 06: a zip or an
    /// elastic waist): the option and the choice. A seam goes with its pieces.
    pub when: Vec<(String, String)>,
    /// How many of each cut piece the garment needs (v2 ticket 07: a collar stand is cut two
    /// times, the outer one and its facing). The solver and the 3D view have one.
    pub cut: u32,
    /// The layer a new piece starts with (v2 ticket 07: a collar lies on the garment), 0 to
    /// [`crate::layer::MAX_LAYER`].
    pub layer: u32,
    /// The mesh edge length a new piece starts with, cm (v2 ticket 18: a finer mesh for a ruffle,
    /// so that it has vertices to fold with); `None`: the engine's default.
    pub mesh_edge: Option<f64>,
    pub source: SourceRef,
}

/// An edge that other pieces take over for one choice (v2 ticket 07: the yoke of a shirt cuts
/// the back into two pieces), or always (no `when`; v2 ticket 18: a side slit leaves only the
/// part of the side seam above it). The seams on the edge go to `parts`, in their order along the edge.
/// With two or more parts, the other side of such a seam is split at the same fractions of its
/// length.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitDef {
    /// The option and the choice for which the parts take the edge over; `None`: always.
    pub when: Option<(String, String)>,
    /// Indices into [`Template::pieces`] and its `edges`.
    pub piece: usize,
    pub edge: usize,
    pub parts: Vec<SideDef>,
}

/// One side of a seam: an edge of a cut piece, on its drawn or mirrored half, run forward (from
/// the edge's first point to its second) or reversed.
#[derive(Debug, Clone, PartialEq)]
pub struct SideDef {
    /// Indices into [`Template::pieces`], the piece's `copies` and its `edges`.
    pub piece: usize,
    pub copy: usize,
    pub edge: usize,
    pub mirrored: bool,
    pub reverse: bool,
    /// The side is a whole named line inside the piece (v2 ticket 26), an index into
    /// [`Template::marks`]; `edge` is then 0 and means nothing.
    pub mark: Option<usize>,
}

/// A seam: the start of side A is sewn to the start of side B, the end to the end.
#[derive(Debug, Clone, PartialEq)]
pub struct SeamDef {
    pub a: SideDef,
    pub b: SideDef,
    /// The length that side A has more than side B (cm; below 0: A is shorter, a band that is
    /// stretched on), as a range the method plans. `None`: the sides are as long as each other.
    pub ease: Option<EaseDef>,
    /// The sides are buttoned together on the garment, not sewn (a button front). The cloth joins
    /// them as it does a seam; the tech pack must not list them as one (v2 ticket 13).
    pub closure: bool,
}

/// The planned ease of a seam: side A minus side B, from `min` to `max` (cm).
#[derive(Debug, Clone, PartialEq)]
pub struct EaseDef {
    pub min: Quantity,
    pub max: Quantity,
    pub source: SourceRef,
}

/// The kinds of place where a detail attaches to a template (ticket 05).
pub const ATTACH_KINDS: [&str; 7] = [
    "neckline",
    "armhole",
    "waist",
    "side",
    "hem",
    "chestPocket",
    "pocket",
];

/// An attach point of a template: where details of one kind go (ticket 05).
#[derive(Debug, Clone, PartialEq)]
pub struct AttachDef {
    /// One of [`ATTACH_KINDS`]; a template has one attach point of each kind at most.
    pub kind: String,
    /// The edges (`front.neckline`) that the detail's outlines and seams are made at.
    pub edges: Vec<String>,
    /// The values (names of the template's `values`) that a detail of this kind may set.
    pub set: Vec<String>,
    /// The detail (its id) that a new design starts with, if any.
    pub start: Option<String>,
    /// The garment is open at this place (v2 ticket 07: the neckline of a shirt with a button
    /// front). Only the details that have parts for an open place (`"open"`) go there.
    pub opening: bool,
}

/// A checked template.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub id: String,
    pub version: u32,
    /// The library fabric of the pieces (a preset key), if the template has one.
    pub fabric: Option<String>,
    pub sources: BTreeMap<String, Source>,
    pub measurements: Vec<Measurement>,
    pub options: Vec<TemplateOption>,
    pub values: Vec<ValueDef>,
    pub points: Vec<PointDef>,
    pub pieces: Vec<PieceDef>,
    pub seams: Vec<SeamDef>,
    /// Where details attach (ticket 05).
    pub attach: Vec<AttachDef>,
    /// The handles of the number options on the garment (v2 ticket 08).
    pub handles: Vec<HandleDef>,
    /// The trims it declares (v2 ticket 17, `trim.rs`).
    pub trims: Vec<TrimDef>,
    /// Edges that other pieces take over for a choice (v2 ticket 07).
    pub splits: Vec<SplitDef>,
    /// Marks inside pieces (v2 ticket 18).
    pub marks: Vec<MarkDef>,
    /// The choice that an option takes for a man's size chart instead of its default
    /// (`"maleDefault"`, v2 ticket 35).
    pub male_defaults: BTreeMap<String, String>,
    /// A new size starts the cloth from its placement (`"remakeFromPlacement": true`, v2 ticket
    /// 35): carried over from the smaller body, a deep armhole stays caught under the shoulder.
    pub remake_from_placement: bool,
    /// A garment that takes no lining says why (`"noLining"`, v2 ticket 35): the key of the
    /// app's message.
    pub no_lining: Option<String>,
    /// The file's JSON, kept to add details to it ([`Template::with_details`]).
    pub(crate) json: Value,
    /// The dependency graph's nodes in an order where each comes after the ones it uses.
    pub(crate) order: Vec<Node>,
    /// What each name refers to (`front.armhole` for an edge).
    pub(crate) names: HashMap<String, Node>,
}

/// A thing with a value in a template: what a name refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Node {
    Measurement(usize),
    Option(usize),
    Value(usize),
    Point(usize),
    /// An edge of a piece: its length.
    Edge(usize, usize),
}

impl Template {
    /// The "worn" object of the piece `key` if it is worn round the neck (v2 ticket 35).
    pub(crate) fn worn(&self, key: &str) -> Option<&Value> {
        self.json
            .get("pieces")?
            .as_array()?
            .iter()
            .find(|piece| piece.get("key").and_then(Value::as_str) == Some(key))?
            .get("worn")
    }

    /// Reads and checks a template file.
    pub fn parse(text: &str) -> Result<Template, TemplateError> {
        let value: Value = serde_json::from_str(text)
            .map_err(|e| format_error("template", format!("not valid JSON: {e}")))?;
        Template::from_json(&value)
    }

    /// Checks a template file's JSON.
    pub fn from_json(value: &Value) -> Result<Template, TemplateError> {
        let root = Fields::object(value, "template")?;
        if root.string("format")? != TEMPLATE_FORMAT {
            return Err(format_error("format", format!("not \"{TEMPLATE_FORMAT}\"")));
        }
        let format_version = root.uint("formatVersion")?;
        if format_version != TEMPLATE_FORMAT_VERSION {
            return Err(format_error(
                "formatVersion",
                format!(
                    "this engine reads format version {TEMPLATE_FORMAT_VERSION}, not {format_version}"
                ),
            ));
        }
        let id = root.string("id")?.to_owned();
        check_key(&id, "id")?;
        let version = u32::try_from(root.uint("version")?)
            .map_err(|_| format_error("version", "too large"))?;
        let fabric = root.optional_string("fabric")?.map(str::to_owned);
        if let Some(key) = &fabric {
            check_fabric(key, "fabric")?;
        }
        let sources = parse_sources(root.optional("sources"), "sources")?;
        let mut builder = Builder {
            sources: &sources,
            names: HashMap::new(),
            choices: HashMap::new(),
            male_defaults: BTreeMap::new(),
        };
        let measurements = builder.measurements(root.array("measurements")?)?;
        let options = builder.options(root.optional_array("options")?)?;
        let values = builder.values(root.optional_array("values")?)?;
        let points = builder.points(root.optional_array("points")?)?;
        let pieces = builder.pieces(root.array("pieces")?, &points)?;
        let attach = attach_points(root.optional_array("attach")?, &values, &pieces)?;
        let handles = handle::parse(root.optional_array("options")?, &pieces)?;
        let trims = builder.trims(root.optional_array("trims")?, &pieces)?;
        let splits = builder.splits(root.optional_array("splits")?, &pieces)?;
        let marks = builder.marks(root.optional_array("marks")?, &pieces, &points)?;
        let seams = builder.seams(root.optional_array("seams")?, &pieces, &marks)?;
        root.no_other(&[
            "format",
            "formatVersion",
            "id",
            "version",
            "fabric",
            "sources",
            "measurements",
            "options",
            "values",
            "points",
            "pieces",
            "seams",
            "attach",
            "trims",
            "splits",
            "marks",
            "remakeFromPlacement",
            "noLining",
        ])?;
        let mut template = Template {
            id,
            version,
            fabric,
            sources: sources.clone(),
            measurements,
            options,
            values,
            points,
            pieces,
            seams,
            attach,
            handles,
            trims,
            splits,
            marks,
            male_defaults: std::mem::take(&mut builder.male_defaults),
            remake_from_placement: root.optional_bool("remakeFromPlacement")?.unwrap_or(false),
            no_lining: root.optional_string("noLining")?.map(str::to_owned),
            json: value.clone(),
            order: Vec::new(),
            names: HashMap::new(),
        };
        template.order = builder.order(&template)?;
        template.names = builder.names;
        Ok(template)
    }

    /// The catalog keys of the template's texts (the app's tests check that both catalogs have
    /// them): its name, its options and choices, its pieces, measurements, values and edges.
    pub fn text_keys(&self) -> Vec<String> {
        let mut keys = vec![format!("template.{}", self.id)];
        keys.extend(self.no_lining.clone());
        for option in &self.options {
            keys.push(format!("designOption.{}", option.name));
            if let OptionKind::Choice { choices, .. } = &option.kind {
                keys.extend(
                    choices
                        .iter()
                        .map(|c| format!("designChoice.{}.{c}", option.name)),
                );
            }
        }
        for piece in &self.pieces {
            keys.extend(
                piece
                    .copies
                    .iter()
                    .map(|c| format!("designPiece.{}", c.key)),
            );
        }
        keys.extend(
            self.measurements
                .iter()
                .map(|m| format!("measurement.{}", m.name())),
        );
        // The names that "How it is drafted" shows (ticket 14): values, pieces and edges.
        keys.extend(
            self.values
                .iter()
                .map(|v| format!("designValue.{}", v.name)),
        );
        for piece in &self.pieces {
            keys.push(format!("designPiece.{}", piece.key));
            keys.extend(piece.edges.iter().map(|e| format!("designEdge.{}", e.name)));
        }
        keys.extend(self.trims.iter().map(|t| format!("designTrim.{}", t.key)));
        keys
    }

    /// The library fabrics that the pieces use (preset keys, each once).
    pub fn fabric_presets(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for piece in &self.pieces {
            if let Some(key) = piece.fabric.as_deref().or(self.fabric.as_deref())
                && !out.contains(&key)
            {
                out.push(key);
            }
        }
        out
    }

    /// The option with this name.
    pub fn option(&self, name: &str) -> Option<&TemplateOption> {
        self.options.iter().find(|o| o.name == name)
    }
}

/// The names a template defines and what they refer to, while it is checked.
struct Builder<'a> {
    sources: &'a BTreeMap<String, Source>,
    names: HashMap<String, Node>,
    /// The choices of each choice option.
    choices: HashMap<String, Vec<String>>,
    male_defaults: BTreeMap<String, String>,
}

impl Builder<'_> {
    fn define(&mut self, name: &str, node: Node, at: &str) -> Result<(), TemplateError> {
        if !matches!(node, Node::Edge(..)) {
            check_name(name, at)?;
        }
        if self.names.insert(name.to_owned(), node).is_some() {
            return Err(invalid(
                at,
                format!("the name '{name}' is defined two times"),
            ));
        }
        Ok(())
    }

    fn measurements(&mut self, list: &[Value]) -> Result<Vec<Measurement>, TemplateError> {
        let mut out = Vec::new();
        for (i, value) in list.iter().enumerate() {
            let at = format!("measurements[{i}]");
            let name = value
                .as_str()
                .ok_or_else(|| format_error(&at, "a measurement is a text"))?;
            let measurement = Measurement::from_name(name).ok_or_else(|| {
                let names: Vec<&str> = Measurement::ALL.iter().map(|m| m.name()).collect();
                invalid(
                    &at,
                    format!(
                        "'{name}' is not a measurement (the measurements are {})",
                        names.join(", ")
                    ),
                )
            })?;
            self.define(name, Node::Measurement(out.len()), &at)?;
            out.push(measurement);
        }
        Ok(out)
    }

    fn options(&mut self, list: &[Value]) -> Result<Vec<TemplateOption>, TemplateError> {
        let mut out = Vec::new();
        for (i, value) in list.iter().enumerate() {
            let fields = Fields::object(value, &format!("options[{i}]"))?;
            let name = fields.string("name")?.to_owned();
            let at = format!("options.{name}");
            let fields = fields.at(&at);
            self.define(&name, Node::Option(out.len()), &at)?;
            let kind = if let Some(choices) = fields.optional("choices") {
                let choices: Vec<String> = choices
                    .as_array()
                    .ok_or_else(|| format_error(format!("{at}.choices"), "a list of texts"))?
                    .iter()
                    .map(|c| {
                        let c = c.as_str().ok_or_else(|| {
                            format_error(format!("{at}.choices"), "a list of texts")
                        })?;
                        check_name(c, &format!("{at}.choices"))?;
                        Ok(c.to_owned())
                    })
                    .collect::<Result<_, TemplateError>>()?;
                if choices.len() < 2 {
                    return Err(invalid(
                        format!("{at}.choices"),
                        "an option has 2 or more choices",
                    ));
                }
                let default = fields.string("default")?.to_owned();
                if !choices.contains(&default) {
                    return Err(invalid(
                        format!("{at}.default"),
                        format!("'{default}' is not one of the choices"),
                    ));
                }
                if let Some(male) = fields.optional_string("maleDefault")? {
                    if !choices.iter().any(|c| c == male) {
                        return Err(invalid(
                            format!("{at}.maleDefault"),
                            format!("'{male}' is not one of the choices"),
                        ));
                    }
                    self.male_defaults.insert(name.clone(), male.to_owned());
                }
                fields.no_other(&["name", "choices", "default", "maleDefault"])?;
                self.choices.insert(name.clone(), choices.clone());
                OptionKind::Choice { choices, default }
            } else {
                let quantity = |field: &str| {
                    let value = fields.get(field)?;
                    self.quantity(value, &format!("{at}.{field}"))
                };
                let (min, max, default) =
                    (quantity("min")?, quantity("max")?, quantity("default")?);
                let step = match fields.optional("step") {
                    None => 0.5,
                    Some(step) => step
                        .as_f64()
                        .filter(|s| *s > 0.0)
                        .ok_or_else(|| format_error(format!("{at}.step"), "a number above 0"))?,
                };
                let percent = match fields.optional("unit").map(|u| u.as_str()) {
                    None => false,
                    Some(Some("%")) => true,
                    Some(_) => return Err(format_error(format!("{at}.unit"), "\"%\"")),
                };
                fields.no_other(&["name", "min", "max", "default", "step", "handle", "unit"])?;
                OptionKind::Number {
                    min,
                    max,
                    default,
                    step,
                    percent,
                }
            };
            out.push(TemplateOption { name, kind });
        }
        Ok(out)
    }

    fn values(&mut self, list: &[Value]) -> Result<Vec<ValueDef>, TemplateError> {
        let mut out = Vec::new();
        for (i, value) in list.iter().enumerate() {
            let fields = Fields::object(value, &format!("values[{i}]"))?;
            let name = fields.string("name")?.to_owned();
            let at = format!("values.{name}");
            let fields = fields.at(&at);
            self.define(&name, Node::Value(out.len()), &at)?;
            let value = self.quantity(fields.get("value")?, &format!("{at}.value"))?;
            let source = self.source(fields.optional("source"), &format!("{at}.source"))?;
            fields.no_other(&["name", "value", "source"])?;
            out.push(ValueDef {
                name,
                value,
                source,
            });
        }
        Ok(out)
    }

    fn points(&mut self, list: &[Value]) -> Result<Vec<PointDef>, TemplateError> {
        let mut out = Vec::new();
        for (i, value) in list.iter().enumerate() {
            let fields = Fields::object(value, &format!("points[{i}]"))?;
            let name = fields.string("name")?.to_owned();
            let at = format!("points.{name}");
            let fields = fields.at(&at);
            self.define(&name, Node::Point(out.len()), &at)?;
            let x = self.quantity(fields.get("x")?, &format!("{at}.x"))?;
            let y = self.quantity(fields.get("y")?, &format!("{at}.y"))?;
            let source = self.source(fields.optional("source"), &format!("{at}.source"))?;
            fields.no_other(&["name", "x", "y", "source"])?;
            out.push(PointDef { name, x, y, source });
        }
        Ok(out)
    }

    fn pieces(
        &mut self,
        list: &[Value],
        points: &[PointDef],
    ) -> Result<Vec<PieceDef>, TemplateError> {
        let mut out: Vec<PieceDef> = Vec::new();
        let mut copy_keys: Vec<String> = Vec::new();
        for (i, value) in list.iter().enumerate() {
            let fields = Fields::object(value, &format!("pieces[{i}]"))?;
            let key = fields.string("key")?.to_owned();
            let at = format!("pieces.{key}");
            let fields = fields.at(&at);
            check_name(&key, &at)?;
            if out.iter().any(|p| p.key == key) {
                return Err(invalid(&at, format!("two pieces have the key '{key}'")));
            }
            let outline =
                self.outline(fields.array("outline")?, points, &format!("{at}.outline"))?;
            let index_of = |name: &str, at: &str| {
                outline
                    .iter()
                    .position(|e| e.point == name)
                    .ok_or_else(|| invalid(at, format!("'{name}' is not a point of the outline")))
            };
            let mut edges = Vec::new();
            if let Some(map) = fields.optional("edges") {
                let map = map
                    .as_object()
                    .ok_or_else(|| format_error(format!("{at}.edges"), "an object"))?;
                for (name, span) in map {
                    let at_edge = format!("{at}.edges.{name}");
                    check_name(name, &at_edge)?;
                    let [from, to] = point_pair(span, &at_edge)?;
                    let (from, to) = (index_of(from, &at_edge)?, index_of(to, &at_edge)?);
                    if from == to {
                        return Err(invalid(&at_edge, "an edge goes from one point to another"));
                    }
                    edges.push(EdgeDef {
                        name: name.clone(),
                        from,
                        to,
                    });
                    self.define(
                        &format!("{key}.{name}"),
                        Node::Edge(out.len(), edges.len() - 1),
                        &at_edge,
                    )?;
                }
            }
            let fold = match fields.optional("fold") {
                None => None,
                Some(span) => {
                    let at_fold = format!("{at}.fold");
                    let [from, to] = point_pair(span, &at_fold)?;
                    let (from, to) = (index_of(from, &at_fold)?, index_of(to, &at_fold)?);
                    if to != (from + 1) % outline.len() {
                        return Err(invalid(
                            &at_fold,
                            "the fold is one outline segment: from a point to the next",
                        ));
                    }
                    if outline[from].curve.is_some() {
                        return Err(invalid(&at_fold, "the fold segment is straight (no curve)"));
                    }
                    Some(from)
                }
            };
            let allowance = match fields.optional("allowance") {
                None => 1.0,
                Some(v) => allowance_value(v, &format!("{at}.allowance"))?,
            };
            let mut edge_allowances = Vec::new();
            if let Some(map) = fields.optional("edgeAllowances") {
                let map = map
                    .as_object()
                    .ok_or_else(|| format_error(format!("{at}.edgeAllowances"), "an object"))?;
                for (name, width) in map {
                    let at_a = format!("{at}.edgeAllowances.{name}");
                    let edge = edges.iter().position(|e| &e.name == name).ok_or_else(|| {
                        invalid(&at_a, format!("'{name}' is not an edge of the piece"))
                    })?;
                    edge_allowances.push((edge, self.quantity(width, &at_a)?));
                }
            }
            let mut edge_elastics = Vec::new();
            if let Some(map) = fields.optional("elastic") {
                let map = map
                    .as_object()
                    .ok_or_else(|| format_error(format!("{at}.elastic"), "an object"))?;
                for (name, ratio) in map {
                    let at_a = format!("{at}.elastic.{name}");
                    let edge = edges.iter().position(|e| &e.name == name).ok_or_else(|| {
                        invalid(&at_a, format!("'{name}' is not an edge of the piece"))
                    })?;
                    edge_elastics.push((edge, self.quantity(ratio, &at_a)?));
                }
            }
            let weight = |v: &Value, at: &str| {
                serde_json::from_value::<crate::interfacing::Weight>(v.clone())
                    .map_err(|_| format_error(at, "\"light\", \"medium\" or \"firm\""))
            };
            let interfacing = fields
                .optional("interfacing")
                .map(|v| weight(v, &format!("{at}.interfacing")))
                .transpose()?;
            let mut strips = Vec::new();
            for (s, strip) in fields.optional_array("interfacedEdges")?.iter().enumerate() {
                let at_s = format!("{at}.interfacedEdges[{s}]");
                let strip_fields = Fields::object(strip, &at_s)?;
                let name = strip_fields.string("edge")?;
                let edge = edges.iter().position(|e| e.name == name).ok_or_else(|| {
                    invalid(&at_s, format!("'{name}' is not an edge of the piece"))
                })?;
                let width = self.quantity(strip_fields.get("width")?, &format!("{at_s}.width"))?;
                let of = weight(strip_fields.get("weight")?, &format!("{at_s}.weight"))?;
                strip_fields.no_other(&["edge", "width", "weight"])?;
                strips.push((edge, width, of));
            }
            let interfacing_not_draped = match fields.optional("interfacingNotDraped") {
                None => false,
                Some(v) => v.as_bool().ok_or_else(|| {
                    format_error(format!("{at}.interfacingNotDraped"), "true or false")
                })?,
            };
            let lining = match fields.optional("lining") {
                None => None,
                Some(value) => {
                    let at_l = format!("{at}.lining");
                    let lining = Fields::object(value, &at_l)?;
                    let edge = |v: &Value| {
                        v.as_str()
                            .and_then(|name| edges.iter().position(|e| e.name == name))
                            .ok_or_else(|| {
                                invalid(&at_l, format!("{v} is not an edge of the piece"))
                            })
                    };
                    let sewn = lining
                        .optional_array("sewn")?
                        .iter()
                        .map(edge)
                        .collect::<Result<Vec<_>, _>>()?;
                    let hem = lining.optional("hem").map(edge).transpose()?;
                    lining.no_other(&["sewn", "hem"])?;
                    Some((sewn, hem))
                }
            };
            let mut notches = Vec::new();
            for (n, notch) in fields.optional_array("notches")?.iter().enumerate() {
                let at_n = format!("{at}.notches[{n}]");
                let notch_fields = Fields::object(notch, &at_n)?;
                let name = notch_fields.string("edge")?;
                let edge = edges.iter().position(|e| e.name == name).ok_or_else(|| {
                    invalid(&at_n, format!("'{name}' is not an edge of the piece"))
                })?;
                let at_value = self.quantity(notch_fields.get("at")?, &format!("{at_n}.at"))?;
                notch_fields.no_other(&["edge", "at"])?;
                notches.push(NotchDef { edge, at: at_value });
            }
            let grain = match fields.optional("grain") {
                None => 0.0,
                Some(g) => g
                    .as_f64()
                    .filter(|g| g.abs() <= 90.0)
                    .ok_or_else(|| format_error(format!("{at}.grain"), "degrees from -90 to 90"))?,
            };
            let fabric = fields.optional_string("fabric")?.map(str::to_owned);
            let own_fabric = fields.optional_bool("ownFabric")?.unwrap_or(false);
            if let Some(key) = &fabric {
                check_fabric(key, &format!("{at}.fabric"))?;
            }
            let piece_placement = match fields.optional("placement") {
                None => None,
                Some(p) => Some(self.placement(p, &format!("{at}.placement"))?),
            };
            let copies = match fields.optional("copies") {
                None => vec![CopyDef {
                    key: key.clone(),
                    mirror: false,
                    placement: piece_placement,
                }],
                Some(list) => {
                    if piece_placement.is_some() {
                        return Err(invalid(
                            &at,
                            "a piece with copies gives each copy its placement",
                        ));
                    }
                    let list = list
                        .as_array()
                        .filter(|l| !l.is_empty())
                        .ok_or_else(|| format_error(format!("{at}.copies"), "a list of copies"))?;
                    let mut copies = Vec::new();
                    for (c, copy) in list.iter().enumerate() {
                        let at_c = format!("{at}.copies[{c}]");
                        let copy_fields = Fields::object(copy, &at_c)?;
                        let copy_key = copy_fields.string("key")?.to_owned();
                        check_name(&copy_key, &at_c)?;
                        let mirror = copy_fields.optional_bool("mirror")?.unwrap_or(false);
                        let placement = match copy_fields.optional("placement") {
                            None => None,
                            Some(p) => Some(self.placement(p, &format!("{at_c}.placement"))?),
                        };
                        copy_fields.no_other(&["key", "mirror", "placement"])?;
                        copies.push(CopyDef {
                            key: copy_key,
                            mirror,
                            placement,
                        });
                    }
                    copies
                }
            };
            for copy in &copies {
                if copy_keys.contains(&copy.key) {
                    return Err(invalid(
                        &at,
                        format!("two cut pieces have the key '{}'", copy.key),
                    ));
                }
                copy_keys.push(copy.key.clone());
            }
            let mut darts: Vec<[usize; 3]> = Vec::new();
            for (d, dart) in fields.optional_array("darts")?.iter().enumerate() {
                let at_d = format!("{at}.darts[{d}]");
                let names = match dart.as_array().map(Vec::as_slice) {
                    Some([Value::String(a), Value::String(b), Value::String(c)]) => [a, b, c],
                    _ => {
                        return Err(format_error(
                            &at_d,
                            "three point names: [\"start\", \"apex\", \"end\"]",
                        ));
                    }
                };
                let n = outline.len();
                let [start, apex, end] = [
                    index_of(names[0], &at_d)?,
                    index_of(names[1], &at_d)?,
                    index_of(names[2], &at_d)?,
                ];
                if apex != (start + 1) % n || end != (apex + 1) % n {
                    return Err(invalid(
                        &at_d,
                        "the points of a dart follow each other in the outline: start, apex, end",
                    ));
                }
                // The segment before the dart, its two legs and the segment after it.
                for segment in [(start + n - 1) % n, start, apex, end] {
                    if outline[segment].curve.is_some() || fold == Some(segment) {
                        return Err(invalid(
                            &at_d,
                            "a dart is on a straight edge: no curve and no fold on its legs or beside them",
                        ));
                    }
                }
                if darts
                    .iter()
                    .any(|other| other.iter().any(|i| [start, apex, end].contains(i)))
                {
                    return Err(invalid(&at_d, "a point is in one dart only"));
                }
                darts.push([start, apex, end]);
            }
            let mut pleats = Vec::new();
            for (p, pleat) in fields.optional_array("pleats")?.iter().enumerate() {
                let at_p = format!("{at}.pleats[{p}]");
                let pleat_fields = Fields::object(pleat, &at_p)?;
                let kind = match pleat_fields.string("kind")? {
                    "knife" => PleatKind::Knife,
                    "box" => PleatKind::Box,
                    _ => return Err(format_error(format!("{at_p}.kind"), "\"knife\" or \"box\"")),
                };
                let points = pleat_fields
                    .array("points")?
                    .iter()
                    .map(|v| {
                        let name = v.as_str().ok_or_else(|| {
                            format_error(format!("{at_p}.points"), "a point name")
                        })?;
                        index_of(name, &at_p)
                    })
                    .collect::<Result<Vec<usize>, _>>()?;
                let n = outline.len();
                if points.len() != kind.point_count()
                    || points.windows(2).any(|w| w[1] != (w[0] + 1) % n)
                {
                    return Err(invalid(
                        &at_p,
                        "the points of a pleat follow each other in the outline: 4 for a knife pleat, 7 for a box pleat",
                    ));
                }
                // The segment before the pleat, its own and the segment after it.
                let before = (points[0] + n - 1) % n;
                if std::iter::once(before)
                    .chain(points.iter().copied())
                    .any(|i| outline[i].curve.is_some() || fold == Some(i))
                {
                    return Err(invalid(
                        &at_p,
                        "a pleat is on a straight edge: no curve and no fold on it or beside it",
                    ));
                }
                let length =
                    self.quantity(pleat_fields.get("length")?, &format!("{at_p}.length"))?;
                let reverse = pleat_fields.optional_bool("reverse")?.unwrap_or(false);
                let pressed = pleat_fields.optional_bool("pressed")?.unwrap_or(false);
                pleat_fields.no_other(&["kind", "points", "length", "reverse", "pressed"])?;
                pleats.push(PleatDef {
                    kind,
                    points,
                    reverse,
                    length,
                    pressed,
                });
            }
            // Cut only when every one of these options has this choice (v2 ticket 35).
            let when = match fields.optional("when") {
                None => Vec::new(),
                Some(value) => {
                    let at = format!("{at}.when");
                    match value.as_object().filter(|map| map.len() > 1) {
                        None => vec![self.when(value, &at)?],
                        Some(map) => map
                            .iter()
                            .map(|(option, choice)| {
                                let one = serde_json::json!({ option: choice });
                                self.when(&one, &at)
                            })
                            .collect::<Result<_, _>>()?,
                    }
                }
            };
            let cut = match fields.optional("cut") {
                None => 1,
                Some(v) => v
                    .as_u64()
                    .filter(|n| (1..=8).contains(n))
                    .ok_or_else(|| format_error(format!("{at}.cut"), "a number from 1 to 8"))?
                    as u32,
            };
            let layer = match fields.optional("layer") {
                None => 0,
                Some(v) => v
                    .as_u64()
                    .filter(|&n| n <= u64::from(crate::layer::MAX_LAYER))
                    .ok_or_else(|| format_error(format!("{at}.layer"), "a number from 0 to 9"))?
                    as u32,
            };
            // A piece of a detail that is worn round the neck (v2 ticket 21, `crate::worn`); the
            // engine reads it from the detail ([`detail::Detail::worn`]).
            if let Some(value) = fields.optional("worn") {
                let at = format!("{at}.worn");
                let worn = Fields::object(value, &at)?;
                worn.optional("slope")
                    .and_then(Value::as_f64)
                    .filter(|s| (0.0..=180.0).contains(s))
                    .ok_or_else(|| format_error(format!("{at}.slope"), "degrees from 0 to 180"))?;
                self.source(worn.optional("source"), &format!("{at}.source"))?;
                if let Some(v) = worn.optional("stand") {
                    v.as_f64()
                        .filter(|h| (0.0..=6.0).contains(h))
                        .ok_or_else(|| format_error(format!("{at}.stand"), "0 to 6 (cm)"))?;
                }
                worn.no_other(&["slope", "stand", "source"])?;
            }
            let mesh_edge = match fields.optional("meshEdge") {
                None => None,
                Some(v) => Some(v.as_f64().filter(|h| (0.5..=5.0).contains(h)).ok_or_else(
                    || format_error(format!("{at}.meshEdge"), "a number from 0.5 to 5 (cm)"),
                )?),
            };
            let source = self.source(fields.optional("source"), &format!("{at}.source"))?;
            fields.no_other(&[
                "key",
                "outline",
                "edges",
                "fold",
                "allowance",
                "edgeAllowances",
                "elastic",
                "interfacing",
                "interfacedEdges",
                "interfacingNotDraped",
                "lining",
                "notches",
                "grain",
                "fabric",
                "ownFabric",
                "placement",
                "copies",
                "darts",
                "pleats",
                "when",
                "cut",
                "layer",
                "worn",
                "meshEdge",
                "source",
            ])?;
            out.push(PieceDef {
                key,
                outline,
                edges,
                fold,
                allowance,
                edge_allowances,
                edge_elastics,
                interfacing,
                strips,
                interfacing_not_draped,
                lining,
                notches,
                grain,
                fabric,
                own_fabric,
                copies,
                darts,
                pleats,
                when,
                cut,
                layer,
                mesh_edge,
                source,
            });
        }
        if out.is_empty() {
            return Err(invalid("pieces", "a template has one piece or more"));
        }
        Ok(out)
    }

    fn outline(
        &mut self,
        list: &[Value],
        points: &[PointDef],
        at: &str,
    ) -> Result<Vec<OutlineEntry>, TemplateError> {
        let mut out: Vec<OutlineEntry> = Vec::new();
        for (i, entry) in list.iter().enumerate() {
            let at_entry = format!("{at}[{i}]");
            let (name, curve) = match entry {
                Value::String(name) => (name.as_str(), None),
                Value::Object(_) => {
                    let fields = Fields::object(entry, &at_entry)?;
                    let name = fields.string("point")?;
                    let curve = match fields.optional("curve") {
                        None | Some(Value::Null) => None,
                        Some(curve) => {
                            let at_curve = format!("{at}.{name}.curve");
                            let c = Fields::object(curve, &at_curve)?;
                            let start =
                                self.quantity(c.get("start")?, &format!("{at_curve}.start"))?;
                            let end = self.quantity(c.get("end")?, &format!("{at_curve}.end"))?;
                            let start_length = c
                                .optional("startLength")
                                .map(|v| self.quantity(v, &format!("{at_curve}.startLength")))
                                .transpose()?;
                            let end_length = c
                                .optional("endLength")
                                .map(|v| self.quantity(v, &format!("{at_curve}.endLength")))
                                .transpose()?;
                            let source =
                                self.source(c.optional("source"), &format!("{at_curve}.source"))?;
                            c.no_other(&["start", "end", "startLength", "endLength", "source"])?;
                            Some(CurveDef {
                                start,
                                end,
                                start_length,
                                end_length,
                                source,
                            })
                        }
                    };
                    fields.no_other(&["point", "curve"])?;
                    (name, curve)
                }
                _ => {
                    return Err(format_error(
                        &at_entry,
                        "a point name, or { \"point\": …, \"curve\": … }",
                    ));
                }
            };
            let index = points.iter().position(|p| p.name == name).ok_or_else(|| {
                invalid(
                    &at_entry,
                    format!("'{name}' is not a point of the template"),
                )
            })?;
            if out.iter().any(|e| e.point == name) {
                return Err(invalid(
                    &at_entry,
                    format!("the point '{name}' is two times in the outline"),
                ));
            }
            out.push(OutlineEntry {
                point: name.to_owned(),
                index,
                curve,
            });
        }
        if out.len() < 3 {
            return Err(invalid(at, "an outline has 3 points or more"));
        }
        Ok(out)
    }

    fn seams(
        &mut self,
        list: &[Value],
        pieces: &[PieceDef],
        marks: &[MarkDef],
    ) -> Result<Vec<SeamDef>, TemplateError> {
        let mut out = Vec::new();
        for (i, seam) in list.iter().enumerate() {
            let at = format!("seams[{i}]");
            let fields = Fields::object(seam, &at)?;
            let side =
                |field: &str| side(fields.get(field)?, pieces, marks, &format!("{at}.{field}"));
            let (a, b) = (side("a")?, side("b")?);
            let ease = match fields.optional("ease") {
                None => None,
                Some(value) => Some(self.ease(value, &format!("{at}.ease"))?),
            };
            let closure = fields.optional_bool("closure")?.unwrap_or(false);
            fields.no_other(&["a", "b", "ease", "closure"])?;
            for (s, name) in [(&a, "a"), (&b, "b")] {
                if s.mirrored && pieces[s.piece].fold.is_none() {
                    return Err(invalid(
                        format!("{at}.{name}"),
                        "a mirrored side needs a piece with a fold",
                    ));
                }
            }
            out.push(SeamDef {
                a,
                b,
                ease,
                closure,
            });
        }
        Ok(out)
    }

    /// `[{ "when": { "yoke": "yoke" }, "edge": "back.armhole", "parts": [ "…", "…" ] }]`.
    fn splits(
        &mut self,
        list: &[Value],
        pieces: &[PieceDef],
    ) -> Result<Vec<SplitDef>, TemplateError> {
        let mut out = Vec::new();
        for (i, value) in list.iter().enumerate() {
            let at = format!("splits[{i}]");
            let fields = Fields::object(value, &at)?;
            let when = fields
                .optional("when")
                .map(|v| self.when(v, &format!("{at}.when")))
                .transpose()?;
            let edge = side(fields.get("edge")?, pieces, &[], &format!("{at}.edge"))?;
            let parts = fields
                .array("parts")?
                .iter()
                .map(|p| side(p, pieces, &[], &format!("{at}.parts")))
                .collect::<Result<Vec<_>, _>>()?;
            fields.no_other(&["when", "edge", "parts"])?;
            if parts.is_empty() {
                return Err(format_error(format!("{at}.parts"), "one edge or more"));
            }
            out.push(SplitDef {
                when,
                piece: edge.piece,
                edge: edge.edge,
                parts,
            });
        }
        Ok(out)
    }

    fn trims(
        &mut self,
        list: &[Value],
        pieces: &[PieceDef],
    ) -> Result<Vec<TrimDef>, TemplateError> {
        trim::parse(
            list,
            pieces,
            |value, at| self.quantity(value, at),
            |value, at| self.source(value, at).map(drop),
        )
    }

    /// `{ "on": "front", "through": ["PkA", "PkB"] }` or `{ "on": "skirtFront", "edge": "side",
    /// "from": 4, "to": 19, "inset": 1, "notches": true }`. `on` names a cut piece.
    fn marks(
        &mut self,
        list: &[Value],
        pieces: &[PieceDef],
        points: &[PointDef],
    ) -> Result<Vec<MarkDef>, TemplateError> {
        let mut out = Vec::new();
        for (i, value) in list.iter().enumerate() {
            let at = format!("marks[{i}]");
            let fields = Fields::object(value, &at)?;
            let on = fields.string("on")?;
            let cut = |p: &PieceDef| p.copies.iter().position(|c| c.key == on);
            let drawn = |p: &PieceDef| {
                let c = p.copies.iter().position(|c| !c.mirror)?;
                (p.key == on).then_some(c)
            };
            let (piece, copy) = pieces
                .iter()
                .enumerate()
                .find_map(|(p, piece)| cut(piece).map(|c| (p, c)))
                .or_else(|| {
                    pieces
                        .iter()
                        .enumerate()
                        .find_map(|(p, piece)| drawn(piece).map(|c| (p, c)))
                })
                .ok_or_else(|| invalid(&at, format!("'{on}' is not a cut piece")))?;
            let line = if let Some(through) = fields.optional("through") {
                let through = through
                    .as_array()
                    .ok_or_else(|| format_error(format!("{at}.through"), "a list of points"))?
                    .iter()
                    .map(|v| {
                        v.as_str()
                            .and_then(|name| points.iter().position(|p| p.name == name))
                            .ok_or_else(|| {
                                invalid(format!("{at}.through"), format!("{v} is not a point"))
                            })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if through.len() < 2 {
                    return Err(format_error(format!("{at}.through"), "two points or more"));
                }
                fields.no_other(&["on", "through", "name", "fold", "turned"])?;
                MarkLine::Through(through)
            } else {
                let name = fields.string("edge")?;
                let edge = pieces[piece]
                    .edges
                    .iter()
                    .position(|e| e.name == name)
                    .ok_or_else(|| invalid(&at, format!("'{name}' is not an edge of '{on}'")))?;
                let from = self.quantity(fields.get("from")?, &format!("{at}.from"))?;
                let to = self.quantity(fields.get("to")?, &format!("{at}.to"))?;
                let inset = fields
                    .optional("inset")
                    .map(|v| self.quantity(v, &format!("{at}.inset")))
                    .transpose()?;
                let notches = fields.optional_bool("notches")?.unwrap_or(false);
                fields.no_other(&["on", "edge", "from", "to", "inset", "notches"])?;
                MarkLine::Edge {
                    edge,
                    from,
                    to,
                    inset,
                    notches,
                }
            };
            let name = fields
                .optional("name")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let fold = match fields.optional("fold") {
                None => 0.0,
                Some(v) => (v.as_f64().filter(|a| a.abs() <= 180.0))
                    .ok_or_else(|| format_error(format!("{at}.fold"), "-180 to 180 degrees"))?,
            };
            out.push(MarkDef {
                piece,
                copy,
                line,
                name,
                fold,
                turned: fields.optional_bool("turned")?.unwrap_or(false),
            });
        }
        Ok(out)
    }

    /// `{ "waist": "zip" }`: one choice option and one of its choices.
    fn when(&self, value: &Value, at: &str) -> Result<(String, String), TemplateError> {
        let entry = value
            .as_object()
            .filter(|map| map.len() == 1)
            .and_then(|map| map.iter().next())
            .and_then(|(option, choice)| Some((option.as_str(), choice.as_str()?)));
        let Some((option, choice)) = entry else {
            return Err(format_error(at, "{ \"option\": \"choice\" }"));
        };
        if !self
            .choices
            .get(option)
            .is_some_and(|choices| choices.iter().any(|c| c == choice))
        {
            return Err(invalid(
                at,
                format!("'{choice}' is not a choice of a choice option '{option}'"),
            ));
        }
        Ok((option.to_owned(), choice.to_owned()))
    }

    fn placement(&self, value: &Value, at: &str) -> Result<PlacementDef, TemplateError> {
        let fields = Fields::object(value, at)?;
        let point = fields.string("point")?.to_owned();
        if !toile_avatar::arrange::is_key(&point) {
            return Err(invalid(
                format!("{at}.point"),
                format!(
                    "'{point}' is not a placement point (they are {})",
                    toile_avatar::arrange::KEYS.join(", ")
                ),
            ));
        }
        let offset = match fields.optional("offset") {
            None => None,
            Some(v) => Some(
                v.as_f64()
                    .filter(|o| (0.0..=50.0).contains(o))
                    .ok_or_else(|| format_error(format!("{at}.offset"), "cm from 0 to 50"))?,
            ),
        };
        let zero = || Quantity::Formula {
            expr: Expr::Number(0.0),
            text: "0".to_owned(),
        };
        let shift = match fields.optional("shift") {
            None => [zero(), zero()],
            Some(v) => match v.as_array().map(Vec::as_slice) {
                Some([x, y]) => [
                    self.quantity(x, &format!("{at}.shift[0]"))?,
                    self.quantity(y, &format!("{at}.shift[1]"))?,
                ],
                _ => return Err(format_error(format!("{at}.shift"), "[x, y], cm")),
            },
        };
        fields.no_other(&["point", "offset", "shift"])?;
        Ok(PlacementDef {
            point,
            offset,
            shift,
        })
    }

    /// `{ "min": …, "max": …, "source": … }`: the planned ease of a seam, cm (side A minus B).
    fn ease(&self, value: &Value, at: &str) -> Result<EaseDef, TemplateError> {
        let fields = Fields::object(value, at)?;
        let min = self.quantity(fields.get("min")?, &format!("{at}.min"))?;
        let max = self.quantity(fields.get("max")?, &format!("{at}.max"))?;
        let source = self.source(fields.optional("source"), &format!("{at}.source"))?;
        fields.no_other(&["min", "max", "source"])?;
        Ok(EaseDef { min, max, source })
    }

    /// A number field: a number, a formula, or a table by a choice option.
    fn quantity(&self, value: &Value, at: &str) -> Result<Quantity, TemplateError> {
        match value {
            Value::Number(n) => Ok(Quantity::Formula {
                expr: Expr::Number(n.as_f64().unwrap_or(f64::NAN)),
                text: n.to_string(),
            }),
            Value::String(text) => {
                let expr =
                    Expr::parse(text).map_err(|e| error(at, TemplateErrorKind::Syntax(e)))?;
                self.check_names(&expr, at)?;
                Ok(Quantity::Formula {
                    expr,
                    text: text.clone(),
                })
            }
            Value::Object(map) => {
                let by = map.get("by").and_then(Value::as_str).ok_or_else(|| {
                    format_error(at, "a table has \"by\": the name of a choice option")
                })?;
                let choices = self.choices.get(by).ok_or_else(|| {
                    invalid(
                        at,
                        format!("'{by}' is not a choice option (defined before the table)"),
                    )
                })?;
                for key in map.keys() {
                    if key != "by" && !choices.contains(key) {
                        return Err(invalid(at, format!("'{key}' is not a choice of '{by}'")));
                    }
                }
                let mut entries = Vec::new();
                for choice in choices {
                    let at_entry = format!("{at}.{choice}");
                    let entry = map.get(choice).ok_or_else(|| {
                        invalid(at, format!("the table has no value for '{choice}'"))
                    })?;
                    let (inner, source) = match entry {
                        Value::Object(fields) => {
                            let f = Fields::object(entry, &at_entry)?;
                            f.no_other(&["value", "source"])?;
                            let source =
                                self.source(fields.get("source"), &format!("{at_entry}.source"))?;
                            (f.get("value")?, Some(source))
                        }
                        other => (other, None),
                    };
                    let Quantity::Formula { expr, text } = self.quantity(inner, &at_entry)? else {
                        return Err(invalid(&at_entry, "a table entry is a number or a formula"));
                    };
                    entries.push(TableEntry {
                        choice: choice.clone(),
                        expr,
                        text,
                        source,
                    });
                }
                Ok(Quantity::Table {
                    by: by.to_owned(),
                    entries,
                })
            }
            _ => Err(format_error(at, "a number, a formula (a text) or a table")),
        }
    }

    /// Every name of `expr` is a measurement, an option, a value, a point coordinate or an edge
    /// defined so far, or one defined later (checked in [`Builder::order`]). Here: the form.
    fn check_names(&self, expr: &Expr, at: &str) -> Result<(), TemplateError> {
        for name in expr.names() {
            if name.split('.').count() > 2 {
                return Err(error(at, TemplateErrorKind::UnknownName(name.to_owned())));
            }
        }
        Ok(())
    }

    /// The node that a name of a formula refers to.
    fn resolve(&self, name: &str, at: &str) -> Result<Node, TemplateError> {
        if let Some((base, member)) = name.split_once('.')
            && (member == "x" || member == "y")
            && let Some(node @ Node::Point(_)) = self.names.get(base)
        {
            return Ok(*node);
        }
        match self.names.get(name) {
            Some(Node::Point(_)) => Err(invalid(
                at,
                format!("'{name}' is a point: use {name}.x or {name}.y"),
            )),
            Some(node) => Ok(*node),
            None => Err(error(at, TemplateErrorKind::UnknownName(name.to_owned()))),
        }
    }

    fn source(&self, value: Option<&Value>, at: &str) -> Result<SourceRef, TemplateError> {
        source_ref(self.sources, value, at)
    }

    /// The nodes of the template in dependency order. An unknown name, a choice used as a number
    /// and a cycle are errors.
    fn order(&self, template: &Template) -> Result<Vec<Node>, TemplateError> {
        // The dependencies of each node, with where they are written.
        let mut nodes: Vec<(Node, String, Vec<Node>)> = Vec::new();
        let deps = |quantities: &[(&Quantity, String)]| -> Result<Vec<Node>, TemplateError> {
            let mut out = Vec::new();
            for (quantity, at) in quantities {
                let by = match quantity {
                    Quantity::Table { by, .. } => Some(by.as_str()),
                    Quantity::Formula { .. } => None,
                };
                for name in quantity.names() {
                    let node = self.resolve(name, at)?;
                    if let Node::Option(i) = node
                        && matches!(template.options[i].kind, OptionKind::Choice { .. })
                        && Some(name) != by
                    {
                        return Err(error(
                            at,
                            TemplateErrorKind::ChoiceAsNumber(name.to_owned()),
                        ));
                    }
                    out.push(node);
                }
            }
            Ok(out)
        };
        for (i, _) in template.measurements.iter().enumerate() {
            nodes.push((Node::Measurement(i), String::new(), Vec::new()));
        }
        for (i, option) in template.options.iter().enumerate() {
            let at = format!("options.{}", option.name);
            let list = match &option.kind {
                OptionKind::Choice { .. } => Vec::new(),
                OptionKind::Number {
                    min, max, default, ..
                } => deps(&[
                    (min, format!("{at}.min")),
                    (max, format!("{at}.max")),
                    (default, format!("{at}.default")),
                ])?,
            };
            nodes.push((Node::Option(i), at, list));
        }
        for (i, value) in template.values.iter().enumerate() {
            let at = format!("values.{}", value.name);
            let list = deps(&[(&value.value, format!("{at}.value"))])?;
            nodes.push((Node::Value(i), at, list));
        }
        for (i, point) in template.points.iter().enumerate() {
            let at = format!("points.{}", point.name);
            let list = deps(&[(&point.x, format!("{at}.x")), (&point.y, format!("{at}.y"))])?;
            nodes.push((Node::Point(i), at, list));
        }
        for (p, piece) in template.pieces.iter().enumerate() {
            // The curves' formulas: every edge over the segment uses them, and so do the
            // notches (checked here, with the piece's last node).
            for (e, edge) in piece.edges.iter().enumerate() {
                let at = format!("pieces.{}.edges.{}", piece.key, edge.name);
                let mut list = Vec::new();
                for index in span(edge.from, edge.to, piece.outline.len()) {
                    let entry = &piece.outline[index];
                    let next = &piece.outline[(index + 1) % piece.outline.len()];
                    list.push(Node::Point(entry.index));
                    list.push(Node::Point(next.index));
                    if let Some(curve) = &entry.curve {
                        let at_curve =
                            format!("pieces.{}.outline.{}.curve", piece.key, entry.point);
                        let mut quantities = vec![
                            (&curve.start, format!("{at_curve}.start")),
                            (&curve.end, format!("{at_curve}.end")),
                        ];
                        if let Some(l) = &curve.start_length {
                            quantities.push((l, format!("{at_curve}.startLength")));
                        }
                        if let Some(l) = &curve.end_length {
                            quantities.push((l, format!("{at_curve}.endLength")));
                        }
                        list.extend(deps(&quantities)?);
                    }
                }
                nodes.push((Node::Edge(p, e), at, list));
            }
            // Curves outside every edge and notches: their names must exist (they are
            // evaluated after every node).
            for entry in &piece.outline {
                if let Some(curve) = &entry.curve {
                    let at_curve = format!("pieces.{}.outline.{}.curve", piece.key, entry.point);
                    deps(&[
                        (&curve.start, format!("{at_curve}.start")),
                        (&curve.end, format!("{at_curve}.end")),
                    ])?;
                    for (l, f) in [
                        (&curve.start_length, "startLength"),
                        (&curve.end_length, "endLength"),
                    ] {
                        if let Some(l) = l {
                            deps(&[(l, format!("{at_curve}.{f}"))])?;
                        }
                    }
                }
            }
            for (n, notch) in piece.notches.iter().enumerate() {
                deps(&[(&notch.at, format!("pieces.{}.notches[{n}].at", piece.key))])?;
            }
            for (edge, width) in &piece.edge_allowances {
                deps(&[(
                    width,
                    format!(
                        "pieces.{}.edgeAllowances.{}",
                        piece.key, piece.edges[*edge].name
                    ),
                )])?;
            }
            for (edge, width, _) in &piece.strips {
                deps(&[(
                    width,
                    format!(
                        "pieces.{}.interfacedEdges.{}",
                        piece.key, piece.edges[*edge].name
                    ),
                )])?;
            }
            for copy in &piece.copies {
                if let Some(placement) = &copy.placement {
                    deps(&[
                        (
                            &placement.shift[0],
                            format!("pieces.{}.placement.shift[0]", copy.key),
                        ),
                        (
                            &placement.shift[1],
                            format!("pieces.{}.placement.shift[1]", copy.key),
                        ),
                    ])?;
                }
            }
        }
        for (i, seam) in template.seams.iter().enumerate() {
            if let Some(ease) = &seam.ease {
                deps(&[
                    (&ease.min, format!("seams[{i}].ease.min")),
                    (&ease.max, format!("seams[{i}].ease.max")),
                ])?;
            }
        }
        // Depth-first: a node goes after its dependencies; a node met again while its
        // dependencies are being placed closes a cycle.
        let index: HashMap<Node, usize> = nodes.iter().enumerate().map(|(i, n)| (n.0, i)).collect();
        let mut state = vec![0u8; nodes.len()]; // 0 new, 1 on the path, 2 placed
        let mut order = Vec::with_capacity(nodes.len());
        let mut path: Vec<usize> = Vec::new();
        fn visit(
            i: usize,
            nodes: &[(Node, String, Vec<Node>)],
            index: &HashMap<Node, usize>,
            state: &mut [u8],
            order: &mut Vec<Node>,
            path: &mut Vec<usize>,
            name: &dyn Fn(Node) -> String,
        ) -> Result<(), TemplateError> {
            match state[i] {
                2 => return Ok(()),
                1 => {
                    let start = path.iter().position(|&p| p == i).unwrap_or(0);
                    let mut names: Vec<String> =
                        path[start..].iter().map(|&p| name(nodes[p].0)).collect();
                    names.push(name(nodes[i].0));
                    return Err(error(nodes[i].1.clone(), TemplateErrorKind::Cycle(names)));
                }
                _ => {}
            }
            state[i] = 1;
            path.push(i);
            for dep in &nodes[i].2 {
                visit(index[dep], nodes, index, state, order, path, name)?;
            }
            path.pop();
            state[i] = 2;
            order.push(nodes[i].0);
            Ok(())
        }
        let name = |node: Node| match node {
            Node::Measurement(i) => template.measurements[i].name().to_owned(),
            Node::Option(i) => template.options[i].name.clone(),
            Node::Value(i) => template.values[i].name.clone(),
            Node::Point(i) => template.points[i].name.clone(),
            Node::Edge(p, e) => format!(
                "{}.{}",
                template.pieces[p].key, template.pieces[p].edges[e].name
            ),
        };
        for i in 0..nodes.len() {
            visit(i, &nodes, &index, &mut state, &mut order, &mut path, &name)?;
        }
        Ok(order)
    }
}

/// The outline indices of the segments of a span from `from` to `to` (in outline order, over
/// the end of the list).
pub(crate) fn span(from: usize, to: usize, len: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = from;
    while i != to {
        out.push(i);
        i = (i + 1) % len;
    }
    out
}

fn side(
    value: &Value,
    pieces: &[PieceDef],
    marks: &[MarkDef],
    at: &str,
) -> Result<SideDef, TemplateError> {
    let (path, mirrored, reverse) = match value {
        Value::String(path) => (path.as_str(), false, false),
        Value::Object(_) => {
            let fields = Fields::object(value, at)?;
            let path = fields.string("edge")?;
            let mirrored = fields.optional_bool("mirrored")?.unwrap_or(false);
            let reverse = fields.optional_bool("reverse")?.unwrap_or(false);
            fields.no_other(&["edge", "mirrored", "reverse"])?;
            (path, mirrored, reverse)
        }
        _ => {
            return Err(format_error(
                at,
                "\"piece.edge\" or { \"edge\": …, \"mirrored\": …, \"reverse\": … }",
            ));
        }
    };
    let (copy_key, edge_name) = path
        .split_once('.')
        .ok_or_else(|| invalid(at, format!("'{path}' is not \"piece.edge\"")))?;
    let (piece, mut copy) = pieces
        .iter()
        .enumerate()
        .find_map(|(p, piece)| {
            piece
                .copies
                .iter()
                .position(|c| c.key == copy_key)
                .map(|c| (p, c))
        })
        // The key of a piece with copies names its drawn one (v2 ticket 07), so a detail for a
        // piece on the fold ("front.neckline") fits a pair of fronts too.
        .or_else(|| {
            pieces.iter().enumerate().find_map(|(p, piece)| {
                let c = piece.copies.iter().position(|c| !c.mirror)?;
                (piece.key == copy_key).then_some((p, c))
            })
        })
        .ok_or_else(|| {
            invalid(
                at,
                format!("'{copy_key}' is not a cut piece of the template"),
            )
        })?;
    // A named line on the cut piece, else an edge.
    let named = |c: usize| {
        marks
            .iter()
            .position(|m| m.piece == piece && m.copy == c && m.name.as_deref() == Some(edge_name))
    };
    let edge = match named(copy) {
        Some(_) => 0,
        None => pieces[piece]
            .edges
            .iter()
            .position(|e| e.name == edge_name)
            .ok_or_else(|| {
                invalid(
                    at,
                    format!("'{edge_name}' is not an edge of '{}'", pieces[piece].key),
                )
            })?,
    };
    // On a pair without a fold, the mirrored half is the other piece of the pair.
    let mut mirrored = mirrored;
    let copies = &pieces[piece].copies;
    if mirrored
        && pieces[piece].fold.is_none()
        && let Some(other) = copies.iter().position(|c| c.mirror != copies[copy].mirror)
    {
        copy = other;
        mirrored = false;
    }
    Ok(SideDef {
        piece,
        copy,
        edge,
        mirrored,
        reverse,
        mark: named(copy),
    })
}

/// The attach points of a template (ticket 05): `{ "kind": "neckline", "edges": ["front.neckline",
/// "back.neckline"], "set": ["neckWidth"], "start": "neckline-round" }`.
fn attach_points(
    list: &[Value],
    values: &[ValueDef],
    pieces: &[PieceDef],
) -> Result<Vec<AttachDef>, TemplateError> {
    let mut out: Vec<AttachDef> = Vec::new();
    for (i, value) in list.iter().enumerate() {
        let at = format!("attach[{i}]");
        let fields = Fields::object(value, &at)?;
        let kind = fields.string("kind")?.to_owned();
        if !ATTACH_KINDS.contains(&kind.as_str()) {
            return Err(invalid(
                format!("{at}.kind"),
                format!(
                    "'{kind}' is not an attach kind (they are {})",
                    ATTACH_KINDS.join(", ")
                ),
            ));
        }
        if out.iter().any(|a| a.kind == kind) {
            return Err(invalid(
                &at,
                format!("two attach points of the kind '{kind}'"),
            ));
        }
        let texts = |field: &str| -> Result<Vec<String>, TemplateError> {
            fields
                .optional_array(field)?
                .iter()
                .map(|v| {
                    v.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| format_error(format!("{at}.{field}"), "a list of texts"))
                })
                .collect()
        };
        let edges = texts("edges")?;
        for edge in &edges {
            let known = edge.split_once('.').is_some_and(|(piece, name)| {
                pieces.iter().any(|p| {
                    (p.key == piece || p.copies.iter().any(|c| c.key == piece))
                        && p.edges.iter().any(|e| e.name == name)
                })
            });
            if !known {
                return Err(invalid(
                    format!("{at}.edges"),
                    format!("'{edge}' is not an edge of a piece (\"piece.edge\")"),
                ));
            }
        }
        let set = texts("set")?;
        for name in &set {
            if !values.iter().any(|v| &v.name == name) {
                return Err(invalid(
                    format!("{at}.set"),
                    format!("'{name}' is not a value of the template"),
                ));
            }
        }
        let start = fields.optional_string("start")?.map(str::to_owned);
        let opening = fields.optional_bool("opening")?.unwrap_or(false);
        fields.no_other(&["kind", "edges", "set", "start", "opening"])?;
        out.push(AttachDef {
            kind,
            edges,
            set,
            start,
            opening,
        });
    }
    Ok(out)
}

fn point_pair<'a>(value: &'a Value, at: &str) -> Result<[&'a str; 2], TemplateError> {
    match value.as_array().map(Vec::as_slice) {
        Some([Value::String(a), Value::String(b)]) => Ok([a, b]),
        _ => Err(format_error(at, "two point names: [\"from\", \"to\"]")),
    }
}

fn allowance_value(value: &Value, at: &str) -> Result<f64, TemplateError> {
    value
        .as_f64()
        .filter(|v| (0.0..=10.0).contains(v))
        .ok_or_else(|| format_error(at, "a seam allowance from 0 to 10 cm"))
}

/// A source: a key of `sources`, `"assumed"`, or `{ "ref": …, "note": … }`.
pub(crate) fn source_ref(
    sources: &BTreeMap<String, Source>,
    value: Option<&Value>,
    at: &str,
) -> Result<SourceRef, TemplateError> {
    let reference = |key: &str, note: Option<String>| {
        if key == "assumed" {
            Ok(SourceRef::Assumed { note })
        } else if sources.contains_key(key) {
            Ok(SourceRef::Source {
                key: key.to_owned(),
                note,
            })
        } else {
            Err(invalid(
                at,
                format!("'{key}' is not a key of \"sources\" (or \"assumed\")"),
            ))
        }
    };
    match value {
        None => Err(invalid(
            at,
            "no source: give a key of \"sources\", or \"assumed\" if no source could be read",
        )),
        Some(Value::String(key)) => reference(key, None),
        Some(object @ Value::Object(_)) => {
            let fields = Fields::object(object, at)?;
            let key = fields.string("ref")?;
            let note = fields.optional_string("note")?.map(str::to_owned);
            fields.no_other(&["ref", "note"])?;
            reference(key, note)
        }
        Some(_) => Err(format_error(
            at,
            "a source key, or { \"ref\": …, \"note\": … }",
        )),
    }
}

pub(crate) fn parse_sources(
    value: Option<&Value>,
    at: &str,
) -> Result<BTreeMap<String, Source>, TemplateError> {
    let mut out = BTreeMap::new();
    let Some(value) = value else {
        return Ok(out);
    };
    let map = value
        .as_object()
        .ok_or_else(|| format_error(at, "an object of sources by key"))?;
    for (key, source) in map {
        let at_source = format!("{at}.{key}");
        check_name(key, &at_source)?;
        if key == "assumed" {
            return Err(invalid(&at_source, "\"assumed\" is not a source key"));
        }
        let fields = Fields::object(source, &at_source)?;
        let text = |field: &str| fields.optional_string(field).map(|v| v.map(str::to_owned));
        let parsed = Source {
            title: fields.string("title")?.to_owned(),
            by: text("by")?,
            url: text("url")?,
            reached: text("reached")?,
        };
        fields.no_other(&["title", "by", "url", "reached"])?;
        out.insert(key.clone(), parsed);
    }
    Ok(out)
}

/// A name or key: letters, digits, `_` and `-`, starting with a letter.
fn check_name(name: &str, at: &str) -> Result<(), TemplateError> {
    let ok = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if ok {
        Ok(())
    } else {
        Err(invalid(
            at,
            format!("'{name}' is not a name (letters, digits and '_', starting with a letter)"),
        ))
    }
}

/// An id (of a template or a size chart): lowercase letters, digits and `-`.
fn check_key(key: &str, at: &str) -> Result<(), TemplateError> {
    if !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        Ok(())
    } else {
        Err(invalid(
            at,
            format!("'{key}' is not an id (lowercase letters, digits and '-')"),
        ))
    }
}

fn check_fabric(key: &str, at: &str) -> Result<(), TemplateError> {
    if crate::fabric::preset(key).is_some() {
        Ok(())
    } else {
        Err(invalid(at, format!("'{key}' is not a library fabric")))
    }
}

/// The fields of a JSON object, with errors that say where.
pub(crate) struct Fields<'a> {
    map: &'a Map<String, Value>,
    at: String,
}

impl<'a> Fields<'a> {
    fn object(value: &'a Value, at: &str) -> Result<Fields<'a>, TemplateError> {
        let map = value
            .as_object()
            .ok_or_else(|| format_error(at, "an object { … }"))?;
        Ok(Fields {
            map,
            at: at.to_owned(),
        })
    }

    /// The same fields, named by `at` in errors.
    fn at(self, at: &str) -> Fields<'a> {
        Fields {
            map: self.map,
            at: at.to_owned(),
        }
    }

    fn field(&self, name: &str) -> String {
        if self.at == "template" {
            name.to_owned()
        } else {
            format!("{}.{name}", self.at)
        }
    }

    fn number(&self, name: &str) -> Result<f64, TemplateError> {
        self.get(name)?
            .as_f64()
            .ok_or_else(|| format_error(self.field(name), "a number"))
    }

    fn optional(&self, name: &str) -> Option<&'a Value> {
        self.map.get(name)
    }

    fn get(&self, name: &str) -> Result<&'a Value, TemplateError> {
        self.map
            .get(name)
            .ok_or_else(|| format_error(self.field(name), "missing"))
    }

    fn string(&self, name: &str) -> Result<&'a str, TemplateError> {
        self.get(name)?
            .as_str()
            .ok_or_else(|| format_error(self.field(name), "a text"))
    }

    fn optional_string(&self, name: &str) -> Result<Option<&'a str>, TemplateError> {
        match self.map.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(format_error(self.field(name), "a text")),
        }
    }

    fn optional_bool(&self, name: &str) -> Result<Option<bool>, TemplateError> {
        match self.map.get(name) {
            None => Ok(None),
            Some(Value::Bool(b)) => Ok(Some(*b)),
            Some(_) => Err(format_error(self.field(name), "true or false")),
        }
    }

    fn uint(&self, name: &str) -> Result<u64, TemplateError> {
        self.get(name)?
            .as_u64()
            .ok_or_else(|| format_error(self.field(name), "a whole number"))
    }

    fn array(&self, name: &str) -> Result<&'a [Value], TemplateError> {
        self.get(name)?
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| format_error(self.field(name), "a list [ … ]"))
    }

    fn optional_array(&self, name: &str) -> Result<&'a [Value], TemplateError> {
        match self.map.get(name) {
            None => Ok(&[]),
            Some(_) => self.array(name),
        }
    }

    /// An error for the first field that is not one of `known`.
    fn no_other(&self, known: &[&str]) -> Result<(), TemplateError> {
        match self.map.keys().find(|k| !known.contains(&k.as_str())) {
            Some(key) => Err(format_error(
                self.field(key),
                format!("unknown field (the fields here are {})", known.join(", ")),
            )),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
use crate::piece::PleatKind;
