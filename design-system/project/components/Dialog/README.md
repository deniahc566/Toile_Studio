# Dialog

Asks for a decision or a short input that must happen before work continues.

- Title: what happens, in STE ("Delete the piece"), not a question.
- Body: the result and whether it can be undone, in one or two sentences.
- Footer: Cancel at the left of the action; the action button names the result ("Delete piece").
- Ground: `scrim`. Surface: `surface-raised` with `shadow-pop`.
- Prefer undo over a dialog. Use a dialog only when undo is not possible or the action affects other people.
- A task with a guide (Measure a fabric: steps, pictures and fields) can use a wider window: give the Dialog a `class` with its own width.
