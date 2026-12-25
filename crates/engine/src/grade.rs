//! Sizes of a pattern of one's own (v2 ticket 33). A template drafts each size itself
//! (`design.rs`); a detached design or a drawn pattern has a **size table** ([`Grading`]): the
//! names of the sizes from small to large, the **base** size (the one that the pieces are drawn
//! in) and the size on the avatar. Each point of a piece has a step for each size
//! (`piece/grade.rs`), so every edit of the base pattern is an edit of all sizes.
//!
//! - The table is on the design, or on the project when it has no design.
//! - A design that leaves its template by an edit takes its steps from the template's own drafts
//!   of each size, in the same undo step.
//! - A new point gets its steps from its place in the old outline, so the other sizes keep their
//!   shapes.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use toile_avatar::Measurements;

use crate::Engine;
use crate::command::Command;
use crate::design::{DesignSize, Recipe};
use crate::error::CommandError;
use crate::geometry::{Point, add, scale, sub};
use crate::id::{IdSource, PieceId, PointId};
use crate::piece::{Piece, clean_name};
use crate::project::Project;
use crate::seam::SEAM_TOLERANCE;
use crate::template::size_chart;

/// The most sizes of a table.
pub const MAX_SIZES: usize = 12;
/// The name of the size of a design that was drafted for a person's own measurements.
pub const OWN_SIZE: &str = "MY";

/// A size table. File format (version 22):
/// `{ "sizes": ["S", "M", "L"], "base": 1, "shown": 2 }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Grading {
    pub(crate) sizes: Vec<String>,
    pub(crate) base: usize,
    pub(crate) shown: usize,
}

impl Grading {
    pub(crate) fn check(&self) -> Result<(), String> {
        let n = self.sizes.len();
        let named = self.sizes.iter().all(|s| clean_name(s).is_ok());
        match (1..=MAX_SIZES).contains(&n) && self.base < n && self.shown < n && named {
            true => Ok(()),
            false => Err("a size table is not valid".into()),
        }
    }
}

/// One row of a new size table: the size's name, and the size of the old table that it was.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SizeEntry {
    pub name: String,
    #[serde(default)]
    pub from: Option<usize>,
}

/// The size table of the garment on screen, for the app.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GradingSnapshot {
    /// Empty: no table yet (one size).
    pub sizes: Vec<String>,
    pub base: usize,
    pub shown: usize,
    /// The sewn edges whose lengths do not fit in a size.
    pub gaps: Vec<SizeGap>,
}

/// A seam that does not fit in one size: side A is longer than side B by `mm` (or shorter).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SizeGap {
    pub seam: crate::id::SeamId,
    pub size: usize,
    pub mm: f64,
}

impl Project {
    /// The size table of the garment of a piece. A piece of no design is of the only design's
    /// garment; beside two designs or more it is in both and has no sizes.
    pub(crate) fn grading_of(&self, piece: PieceId) -> Option<&Grading> {
        match (self.designs.iter()).find(|d| d.pieces.iter().any(|p| p.piece == piece)) {
            Some(design) => design.grading.as_ref(),
            None => match self.designs.as_slice() {
                [] => self.grading.as_ref(),
                [design] => design.grading.as_ref(),
                _ => None,
            },
        }
    }

    /// The size table of the garment on screen.
    pub(crate) fn grading(&self) -> Option<&Grading> {
        match self.shown_index() {
            Some(i) => self.designs[i].grading.as_ref(),
            None => self.grading.as_ref(),
        }
    }

    fn grading_slot(&mut self) -> &mut Option<Grading> {
        match self.shown_index() {
            Some(i) => &mut self.designs[i].grading,
            None => &mut self.grading,
        }
    }

    /// True if the size table of the garment on screen is that of the piece.
    fn has_garment_table(&self, piece: PieceId) -> bool {
        self.designs.len() < 2
            || (self.shown_index())
                .is_some_and(|i| self.designs[i].pieces.iter().any(|p| p.piece == piece))
    }

