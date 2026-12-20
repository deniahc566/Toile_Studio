# 08: Edit on the 3D garment: tap a part, drag its handles, drag details on

**What to build:** Direct manipulation, as in Canva:
- Tap a part of the 3D garment (the body, a sleeve, the collar) and it is selected; the top toolbar shows its options.
- Handles on the garment change its parameters: drag the hem up or down, the neckline deeper, the sleeve shorter. The pattern follows, and the cloth follows (ticket 04).
- Drag a detail from the library onto the garment: it goes where it fits (the nearest attach point), and the places where it fits light up while it is dragged.

**Blocked by:** 03, 04, 05

**Status:** ready-for-agent

- [ ] A tap on the 3D garment selects the part under it; the toolbar shows the part's options; Esc or a tap on empty space clears it.
- [ ] Hem, neckline and sleeve-length handles change their parameter within its range; one undo step per drag; works with touch, pen and mouse.
- [ ] Dragging a sleeve or a neckline from the library onto the garment applies it at the nearest place it fits; the places light up during the drag.
- [ ] Browser checks for each of the above, with axe on the toolbar.
