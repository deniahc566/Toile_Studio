# Input: touch, Pencil, keyboard

Toile runs in a browser and on iPad (Safari, iPadOS 26 or later). Every interaction works with a mouse, a trackpad, a finger, Apple Pencil and a keyboard.

## Pointer types

| Input | 2D canvas | 3D viewport | Chrome |
|---|---|---|---|
| Mouse, trackpad | Draw, select, drag points; wheel to zoom | Drag to orbit; Shift-drag to pan; wheel to zoom | Compact density |
| Apple Pencil (`pointerType: "pen"`) | Draw and drag points with full precision; pressure is not used for geometry | Drag fabric | Touch density for toolbars |
| Finger | Two fingers: pan and pinch zoom. One finger on an empty area: pan | One finger: orbit. Two fingers: pan and zoom | Touch density |

- When the Pencil is in contact, ignore finger touches on the canvas (palm rejection).
- A long press (500 ms) opens the context menu. Nothing depends on hover.
- Every drag has a NumberField in the inspector for the same value.

## Browser defaults to turn off on the canvases

- `touch-action: none` (no double-tap zoom, no browser pan)
- `overscroll-behavior: none`
- `-webkit-user-select: none` and `-webkit-touch-callout: none` (no loupe, no callout on long press)

## Keyboard

- Every command is in the menu bar with a shortcut. Tools have single-key shortcuts (V select, P draw, L internal line, D dart, K pleat, N notch, S sew, G grainline).
- Undo and redo: ⌘Z and ⇧⌘Z (Ctrl on Windows and Linux).
- Tab moves through the chrome. The canvases take focus as one element; arrow keys move the selection by 1 mm (Shift: 10 mm).
- On iPad with a Magic Keyboard, the same shortcuts work.
- Nothing needs a keyboard. A key that acts on work in progress (Esc, Enter and Backspace while an outline, an internal line or a seam's first side has points) also has a button: in the 2D pane header, at its left, next to Snap (never over the canvas: a floating overlay covers the place where a large piece is drawn), with the key in each tooltip. Where the header is narrow, view buttons that the work does not need step aside while it is open; they stay in the menu bar with their keys. Undo removes the last point of that work first. A hint names the button with its key: "Select Cancel (Esc) to stop."
- On touch, a long press (500 ms) on a button with a tooltip shows the tooltip and does not press the button.
