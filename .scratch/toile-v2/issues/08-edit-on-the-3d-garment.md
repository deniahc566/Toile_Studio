# 08: Edit on the 3D garment: tap a part, drag its handles, drag details on

**What to build:** Direct manipulation, as in Canva:
- Tap a part of the 3D garment (the body, a sleeve, the collar) and it is selected; the top toolbar shows its options.
- Handles on the garment change its parameters: drag the hem up or down, the neckline deeper, the sleeve shorter. The pattern follows, and the cloth follows (ticket 04).
- Drag a detail from the library onto the garment: it goes where it fits (the nearest attach point), and the places where it fits light up while it is dragged.

**Blocked by:** 03, 04, 05

**Status:** done (see Result)

- [x] A tap on the 3D garment selects the part under it; the toolbar shows the part's options; Esc or a tap on empty space clears it.
- [x] Hem, neckline and sleeve-length handles change their parameter within its range; one undo step per drag; works with touch, pen and mouse.
- [x] Dragging a sleeve or a neckline from the library onto the garment applies it at the nearest place it fits; the places light up during the drag.
- [x] Browser checks for each of the above, with axe on the toolbar.

## Result

2026-12-22. In the design editor (`#/design`); the advanced editor is as it was.

**What it is**

- **Tap or drag.** A press that stays within 5 px of where it went down (a finger 10 px), with no second pointer, is a tap, for mouse, finger and pen. A tap selects the part under it, or clears the selection. A press that moves farther is a drag: from the cloth it pulls the cloth, from beside it it turns the camera. A press on the cloth takes it only when it moves past the slop, so a tap never moves the cloth.
- **Selection.** A part is the pieces that the detail of an attach point adds (neckline, sleeves), or the body (the rest); it comes from the design's data. The cloth marks it. The toolbar shows the body's template options, or the detail's style and options, then the fabric and the trims. A second tap selects one piece. A piece narrower than 60 mm on the pattern (a neckband) is taken by a tap within 10 px of it (a finger 16 px). A garment with no detail part (the skirt) has the design's name as the title.
- **Handles.** Data on a number option: `"handle": {"edge": "front.hem", "at": 1}`; `edge` can be a list, and a handle goes with its piece (the skirt with zip or elastic). Declared for the T-shirt's length, the skirt's and the dress's skirt length, the neck depth of the four necklines and the sleeve length of the five sleeves. The engine finds the direction by drafting the garment one step on. The value follows the pointer along that direction, in the option's range and steps; one drag is one undo step; Esc gives it up. The handle is a slider (arrows, Page Up and Down, Home, End).
- **Drag a detail** from the Details tab: the attach edges of its kind light up, a drop within 96 px of a lit line applies it, anything else changes nothing. A finger scrolls the list up and down and takes a detail to the side.

**Following the cloth.** The handles and places read back only their own vertices (about 80 on a T-shirt, 1.3 KB) after a step of the GPU solver, one read at a time; without WebGPU the page has the positions already. They are a frame or two late while the cloth moves. At rest no step runs and nothing is read (checked: a tap on a cloth at rest runs no step).

**Numbers**

- First load, gzip -9, against the integration branch at ticket 06: wasm +11.8 KB, JavaScript +4.2 KB, CSS +0.4 KB.
- Measured in headless Chromium with SwiftShader (no real GPU).

**Checks**

- Three browser checks named "v2 ticket 08" (selection; handles with mouse, touch, pen and keys; drag of a detail with mouse and touch), with axe with a part selected and with the handles.
- One older locator was made exact (`browser-test-follow.mjs`: the slider "Body length" also matched the handle "Body length on the garment").
- The toolbar with a part selected has two rows or fewer at 1024 × 1366, 1180 × 820 and 1280 × 800, in both languages.

**Not met or not done**

- A logo cannot be dragged on the garment (step 4 of the task): it needs a pick of the point on the pattern and an edit of the logo's place.
- Touch and pen are emulated events: not tried on an iPad or with an Apple Pencil, and not in Safari.
- A handle of a pair (sleeves) shows on one side only. A handle or a place that faces away from the camera does not show (a focused handle does).
- At the first zoom the neckband is a few pixels high: its mark is small.
- Changing the selection can change the toolbar's height, so the 3D view moves by a few pixels.
- The new Vietnamese terms are plain words: the user should review them.