    /// The pieces that the size table of the garment on screen is for.
    fn garment(&self) -> Vec<usize> {
        (0..self.pieces.len())
            .filter(|&i| self.has_garment_table(self.pieces[i].id()))
            .collect()
    }

    fn template_on_screen(&self) -> bool {
        self.shown_index()
            .is_some_and(|i| self.designs[i].is_live())
    }

    /// The pieces in their shown sizes, or `None` if every garment shows its base size.
    pub(crate) fn sized(&self) -> Option<Project> {
        let off_base = |piece: &Piece| {
            (self.grading_of(piece.id()))
                .filter(|g| g.shown != g.base && piece.size_count() > 0)
                .map(|g| g.shown)
        };
        if !self.pieces.iter().any(|p| off_base(p).is_some()) {
            return None;
        }
        Some(self.in_sizes(off_base))
    }

    /// The project with each piece in the size that `size` gives it, if it gives one.
    fn in_sizes(&self, size: impl Fn(&Piece) -> Option<usize>) -> Project {
        let mut project = self.clone();
        for piece in &mut project.pieces {
            if let Some(size) = size(piece) {
                *piece = Arc::new(piece.sized(size));
            }
        }
        self.lines_go_with_their_pieces(&mut project);
        project
    }

    /// An inner line that a piece is sewn onto (v2 ticket 26) and whose points have no steps of
    /// their own does not stretch with the outline around it: in each size of `sized` it moves
    /// there as a whole and keeps the shape of the edge that is sewn onto it, so the two fit.
    fn lines_go_with_their_pieces(&self, sized: &mut Project) {
        for seam in &self.seams {
            let Some((line, edge)) = self.line_and_edge(&seam.a, &seam.b) else {
                continue;
            };
            let (Some(host), Some(upper)) = (self.piece(line.piece), self.piece(edge.piece)) else {
                continue;
            };
            let Some(points) = host.line_points(line.from, line.to) else {
                continue;
            };
            if points.iter().any(|&p| host.own_step(p).is_some()) {
                continue;
            }
            let (Some(new_host), Some(new_upper)) =
                (sized.piece(line.piece), sized.piece(edge.piece))
            else {
                continue;
            };
            let (Some(side), Some(new_side), Some(whole)) =
                (upper.edge(&edge), new_upper.edge(&edge), host.edge(&line))
            else {
                continue;
            };
            // Each point of the line: where it is, the place of the edge that is sewn to it, and
            // that place in the size.
            let places: Vec<(Point, Point, Point)> = points
                .iter()
                .filter_map(|&p| {
                    let to = match p == line.from {
                        true => 0.0,
                        false => host.span(line.from, p)?.length,
                    };
                    let along = to / whole.length;
                    let along = if seam.reversed { 1.0 - along } else { along };
                    let at = along * side.length;
                    // The same part of the same segment in the size: corner stays on corner.
                    let (mut before, mut k) = (0.0, 0);
                    while k + 1 < side.lengths.len() && at > before + side.lengths[k] {
                        before += side.lengths[k];
                        k += 1;
                    }
                    let part = (at - before) / side.lengths[k].max(1e-9);
                    let new_before: f64 = new_side.lengths.iter().take(k).sum();
                    Some((
                        host.point(p)?,
                        side.at_length(at).0,
                        new_side
                            .at_length(new_before + part * new_side.lengths.get(k)?)
                            .0,
                    ))
                })
                .collect();
            let now: Vec<Point> = points.iter().filter_map(|&p| new_host.point(p)).collect();
            if places.len() != points.len() || now.len() != points.len() {
                continue;
            }
            let n = points.len() as f64;
            let mean = |of: &dyn Fn(&(Point, Point, Point)) -> Point| {
                scale(places.iter().map(of).fold(p0(), add), 1.0 / n)
            };
            let (on, from, to) = (mean(&|p| p.0), mean(&|p| p.1), mean(&|p| p.2));
            let middle = scale(now.into_iter().fold(p0(), add), 1.0 / n);
            // The turn (for a mirrored pair, after a flip) from the edge to the line.
            let fit = |flip: f64| {
                let (c, s) = places.iter().fold((0.0, 0.0), |(c, s), place| {
                    let a = sub(place.1, from);
                    let a = Point::new(flip * a.x, a.y);
                    let b = sub(place.0, on);
                    (c + a.x * b.x + a.y * b.y, s + a.x * b.y - a.y * b.x)
                });
                (flip, c, s, f64::hypot(c, s))
            };
            let (straight, flipped) = (fit(1.0), fit(-1.0));
            let (flip, c, s, norm) = if straight.3 >= flipped.3 {
                straight
            } else {
                flipped
            };
            if norm < 1.0e-9 {
                continue;
            }
            let (c, s) = (c / norm, s / norm);
            let moved: Vec<(PointId, Point)> = points
                .iter()
                .zip(&places)
                .map(|(&p, place)| {
                    let d = sub(sub(place.2, to), sub(place.1, from));
                    let d = Point::new(flip * d.x, d.y);
                    let d = Point::new(c * d.x - s * d.y, s * d.x + c * d.y);
                    (p, add(add(middle, sub(place.0, on)), d))
                })
                .collect();
            if let Some(i) = sized.position(|p| p.id() == line.piece) {
                Arc::make_mut(&mut sized.pieces[i]).set_line_points(host, &moved);
            }
        }
    }

