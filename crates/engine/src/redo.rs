//! The Redo of a draft (ticket 43): what Undo took from a draft (a point of an outline, a pick of
//! the Sew tool) comes back with Redo while nothing else changed.
//!
//! The draft clears the stack at its next step of its own (a new point, a new pick). A change of
//! the project is the stack's own rule: it keeps the project revision of its last push, and gives
//! an item back only at that revision. The revision only grows, so items kept before a change
//! never come back; the next push forgets them.

/// The items that Undo took from a draft, the last one taken last, and the project revision then.
#[derive(Debug, Clone, PartialEq)]
pub struct RedoStack<T> {
    items: Vec<T>,
    at: u64,
}

impl<T> Default for RedoStack<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            at: 0,
        }
    }
}

impl<T> RedoStack<T> {
    /// Keeps `item` for Redo. `revision` is the project's revision now; items kept at another
    /// revision are forgotten.
    pub fn push(&mut self, item: T, revision: u64) {
        if self.at != revision {
            self.items.clear();
            self.at = revision;
        }
        self.items.push(item);
    }

    /// The item that [`RedoStack::pop`] gives at the project's `revision`, if any.
    pub fn peek(&self, revision: u64) -> Option<&T> {
        self.items.last().filter(|_| self.at == revision)
    }

    /// True if [`RedoStack::pop`] gives an item at the project's `revision`.
    pub fn can(&self, revision: u64) -> bool {
        self.peek(revision).is_some()
    }

    /// The last item kept, if the project still has the revision it was kept at.
    pub fn pop(&mut self, revision: u64) -> Option<T> {
        if self.at != revision {
            return None;
        }
        self.items.pop()
    }

    /// Forgets the items (the draft took a new step, or ended).
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_come_back_in_order_only_at_the_revision_they_were_kept_at() {
        let mut redo = RedoStack::default();
        assert!(!redo.can(0));
        assert_eq!(redo.pop(0), None);
        redo.push('a', 3);
        redo.push('b', 3);
        assert_eq!(redo.peek(3), Some(&'b'));
        assert!(!redo.can(4), "the project changed");
        assert_eq!(redo.pop(4), None);
        assert_eq!(
            redo.pop(3),
            Some('b'),
            "the last one taken comes back first"
        );
        assert_eq!(redo.pop(3), Some('a'));
        assert_eq!(redo.pop(3), None);

        // A push at a new revision forgets the items of the old one.
        redo.push('c', 3);
        redo.push('d', 5);
        assert_eq!(redo.pop(5), Some('d'));
        assert_eq!(redo.pop(5), None, "c was kept at revision 3");
        assert_eq!(redo.pop(3), None);

        redo.push('e', 5);
        redo.clear();
        assert!(!redo.can(5));
    }
}
