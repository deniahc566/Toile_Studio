//! Undo and redo.
//!
//! The history keeps copies of the whole project, not reversible operations: before each change
//! the engine pushes the project as it was. A copy is cheap because the pieces are shared
//! (`Arc<Piece>`, copy on write): a step costs one `Vec` of pointers and the pieces that the
//! change replaced. One more command kind needs no undo code, and an undo cannot go wrong.

use crate::id::DesignId;
use crate::project::Project;

/// The most steps that undo can go back.
pub const MAX_UNDO_STEPS: usize = 200;

#[derive(Debug, Default)]
pub(crate) struct History {
    /// The project before each change, the last change last.
    undo: Vec<Step>,
    /// The project after each undone change, the last undo last.
    redo: Vec<Step>,
}

#[derive(Debug)]
struct Step {
    /// What the change did: a key of `message::UNDO_LABELS` ("undo.addPiece").
    label: &'static str,
    project: Project,
    /// The designs on screen around the change (v2 ticket 12): Undo and Redo go to the design
    /// that the step changed.
    designs: ChangedDesigns,
}

/// What a step was about, for the design on screen after Undo and Redo.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ChangedDesigns {
    /// The design that the change was made on: a deleted design, else the one on screen after it.
    changed: Option<DesignId>,
    /// The design on screen before and after the change.
    before: Option<DesignId>,
    after: Option<DesignId>,
}

impl ChangedDesigns {
    pub(crate) fn between(before: &Project, after: &Project) -> Self {
        let deleted = before
            .designs
            .iter()
            .find(|d| after.designs.iter().all(|a| a.id != d.id));
        Self {
            changed: deleted.map(|d| d.id).or_else(|| after.shown_id()),
            before: before.shown_id(),
            after: after.shown_id(),
        }
    }
}

impl History {
    /// Records a change: `before` is the project before it. Clears the redo steps.
    pub(crate) fn record(&mut self, label: &'static str, before: Project, designs: ChangedDesigns) {
        debug_assert!(
            crate::message::UNDO_LABELS.contains(&label),
            "the undo label {label} is not in message::UNDO_LABELS"
        );
        if self.undo.len() == MAX_UNDO_STEPS {
            self.undo.remove(0);
        }
        self.undo.push(Step {
            label,
            project: before,
            designs,
        });
        self.redo.clear();
    }

    /// Puts back the project before the last change. False if there is nothing to undo.
    pub(crate) fn undo(&mut self, current: &mut Project) -> bool {
        Self::step(&mut self.undo, &mut self.redo, current, |d| d.before)
    }

    /// Puts back the project after the last undone change. False if there is nothing to redo.
    pub(crate) fn redo(&mut self, current: &mut Project) -> bool {
        Self::step(&mut self.redo, &mut self.undo, current, |d| d.after)
    }

    fn step(
        from: &mut Vec<Step>,
        to: &mut Vec<Step>,
        current: &mut Project,
        otherwise: fn(&ChangedDesigns) -> Option<DesignId>,
    ) -> bool {
        let Some(mut step) = from.pop() else {
            return false;
        };
        let shown = current.shown_id();
        std::mem::swap(current, &mut step.project);
        // The design that the step changed; else the one of then; else the one of now.
        current.shown = [step.designs.changed, otherwise(&step.designs), shown]
            .into_iter()
            .flatten()
            .find(|&id| current.design_index(id).is_ok());
        current.shown = current.shown_id();
        to.push(step);
        true
    }

    pub(crate) fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    /// What Undo reverts, if anything.
    pub(crate) fn undo_label(&self) -> Option<&'static str> {
        self.undo.last().map(|step| step.label)
    }

    /// What Redo does again, if anything.
    pub(crate) fn redo_label(&self) -> Option<&'static str> {
        self.redo.last().map(|step| step.label)
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }
}
