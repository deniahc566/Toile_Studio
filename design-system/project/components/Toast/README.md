# Toast

Tells the result of an action that does not block work; it closes after 6 seconds.

- Messages show at the top centre of the window, under the header and the pane headers, so they cover no command and the bottom of the canvases stays free for hints and legends.
- A state that the person can check later (the browser can delete projects) is not a toast: show it in the place where it applies (Settings, the Open project dialog) and mark the button that opens that place once.

- Always show a status icon with the color: `status-success`, `status-warning` or `status-danger`. Text stays `ink`.
- Text is STE: say what happened, then what to do. Give numbers with units in `data`.
- One action at most, as a ghost Button ("Show seam", "Undo").
- Errors that block work go in the inspector or a Dialog, not in a toast.
