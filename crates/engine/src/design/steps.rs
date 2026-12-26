//! "How it is drafted" (v2 ticket 14): the drafting steps of a live design, for the formula view.
//!
//! The steps are the ones that the evaluator makes ([`Drafted::steps`]), of the template with the
//! design's details merged in, for its body and options. This module adds what the view needs and
//! the evaluator does not keep: the formula that was used (the chosen entry of a table, the default
//! of a number option), a step for each curve of the outlines, and the points and segments of the
//! design's pieces that each step draws. It reads the project and changes nothing.
//!
//! Which points and lines a step draws:
//! - a point: itself (in each piece that has it) and the lines that end at it;
//! - a curve: its segment and its two ends;
//! - an edge length: the segments of the edge and their points;
//! - a measurement, an option or a value: the points whose formulas use it, also through other
//!   values and option defaults (not through other points), the lines that end at them, and the
//!   curves whose formulas use it.
//!
//! The map from a template point to a point of a piece: the pieces of a live design are the drafted
//! ones (any edit of them takes the design off its template), so outline point `i` of a design's
//! piece is point `i` of the drafted piece with the same key.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{DesignSize, combined_options, draft, merged_template};
use crate::Engine;
use crate::id::{DesignId, PointId};
use crate::template::{
    CurveDef, Drafted, DraftedPiece, OptionKind, Quantity, ResolvedOptionKind, Source, SourceRef,
    StepValue, Template, template,
};

/// The drafting steps of a design. Wire format: camelCase (see `toile-web`'s `drafting.rs`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drafting {
    /// The measurements, options, values, points and edge lengths in the order of their
    /// dependencies, then the curves.
    pub steps: Vec<DraftingStep>,
    /// The sources that the steps name, by key.
    pub sources: BTreeMap<String, Source>,
}

/// One drafting step.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftingStep {
    /// Unique in the design, and the same after a change of the size or an option.
    pub id: String,
    /// "measurement", "option", "value", "point", "edge" or "curve".
    pub kind: &'static str,
    /// The name of the measurement, option, value or point; an edge's name; a curve's first point.
    pub name: String,
    /// An edge's or a curve's piece (its template key).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub piece: Option<String>,
    /// A curve's second point.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    pub formulas: Vec<DraftingFormula>,
    /// None for a curve: its formulas have its values.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<StepValue>,
    /// "%" for an option that is a share (v2 ticket 37).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<&'static str>,
    /// The choice that picked the formula from a table.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen: Option<Chosen>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceRef>,
    /// True for an option that the user set (false: the template's default).
    pub set: bool,
    /// The points of the design's pieces to highlight.
    pub points: Vec<PointId>,
    /// The segments to highlight, by their start points.
    pub segments: Vec<PointId>,
}

/// A formula of a step as the template writes it, with its value (cm, or degrees).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DraftingFormula {
    /// "value"; "x" or "y" of a point; "default" of an option; "start", "end" (degrees),
    /// "startLength" or "endLength" (cm) of a curve.
    pub part: &'static str,
    pub text: String,
    pub value: f64,
}

/// The entry of a table that a formula comes from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Chosen {
    pub option: String,
    pub choice: String,
}

/// The values of a drafting by name, as formulas use them.
struct Values {
    numbers: Vec<(String, f64)>,
    choices: Vec<(String, String)>,
}

impl Values {
    fn of(drafted: &Drafted) -> Values {
        let mut numbers = Vec::new();
        let mut choices = Vec::new();
        for step in &drafted.steps {
            match &step.value {
                StepValue::Number(n) => {
                    numbers.push((step.name.clone(), *n));
                }
                StepValue::Choice(c) => {
                    choices.push((step.name.clone(), c.clone()));
                }
                StepValue::Point { x, y } => {
                    numbers.push((format!("{}.x", step.name), *x));
                    numbers.push((format!("{}.y", step.name), *y));
                }
            }
        }
        Values { numbers, choices }
    }
}

/// The value of `name` in a short list.
fn find<'a, K: AsRef<str>, V>(list: &'a [(K, V)], name: &str) -> Option<&'a V> {
    list.iter()
        .find(|(k, _)| k.as_ref() == name)
        .map(|(_, v)| v)
}

/// A formula that was used: what the view shows, the names it uses, and its table entry.
struct Used {
    formula: DraftingFormula,
    names: Vec<String>,
    chosen: Option<Chosen>,
    /// The source of the table entry, if it has its own.
    source: Option<SourceRef>,
}

