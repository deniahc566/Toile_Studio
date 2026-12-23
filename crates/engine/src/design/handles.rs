//! The handles and the attach places of the design on screen on its pieces (v2 ticket 08, direct
//! manipulation in the 3D view): points in the pieces' pattern coordinates, which the 3D view
//! finds again on the cloth. Read only.

use std::collections::BTreeMap;

use super::{Design, Recipe, combined_options, draft, merged_template};
use crate::Engine;
use crate::geometry::Point;
use crate::id::{DesignId, PieceId};
use crate::project::Project;
use crate::template::{
    Drafted, DraftedPiece, OptionValue, ResolvedOptionKind, Template, reflect, template,
};

/// The points of an attach edge that a place is made of.
const PLACE_STEPS: u32 = 8;

/// The handle of a number option of a design on one of its pieces.
#[derive(Debug, Clone, PartialEq)]
pub struct DesignHandle {
    pub design: DesignId,
    pub option: String,
    /// The attach kind whose detail has the option; `None`: an option of the template.
    pub attach: Option<String>,
    pub piece: PieceId,
    /// The handle in the piece's pattern coordinates, mm.
    pub at: Point,
    /// How the handle moves on the pattern when the value goes up by 1 cm, mm.
    pub per_cm: Point,
}

/// A part of an attach edge of a design: where a detail of this kind goes.
#[derive(Debug, Clone, PartialEq)]
pub struct DesignPlace {
    pub design: DesignId,
    pub kind: String,
    pub piece: PieceId,
    /// A line along the edge in the piece's pattern coordinates, mm.
    pub line: Vec<Point>,
}

/// A live design with its recipe drafted again.
struct Again<'a> {
    design: &'a Design,
    recipe: &'a Recipe,
    base: &'a Template,
    template: Template,
    drafted: Drafted,
    options: BTreeMap<String, OptionValue>,
    /// For each drafted piece: the design's piece and the move from drafted to pattern, mm.
    pieces: Vec<Option<(PieceId, Point)>>,
}

fn again<'a>(project: &'a Project, design: &'a Design) -> Option<Again<'a>> {
    let recipe = design.recipe.as_ref().filter(|_| design.is_live())?;
    let base = template(&recipe.template)?;
    let template = merged_template(base, recipe).ok()?;
    let measurements = recipe.size.measurements().ok()?;
    let (drafted, options) =
        draft(&template, &measurements, combined_options(recipe), None).ok()?;
    let pieces = drafted
        .pieces
        .iter()
        .map(|drafted| {
            let id = design
                .pieces
                .iter()
                .find(|p| p.key.as_deref() == Some(&drafted.key))?
                .piece;
            let piece = project.pieces.iter().find(|p| p.id() == id)?;
            let first = piece.point(piece.outline().first()?.start)?;
            let from = drafted.points.first()?.1;
            Some((id, Point::new(first.x - from.x, first.y - from.y)))
        })
        .collect();
    Some(Again {
        design,
        recipe,
        base,
        template,
        drafted,
        options,
        pieces,
    })
}

fn moved(p: Point, by: Point) -> Point {
    Point::new(p.x + by.x, p.y + by.y)
}

