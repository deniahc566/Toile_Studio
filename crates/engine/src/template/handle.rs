//! Handles on the garment (v2 ticket 08): where the 3D view puts the handle of a number option,
//! as data of the option. A template or a detail writes it on the option:
//!
//! ```json
//! { "name": "length", "min": 40, "max": 80, "default": "backLength + 23",
//!   "handle": { "edge": "front.hem", "at": 1 } }
//! ```
//!
//! The handle is the point `at` of the way along the edge `edge` of a piece (0 to 1; without
//! `at`, the middle). It must be a point that the option moves: how the point moves when the value
//! goes up is the direction that the handle is dragged in. A piece with copies (a pair of sleeves)
//! has the handle on each copy. `edge` can be a list, for pieces that depend on a choice (`when`):
//! a handle goes with its piece, so only the pieces that are cut have it. At least one of the list
//! must be an edge of the template.

use serde_json::Value;

use super::{Drafted, DraftedPiece, Fields, PieceDef, TemplateError, format_error, invalid, span};
use crate::geometry::{Point, cubic_length};

/// The handle of a number option.
#[derive(Debug, Clone, PartialEq)]
pub struct HandleDef {
    pub option: String,
    /// Indices into the template's pieces and that piece's edges.
    pub piece: usize,
    pub edge: usize,
    /// The part of the edge's length from its start, 0 to 1.
    pub at: f64,
}

/// The handle of an option on one cut piece of a drafted garment.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HandlePoint<'a> {
    pub option: &'a str,
    /// The index of the cut piece in the drafted pieces.
    pub piece: usize,
    /// On the drafted piece, mm.
    pub at: Point,
}

/// The handles of the `options` of a template file (already checked as options).
pub(super) fn parse(
    options: &[Value],
    pieces: &[PieceDef],
) -> Result<Vec<HandleDef>, TemplateError> {
    let mut out = Vec::new();
    for option in options {
        let (Some(name), Some(handle)) = (
            option.get("name").and_then(Value::as_str),
            option.get("handle"),
        ) else {
            continue;
        };
        let at = format!("options.{name}.handle");
        if option.get("choices").is_some() {
            return Err(invalid(at, "a handle is for a number option"));
        }
        let fields = Fields::object(handle, &at)?;
        let paths: Vec<&str> = match fields.optional("edge") {
            Some(Value::String(path)) => vec![path],
            Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        if paths.is_empty() {
            return Err(format_error(
                format!("{at}.edge"),
                "\"piece.edge\" or a list of them",
            ));
        }
        let along = match fields.optional("at") {
            None => 0.5,
            Some(value) => value
                .as_f64()
                .filter(|a| (0.0..=1.0).contains(a))
                .ok_or_else(|| format_error(format!("{at}.at"), "a number from 0 to 1"))?,
        };
        fields.no_other(&["edge", "at"])?;
        let before = out.len();
        for path in &paths {
            let found = path.split_once('.').and_then(|(piece, edge)| {
                let piece_index = pieces.iter().position(|p| p.key == piece)?;
                let edges = &pieces[piece_index].edges;
                Some((piece_index, edges.iter().position(|e| e.name == edge)?))
            });
            if let Some((piece, edge)) = found {
                out.push(HandleDef {
                    option: name.to_owned(),
                    piece,
                    edge,
                    at: along,
                });
            }
        }
        if out.len() == before {
            return Err(invalid(
                format!("{at}.edge"),
                format!(
                    "'{}' is not an edge of a piece (\"piece.edge\")",
                    paths.join("', '")
                ),
            ));
        }
    }
    Ok(out)
}

impl super::Template {
    /// The handles on each cut piece of a garment drafted from this template.
    pub(crate) fn handle_points(&self, drafted: &Drafted) -> Vec<HandlePoint<'_>> {
        let mut out = Vec::new();
        for handle in &self.handles {
            let key = &self.pieces[handle.piece].key;
            for (index, piece) in drafted.pieces.iter().enumerate() {
                if &piece.piece == key {
                    out.push(HandlePoint {
                        option: &handle.option,
                        piece: index,
                        at: self.edge_point(piece, handle.piece, handle.edge, handle.at),
                    });
                }
            }
        }
        out
    }

    /// The point `at` (0 to 1) of the way along an edge of a drafted cut piece of the template
    /// piece `def`, from the edge's start, mm.
    pub(crate) fn edge_point(
        &self,
        piece: &DraftedPiece,
        def: usize,
        edge: usize,
        at: f64,
    ) -> Point {
        let def = &self.pieces[def];
        let edge = &def.edges[edge];
        // A seam in parts can have put points into the drafted outline (named with a `+`,
        // v2 ticket 07): the template's indices count the others.
        let own: Vec<usize> = (0..piece.points.len())
            .filter(|&i| !piece.points[i].0.ends_with('+'))
            .collect();
        let n = def.outline.len();
        // A mirrored copy's outline runs the other way: from the image of `to` to that of `from`.
        let (from, to, at) = if piece.mirror {
            let image = |i: usize| if i == 0 { 0 } else { n - i };
            (image(edge.to), image(edge.from), 1.0 - at)
        } else {
            (edge.from, edge.to, at)
        };
        let (from, to, n) = (own[from], own[to], piece.points.len());
        let segments = span(from, to, n);
        let length = |i: usize| {
            let (a, b) = (piece.points[i].1, piece.points[(i + 1) % n].1);
            match piece.curves[i] {
                None => a.distance(b),
                Some((c1, c2)) => cubic_length(a, c1, c2, b),
            }
        };
        let mut left = at * segments.iter().map(|&i| length(i)).sum::<f64>();
        for (k, &i) in segments.iter().enumerate() {
            let l = length(i);
            if left <= l || k + 1 == segments.len() {
                let t = if l > 0.0 {
                    (left / l).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (a, b) = (piece.points[i].1, piece.points[(i + 1) % n].1);
                return match piece.curves[i] {
                    None => a.lerp(b, t),
                    Some((c1, c2)) => {
                        let ab = a.lerp(c1, t);
                        let bc = c1.lerp(c2, t);
                        let cd = c2.lerp(b, t);
                        ab.lerp(bc, t).lerp(bc.lerp(cd, t), t)
                    }
                };
            }
            left -= l;
        }
        piece.points[from].1
    }
}
