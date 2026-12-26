//! Drafting: a template, option values and body measurements → the pieces and seams of the
//! garment ([`Drafted`]). Deterministic: the same inputs give the same numbers.
//!
//! The nodes (measurements, options, values, points, edge lengths) are evaluated in the order of
//! their dependencies (checked when the template loads, `mod.rs`). Then each piece is built in
//! centimetres from its points and curves, mirrored for a mirrored copy, laid out left to right
//! (no two pieces overlap on the pattern) and given in millimetres, the engine's unit.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use toile_avatar::Measurements;

use super::expr::{EvalError, Expr};
use super::{
    CurveDef, MarkLine, Node, OptionKind, PieceDef, PlacementDef, Quantity, SourceRef, Template,
    TemplateError, TemplateErrorKind, TrimDefKind, error, span,
};
use crate::geometry::{Point, cubic_length};
use crate::piece::PleatKind;
use crate::placement::Placement;
use crate::trim::{ButtonRow, TrimSpec};

/// The room between two pieces on the pattern, cm.
const LAYOUT_GAP: f64 = 5.0;

/// An option value in a design's recipe: a number (cm) or a choice. Wire and file format: a
/// number or a text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OptionValue {
    Number(f64),
    Choice(String),
}

/// An option of a template with its value for a recipe: what the Design panel shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedOption {
    pub name: String,
    #[serde(flatten)]
    pub kind: ResolvedOptionKind,
    /// True if the recipe sets it; false: the default.
    pub set: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ResolvedOptionKind {
    Choice {
        choices: Vec<String>,
        value: String,
        default: String,
    },
    /// cm. The default is in the range (a default formula out of it is brought to its end).
    Number {
        value: f64,
        min: f64,
        max: f64,
        default: f64,
        step: f64,
        /// "cm", or "%" for a share (v2 ticket 37).
        unit: &'static str,
    },
}

/// One drafting step (for the formula view, v2 ticket 14): a measurement, an option, a value, a
/// point or an edge length, in the order of the dependencies, with its formula and source.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub name: String,
    /// "measurement", "option", "value", "point" or "edge".
    pub kind: &'static str,
    /// The formulas as written: one (a value), two (a point: x and y), none (an input, an edge).
    pub formulas: Vec<String>,
    pub value: StepValue,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum StepValue {
    Number(f64),
    Choice(String),
    Point { x: f64, y: f64 },
}

/// The garment of a template for one recipe: its options as resolved, the drafting steps, and
/// the pieces and seams in mm.
#[derive(Debug, Clone, PartialEq)]
pub struct Drafted {
    pub options: Vec<ResolvedOption>,
    pub steps: Vec<Step>,
    pub pieces: Vec<DraftedPiece>,
    pub seams: Vec<DraftedSeam>,
    /// The declared trims, one per key (v2 ticket 17).
    pub trims: Vec<DraftedTrim>,
}

/// A declared trim in mm: its values and where it goes.
#[derive(Debug, Clone, PartialEq)]
pub struct DraftedTrim {
    pub key: String,
    /// A new design has it.
    pub start: bool,
    pub spec: crate::trim::TrimSpec,
    /// The pieces and edges it is on (both halves of a folded piece).
    pub places: Vec<DraftedPlace>,
}

/// An edge of a drafted piece: from outline point `from` to `to`, on its drawn or mirrored half.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DraftedPlace {
    pub piece: usize,
    pub from: usize,
    pub to: usize,
    pub mirrored: bool,
}

/// One cut piece, ready for the engine (mm, y down, clockwise on the screen).
#[derive(Debug, Clone, PartialEq)]
pub struct DraftedPiece {
    /// The cut piece's key (the copy's key; the piece's key for a piece without copies).
    pub key: String,
    /// The template piece's key.
    pub piece: String,
    /// True for the mirror image of the template piece (the other one of a pair).
    pub mirror: bool,
    /// How many of this cut piece the garment needs ([`super::PieceDef::cut`]).
    pub cut: u32,
    /// The layer of a new piece ([`super::PieceDef::layer`]).
    pub layer: u32,
    /// The mesh edge length of a new piece, mm ([`super::PieceDef::mesh_edge`]).
    pub mesh_edge: Option<f64>,
    /// The outline points with their template names, in outline order.
    pub points: Vec<(String, Point)>,
    /// For each segment (from point i to point i + 1, the last to the first): the two handles of
    /// a curve (absolute positions), or `None` for a line.
    pub curves: Vec<Option<(Point, Point)>>,
    /// The fold segment's index.
    pub fold: Option<usize>,
    /// The darts: the indices of the start, apex and end points, in outline order.
    pub darts: Vec<[usize; 3]>,
    /// The pleats (v2 ticket 18): their fold lines' length in mm, their points by index.
    pub pleats: Vec<DraftedPleat>,
    /// The seam allowance of the piece, mm, and of single segments (by index).
    pub allowance: f64,
    pub segment_allowances: Vec<(usize, f64)>,
    /// Outline segments with an elastic (v2 ticket 37): the segment and its ratio.
    pub segment_elastics: Vec<(usize, f64)>,
    /// The interfacing of the whole piece and of single segments: segment, width (mm), weight
    /// (v2 ticket 27).
    pub interfacing: Option<crate::interfacing::Weight>,
    pub strips: Vec<(usize, f64, crate::interfacing::Weight)>,
    /// The pattern has the interfacing, the 3D view does not drape it.
    pub interfacing_not_draped: bool,
    /// The piece takes a lining (v2 ticket 27).
    pub lining: Option<crate::lining::DraftedLining>,
    /// The key of the piece that this one is the lining of.
    pub lines_piece: Option<String>,
    /// Notches: a segment's index and the fraction of its arc length.
    pub notches: Vec<(usize, f64)>,
    /// The grain angle, degrees (as `Command::SetGrainAngle`).
    pub grain: f64,
    /// The library fabric (a preset key).
    pub fabric: Option<String>,
    /// The piece keeps this fabric in the design and does not take the design's.
    pub own_fabric: bool,
    pub placement: Option<Placement>,
    /// Internal lines, as points (v2 ticket 18: where a pocket goes).
    pub lines: Vec<Vec<Point>>,
    /// The fold angle of each of the lines, degrees (v2 ticket 25).
    pub line_folds: Vec<f64>,
    /// Which of the lines turn a part of the piece back (`"turned"`).
    pub line_turned: Vec<bool>,
    /// Where the template's origin (x = 0, y = 0) is on this laid out piece, mm: a point minus
    /// this is the point in the template's frame (v2 ticket 08: how a handle's edge moves).
    pub origin: Point,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DraftedPleat {
    pub kind: PleatKind,
    /// Indices into the outline points, in outline order.
    pub points: Vec<usize>,
    pub length: f64,
    pub reverse: bool,
    pub pressed: bool,
}

/// One side of a drafted seam: the span of a piece's outline from point index `from` to `to` in
/// outline order, on the drawn or the mirrored half; `forward`: the side runs from `from` to
/// `to`, else from `to` to `from`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DraftedSide {
    pub piece: usize,
    pub from: usize,
    pub to: usize,
    pub mirrored: bool,
    pub forward: bool,
    /// The side is the whole inner line of this index of [`DraftedPiece::lines`] (v2 ticket 26);
    /// `from` and `to` are then 0.
    pub line: Option<usize>,
}