/// The formula of `quantity` for these values. None if it has no value (not after a draft).
fn used(part: &'static str, quantity: &Quantity, values: &Values) -> Option<Used> {
    let (expr, text, by, source) = match quantity {
        Quantity::Formula { expr, text } => (expr, text, None, None),
        Quantity::Table { by, entries } => {
            let choice = find(&values.choices, by)?;
            let entry = entries.iter().find(|e| &e.choice == choice)?;
            let chosen = Chosen {
                option: by.clone(),
                choice: choice.clone(),
            };
            (&entry.expr, &entry.text, Some(chosen), entry.source.clone())
        }
    };
    let value = expr
        .eval(&mut |name| find(&values.numbers, name).copied().ok_or(()))
        .ok()?;
    let mut names: Vec<String> = expr.names().into_iter().map(str::to_owned).collect();
    names.extend(by.iter().map(|c| c.option.clone()));
    Some(Used {
        formula: DraftingFormula {
            part,
            text: text.clone(),
            value,
        },
        names,
        chosen: by,
        source,
    })
}

/// A curve of a template's outline: its piece, its two points and its formulas.
struct Curve<'a> {
    piece: &'a str,
    from: &'a str,
    to: &'a str,
    def: &'a CurveDef,
    formulas: Vec<Used>,
}

fn curves<'a>(template: &'a Template, values: &Values) -> Vec<Curve<'a>> {
    let mut out = Vec::new();
    for piece in &template.pieces {
        let n = piece.outline.len();
        for (i, entry) in piece.outline.iter().enumerate() {
            let Some(def) = &entry.curve else {
                continue;
            };
            let parts = [
                ("start", Some(&def.start)),
                ("end", Some(&def.end)),
                ("startLength", def.start_length.as_ref()),
                ("endLength", def.end_length.as_ref()),
            ];
            out.push(Curve {
                piece: &piece.key,
                from: &entry.point,
                to: &piece.outline[(i + 1) % n].point,
                def,
                formulas: parts
                    .into_iter()
                    .filter_map(|(part, q)| used(part, q?, values))
                    .collect(),
            });
        }
    }
    out
}

/// A piece of the design with the drafted piece it is, and the IDs of its outline points.
struct Placed<'a> {
    drafted: &'a DraftedPiece,
    ids: Vec<PointId>,
}

impl Placed<'_> {
    fn position(&self, point: &str) -> Option<usize> {
        self.drafted
            .points
            .iter()
            .position(|(name, _)| name == point)
    }

    /// The start points of the segments of this piece that join the template's points `from` and
    /// `to` (a mirrored copy's outline runs the other way): one segment, or two where a seam in
    /// parts put a point between them ([`is_split`]).
    fn segment(&self, from: &str, to: &str) -> Option<Vec<PointId>> {
        let (a, b) = if self.drafted.mirror {
            (to, from)
        } else {
            (from, to)
        };
        let i = self.position(a)?;
        let at = |k: usize| k % self.ids.len();
        let mut ids = vec![self.ids[i]];
        let mut next = at(i + 1);
        while is_split(&self.drafted.points[next].0) {
            ids.push(self.ids[next]);
            next = at(next + 1);
        }
        (self.drafted.points[next].0 == b).then_some(ids)
    }
}

/// True for a point that splits a segment for a seam in parts (`template/eval.rs`): its name is
/// the segment's start point and a `+`.
fn is_split(name: &str) -> bool {
    name.ends_with('+')
}

/// The points and segments to highlight.
#[derive(Default)]
struct Highlight {
    points: Vec<PointId>,
    segments: Vec<PointId>,
}

fn add(list: &mut Vec<PointId>, id: PointId) {
    if !list.contains(&id) {
        list.push(id);
    }
}

impl Highlight {
    /// The point in each piece that has it, and the two segments that end at it. A point that
    /// splits a segment goes with the segment's start point.
    fn point(&mut self, pieces: &[Placed], name: &str) {
        for piece in pieces {
            let n = piece.ids.len();
            let found = (piece.drafted.points.iter().enumerate())
                .filter(|(_, (point, _))| point.trim_end_matches('+') == name);
            for (i, _) in found {
                add(&mut self.points, piece.ids[i]);
                add(&mut self.segments, piece.ids[i]);
                add(&mut self.segments, piece.ids[(i + n - 1) % n]);
            }
        }
    }

