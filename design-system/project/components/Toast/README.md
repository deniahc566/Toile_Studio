# Toast

Tells the result of an action that does not block work; it closes after 6 seconds.

- Always show a status icon with the color: `status-success`, `status-warning` or `status-danger`. Text stays `ink`.
- Text is STE: say what happened, then what to do. Give numbers with units in `data`.
- One action at most, as a ghost Button ("Show seam", "Undo").
- Errors that block work go in the inspector or a Dialog, not in a toast.