/// A drafted seam: the start of side A is sewn to the start of side B.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DraftedSeam {
    pub a: DraftedSide,
    pub b: DraftedSide,
    /// The planned ease, mm: side A minus side B, from the first to the second (v2 ticket 05).
    /// `None`: the sides are planned equal.
    pub ease: Option<(f64, f64)>,
    /// Closed with buttons, not sewn (v2 ticket 13).
    pub closure: bool,
}

/// The value of a node.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Val {
    Number(f64),
    Choice(usize),
    Point(Point),
}

/// The values while drafting.
struct State<'a> {
    template: &'a Template,
    values: BTreeMap<NodeKey, Val>,
}

/// A node as an ordered key (for the map of values).
type NodeKey = (u8, usize, usize);

fn key(node: Node) -> NodeKey {
    match node {
        Node::Measurement(i) => (0, i, 0),
        Node::Option(i) => (1, i, 0),
        Node::Value(i) => (2, i, 0),
        Node::Point(i) => (3, i, 0),
        Node::Edge(p, e) => (4, p, e),
    }
}

impl State<'_> {
    fn number(&self, name: &str) -> Result<f64, String> {
        let template = self.template;
        if let Some((base, member)) = name.split_once('.')
            && (member == "x" || member == "y")
            && let Some(node @ Node::Point(_)) = template.names.get(base)
        {
            return match self.values.get(&key(*node)) {
                Some(Val::Point(p)) => Ok(if member == "x" { p.x } else { p.y }),
                _ => Err(name.to_owned()),
            };
        }
        match template
            .names
            .get(name)
            .and_then(|node| self.values.get(&key(*node)))
        {
            Some(Val::Number(n)) => Ok(*n),
            _ => Err(name.to_owned()),
        }
    }

    fn eval(&self, quantity: &Quantity, at: &str) -> Result<f64, TemplateError> {
        let expr: &Expr = match quantity {
            Quantity::Formula { expr, .. } => expr,
            Quantity::Table { by, entries } => {
                let chosen = match self
                    .template
                    .names
                    .get(by.as_str())
                    .and_then(|n| self.values.get(&key(*n)))
                {
                    Some(Val::Choice(c)) => *c,
                    _ => return Err(error(at, TemplateErrorKind::UnknownName(by.clone()))),
                };
                &entries[chosen].expr
            }
        };
        expr.eval(&mut |name| self.number(name))
            .map_err(|e| match e {
                EvalError::Name(name) => error(at, TemplateErrorKind::UnknownName(name)),
                EvalError::Math(math) => error(at, TemplateErrorKind::Math(math)),
            })
    }

    /// True if the piece is cut for the chosen options.
    fn cut(&self, piece: &PieceDef) -> bool {
        piece.when.as_ref().is_none_or(|when| self.holds(when))
    }

    /// True if the choice option has this choice.
    fn holds(&self, (option, choice): &(String, String)) -> bool {
        let template = self.template;
        let chosen = template
            .names
            .get(option.as_str())
            .and_then(|n| self.values.get(&key(*n)));
        match (template.option(option).map(|o| &o.kind), chosen) {
            (Some(OptionKind::Choice { choices, .. }), Some(Val::Choice(c))) => {
                &choices[*c] == choice
            }
            _ => false,
        }
    }

    fn point(&self, index: usize) -> Point {
        match self.values.get(&key(Node::Point(index))) {
            Some(Val::Point(p)) => *p,
            _ => unreachable!("the points are evaluated before the pieces"),
        }
    }

    /// The handles of a curve from `a` to `b` (cm).
    fn curve(
        &self,
        curve: &CurveDef,
        a: Point,
        b: Point,
        at: &str,
    ) -> Result<(Point, Point), TemplateError> {
        let chord = a.distance(b);
        let start = self
            .eval(&curve.start, &format!("{at}.start"))?
            .to_radians();
        let end = self.eval(&curve.end, &format!("{at}.end"))?.to_radians();
        let length = |q: &Option<Quantity>, field: &str| -> Result<f64, TemplateError> {
            let value = match q {
                Some(q) => self.eval(q, &format!("{at}.{field}"))?,
                None => chord / 3.0,
            };
            if value > 0.0 {
                Ok(value)
            } else {
                Err(error(
                    format!("{at}.{field}"),
                    TemplateErrorKind::Invalid(format!(
                        "a handle length is above 0 (it is {value:.3})"
                    )),
                ))
            }
        };
        let (l0, l1) = (
            length(&curve.start_length, "startLength")?,
            length(&curve.end_length, "endLength")?,
        );
        Ok((
            Point::new(a.x + l0 * start.cos(), a.y + l0 * start.sin()),
            Point::new(b.x - l1 * end.cos(), b.y - l1 * end.sin()),
        ))
    }

    /// The length of a segment of a piece (cm).
    fn segment_length(&self, piece: &PieceDef, index: usize) -> Result<f64, TemplateError> {
        let entry = &piece.outline[index];
        let next = &piece.outline[(index + 1) % piece.outline.len()];
        let (a, b) = (self.point(entry.index), self.point(next.index));
        Ok(match &entry.curve {
            None => a.distance(b),
            Some(curve) => {
                let at = format!("pieces.{}.outline.{}.curve", piece.key, entry.point);
                let (c1, c2) = self.curve(curve, a, b, &at)?;
                cubic_length(a, c1, c2, b)
            }
        })
    }
}

