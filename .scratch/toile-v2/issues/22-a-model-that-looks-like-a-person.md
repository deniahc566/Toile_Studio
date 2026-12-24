# 22: A model that looks like a person

**Why:** The first outside look at the app found the model ugly beside Clo3D's (2026-12-24). That is right: ours is a gray mannequin with an egg for a head, paddles for hands and no feet to speak of; Clo3D shows a person with a face, hair in a bun, skin, fingers and heels. The model fills most of the screen, so it sets the first impression of every garment.

**What to build:** The 3D view shows a woman or a man who looks like a person: a face with eyes, brows and lips, hair, skin, hands with fingers, feet in simple shoes, and a plain base layer under the garment. The body follows the measurements as now, and **no garment drapes differently**: the cloth still collides with today's body (`Shape`, a distance field); the person is what is drawn, fitted to that body.

The gray mannequin stays as a choice (a neutral look for a pattern teacher).

**Data (all CC0, commercial use allowed, no credit needed; we credit anyway):** MakeHuman's base mesh, body shapes, eyes, brows, lashes, hair, shoes and skins. Checked on 2026-12-24 in the files themselves:
- `github.com/makehumancommunity/makehuman` (a8bc2d5): base mesh, targets, eyes; `LICENSE.md` part C and `LICENSE.ASSETS.md` (CC0). Its **code is AGPL: read no code from it, copy none**.
- npm `ara3d-data` 1.4.0 (`"license": "CC0-1.0"`, `assets/LICENSE.txt` names the authors): the same data with skins, hair and shoes.
- PyPI `anny` 0.6.2, `data/mpfb2` (CC0): the same base mesh, targets and rigs.
- Not SMPL or SMPL-X (no commercial use), not anny's "smplx" topology.

**Blocked by:** none. It meets ticket 21 (collars) at the neck.

**Status:** ready-for-agent

- [ ] Women's and men's S to XL and the ends of the measurement ranges: a person with believable proportions; pictures from the front, three quarters, the side and the back, whole and near (face, hands, feet).
- [ ] No skin comes through a garment: every point of the skin from the base of the neck to the wrists and the ankles is on or inside the collision body, and no more than a few mm inside it where cloth lies on it. A test measures it for the sizes and the ends.
- [ ] No drape changes: the numbers of the drape tests are the same, bit for bit.
- [ ] It is never shown undressed: a plain base layer covers the body like the underwear of a shop mannequin, also with no garment on.
- [ ] The Avatar tab chooses Person or Mannequin, and a skin tone; the choice stays on the device. The mockup images, the video, the grid's pictures and the glTF with the avatar show the same model. The ghost mannequin images are as before.
- [ ] WebGPU and WebGL2 look the same; the time of a frame on SwiftShader does not grow by more than 10 %.
- [ ] The first load does not grow by more than 15 KB: the person's files load after the first picture (the mannequin shows until then), at most 700 KB for one body, and work offline once loaded.
- [ ] UI text in both languages; the sources and the license in the repository and in the app's About or licenses text, if it has one.

## Round 2 (2026-12-24, main session)

The rule of the fit changed: the person keeps the person's own form and is only pushed in where it would come out of the collision body (arms, legs, shoulders' outer corner up to about 25 mm inside; bust, waist, hip, upper back at most about 6 mm for S to XL). Accepted with a dress on beside the Clo3D reference. To do before part 2:
- the base layer reads as smooth cloth on both: no body detail under it (**a must before it ships**);
- her head 4 to 6 % smaller, the face narrower, the eyes a little more open; his torso flatter at the chest and hip;
- a visible twist in the bun, no light line at the parting; the flats without the marks at toe and heel;
- hair files for the low bun (default) and the ponytail.

Part 2 also: a body of 8 to 10 thousand triangles for the live view (the user's iPad has no WebGPU), the full one for pictures; the mannequin shows until the files are there; browser checks that compare pictures run on the mannequin.

