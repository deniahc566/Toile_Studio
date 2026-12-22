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
//! **Undo and Redo** go to the design that the step changed (`history.rs`).

use toile_avatar::Measurements;

use crate::design::{Design, DesignPiece};
use crate::error::CommandError;
use crate::id::{DesignId, IdSource, PieceId};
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
        self.shown_index()
            .and_then(|i| self.designs[i].body)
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