impl Template {
    /// Drafts the garment for these measurements (cm) and option values (the options that are
    /// not given take their defaults). Errors say which formula and why, or which option value
    /// the template does not take.
    pub fn draft(
        &self,
        measurements: &Measurements,
        options: &BTreeMap<String, OptionValue>,
    ) -> Result<Drafted, TemplateError> {
        if let Some(name) = options.keys().find(|name| self.option(name).is_none()) {
            return Err(error(
                format!("options.{name}"),
                TemplateErrorKind::OptionNotValid(format!("the template has no option '{name}'")),
            ));
        }
        let mut state = State {
            template: self,
            values: BTreeMap::new(),
        };
        let mut resolved = Vec::new();
        let mut steps = Vec::new();
        for &node in &self.order {
            let value = match node {
                Node::Measurement(i) => {
                    let measurement = self.measurements[i];
                    let value = measurements.get(measurement);
                    steps.push(Step {
                        name: measurement.name().to_owned(),
                        kind: "measurement",
                        formulas: Vec::new(),
                        value: StepValue::Number(value),
                        source: None,
                    });
                    Val::Number(value)
                }
                Node::Option(i) => {
                    let (option, value) =
                        self.resolve_option(&state, i, options.get(&self.options[i].name))?;
                    steps.push(Step {
                        name: option.name.clone(),
                        kind: "option",
                        formulas: Vec::new(),
                        value: match &option.kind {
                            ResolvedOptionKind::Choice { value, .. } => {
                                StepValue::Choice(value.clone())
                            }
                            ResolvedOptionKind::Number { value, .. } => StepValue::Number(*value),
                        },
                        source: None,
                    });
                    resolved.push((i, option));
                    value
                }
                Node::Value(i) => {
                    let def = &self.values[i];
                    let value = state.eval(&def.value, &format!("values.{}.value", def.name))?;
                    steps.push(Step {
                        name: def.name.clone(),
                        kind: "value",
                        formulas: vec![def.value.text()],
                        value: StepValue::Number(value),
                        source: Some(
                            table_source(&state, &def.value).unwrap_or_else(|| def.source.clone()),
                        ),
                    });
                    Val::Number(value)
                }
                Node::Point(i) => {
                    let def = &self.points[i];
                    let at = format!("points.{}", def.name);
                    let x = state.eval(&def.x, &format!("{at}.x"))?;
                    let y = state.eval(&def.y, &format!("{at}.y"))?;
                    steps.push(Step {
                        name: def.name.clone(),
                        kind: "point",
                        formulas: vec![def.x.text(), def.y.text()],
                        value: StepValue::Point { x, y },
                        source: Some(def.source.clone()),
                    });
                    Val::Point(Point::new(x, y))
                }
                Node::Edge(p, e) => {
                    let piece = &self.pieces[p];
                    let edge = &piece.edges[e];
                    // The length that is sewn: a dart's two legs on the edge and the layers of a
                    // pleat underneath (v2 ticket 18) are not part of it.
                    let mut length = 0.0;
                    for index in span(edge.from, edge.to, piece.outline.len())
                        .into_iter()
                        .filter(|i| !on_dart_leg(piece, *i))
                    {
                        length += state.segment_length(piece, index)?;
                    }
                    steps.push(Step {
                        name: format!("{}.{}", piece.key, edge.name),
                        kind: "edge",
                        formulas: Vec::new(),
                        value: StepValue::Number(length),
                        source: None,
                    });
                    Val::Number(length)
                }
            };
            state.values.insert(key(node), value);
        }
        resolved.sort_by_key(|(i, _)| *i);
        let options = resolved.into_iter().map(|(_, option)| option).collect();

        // The pieces in cm, each in its own frame; then laid out and in mm.
        let mut pieces = Vec::new();
        // Where each template piece's copies are in `pieces`; `None`: not cut for these options.
        let mut at = Vec::new();
        for piece in &self.pieces {
            if !state.cut(piece) {
                at.push(None);
                continue;
            }
            at.push(Some(pieces.len()));
            for copy in &piece.copies {
                pieces.push(self.build_piece(
                    &state,
                    piece,
                    copy.mirror,
                    copy.placement.as_ref(),
                    &copy.key,
                )?);
            }
        }
        self.build_marks(&state, &mut pieces, &at)?;
        layout(&mut pieces);
        let mut trims = self.build_trims(&state, &pieces, &at)?;
        let seams = self.build_seams(&state, &mut pieces, &at, &mut trims)?;
        for piece in &mut pieces {
            scale(piece, 10.0);
        }
        Ok(Drafted {
            options,
            steps,
            pieces,
            seams,
            trims,
        })
    }

    fn resolve_option(
        &self,
        state: &State,
        index: usize,
        given: Option<&OptionValue>,
    ) -> Result<(ResolvedOption, Val), TemplateError> {
        let option = &self.options[index];
        let at = format!("options.{}", option.name);
        let not_valid = |text: String| error(&at, TemplateErrorKind::OptionNotValid(text));
        match &option.kind {
            OptionKind::Choice { choices, default } => {
                let value = match given {
                    None => default.clone(),
                    Some(OptionValue::Choice(choice)) if choices.contains(choice) => choice.clone(),
                    Some(other) => {
                        return Err(not_valid(format!(
                            "{} is not a choice of '{}' ({})",
                            describe(other),
                            option.name,
                            choices.join(", ")
                        )));
                    }
                };
                let chosen = choices.iter().position(|c| *c == value).expect("a choice");
                Ok((
                    ResolvedOption {
                        name: option.name.clone(),
                        kind: ResolvedOptionKind::Choice {
                            choices: choices.clone(),
                            value,
                            default: default.clone(),
                        },
                        set: given.is_some(),
                    },
                    Val::Choice(chosen),
                ))
            }
            OptionKind::Number {
                min,
                max,
                default,
                step,
                percent,
            } => {
                let min = state.eval(min, &format!("{at}.min"))?;
                let max = state.eval(max, &format!("{at}.max"))?;
                if min > max {
                    return Err(error(
                        &at,
                        TemplateErrorKind::Invalid(format!(
                            "the range is empty: from {min:.2} to {max:.2} cm"
                        )),
                    ));
                }
                let default = state
                    .eval(default, &format!("{at}.default"))?
                    .clamp(min, max);
                let value = match given {
                    None => default,
                    Some(OptionValue::Number(n))
                        if n.is_finite() && *n >= min - 1e-9 && *n <= max + 1e-9 =>
                    {
                        n.clamp(min, max)
                    }
                    Some(other) => {
                        return Err(not_valid(format!(
                            "{} is not a number from {} to {} cm",
                            describe(other),
                            round(min),
                            round(max)
                        )));
                    }
                };
                Ok((
                    ResolvedOption {
                        name: option.name.clone(),
                        kind: ResolvedOptionKind::Number {
                            value,
                            min,
                            max,
                            default,
                            step: *step,
                            unit: if *percent { "%" } else { "cm" },
                        },
                        set: given.is_some(),
                    },
                    Val::Number(value),
                ))
            }
        }
    }