    /// One segment of a template piece, in each of its copies.
    fn segment(&mut self, pieces: &[Placed], piece: &str, from: &str, to: &str, ends: bool) {
        for placed in pieces.iter().filter(|p| p.drafted.piece == piece) {
            let Some(ids) = placed.segment(from, to) else {
                continue;
            };
            for id in ids {
                add(&mut self.segments, id);
            }
            if ends {
                for name in [from, to] {
                    if let Some(i) = placed.position(name) {
                        add(&mut self.points, placed.ids[i]);
                    }
                }
            }
        }
    }
}

/// `source` and every value and option default that uses it, also through other ones.
fn closure<'a>(source: &'a str, feeds: &'a [(&str, Vec<&str>)]) -> Vec<&'a str> {
    let mut out = vec![source];
    let mut done = 0;
    while done < out.len() {
        let used = out[done];
        for (name, names) in feeds {
            if names.contains(&used) && !out.contains(name) {
                out.push(name);
            }
        }
        done += 1;
    }
    out
}

impl Engine {
    /// The drafting steps of a design whose pieces follow its template, with its details, for its
    /// size and options. None for a detached design (it has no steps) and for no such design.
    pub fn drafting(&self, id: DesignId) -> Option<Drafting> {
        let project = self.project.as_ref()?;
        let design = project.designs.iter().find(|d| d.id == id && d.is_live())?;
        let recipe = design.recipe.as_ref()?;
        let base = template(&recipe.template)?;
        let merged = merged_template(base, recipe).ok()?;
        let measurements = DesignSize::measurements(&recipe.size).ok()?;
        let (drafted, _) = draft(&merged, &measurements, combined_options(recipe), None).ok()?;

        let pieces: Vec<Placed> = drafted
            .pieces
            .iter()
            .filter_map(|drafted| {
                let id = design
                    .pieces
                    .iter()
                    .find(|p| p.key.as_deref() == Some(&drafted.key))?
                    .piece;
                let piece = project.pieces.iter().find(|p| p.id() == id)?;
                let ids: Vec<PointId> = piece.outline().iter().map(|s| s.start).collect();
                (ids.len() == drafted.points.len()).then_some(Placed { drafted, ids })
            })
            .collect();
        Some(steps(&merged, &drafted, &pieces))
    }
}

