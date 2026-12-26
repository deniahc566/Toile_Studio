//! The collection (v2 ticket 12): a project holds several designs, and one of them is on screen.
//!
//! **The design on screen** is view state: it is not an undo step. It is kept with the project in
//! memory (`Project::shown`, so every part of the engine can ask which pieces show) and in the file
//! (`"shown"`, outside `project`), so a project opens on the design it was saved on.
//! [`Command::ShowDesign`](crate::Command::ShowDesign) changes it. The 3D view, the cloth, the
//! pattern view, the toolbar, the panels and the exports have this design only: the pieces of the
//! other designs are not in [`Engine::pieces`](crate::Engine::pieces) or in the snapshot's
//! `pieces`, `seams`, `trims` and `logos` (`Engine::all_pieces` has them all). A project with one
//! design (or none) shows everything, as before.
//!
//! A piece that is in no design (drawn beside a design that follows its template) shows with every
//! design; the next new design takes it into the design it was drawn beside
//! ([`Project::adopt_loose_pieces`]).
//!
//! **The mannequin of a design.** Each design is shown on a mannequin of its own: the size of the
//! design when it was added or its size changed, else the project's mannequin
//! ([`Project::body`]). "Change avatar measurements" gives every design the same one.
//!
//! An outfit is on one mannequin (v2 ticket 34, `outfit.rs`).
//!
//! **Undo and Redo** go to the design that the step changed (`history.rs`).

use toile_avatar::Measurements;

use crate::command::Command;
use crate::design::{Design, DesignPiece, NEW_DESIGN_GAP, bounds};
use crate::error::CommandError;
use crate::geometry::Point;
use crate::id::SeamId;
use crate::id::{DesignId, IdSource, PieceId};
use crate::piece::{Piece, clean_name};
use crate::project::Project;

impl Project {
    /// The index of the design on screen, if the project has a design.
    pub(crate) fn shown_index(&self) -> Option<usize> {
        let chosen = self
            .shown
            .and_then(|id| self.designs.iter().position(|d| d.id == id));
        chosen.or_else(|| {
            // Without a choice: the newest design that follows its template, else the newest
            // made from a template, else the newest.
            let last = |keep: fn(&Design) -> bool| self.designs.iter().rposition(keep);
            last(Design::is_live)
                .or_else(|| last(|d| d.recipe.is_some()))
                .or_else(|| self.designs.len().checked_sub(1))
        })
    }

    /// The design on screen.
    pub(crate) fn shown_id(&self) -> Option<DesignId> {
        self.shown_index().map(|i| self.designs[i].id)
    }

    /// True if the piece is on screen: it is not a piece of another design.
    pub(crate) fn is_shown(&self, piece: PieceId) -> bool {
        if self.designs.len() < 2 {
            return true;
        }
        let shown = self.shown_index();
        self.designs
            .iter()
            .enumerate()
            .all(|(i, d)| Some(i) == shown || d.pieces.iter().all(|p| p.piece != piece))
    }

    /// Puts a design on screen. True if it was not.
    pub(crate) fn show(&mut self, design: DesignId) -> Result<bool, CommandError> {
        self.design_index(design)?;
        let changed = self.shown_id() != Some(design);
        self.shown = Some(design);
        Ok(changed)
    }

    /// The measurements of the mannequin that the design on screen is on.
    pub(crate) fn body(&self) -> Measurements {
        self.body_at(self.shown_index())
    }

    /// The measurements of the mannequin that the design at `index` is shown on; without a
    /// design, the project's.
    pub(crate) fn body_at(&self, index: Option<usize>) -> Measurements {
        index
            // One person wears an outfit (v2 ticket 34).
            .and_then(|i| self.designs[self.mannequin_of(i)].body)
            .unwrap_or(self.mannequin)
    }

    /// The design at `index` is drafted for `measurements`: it is shown on that mannequin. With
    /// one design it is the project's mannequin.
    pub(crate) fn dress(&mut self, index: usize, measurements: Measurements) {
        if self.designs.len() == 1 {
            self.mannequin = measurements;
            self.designs[index].body = None;
        } else {
            self.designs[index].body = (measurements != self.mannequin).then_some(measurements);
        }
    }

    /// The pieces that are in no design.
    pub(crate) fn loose_pieces(&self) -> Vec<PieceId> {
        self.pieces
            .iter()
            .map(|p| p.id())
            .filter(|&id| {
                self.designs
                    .iter()
                    .all(|d| d.pieces.iter().all(|p| p.piece != id))
            })
            .collect()
    }

    /// Before a new design: every piece of the project goes into a design, so it shows with that
    /// design only. The loose pieces go into the design on screen if it does not follow a
    /// template, else into a detached design of their own, named as the project (as a file of
    /// version 13 opens).
    pub(crate) fn adopt_loose_pieces(&mut self, ids: &mut IdSource) {
        let loose = self.loose_pieces();
        if loose.is_empty() {
            return;
        }
        let into = match self.shown_index().filter(|&i| !self.designs[i].is_live()) {
            Some(index) => index,
            None => {
                let name = self.free_design_name(&self.name.clone());
                self.designs.push(Design::detached(ids.design(), name));
                self.designs.len() - 1
            }
        };
        // With the size table of a project that had no design (v2 ticket 33).
        if let Some(grading) = self.grading.take() {
            self.designs[into].grading = Some(grading);
        }
        // With the colorways of a project that had no design.
        if !self.looks.list.is_empty() {
            self.designs[into].looks = std::mem::take(&mut self.looks);
        }
        // The seams between two loose pieces go with them.
        let seams: Vec<_> = self
            .seams
            .iter()
            .filter(|s| loose.contains(&s.a.piece) && loose.contains(&s.b.piece))
            .map(|s| s.id)
            .filter(|id| self.designs.iter().all(|d| !d.seams.contains(id)))
            .collect();
        let design = &mut self.designs[into];
        design.seams.extend(seams);
        design.pieces.extend(
            loose
                .into_iter()
                .map(|piece| DesignPiece { piece, key: None }),
        );
    }