    /// One cut piece in cm, in its template frame (mirrored for a mirrored copy).
    fn build_piece(
        &self,
        state: &State,
        piece: &PieceDef,
        mirror: bool,
        placement: Option<&PlacementDef>,
        key: &str,
    ) -> Result<DraftedPiece, TemplateError> {
        let at = format!("pieces.{}", piece.key);
        let n = piece.outline.len();
        let points: Vec<(String, Point)> = piece
            .outline
            .iter()
            .map(|e| (e.point.clone(), state.point(e.index)))
            .collect();
        for i in 0..n {
            let (a, b) = (points[i].1, points[(i + 1) % n].1);
            if a.distance(b) < 1e-3 {
                return Err(error(
                    format!("{at}.outline"),
                    TemplateErrorKind::Invalid(format!(
                        "the points {} and {} are at the same place ({:.2}, {:.2})",
                        points[i].0,
                        points[(i + 1) % n].0,
                        a.x,
                        a.y
                    )),
                ));
            }
        }
        let area = 0.5
            * (0..n)
                .map(|i| {
                    let (a, b) = (points[i].1, points[(i + 1) % n].1);
                    a.x * b.y - b.x * a.y
                })
                .sum::<f64>();
        if area <= 0.0 {
            return Err(error(
                format!("{at}.outline"),
                TemplateErrorKind::Invalid(
                    "the outline goes counterclockwise on the screen: list its points clockwise (y is down)".into(),
                ),
            ));
        }
        let mut curves = Vec::with_capacity(n);
        for (i, entry) in piece.outline.iter().enumerate() {
            curves.push(match &entry.curve {
                None => None,
                Some(curve) => {
                    let (a, b) = (points[i].1, points[(i + 1) % n].1);
                    Some(state.curve(
                        curve,
                        a,
                        b,
                        &format!("{at}.outline.{}.curve", entry.point),
                    )?)
                }
            });
        }
        // A dart is on a straight edge: its two ends on the line from the point before it to the
        // point after it, in this order.
        for [start, apex, end] in &piece.darts {
            let (before, after) = (points[(start + n - 1) % n].1, points[(end + 1) % n].1);
            let length = before.distance(after);
            let (ux, uy) = ((after.x - before.x) / length, (after.y - before.y) / length);
            let along = |p: Point| (p.x - before.x) * ux + (p.y - before.y) * uy;
            let off = |p: Point| ((p.x - before.x) * uy - (p.y - before.y) * ux).abs();
            let (a, b) = (points[*start].1, points[*end].1);
            if off(a) > 1e-6
                || off(b) > 1e-6
                || along(a) <= 0.0
                || along(b) <= along(a)
                || along(b) >= length
            {
                return Err(error(
                    format!("{at}.darts"),
                    TemplateErrorKind::Invalid(format!(
                        "the dart {} → {} → {} is not on a straight edge: its start and end are on the line from the point before it to the point after it",
                        points[*start].0, points[*apex].0, points[*end].0
                    )),
                ));
            }
        }
        let mut segment_allowances = Vec::new();
        for (edge, width) in &piece.edge_allowances {
            let edge = &piece.edges[*edge];
            let at_width = format!("{at}.edgeAllowances.{}", edge.name);
            let width = state.eval(width, &at_width)?;
            if !(0.0..=10.0).contains(&width) {
                return Err(error(
                    at_width,
                    TemplateErrorKind::Invalid(format!(
                        "a seam allowance is from 0 to 10 cm (it is {width:.2})"
                    )),
                ));
            }
            for index in span(edge.from, edge.to, n) {
                segment_allowances.push((index, width * 10.0));
            }
        }
        let mut segment_elastics = Vec::new();
        for (edge, ratio) in &piece.edge_elastics {
            let edge = &piece.edges[*edge];
            let at_ratio = format!("{at}.elastic.{}", edge.name);
            let ratio = state.eval(ratio, &at_ratio)?;
            if !(crate::elastic::ELASTIC_RANGE.0..=1.0).contains(&ratio) {
                return Err(error(
                    at_ratio,
                    TemplateErrorKind::Invalid(format!(
                        "an elastic is from 0.6 to 1 of its edge (it is {ratio:.2})"
                    )),
                ));
            }
            if ratio < 1.0 {
                for index in span(edge.from, edge.to, n) {
                    segment_elastics.push((index, ratio));
                }
            }
        }
        let mut strips = Vec::new();
        for (edge, width, weight) in &piece.strips {
            let edge = &piece.edges[*edge];
            let at_width = format!("{at}.interfacedEdges.{}", edge.name);
            let width = state.eval(width, &at_width)? * 10.0;
            let range = crate::interfacing::MIN_STRIP_WIDTH..=crate::interfacing::MAX_STRIP_WIDTH;
            if !range.contains(&width) {
                return Err(error(
                    at_width,
                    TemplateErrorKind::Invalid(format!(
                        "an interfaced strip is from 0.5 to 30 cm wide (it is {width:.0} mm)"
                    )),
                ));
            }
            for index in span(edge.from, edge.to, n) {
                strips.push((index, width, *weight));
            }
        }
        let lining = piece.lining.as_ref().map(|(sewn, hem)| {
            let edge = |e: usize| &piece.edges[e];
            crate::lining::DraftedLining {
                sewn: sewn.iter().map(|&e| (edge(e).from, edge(e).to)).collect(),
                hem: hem.map_or_else(Vec::new, |e| {
                    let (from, to) = (edge(e).from, edge(e).to);
                    let mut points = span(from, to, n);
                    points.push(to);
                    points
                }),
            }
        });
        let mut notches = Vec::new();
        for (k, notch) in piece.notches.iter().enumerate() {
            let at_notch = format!("{at}.notches[{k}].at");
            let distance = state.eval(&notch.at, &at_notch)?;
            let edge = &piece.edges[notch.edge];
            let segments: Vec<usize> = span(edge.from, edge.to, n)
                .into_iter()
                .filter(|i| !on_dart_leg(piece, *i))
                .collect();
            let mut walked = 0.0;
            let mut placed = None;
            for &index in &segments {
                let length = state.segment_length(piece, index)?;
                if distance <= walked + length + 1e-9 {
                    placed = Some((index, ((distance - walked) / length).clamp(0.0, 1.0)));
                    break;
                }
                walked += length;
            }
            match placed {
                Some(p) if distance >= -1e-9 => notches.push(p),
                _ => {
                    return Err(error(
                        at_notch,
                        TemplateErrorKind::Invalid(format!(
                            "{distance:.2} cm is not on the edge '{}' ({walked:.2} cm long)",
                            edge.name
                        )),
                    ));
                }
            }
        }
        let mut pleats = Vec::with_capacity(piece.pleats.len());
        for (i, pleat) in piece.pleats.iter().enumerate() {
            let at_length = format!("{at}.pleats[{i}].length");
            let length = state.eval(&pleat.length, &at_length)?;
            let [low, high] = crate::piece::PLEAT_LENGTH;
            if !(low..=high).contains(&(length * 10.0)) {
                return Err(error(
                    at_length,
                    TemplateErrorKind::Invalid(format!(
                        "a pleat is from {} to {} cm long (it is {length:.2})",
                        low / 10.0,
                        high / 10.0
                    )),
                ));
            }
            pleats.push(DraftedPleat {
                kind: pleat.kind,
                points: pleat.points.clone(),
                length: length * 10.0,
                reverse: pleat.reverse,
                pressed: pleat.pressed,
            });
        }
        let mut drafted = DraftedPiece {
            origin: Point::default(),
            key: key.to_owned(),
            piece: piece.key.clone(),
            mirror: false,
            cut: piece.cut,
            layer: piece.layer,
            mesh_edge: piece.mesh_edge.map(|h| h * 10.0),
            points,
            curves,
            fold: piece.fold,
            darts: piece.darts.clone(),
            pleats,
            allowance: piece.allowance * 10.0,
            segment_allowances,
            segment_elastics,
            interfacing: piece.interfacing,
            interfacing_not_draped: piece.interfacing_not_draped,
            strips,
            lining,
            lines_piece: None,
            notches,
            lines: Vec::new(),
            line_folds: Vec::new(),
            line_turned: Vec::new(),
            grain: piece.grain,
            fabric: piece.fabric.clone().or_else(|| self.fabric.clone()),
            own_fabric: piece.own_fabric,
            placement: match placement {
                None => None,
                Some(p) => {
                    let mut placement = Placement::at(&p.point);
                    if let Some(offset) = p.offset {
                        placement.offset = offset * 10.0;
                    }
                    let at_shift = format!("pieces.{key}.placement.shift");
                    let x = state.eval(&p.shift[0], &format!("{at_shift}[0]"))?;
                    let y = state.eval(&p.shift[1], &format!("{at_shift}[1]"))?;
                    let limit = crate::placement::MAX_SHIFT_MM;
                    if x.abs() * 10.0 > limit || y.abs() * 10.0 > limit {
                        return Err(error(
                            at_shift,
                            TemplateErrorKind::Invalid(format!(
                                "the shift ({x:.1}, {y:.1}) cm is more than {} cm",
                                limit / 10.0
                            )),
                        ));
                    }
                    placement.shift = Point::new(x * 10.0, y * 10.0);
                    Some(placement)
                }
            },
        };
        if mirror {
            mirror_piece(&mut drafted);
        }
        Ok(drafted)
    }