fn steps(template: &Template, drafted: &Drafted, pieces: &[Placed]) -> Drafting {
    let values = Values::of(drafted);
    let curves = curves(template, &values);

    // The formulas of each value, option default and point, by name.
    let mut formulas: Vec<(&str, Vec<Used>)> = Vec::new();
    for def in &template.values {
        let list = used("value", &def.value, &values).into_iter().collect();
        formulas.push((&def.name, list));
    }
    for def in &template.points {
        let list = [("x", &def.x), ("y", &def.y)]
            .into_iter()
            .filter_map(|(part, q)| used(part, q, &values))
            .collect();
        formulas.push((&def.name, list));
    }
    for option in &template.options {
        let OptionKind::Number { default, .. } = &option.kind else {
            continue;
        };
        let list = used("default", default, &values).into_iter().collect();
        formulas.push((&option.name, list));
    }
    let set = |name: &str| drafted.options.iter().any(|o| o.name == name && o.set);
    // What a change goes through: the values, and the options that take their defaults.
    let feeds: Vec<(&str, Vec<&str>)> = formulas
        .iter()
        .filter(|(name, _)| {
            template.values.iter().any(|v| v.name == *name)
                || (template.option(name).is_some() && !set(name))
        })
        .map(|(name, list)| {
            let names = list.iter().flat_map(|u| u.names.iter().map(String::as_str));
            (*name, names.collect())
        })
        .collect();

    // The edge lengths that a formula uses are steps too; the others are not part of the method.
    let used_names: Vec<&str> = formulas
        .iter()
        .map(|(_, list)| list)
        .chain(curves.iter().map(|c| &c.formulas))
        .flatten()
        .flat_map(|u| u.names.iter().map(String::as_str))
        .collect();

    // The points and curves that a measurement, an option or a value draws.
    let drawn_by = |source: &str| -> Highlight {
        let affected = closure(source, &feeds);
        let uses = |list: &[Used]| {
            list.iter()
                .any(|u| u.names.iter().any(|n| affected.contains(&n.as_str())))
        };
        let mut highlight = Highlight::default();
        for def in &template.points {
            if find(&formulas, &def.name).is_some_and(|f| uses(f)) {
                highlight.point(pieces, &def.name);
            }
        }
        for curve in curves.iter().filter(|c| uses(&c.formulas)) {
            highlight.segment(pieces, curve.piece, curve.from, curve.to, false);
        }
        highlight
    };

    let mut out = Vec::new();
    let mut add = |mut step: DraftingStep, highlight: Highlight| {
        step.points = highlight.points;
        step.segments = highlight.segments;
        out.push(step);
    };
    let empty = |kind: &'static str, name: &str| DraftingStep {
        id: format!("{kind}:{name}"),
        kind,
        name: name.to_owned(),
        piece: None,
        to: None,
        formulas: Vec::new(),
        value: None,
        unit: None,
        chosen: None,
        source: None,
        set: false,
        points: Vec::new(),
        segments: Vec::new(),
    };

    for step in &drafted.steps {
        let mut out = empty(step.kind, &step.name);
        out.value = Some(step.value.clone());
        out.source = step.source.clone();
        if let Some(list) = find(&formulas, &step.name) {
            out.formulas = list.iter().map(|u| u.formula.clone()).collect();
            out.chosen = list.iter().find_map(|u| u.chosen.clone());
            // A table entry with its own source (the evaluator gives it for a value only).
            if step.kind == "point" {
                out.source = list.iter().find_map(|u| u.source.clone()).or(out.source);
            }
        }
        let highlight = match step.kind {
            "point" => {
                let mut highlight = Highlight::default();
                highlight.point(pieces, &step.name);
                highlight
            }
            "edge" => {
                if !used_names.contains(&step.name.as_str()) {
                    continue;
                }
                let Some((piece, edge)) = step.name.split_once('.') else {
                    continue;
                };
                out.piece = Some(piece.to_owned());
                out.name = edge.to_owned();
                edge_highlight(template, pieces, piece, edge)
            }
            "option" => {
                out.set = set(&step.name);
                // The default is in the option's range: a formula out of it is at its end.
                let default = drafted.options.iter().find(|o| o.name == step.name);
                if let Some(ResolvedOptionKind::Number { default, unit, .. }) =
                    default.map(|o| &o.kind)
                {
                    out.unit = (*unit == "%").then_some(*unit);
                    out.formulas.iter_mut().for_each(|f| f.value = *default);
                }
                drawn_by(&step.name)
            }
            _ => drawn_by(&step.name),
        };
        add(out, highlight);
    }
    for curve in &curves {
        let mut step = empty("curve", curve.from);
        step.id = format!("curve:{}.{}", curve.piece, curve.from);
        step.piece = Some(curve.piece.to_owned());
        step.to = Some(curve.to.to_owned());
        step.formulas = curve.formulas.iter().map(|u| u.formula.clone()).collect();
        step.chosen = curve.formulas.iter().find_map(|u| u.chosen.clone());
        step.source = Some(curve.def.source.clone());
        let mut highlight = Highlight::default();
        highlight.segment(pieces, curve.piece, curve.from, curve.to, true);
        add(step, highlight);
    }

    let sources = out
        .iter()
        .filter_map(|step| match &step.source {
            Some(SourceRef::Source { key, .. }) => {
                Some((key.clone(), template.sources.get(key)?.clone()))
            }
            _ => None,
        })
        .collect();
    Drafting {
        steps: out,
        sources,
    }
}

/// The segments of an edge of a template piece, and their points, in each copy of the piece.
fn edge_highlight(template: &Template, pieces: &[Placed], piece: &str, edge: &str) -> Highlight {
    let mut highlight = Highlight::default();
    let Some(def) = template.pieces.iter().find(|p| p.key == piece) else {
        return highlight;
    };
    let Some(edge) = def.edges.iter().find(|e| e.name == edge) else {
        return highlight;
    };
    let n = def.outline.len();
    let mut i = edge.from;
    while i != edge.to {
        let (from, to) = (&def.outline[i].point, &def.outline[(i + 1) % n].point);
        highlight.segment(pieces, piece, from, to, true);
        i = (i + 1) % n;
    }
    highlight
}

#[cfg(test)]
mod tests;