    /// The seams of the garment on screen that do not fit, in each size but the base (the seam
    /// list shows the base).
    fn size_gaps(&self, grading: &Grading) -> Vec<SizeGap> {
        let mut out = Vec::new();
        for size in (0..grading.sizes.len()).filter(|&s| s != grading.base) {
            let project =
                self.in_sizes(|p| (p.size_count() > 0 && self.is_shown(p.id())).then_some(size));
            for seam in &project.seams {
                if !self.is_shown(seam.a.piece) {
                    continue;
                }
                let mm = project.sewn_length(&seam.a) - project.sewn_length(&seam.b);
                let fits = match seam.ease {
                    Some(ease) => {
                        mm >= ease.min - SEAM_TOLERANCE && mm <= ease.max + SEAM_TOLERANCE
                    }
                    None => mm.abs() <= SEAM_TOLERANCE,
                };
                if !fits {
                    out.push(SizeGap {
                        seam: seam.id,
                        size,
                        mm,
                    });
                }
            }
        }
        out
    }

    /// `gaps`: those of before a drag. They take a copy of the pattern in each size to find, too
    /// much for each move of a pointer.
    pub(crate) fn grading_snapshot(&self, gaps: Option<&[SizeGap]>) -> Option<GradingSnapshot> {
        let grading = self.grading()?;
        Some(GradingSnapshot {
            sizes: grading.sizes.clone(),
            base: grading.base,
            shown: grading.shown,
            gaps: gaps.map_or_else(|| self.size_gaps(grading), <[SizeGap]>::to_vec),
        })
    }

