# Salon

The presentation backdrop of the 3D view: a toile wall behind the avatar, for buyer reviews and the tech pack cover.

- The default backdrop is Studio: the neutral gray ground (`viewport-top` to `viewport-bottom`). Fit work, color work and the maps always use Studio.
- Salon changes only the wall: `salon-ground` with the toile repeat in `salon-ink`, printed faint so the garment stays in front. The light on the garment and the floor shadow do not change, so the fabric color is still true.
- The person picks it in the View menu (Backdrop > Salon) or in the 3D view's overlay. A screenshot and a turntable video use the backdrop that is on.
- In the renderer, the repeat is a texture on a far plane; it does not move with the orbit (a wall, not a skybox).