    /// The marks inside the pieces (v2 ticket 18). The pieces are in their own frames, in cm,
    /// the mirrored copies mirrored already.
    fn build_marks(
        &self,
        state: &State,
        pieces: &mut [DraftedPiece],
        at: &[Option<usize>],
    ) -> Result<(), TemplateError> {
        for (i, mark) in self.marks.iter().enumerate() {
            let Some(first) = at[mark.piece] else {
                continue;
            };
            let piece = &mut pieces[first + mark.copy];
            let mirror = piece.mirror;
            let flip = |p: Point| Point::new(if mirror { -p.x } else { p.x }, p.y);
            match &mark.line {
                MarkLine::Through(points) => {
                    let line = points.iter().map(|&p| flip(state.point(p))).collect();
                    piece.lines.push(line);
                    piece.line_folds.push(mark.fold);
                    piece.line_turned.push(mark.turned);
                }
                MarkLine::Edge {
                    edge,
                    from,
                    to,
                    inset,
                    notches,
                } => {
                    let def = &self.pieces[mark.piece];
                    let edge = &def.edges[*edge];
                    let here = format!("marks[{i}]");
                    let from = state.eval(from, &format!("{here}.from"))?;
                    let to = state.eval(to, &format!("{here}.to"))?;
                    let inset = inset
                        .as_ref()
                        .map(|q| state.eval(q, &format!("{here}.inset")))
                        .transpose()?;
                    let n = def.outline.len();
                    let (start, end) = if mirror {
                        let image = |i: usize| if i == 0 { 0 } else { n - i };
                        (image(edge.to), image(edge.from))
                    } else {
                        (edge.from, edge.to)
                    };
                    let path = sampled(piece, start, end, mirror);
                    let length = path.last().map_or(0.0, |&(_, at)| at);
                    if !(from >= 0.0 && to > from + 0.5 && to <= length) {
                        return Err(error(
                            here,
                            TemplateErrorKind::Invalid(format!(
                                "{from:.2} to {to:.2} cm is not on the edge '{}' ({length:.2} cm)",
                                edge.name
                            )),
                        ));
                    }
                    if *notches {
                        for distance in [from, to] {
                            // A mirrored outline runs the other way.
                            let along = if mirror { length - distance } else { distance };
                            piece.notches.push(notch_at(piece, start, end, along));
                        }
                    }
                    if let Some(inset) = inset {
                        // The outline is clockwise: inside is to the right of its direction, so
                        // to the left where the path runs backward.
                        let side = if mirror { -inset } else { inset };
                        let steps = ((to - from) / 1.5).ceil().max(1.0) as usize;
                        let line = (0..=steps)
                            .map(|k| {
                                let s = from + (to - from) * k as f64 / steps as f64;
                                let (p, along) = sample(&path, s);
                                Point::new(p.x - along.y * side, p.y + along.x * side)
                            })
                            .collect();
                        piece.lines.push(line);
                        piece.line_folds.push(mark.fold);
                        piece.line_turned.push(mark.turned);
                    }
                }
            }
        }
        Ok(())
    }

    /// An edge of a cut piece as a span of its drafted piece. `first`: where the copies of its
    /// template piece start in `pieces`.
    fn drafted_side(
        &self,
        pieces: &[DraftedPiece],
        s: &super::SideDef,
        first: usize,
    ) -> DraftedSide {
        let def = &self.pieces[s.piece];
        let index = first + s.copy;
        // A named line: its index among the lines of its cut piece, which are made in the order
        // of the marks.
        if let Some(mark) = s.mark {
            let line = self.marks[..mark]
                .iter()
                .filter(|m| (m.piece, m.copy) == (s.piece, s.copy))
                .filter(|m| !matches!(m.line, MarkLine::Edge { inset: None, .. }))
                .count();
            return DraftedSide {
                piece: index,
                from: 0,
                to: 0,
                mirrored: s.mirrored,
                forward: !s.reverse,
                line: Some(line),
            };
        }
        let edge = &def.edges[s.edge];
        let n = def.outline.len();
        let (from, to, forward) = if pieces[index].mirror {
            // A mirrored copy's outline runs the other way: the edge's segments are the span
            // from the image of `to` to the image of `from`, run backward.
            let image = |i: usize| if i == 0 { 0 } else { n - i };
            (image(edge.to), image(edge.from), false)
        } else {
            (edge.from, edge.to, true)
        };
        DraftedSide {
            piece: index,
            from,
            to,
            mirrored: s.mirrored,
            forward: forward != s.reverse,
            line: None,
        }
    }