    pub(crate) fn apply_grade(
        &mut self,
        command: Command,
    ) -> Result<Option<&'static str>, CommandError> {
        if command == Command::GradeByHand {
            let Some(index) = self.shown_index().filter(|&i| self.designs[i].is_live()) else {
                return Ok(None);
            };
            self.grade_from_template(index);
            self.designs[index].detached = true;
            return Ok(Some("undo.gradeByHand"));
        }
        if self.template_on_screen() {
            return Err(CommandError::Grade("error.gradeTemplate"));
        }
        let before = (self.pieces.clone(), self.grading().cloned());
        let label = match command {
            Command::SetSizes { sizes, base } => {
                self.set_sizes(&sizes, base)?;
                "undo.setSizes"
            }
            Command::SetSteps { points, x, y, row } => {
                let grading = self.graded()?.clone();
                let finite = |v: Option<f64>| v.is_none_or(f64::is_finite);
                if !finite(x) || !finite(y) || row.is_some_and(|r| r + 1 >= grading.sizes.len()) {
                    return Err(CommandError::PointNotValid);
                }
                for point in points {
                    self.change_step(point, |steps| match row {
                        None => {
                            for (i, s) in steps.iter_mut().enumerate() {
                                let k = i as f64 - grading.base as f64;
                                s.x = x.map_or(s.x, |x| x * k);
                                s.y = y.map_or(s.y, |y| y * k);
                            }
                        }
                        // The step from the size `row` to the next one: the sizes beyond it
                        // (away from the base) move with it.
                        Some(row) => {
                            let now = sub(steps[row + 1], steps[row]);
                            let delta = Point::new(
                                x.map_or(0.0, |x| x - now.x),
                                y.map_or(0.0, |y| y - now.y),
                            );
                            for (i, s) in steps.iter_mut().enumerate() {
                                if row >= grading.base && i > row {
                                    *s = add(*s, delta);
                                } else if row < grading.base && i <= row {
                                    *s = sub(*s, delta);
                                }
                            }
                        }
                    })?;
                }
                "undo.gradePoints"
            }
            Command::MoveSizePoints {
                points,
                size,
                delta,
                all,
            } => {
                let grading = self.graded()?.clone();
                if !delta.is_finite() || size >= grading.sizes.len() || size == grading.base {
                    return Err(CommandError::PointNotValid);
                }
                for point in points {
                    self.change_step(point, |steps| {
                        let steps_to = size as f64 - grading.base as f64;
                        match all {
                            true => {
                                for (i, s) in steps.iter_mut().enumerate() {
                                    let k = (i as f64 - grading.base as f64) / steps_to;
                                    *s = add(*s, scale(delta, k));
                                }
                            }
                            false => steps[size] = add(steps[size], delta),
                        }
                    })?;
                }
                "undo.gradePoints"
            }
            Command::CopySteps {
                from,
                to,
                flip_x,
                flip_y,
            } => {
                let source = self.piece_of_point(from)?;
                let n = self.graded()?.sizes.len();
                let steps: Vec<Point> = (0..n)
                    .map(|s| flip(self.pieces[source].step_of(from, s), flip_x, flip_y))
                    .collect();
                for point in to {
                    self.change_step(point, |s| s.clone_from_slice(&steps))?;
                }
                "undo.gradePoints"
            }
            Command::CopyPieceSteps {
                from,
                to,
                flip_x,
                flip_y,
            } => {
                self.copy_piece_steps(from, to, flip_x, flip_y)?;
                "undo.gradePoints"
            }
            Command::ShowSize { size } => {
                let old = self.graded()?.clone();
                if size >= old.sizes.len() {
                    return Err(CommandError::PointNotValid);
                }
                if size == old.shown {
                    return Ok(None);
                }
                self.follow_body(&old.sizes[old.shown], &old.sizes[size]);
                self.grading_slot().as_mut().expect("a table").shown = size;
                return Ok(Some("undo.showSize"));
            }
            other => unreachable!("not a command of sizes: {other:?}"),
        };
        let same = before.1.as_ref() == self.grading()
            && before.0.len() == self.pieces.len()
            && (before.0.iter().zip(&self.pieces)).all(|(a, b)| Arc::ptr_eq(a, b) || a == b);
        Ok((!same).then_some(label))
    }

    fn graded(&self) -> Result<&Grading, CommandError> {
        self.grading()
            .ok_or(CommandError::Grade("error.gradeNoSizes"))
    }

    fn piece_of_point(&self, point: PointId) -> Result<usize, CommandError> {
        let index = (self.pieces.iter())
            .position(|p| p.point(point).is_some() && self.is_shown(p.id()))
            .ok_or(CommandError::PointNotFound(point))?;
        self.sizable(index)
    }

    /// The piece at `index`, if the size table on screen can grade it.
    fn sizable(&self, index: usize) -> Result<usize, CommandError> {
        match self.has_garment_table(self.pieces[index].id()) {
            true => Ok(index),
            false => Err(CommandError::Grade("error.gradeLoose")),
        }
    }

    /// Changes the steps of one point (from where it is now: a follower gets its own).
    fn change_step(
        &mut self,
        point: PointId,
        change: impl FnOnce(&mut [Point]),
    ) -> Result<(), CommandError> {
        let index = self.piece_of_point(point)?;
        let n = self.graded()?.sizes.len();
        let piece = &self.pieces[index];
        let old: Vec<Point> = (0..n).map(|s| piece.step_of(point, s)).collect();
        let mut new = old.clone();
        change(&mut new);
        let fine = |p: &Point| p.is_finite() && p.x.abs().max(p.y.abs()) < 10_000.0;
        if !new.iter().all(fine) {
            return Err(CommandError::PointNotValid);
        }
        if new != old || (piece.own_step(point).is_none() && new.iter().any(|&p| p != p0())) {
            Arc::make_mut(&mut self.pieces[index]).set_step(point, new);
        }
        Ok(())
    }

    /// Gives each outline point of `to` the steps of the point of `from` at the same place of its
    /// box (mirrored first with a flip).
    fn copy_piece_steps(
        &mut self,
        from: PieceId,
        to: PieceId,
        flip_x: bool,
        flip_y: bool,
    ) -> Result<(), CommandError> {
        let n = self.graded()?.sizes.len();
        let source = Arc::clone(&self.pieces[self.sizable(self.index_of(from)?)?]);
        let target = Arc::clone(&self.pieces[self.sizable(self.index_of(to)?)?]);
        let places = |piece: &Piece, flip_x: bool, flip_y: bool| -> Vec<(PointId, Point)> {
            let b = piece.path().bounds();
            let size = |v: f64| v.max(1e-9);
            (piece.outline().iter())
                .filter_map(|s| {
                    let p = piece.point(s.start)?;
                    let u = (p.x - b.min.x) / size(b.width());
                    let v = (p.y - b.min.y) / size(b.height());
                    let at = Point::new(
                        if flip_x { 1.0 - u } else { u },
                        if flip_y { 1.0 - v } else { v },
                    );
                    Some((s.start, at))
                })
                .collect()
        };
        let sources = places(&source, flip_x, flip_y);
        for (point, at) in places(&target, false, false) {
            let Some(&(near, _)) =
                (sources.iter()).min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))
            else {
                continue;
            };
            let steps: Vec<Point> = (0..n)
                .map(|s| flip(source.step_of(near, s), flip_x, flip_y))
                .collect();
            self.change_step(point, |s| s.clone_from_slice(&steps))?;
        }
        Ok(())
    }

    /// A new size table for the garment on screen. A kept size keeps its pattern; a new one goes
    /// on by the steps of its neighbors; with another base size, the pieces are drawn in it.
    fn set_sizes(&mut self, sizes: &[SizeEntry], base: usize) -> Result<(), CommandError> {
        let old = self.grading().cloned();
        let garment = self.garment();
        if sizes.is_empty() {
            *self.grading_slot() = None;
            for i in garment {
                if self.pieces[i].size_count() > 0 {
                    Arc::make_mut(&mut self.pieces[i]).clear_grade();
                }
            }
            return Ok(());
        }
        let count = old.as_ref().map_or(0, |g| g.sizes.len());
        let n = sizes.len();
        if n > MAX_SIZES || base >= n || sizes.iter().any(|s| s.from.is_some_and(|f| f >= count)) {
            return Err(CommandError::Grade("error.gradeSizes"));
        }
        let mut names: Vec<String> = Vec::with_capacity(n);
        for size in sizes {
            let name = clean_name(&size.name)?;
            if names.contains(&name) || name.chars().count() > 12 {
                return Err(CommandError::Grade("error.gradeName"));
            }
            names.push(name);
        }
        let from: Vec<Option<usize>> = sizes.iter().map(|s| s.from).collect();
        // The size on the avatar stays, if it is still in the table.
        let shown = old
            .as_ref()
            .and_then(|g| from.iter().position(|&f| f == Some(g.shown)))
            .unwrap_or(base);
        let same = old.as_ref().is_some_and(|g| {
            n == g.sizes.len() && base == g.base && (0..n).all(|i| from[i] == Some(i))
        });
        if !same {
            for i in garment {
                if self.pieces[i].size_count() > 0 {
                    Arc::make_mut(&mut self.pieces[i]).resize_steps(&from, base);
                }
            }
        }
        if let Some(old) = &old
            && names[shown] != old.sizes[old.shown]
        {
            self.follow_body(&old.sizes[old.shown], &names[shown]);
        }
        *self.grading_slot() = Some(Grading {
            sizes: names,
            base,
            shown,
        });
        Ok(())
    }

    /// The measurements of a size of the garment on screen: of the chart of the body's kind, or
    /// the person's own for [`OWN_SIZE`].
    fn size_body(&self, name: &str) -> Option<Measurements> {
        if name == OWN_SIZE {
            let recipe = self.designs.get(self.shown_index()?)?.recipe.as_ref()?;
            return match &recipe.size {
                DesignSize::Body { measurements } => Some(*measurements),
                DesignSize::Chart { .. } => None,
            };
        }
        crate::body::chart_of(self.body().kind).measurements(name)
    }

    /// The mannequin goes to the new size, if it is the body of the old one.
    fn follow_body(&mut self, old: &str, new: &str) {
        if self.size_body(old) != Some(self.body()) {
            return;
        }
        let Some(body) = self.size_body(new) else {
            return;
        };
        match self.shown_index() {
            Some(i) => self.dress(i, body),
            None => self.mannequin = body,
        }
    }

    /// The design at `index` leaves its template: its size table and the steps of its pieces come
    /// from the template's own drafts of each size. A size that does not draft is left out; a
    /// piece that is drafted unlike in two sizes keeps one size.
    pub(crate) fn grade_from_template(&mut self, index: usize) {
        let Some(recipe) = self.designs[index].recipe.clone() else {
            return;
        };
        if self.designs[index].grading.is_some() {
            return;
        }
        let Some((grading, drafts)) = template_sizes(&recipe) else {
            return;
        };
        let mut ids = IdSource::default();
        for design_piece in self.designs[index].pieces.clone() {
            let Some(key) = &design_piece.key else {
                continue;
            };
            let Ok(at) = self.index_of(design_piece.piece) else {
                continue;
            };
            let Some(sizes) = sized_drafts(&self.pieces[at], key, &drafts, &mut ids) else {
                continue;
            };
            Arc::make_mut(&mut self.pieces[at]).steps_from(&sizes);
        }
        self.designs[index].grading = Some(grading);
    }
}

