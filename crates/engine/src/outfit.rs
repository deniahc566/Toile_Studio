//! The outfit (v2 ticket 34): the designs worn together on one person, from inside to outside.
//!
//! The project keeps their IDs (`outfit`, written only when set): two of them, or none. Only two
//! layers: the app drapes the outer garment over the inner one, held still. A design that is
//! deleted leaves the outfit (an outfit of one is none); a copy of a design is not in it.
//!
//! One person wears the outfit: each of its designs is shown on the mannequin of the outer one
//! ([`Project::body`]), whatever its own size.

use crate::error::CommandError;
use crate::id::DesignId;
use crate::project::Project;

/// The garments of an outfit.
pub const OUTFIT_SIZE: usize = 2;

impl Project {
    /// Checks a list of designs as an outfit: none, or [`OUTFIT_SIZE`] different designs of the
    /// project.
    pub(crate) fn check_outfit(&self, designs: &[DesignId]) -> Result<(), CommandError> {
        if designs.is_empty() {
            return Ok(());
        }
        for &design in designs {
            self.design_index(design)?;
        }
        if designs.len() != OUTFIT_SIZE || designs[0] == designs[1] {
            return Err(CommandError::Outfit);
        }
        Ok(())
    }

    /// [`Command::SetOutfit`](crate::Command::SetOutfit).
    pub(crate) fn apply_outfit(
        &mut self,
        designs: Vec<DesignId>,
    ) -> Result<Option<&'static str>, CommandError> {
        self.check_outfit(&designs)?;
        if self.outfit == designs {
            return Ok(None);
        }
        // The design on screen stays on screen.
        self.shown = self.shown_id();
        self.outfit = designs;
        Ok(Some("undo.outfit"))
    }

    /// After a command: an outfit that lost a design is none.
    pub(crate) fn tidy_outfit(&mut self) {
        if !self.outfit.is_empty() && self.check_outfit(&self.outfit).is_err() {
            self.outfit.clear();
        }
    }

    /// The index of the design whose mannequin `design` is shown on: the outer one of its outfit,
    /// else itself.
    pub(crate) fn mannequin_of(&self, index: usize) -> usize {
        if !self.outfit.contains(&self.designs[index].id) {
            return index;
        }
        let outer = self.outfit.last().expect("not empty");
        self.design_index(*outer).unwrap_or(index)
    }
}

#[cfg(test)]
mod tests;