    /// The declared trims (v2 ticket 17), one per key: the values of the first entry, the places
    /// of all entries. A place goes with its piece, and a trim with its last place (a skirt with
    /// an elastic waist has no zip). A value out of its range is an error.
    fn build_trims(
        &self,
        state: &State,
        pieces: &[DraftedPiece],
        at: &[Option<usize>],
    ) -> Result<Vec<DraftedTrim>, TemplateError> {
        let mut out: Vec<DraftedTrim> = Vec::new();
        for def in &self.trims {
            let mut places = Vec::new();
            for (side, half) in &def.on {
                let Some(first) = at[side.piece] else {
                    continue;
                };
                let piece = &self.pieces[side.piece];
                let edge = &piece.edges[side.edge];
                let drafted = self.drafted_side(pieces, side, first);
                let place = |mirrored| DraftedPlace {
                    piece: drafted.piece,
                    from: drafted.from,
                    to: drafted.to,
                    mirrored,
                };
                // The fold line is one line in the middle of the piece.
                let on_fold = piece.fold == Some(edge.from)
                    && edge.to == (edge.from + 1) % piece.outline.len();
                let folded = piece.fold.is_some() && !on_fold;
                if !folded || *half != Some(true) {
                    places.push(place(false));
                }
                if folded && *half != Some(false) {
                    places.push(place(true));
                }
            }
            if places.is_empty() {
                continue;
            }
            if let Some(trim) = out.iter_mut().find(|t| t.key == def.key) {
                trim.places.extend(places);
                continue;
            }
            let at = format!("trims.{}", def.key);
            let mm = |q: &Quantity, name: &str| -> Result<f64, TemplateError> {
                Ok(state.eval(q, &format!("{at}.{name}"))? * 10.0)
            };
            let spec = match &def.kind {
                TrimDefKind::Buttons {
                    size,
                    row,
                    first,
                    last,
                    offset,
                } => TrimSpec::Buttons {
                    size: mm(size, "size")?,
                    row: match row {
                        Ok(count) => ButtonRow::Count(*count),
                        Err(spacing) => ButtonRow::Spacing(mm(spacing, "spacing")?),
                    },
                    first: mm(first, "first")?,
                    last: mm(last, "last")?,
                    offset: mm(offset, "offset")?,
                },
                TrimDefKind::Zip { length, invisible } => TrimSpec::Zip {
                    length: mm(length, "length")?,
                    invisible: *invisible,
                },
                TrimDefKind::Topstitch { offset, rows } => TrimSpec::Topstitch {
                    offset: mm(offset, "offset")?,
                    rows: *rows,
                },
            };
            if let Err(value) = spec.check() {
                return Err(error(
                    at,
                    TemplateErrorKind::Invalid(format!("{} is out of its range", value.key())),
                ));
            }
            out.push(DraftedTrim {
                key: def.key.clone(),
                start: def.start,
                spec,
                places,
            });
        }
        Ok(out)
    }

    /// The seams as spans of the drafted pieces (in the order of `pieces`: each template piece's
    /// copies in order). A seam on an edge that other pieces take over ([`super::SplitDef`]) goes
    /// to them; where they are two or more, the other side gets a point at each place between
    /// them (`pieces` and the places of `trims` follow).
    fn build_seams(
        &self,
        state: &State,
        pieces: &mut [DraftedPiece],
        at: &[Option<usize>],
        trims: &mut [DraftedTrim],
    ) -> Result<Vec<DraftedSeam>, TemplateError> {
        let mut planned = Vec::with_capacity(self.seams.len());
        for (i, seam) in self.seams.iter().enumerate() {
            let parts = |s: &super::SideDef| -> Vec<super::SideDef> {
                let split = self.splits.iter().find(|split| {
                    split.piece == s.piece
                        && split.edge == s.edge
                        && split.when.as_ref().is_none_or(|when| state.holds(when))
                });
                let Some(split) = split else {
                    return vec![s.clone()];
                };
                let mut parts: Vec<super::SideDef> = split
                    .parts
                    .iter()
                    .map(|p| super::SideDef {
                        // A part of the same piece is on the copy that the seam names.
                        copy: if p.piece == s.piece { s.copy } else { p.copy },
                        mirrored: s.mirrored,
                        reverse: s.reverse,
                        ..p.clone()
                    })
                    .collect();
                // In the order in which the side is sewn.
                if s.reverse {
                    parts.reverse();
                }
                parts
            };
            let (a, b) = (parts(&seam.a), parts(&seam.b));
            // A seam goes with its pieces.
            if a.iter().chain(&b).any(|s| at[s.piece].is_none()) {
                continue;
            }
            let ease = match &seam.ease {
                None => None,
                Some(ease) => {
                    let at = format!("seams[{i}].ease");
                    let min = state.eval(&ease.min, &format!("{at}.min"))? * 10.0;
                    let max = state.eval(&ease.max, &format!("{at}.max"))? * 10.0;
                    if min > max {
                        return Err(error(
                            at,
                            TemplateErrorKind::Invalid(format!(
                                "the ease range is empty: from {:.1} to {:.1} mm",
                                min, max
                            )),
                        ));
                    }
                    Some((min, max))
                }
            };
            if a.len() > 1 && b.len() > 1 {
                return Err(error(
                    format!("seams[{i}]"),
                    TemplateErrorKind::Invalid("both sides are split into parts".into()),
                ));
            }
            let sides = |list: Vec<super::SideDef>| -> Vec<DraftedSide> {
                list.iter()
                    .map(|s| self.drafted_side(pieces, s, at[s.piece].expect("cut")))
                    .collect()
            };
            planned.push(Planned {
                a: sides(a),
                b: sides(b),
                ease,
                closure: seam.closure,
            });
        }

        // The points between the parts, on the side that is whole.
        let mut fractions = vec![Vec::new(); planned.len()];
        for i in 0..planned.len() {
            let (parts_are_a, count) = match (planned[i].a.len(), planned[i].b.len()) {
                (1, 1) => continue,
                (a, 1) => (true, a),
                (_, b) => (false, b),
            };
            let entry = &planned[i];
            let (split, whole) = match parts_are_a {
                true => (&entry.a, entry.b[0]),
                false => (&entry.b, entry.a[0]),
            };
            let lengths: Vec<f64> = split
                .iter()
                .map(|s| span_length(&pieces[s.piece], s.from, s.to))
                .collect();
            let total: f64 = lengths.iter().sum();
            fractions[i] = lengths.iter().map(|l| l / total).collect();
            // In the order of the sewing, from the side's start.
            let mut points: Vec<usize> = Vec::new();
            let mut sewn = 0.0;
            for fraction in fractions[i].iter().take(count - 1) {
                sewn += fraction;
                let now = match parts_are_a {
                    true => planned[i].b[0],
                    false => planned[i].a[0],
                };
                let length = span_length(&pieces[now.piece], now.from, now.to);
                let along = if whole.forward { sewn } else { 1.0 - sewn };
                let (point, inserted) = split_at(&mut pieces[now.piece], now, along * length);
                if let Some(q) = inserted {
                    let shift = |index: &mut usize| *index += usize::from(*index >= q);
                    points.iter_mut().for_each(shift);
                    for side in planned
                        .iter_mut()
                        .flat_map(|p| p.a.iter_mut().chain(&mut p.b))
                    {
                        if side.piece == now.piece {
                            shift(&mut side.from);
                            shift(&mut side.to);
                        }
                    }
                    for place in trims.iter_mut().flat_map(|t| &mut t.places) {
                        if place.piece == now.piece {
                            shift(&mut place.from);
                            shift(&mut place.to);
                        }
                    }
                }
                points.push(point);
            }
            let whole = match parts_are_a {
                true => planned[i].b[0],
                false => planned[i].a[0],
            };
            let ends = match whole.forward {
                true => (whole.from, whole.to),
                false => (whole.to, whole.from),
            };
            let along: Vec<usize> = std::iter::once(ends.0)
                .chain(points)
                .chain(std::iter::once(ends.1))
                .collect();
            let sub: Vec<DraftedSide> = along
                .windows(2)
                .map(|w| {
                    let (from, to) = match whole.forward {
                        true => (w[0], w[1]),
                        false => (w[1], w[0]),
                    };
                    DraftedSide { from, to, ..whole }
                })
                .collect();
            match parts_are_a {
                true => planned[i].b = sub,
                false => planned[i].a = sub,
            }
        }

        let mut out = Vec::with_capacity(planned.len());
        for (entry, fractions) in planned.into_iter().zip(fractions) {
            for (k, (a, b)) in entry.a.into_iter().zip(entry.b).enumerate() {
                let fraction = fractions.get(k).copied().unwrap_or(1.0);
                let ease = entry
                    .ease
                    .map(|(min, max)| (min * fraction, max * fraction));
                out.push(DraftedSeam {
                    a,
                    b,
                    ease,
                    closure: entry.closure,
                });
            }
        }
        Ok(out)
    }
}