fn p0() -> Point {
    Point::default()
}

fn flip(step: Point, flip_x: bool, flip_y: bool) -> Point {
    Point::new(
        if flip_x { -step.x } else { step.x },
        if flip_y { -step.y } else { step.y },
    )
}

/// The size table of a template design, and the garment drafted in each of its sizes.
fn template_sizes(recipe: &Recipe) -> Option<(Grading, Vec<crate::template::Drafted>)> {
    let (chart, own) = match &recipe.size {
        DesignSize::Chart { chart, size } => (size_chart(chart)?, Some(size.as_str())),
        DesignSize::Body { measurements } => (crate::body::chart_of(measurements.kind), None),
    };
    let mut sizes = Vec::new();
    let mut drafts = Vec::new();
    let draft = |m: Measurements| crate::design::draft_recipe(recipe, &m).ok();
    for name in &chart.sizes {
        if let Some(drafted) = chart.measurements(name).and_then(draft) {
            sizes.push(name.clone());
            drafts.push(drafted);
        }
    }
    let base = match (own, &recipe.size) {
        (Some(own), _) => sizes.iter().position(|s| s == own)?,
        (None, DesignSize::Body { measurements }) => {
            sizes.push(OWN_SIZE.into());
            drafts.push(draft(*measurements)?);
            sizes.len() - 1
        }
        _ => return None,
    };
    let grading = Grading {
        sizes,
        base,
        shown: base,
    };
    Some((grading, drafts))
}