impl Again<'_> {
    fn handles(&self, out: &mut Vec<DesignHandle>) {
        let now = self.template.handle_points(&self.drafted);
        let measurements = match self.recipe.size.measurements() {
            Ok(measurements) => measurements,
            Err(_) => return,
        };
        for option in &self.drafted.options {
            let ResolvedOptionKind::Number {
                value, max, step, ..
            } = option.kind
            else {
                continue;
            };
            if !now.iter().any(|h| h.option == option.name) {
                continue;
            }
            // The same garment one step on (or back, at the top of the range): how the edge moves.
            let other = if value + step <= max {
                value + step
            } else {
                value - step
            };
            let mut options = self.options.clone();
            options.insert(option.name.clone(), OptionValue::Number(other));
            let Ok(next) = self.template.draft(&measurements, &options) else {
                continue;
            };
            let then = self.template.handle_points(&next);
            let attach = if self.base.option(&option.name).is_some() {
                None
            } else {
                self.recipe
                    .details
                    .iter()
                    .filter_map(|d| crate::template::detail(&d.id))
                    .find(|d| d.option_names.contains(&option.name))
                    .map(|d| d.attach.clone())
            };
            for (a, b) in now
                .iter()
                .zip(&then)
                .filter(|(a, _)| a.option == option.name)
            {
                let Some((piece, delta)) = self.pieces[a.piece] else {
                    continue;
                };
                // In the template's frame: the layout of the pieces can move with the value.
                let (from, to) = (
                    self.drafted.pieces[a.piece].origin,
                    next.pieces[b.piece].origin,
                );
                let per_cm = Point::new(
                    ((b.at.x - to.x) - (a.at.x - from.x)) / (other - value),
                    ((b.at.y - to.y) - (a.at.y - from.y)) / (other - value),
                );
                if per_cm.x.hypot(per_cm.y) < 1e-6 {
                    continue;
                }
                out.push(DesignHandle {
                    design: self.design.id,
                    option: option.name.clone(),
                    attach: attach.clone(),
                    piece,
                    at: moved(a.at, delta),
                    per_cm,
                });
            }
        }
    }

    fn places(&self, out: &mut Vec<DesignPlace>) {
        for attach in &self.template.attach {
            for path in &attach.edges {
                let Some((key, name)) = path.split_once('.') else {
                    continue;
                };
                for (def, piece) in self.template.pieces.iter().enumerate() {
                    let Some(edge) = piece.edges.iter().position(|e| e.name == name) else {
                        continue;
                    };
                    for (index, drafted) in self.drafted.pieces.iter().enumerate() {
                        if drafted.piece != piece.key || (piece.key != key && drafted.key != key) {
                            continue;
                        }
                        let Some((id, delta)) = self.pieces[index] else {
                            continue;
                        };
                        let line: Vec<Point> = (0..=PLACE_STEPS)
                            .map(|k| {
                                let at = f64::from(k) / f64::from(PLACE_STEPS);
                                self.template.edge_point(drafted, def, edge, at)
                            })
                            .collect();
                        let mut add = |line: Vec<Point>| {
                            out.push(DesignPlace {
                                design: self.design.id,
                                kind: attach.kind.clone(),
                                piece: id,
                                line: line.into_iter().map(|p| moved(p, delta)).collect(),
                            });
                        };
                        // A piece cut on the fold has the edge on both halves.
                        if let Some(fold) = fold_line(drafted) {
                            add(line.iter().map(|&p| reflect(p, fold.0, fold.1)).collect());
                        }
                        add(line);
                    }
                }
            }
        }
    }
}

fn fold_line(piece: &DraftedPiece) -> Option<(Point, Point)> {
    let fold = piece.fold?;
    let n = piece.points.len();
    Some((piece.points[fold].1, piece.points[(fold + 1) % n].1))
}

impl Engine {
    /// The design on screen, if it is live (v2 ticket 12): only it is on the 3D garment.
    fn live_designs(&self) -> impl Iterator<Item = Again<'_>> {
        self.project.iter().flat_map(|project| {
            project
                .designs
                .iter()
                .filter(|design| Some(design.id) == project.shown_id())
                .filter_map(move |design| again(project, design))
        })
    }

    /// The handles of the number options of the design on screen on its pieces.
    pub fn design_handles(&self) -> Vec<DesignHandle> {
        let mut out = Vec::new();
        for design in self.live_designs() {
            design.handles(&mut out);
        }
        out
    }

    /// The attach edges of the design on screen on its pieces.
    pub fn design_places(&self) -> Vec<DesignPlace> {
        let mut out = Vec::new();
        for design in self.live_designs() {
            design.places(&mut out);
        }
        out
    }
}