    /// [`Command::DuplicateDesign`], [`Command::RenameDesign`], [`Command::MoveDesign`] and
    /// [`Command::DeleteDesign`]. Returns the label of the undo step, or `None` if nothing
    /// changed.
    pub(crate) fn apply_collection(
        &mut self,
        command: Command,
        ids: &mut IdSource,
    ) -> Result<Option<&'static str>, CommandError> {
        match command {
            Command::DuplicateDesign { design } => {
                let index = self.design_index(design)?;
                self.duplicate_design(index, ids);
                Ok(Some("undo.duplicateDesign"))
            }
            Command::RenameDesign { design, name } => {
                let index = self.design_index(design)?;
                let name = clean_name(&name)?;
                if self.designs[index].name == name {
                    return Ok(None);
                }
                self.designs[index].name = name;
                Ok(Some("undo.renameDesign"))
            }
            Command::MoveDesign { design, to } => {
                let index = self.design_index(design)?;
                let to = to.min(self.designs.len() - 1);
                if to == index {
                    return Ok(None);
                }
                // The same design stays on screen.
                self.shown = self.shown_id();
                let design = self.designs.remove(index);
                self.designs.insert(to, design);
                Ok(Some("undo.moveDesign"))
            }
            Command::DeleteDesign { design } => {
                let index = self.design_index(design)?;
                // Its neighbor comes on screen if it was there.
                let shown = self.shown_index();
                let gone = self.designs.remove(index);
                self.shown = match shown {
                    Some(shown) if shown != index => {
                        Some(self.designs[shown - usize::from(shown > index)].id)
                    }
                    _ => self
                        .designs
                        .get(index.min(self.designs.len().saturating_sub(1)))
                        .map(|d| d.id),
                };
                // Its seams, trims and logos go with its pieces (`Project::apply`).
                self.pieces
                    .retain(|p| gone.pieces.iter().all(|dp| dp.piece != p.id()));
                Ok(Some("undo.deleteDesign"))
            }
            other => unreachable!("not a collection command: {other:?}"),
        }
    }

    /// A copy of the design at `index` after it: its pieces (to the right of every piece), seams,
    /// trims, logos, colorways and recipe, all with new IDs. It comes on screen.
    fn duplicate_design(&mut self, index: usize, ids: &mut IdSource) {
        let source = self.designs[index].clone();
        let own = |id: PieceId| source.pieces.iter().any(|p| p.piece == id);
        let originals: Vec<&Piece> = self
            .pieces
            .iter()
            .map(AsRef::as_ref)
            .filter(|p| own(p.id()))
            .collect();
        let delta = match (
            bounds(self.pieces.iter().map(AsRef::as_ref)),
            bounds(originals.iter().copied()),
        ) {
            (Some(all), Some(these)) => Point::new(all.max.x + NEW_DESIGN_GAP - these.min.x, 0.0),
            _ => Point::new(0.0, 0.0),
        };
        let originals: Vec<PieceId> = originals.iter().map(|p| p.id()).collect();
        let copies = self.copy_pieces(&originals, delta, ids);
        let pieces = copies.pieces;
        let piece = |id: PieceId| pieces.get(&id).copied().unwrap_or(id);
        // The copy's seams, in the order of the design's list.
        let seams: Vec<SeamId> = source
            .seams
            .iter()
            .filter_map(|id| copies.seams.iter().find(|s| s.0 == *id).map(|s| s.1))
            .collect();

        let mut copy = source.clone();
        copy.id = ids.design();
        let base = source
            .name
            .rsplit_once(' ')
            .filter(|(_, number)| number.parse::<u32>().is_ok())
            .map_or(source.name.as_str(), |(base, _)| base);
        copy.name = self.free_design_name(base);
        copy.seams = seams;
        copy.pieces
            .iter_mut()
            .for_each(|p| p.piece = piece(p.piece));
        copy.looks.active = None;
        for colorway in &mut copy.looks.list {
            let id = ids.colorway();
            if source.looks.active == Some(colorway.id) {
                copy.looks.active = Some(id);
            }
            colorway.id = id;
            colorway
                .pieces
                .iter_mut()
                .for_each(|e| e.piece = piece(e.piece));
        }
        self.shown = Some(copy.id);
        self.designs.insert(index + 1, copy);
    }

    /// `name`, or if a design has it, `name` with the smallest number from 2 that no design has
    /// ("T-shirt 2").
    pub(crate) fn free_design_name(&self, name: &str) -> String {
        let taken = |name: &str| self.designs.iter().any(|d| d.name == name);
        if !taken(name) {
            return name.to_owned();
        }
        (2..)
            .map(|n| format!("{name} {n}"))
            .find(|candidate| !taken(candidate))
            .expect("a free name")
    }
}

#[cfg(test)]
mod tests;