/// Where the sizes of a piece are laid on each other: x the fold, or else the middle of the
/// grainline; y the top. The same as in the printed pattern.
fn anchor(piece: &Piece) -> Point {
    let x = piece
        .fold_line()
        .map_or(piece.grainline_placement().center.x, |(a, _)| a.x);
    Point::new(x, piece.path().bounds().min.y)
}

/// `piece` in each size, from the drafts, on the same anchor.
fn sized_drafts(
    piece: &Piece,
    key: &str,
    drafts: &[crate::template::Drafted],
    ids: &mut IdSource,
) -> Option<Vec<Piece>> {
    let at = anchor(piece);
    drafts
        .iter()
        .map(|draft| {
            let drafted = draft.pieces.iter().find(|p| p.key == key)?;
            let (mut sized, _) = Piece::drafted(ids.piece(), key.into(), drafted, ids).ok()?;
            sized.translate(sub(at, anchor(&sized)));
            piece.same_shape(&sized).then_some(sized)
        })
        .collect()
}

impl Engine {
    /// The engine as the 3D view and the cloth read it: the pieces in the size on the avatar.
    pub fn sized(&self) -> &Engine {
        self.sized.as_deref().unwrap_or(self)
    }

    /// After a change of the state: [`Engine::sized`].
    pub(crate) fn resize(&mut self) {
        self.sized = self
            .project
            .as_ref()
            .and_then(Project::sized)
            .map(|project| {
                Box::new(Engine {
                    project: Some(project),
                    ids: self.ids.clone(),
                    revision: self.revision,
                    generation: self.generation,
                    ..Engine::default()
                })
            });
    }