/// A seam before its sides in parts are matched.
struct Planned {
    a: Vec<DraftedSide>,
    b: Vec<DraftedSide>,
    ease: Option<(f64, f64)>,
    closure: bool,
}

/// The arc length of the segments from point `from` to point `to` (no darts).
fn span_length(piece: &DraftedPiece, from: usize, to: usize) -> f64 {
    span(from, to, piece.points.len())
        .into_iter()
        .map(|i| segment_length(piece, i))
        .sum()
}

fn segment_length(piece: &DraftedPiece, index: usize) -> f64 {
    let (a, b) = (
        piece.points[index].1,
        piece.points[(index + 1) % piece.points.len()].1,
    );
    match piece.curves[index] {
        None => a.distance(b),
        Some((c1, c2)) => cubic_length(a, c1, c2, b),
    }
}

/// The span of a piece's outline from point `from` to point `to` as points with their distance
/// along it; `backward`: from `to` to `from`.
fn sampled(piece: &DraftedPiece, from: usize, to: usize, backward: bool) -> Vec<(Point, f64)> {
    const PARTS: usize = 32;
    let n = piece.points.len();
    let mut points = Vec::new();
    for i in span(from, to, n) {
        let (a, b) = (piece.points[i].1, piece.points[(i + 1) % n].1);
        for k in 0..=PARTS {
            let t = k as f64 / PARTS as f64;
            points.push(match piece.curves[i] {
                None => between(a, b, t),
                Some((c1, c2)) => {
                    let (p, q, r) = (between(a, c1, t), between(c1, c2, t), between(c2, b, t));
                    between(between(p, q, t), between(q, r, t), t)
                }
            });
        }
    }
    points.dedup_by(|a, b| a.distance(*b) < 1e-9);
    if backward {
        points.reverse();
    }
    let mut walked = 0.0;
    let mut last = points.first().copied().unwrap_or_default();
    points
        .into_iter()
        .map(|p| {
            walked += last.distance(p);
            last = p;
            (p, walked)
        })
        .collect()
}

/// The point at `s` along a sampled path, and the unit direction there.
fn sample(path: &[(Point, f64)], s: f64) -> (Point, Point) {
    let i = path
        .partition_point(|&(_, at)| at < s)
        .clamp(1, path.len() - 1);
    let ((a, at_a), (b, at_b)) = (path[i - 1], path[i]);
    let length = a.distance(b);
    let along = Point::new((b.x - a.x) / length, (b.y - a.y) / length);
    (
        between(a, b, ((s - at_a) / (at_b - at_a)).clamp(0.0, 1.0)),
        along,
    )
}

/// The notch `distance` along the span from point `from` to point `to`: its segment and the
/// fraction of the segment's length.
fn notch_at(piece: &DraftedPiece, from: usize, to: usize, distance: f64) -> (usize, f64) {
    let segments = span(from, to, piece.points.len());
    let mut walked = 0.0;
    for &i in &segments {
        let length = segment_length(piece, i);
        if distance <= walked + length {
            return (i, ((distance - walked) / length).clamp(0.0, 1.0));
        }
        walked += length;
    }
    (*segments.last().expect("a span has a segment"), 1.0)
}

fn between(a: Point, b: Point, t: f64) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// The point `distance` along the side's span from its `from`: the point of the outline there, or
/// a new one that splits the segment in two (the outline stays the same line). Returns its index,
/// and the index it was inserted at if it is new: the indices of the piece from there on go up by
/// one.
fn split_at(piece: &mut DraftedPiece, side: DraftedSide, distance: f64) -> (usize, Option<usize>) {
    const SNAP: f64 = 1e-4;
    let n = piece.points.len();
    let mut walked = 0.0;
    let segments = span(side.from, side.to, n);
    let (mut segment, mut length) = (segments[0], segment_length(piece, segments[0]));
    for &i in &segments {
        (segment, length) = (i, segment_length(piece, i));
        if distance <= walked + length {
            break;
        }
        walked += length;
    }
    let along = (distance - walked).clamp(0.0, length);
    if along < SNAP {
        return (segment, None);
    }
    if length - along < SNAP {
        return ((segment + 1) % n, None);
    }
    let (a, b) = (piece.points[segment].1, piece.points[(segment + 1) % n].1);
    let (point, first, second, fraction) = match piece.curves[segment] {
        None => (between(a, b, along / length), None, None, along / length),
        Some((c1, c2)) => {
            // The parameter at which the first part has this length (the length grows with it).
            let halves = |t: f64| {
                let (p, q, r) = (between(a, c1, t), between(c1, c2, t), between(c2, b, t));
                let (s, u) = (between(p, q, t), between(q, r, t));
                let at = between(s, u, t);
                (at, (p, s), (u, r))
            };
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..50 {
                let t = (low + high) / 2.0;
                let (at, (p, s), _) = halves(t);
                if cubic_length(a, p, s, at) < along {
                    low = t;
                } else {
                    high = t;
                }
            }
            let (at, first, second) = halves((low + high) / 2.0);
            (at, Some(first), Some(second), along / length)
        }
    };
    let q = segment + 1;
    let name = format!("{}+", piece.points[segment].0);
    piece.points.insert(q, (name, point));
    piece.curves[segment] = first;
    piece.curves.insert(q, second);
    let shift = |index: &mut usize| *index += usize::from(*index >= q);
    if let Some(fold) = &mut piece.fold {
        shift(fold);
    }
    for dart in &mut piece.darts {
        dart.iter_mut().for_each(shift);
    }
    for pleat in &mut piece.pleats {
        pleat.points.iter_mut().for_each(shift);
    }
    for (s, _) in &mut piece.segment_allowances {
        shift(s);
    }
    if let Some(&(_, width)) = piece.segment_allowances.iter().find(|(s, _)| *s == segment) {
        piece.segment_allowances.push((q, width));
    }
    for (s, _) in &mut piece.segment_elastics {
        shift(s);
    }
    if let Some(&(_, ratio)) = piece.segment_elastics.iter().find(|(s, _)| *s == segment) {
        piece.segment_elastics.push((q, ratio));
    }
    for (s, f) in &mut piece.notches {
        if *s > segment {
            *s += 1;
        } else if *s == segment {
            if *f <= fraction {
                *f /= fraction;
            } else {
                (*s, *f) = (q, (*f - fraction) / (1.0 - fraction));
            }
        }
    }
    (q, Some(q))
}

