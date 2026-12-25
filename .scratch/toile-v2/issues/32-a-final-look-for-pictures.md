# 32: A final look for pictures and video

**Why:** The user wants Toile to come near Clo3D here too (2026-12-24: "still to be done"), for a fashion student and for pictures that sell.

**What to build:** The live view stays fast; a picture or a video for a shop is made slowly and well: finer cloth and better light.

**Blocked by:** 22 (the model), 21

**Status:** done, except the iPad measurement (user)

- [ ] **Fine cloth:** "Final quality" in the mockup and video dialogs meshes the garment again at about 8 to 10 mm (20 mm live), goes on from the drape that is there, settles, and then draws. The live design does not change. Progress, Cancel, and an honest estimate of the time; measured on SwiftShader, the CPU path and, by the user, on the iPad.
- [x] **Light:** soft shadows, darkening where cloth lies on cloth or on skin, a studio light with a soft gradient behind, two or three light set-ups to choose from; cloth with its own sheen (satin, denim, knit).
- [x] Seams, hems and topstitch read near: a hem has an edge with thickness.
- [x] Beside the Clo3D reference of ticket 22 and beside today's mockups: what is better, what is still worse, in plain words.
- [x] Works without WebGPU, or says plainly what it leaves out there.
- [x] UI text in both languages (new terms in `design-system/project/01-writing.md`); touch, Pencil, mouse and keyboard; each change is one undo step; axe passes.
- [x] README section and the Result: what was chosen, what was measured, how it looks (pictures from the front, the side and near), what is assumed, what is not met.

## Result (2026-12-25)

**What was built.** "Quality: Final" in the two export dialogs (the default for images; videos stay quick).
- A final picture is the mean of 64 samples (24 per video frame) of the view's own draws: soft key light and light from all around with shadow maps, the camera moved by part of a pixel. Soft box, Window and Dramatic are each balanced so that cloth facing the camera keeps its chosen color; the mood is in the sides. A soft contact shade lies under the feet.
- Background "White" is 255 outside the shadow; "Shaded white" is the darker-cornered one.
- "Finer cloth" (on by default): the pieces meshed again at 10 mm instead of 20 mm and settled apart, with the collar laid. If it fails, the pictures show the cloth as it is, with a note. Cancel works at every step.
- Edges that are not sewn get a lip, seams get a strip that reads as the seam line.
- The person: no corner under the knee any more (fixed in the mesh files, also in the view; the body the cloth meets is unchanged), a soft shade in the armhole, hair that casts hair-shaped shadows.
- While it works there are no per-sample timers, the screen stays on where the browser can, and the dialog asks to keep the page open. One time estimate, none while the cloth settles.

**Colors** (Soft box, a patch on the chest, out of 255): denim 1, khaki skirt 1, gray-blue T-shirt 8 darker, white shirt 15 darker, pink dress 17 darker. The shift is the same in red, green and blue, so the hue holds. Very light colors read darker because of the soft highlight limit and the figure's shade.

**Shiny fabrics** keep their color flat toward the camera and have bright bands and darker troughs in the folds. Silk satin, median of the chest, out of 255: ivory within 6, dusty rose within 2, navy up to 12 lighter (its bands). No pure white on the cloth. Matte fabrics, the view and Quick are unchanged. No preset is a leather.

**Measured** (SwiftShader, no GPU, 4 CPUs shared with other work, so times are high and uneven).

| 3 images of 2048 px | time |
|---|---|
| Quick | 4 to 20 s |
| WebGL2, Final, finer cloth, four garments | 103 to 166 s |
| WebGPU, Final, finer cloth, T-shirt | 1255 s |

A Final video was not run to the end. A real GPU should be far faster (assumed, not measured).

**Size.** 3 166 051 bytes after gzip with ticket 33 merged, about 29 000 more than `main` (3 137 464). The limit is 3 179 000. Loading the final shaders on demand would not help: the service worker caches every file at the first load.

**The live view** draws with the same pipelines and the same light as before; only the leg's outline differs. Frame time was not timed.

**How it looks**, before on the left (`pictures/32/`):
- Front: [T-shirt](../pictures/32/tshirt-front.jpg), [dress](../pictures/32/dress-front.jpg), [shirt](../pictures/32/shirt-front.jpg), [skirt](../pictures/32/skirt-front.jpg).
- Side: [T-shirt](../pictures/32/tshirt-side.jpg), [dress](../pictures/32/dress-side.jpg), [shirt](../pictures/32/shirt-side.jpg), [skirt](../pictures/32/skirt-side.jpg).
- Near: [T-shirt](../pictures/32/tshirt-near.jpg), [dress](../pictures/32/dress-near.jpg), [shirt](../pictures/32/shirt-near.jpg), [skirt](../pictures/32/skirt-near.jpg).
- [Soft box, Window, Dramatic](../pictures/32/lights.jpg); [fabrics](../pictures/32/fabrics.jpg) (top: satin ivory, dusty rose, navy; bottom: taffeta, denim, cotton jersey); [one run on WebGPU](../pictures/32/tshirt-webgpu.jpg).

**Better than the mockups before:** whites are white, the floor shadow has direction, the body and garment have shape, and the collar, darts, seams, cuffs and hems read.

**Still worse than Clo3D** (from general knowledge, not compared side by side):
- The shirt's collar: it now has two visible layers, but the gap at the stand and the flat points do not look like a pressed collar.
- Seams are a thin line, without puckering or pressed allowances.
- No light bounced from cloth to cloth or skin. Weave and knit near are weak. Satin's bright bands follow the soft box only: it mirrors no room, no skin and no other cloth, so it looks smoother and more even than real satin.
- The person's arms and ankles have a slightly uneven outline; face and hands look like a model, not a photo. One pose, no depth of field.

**Assumed.** 10 mm is fine enough; the light values suit the user (chosen by eye).

**Not met.**
- Not measured on the iPad or any real GPU.
- A browser whose GPU cannot blend into 16-bit float textures gets quick pictures only; this path was not run.
- A dark block behind the export dialog in WebGPU screenshots is there in the build before this ticket too; left as it is.
- The Vietnamese words were not reviewed by a person.