    /// The step of a point in each size of its garment's table, mm from its base place; `None`
    /// for a point of a piece without a table.
    pub fn steps_of(&self, point: PointId) -> Option<Vec<Point>> {
        let project = self.project.as_ref()?;
        let piece = project.pieces.iter().find(|p| p.point(point).is_some())?;
        let grading = project.grading_of(piece.id())?;
        Some(
            (0..grading.sizes.len())
                .map(|s| piece.step_of(point, s))
                .collect(),
        )
    }

    /// The pieces on screen in each size, for the nest view: the size's index, the piece.
    pub fn nest(&self) -> Vec<(usize, Piece)> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let Some(grading) = project.grading() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for size in 0..grading.sizes.len() {
            let sized = project.in_sizes(|p| (p.size_count() > 0).then_some(size));
            for piece in self.pieces().filter(|p| p.size_count() > 0) {
                out.extend(sized.piece(piece.id()).map(|p| (size, p.clone())));
            }
        }
        out
    }

    /// The size table of the garment on screen: the names, the base, the size on the avatar.
    pub fn size_table(&self) -> Option<(&[String], usize, usize)> {
        let grading = self.project.as_ref()?.grading()?;
        Some((&grading.sizes, grading.base, grading.shown))
    }

    /// Before the command is applied: a live design that the command takes off its template gets
    /// its sizes first, so that the command changes all of them.
    pub(crate) fn graded_before(
        &mut self,
        command: &Command,
        before: &Project,
        ids_before: &IdSource,
    ) -> Result<(), CommandError> {
        let Some(project) = &self.project else {
            return Ok(());
        };
        let left: Vec<usize> = (before.designs.iter().enumerate())
            .filter(|(_, d)| d.is_live() && d.grading.is_none())
            .filter(|(_, d)| (project.designs.iter()).any(|a| a.id == d.id && a.detached))
            .map(|(i, _)| i)
            .collect();
        if left.is_empty() {
            return Ok(());
        }
        let mut again = before.clone();
        for index in left {
            again.grade_from_template(index);
        }
        self.ids = ids_before.clone();
        again.apply(command.clone(), &mut self.ids)?;
        self.project = Some(again);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