/// True if the segment that starts at outline index `index` is a leg of a dart.
fn on_dart_leg(piece: &PieceDef, index: usize) -> bool {
    piece
        .darts
        .iter()
        .any(|[start, apex, _]| index == *start || index == *apex)
        || piece.pleats.iter().any(|p| p.intake().contains(&index))
}

/// The source of the chosen entry of a table, if it has its own.
fn table_source(state: &State, quantity: &Quantity) -> Option<SourceRef> {
    let Quantity::Table { by, entries } = quantity else {
        return None;
    };
    let node = state.template.names.get(by.as_str())?;
    match state.values.get(&key(*node)) {
        Some(Val::Choice(c)) => entries[*c].source.clone(),
        _ => None,
    }
}

fn describe(value: &OptionValue) -> String {
    match value {
        OptionValue::Number(n) => format!("{n}"),
        OptionValue::Choice(c) => format!("'{c}'"),
    }
}

/// A number for a message: two decimals at most.
fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// The mirror image (x → −x) of a piece, with its outline clockwise again: the first point stays
/// first and the others go in the opposite order.
fn mirror_piece(piece: &mut DraftedPiece) {
    let n = piece.points.len();
    let flip = |p: Point| Point::new(-p.x, p.y);
    // New point k is old point image(k); new segment k is old segment n − 1 − k, reversed.
    let image = |k: usize| if k == 0 { 0 } else { n - k };
    let points: Vec<(String, Point)> = (0..n)
        .map(|k| {
            let (name, p) = &piece.points[image(k)];
            (name.clone(), flip(*p))
        })
        .collect();
    let curves = (0..n)
        .map(|k| piece.curves[n - 1 - k].map(|(c1, c2)| (flip(c2), flip(c1))))
        .collect();
    piece.points = points;
    piece.curves = curves;
    piece.fold = piece.fold.map(|f| n - 1 - f);
    for (segment, _) in &mut piece.segment_allowances {
        *segment = n - 1 - *segment;
    }
    for (segment, _) in &mut piece.segment_elastics {
        *segment = n - 1 - *segment;
    }
    for (segment, _, _) in &mut piece.strips {
        *segment = n - 1 - *segment;
    }
    for (segment, fraction) in &mut piece.notches {
        *segment = n - 1 - *segment;
        *fraction = 1.0 - *fraction;
    }
    for p in piece.lines.iter_mut().flatten() {
        *p = flip(*p);
    }
    for dart in &mut piece.darts {
        // The other way round: the image of the end starts it.
        let [start, apex, end] = *dart;
        *dart = [image(end), image(apex), image(start)];
    }
    for pleat in &mut piece.pleats {
        // The other way round too. A knife pleat's `reverse` is about the outline's direction,
        // so it flips; a box pleat reads the same both ways.
        pleat.points = pleat.points.iter().rev().map(|&i| image(i)).collect();
        pleat.reverse ^= pleat.kind == PleatKind::Knife;
    }
    if let Some(lining) = &mut piece.lining {
        // Each edge and the hem run the other way round.
        for edge in &mut lining.sewn {
            *edge = (image(edge.1), image(edge.0));
        }
        lining.hem = lining.hem.iter().rev().map(|&i| image(i)).collect();
    }
    piece.grain = -piece.grain + 0.0;
    piece.mirror = true;
}

/// The reflection of `p` across the line through `a` and `b`.
pub(crate) fn reflect(p: Point, a: Point, b: Point) -> Point {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length2 = dx * dx + dy * dy;
    let t = ((p.x - a.x) * dx + (p.y - a.y) * dy) / length2;
    let foot = Point::new(a.x + t * dx, a.y + t * dy);
    Point::new(2.0 * foot.x - p.x, 2.0 * foot.y - p.y)
}

/// The box around a piece's outline and handles (with its mirrored half if it is folded), cm.
fn bounds(piece: &DraftedPiece) -> (Point, Point) {
    let mut all: Vec<Point> = piece.points.iter().map(|(_, p)| *p).collect();
    all.extend(piece.curves.iter().flatten().flat_map(|(a, b)| [*a, *b]));
    if let Some(f) = piece.fold {
        let n = piece.points.len();
        let (a, b) = (piece.points[f].1, piece.points[(f + 1) % n].1);
        let mirrored: Vec<Point> = all.iter().map(|p| reflect(*p, a, b)).collect();
        all.extend(mirrored);
    }
    let mut min = Point::new(f64::INFINITY, f64::INFINITY);
    let mut max = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in all {
        min = Point::new(min.x.min(p.x), min.y.min(p.y));
        max = Point::new(max.x.max(p.x), max.y.max(p.y));
    }
    (min, max)
}

/// Puts the pieces in a row from left to right, their tops at y = 0, [`LAYOUT_GAP`] apart (cm).
fn layout(pieces: &mut [DraftedPiece]) {
    let mut cursor = 0.0;
    for piece in pieces {
        let (min, max) = bounds(piece);
        let delta = Point::new(cursor - min.x, -min.y);
        let shift = |p: &mut Point| *p = Point::new(p.x + delta.x, p.y + delta.y);
        for (_, p) in &mut piece.points {
            shift(p);
        }
        for (a, b) in piece.curves.iter_mut().flatten() {
            shift(a);
            shift(b);
        }
        for p in piece.lines.iter_mut().flatten() {
            shift(p);
        }
        piece.origin = delta;
        cursor += max.x - min.x + LAYOUT_GAP;
    }
}

/// cm → mm for the geometry (the allowances and placements are in mm already).
fn scale(piece: &mut DraftedPiece, factor: f64) {
    let s = |p: &mut Point| *p = Point::new(p.x * factor, p.y * factor);
    s(&mut piece.origin);
    for p in piece.lines.iter_mut().flatten() {
        s(p);
    }
    for (_, p) in &mut piece.points {
        s(p);
    }
    for (a, b) in piece.curves.iter_mut().flatten() {
        s(a);
        s(b);
    }
}
