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
- A final picture is the mean of 64 samples (24 per video frame) of the view's own draws, each with one direction of a soft key light, one of the light from all around, a shadow map for each and the camera moved by a part of a pixel. So soft shadows, occlusion, the floor shadow and smooth edges come from one method. A backdrop with a soft gradient; light set-ups Soft box, Window, Dramatic; shiny fabrics mirror the room.
- "Finer cloth" (on by default): the pieces meshed again at half their edge length (10 mm for 20 mm), the drape carried over, settled apart for at most 3 s of simulated time. The design and the view are not touched. It did not crumple: it adds folds on the chest and the sleeves; on long sleeves they are many.
- Edges that are not sewn get a 2.6 mm lip; each side of a seam gets a 1.7 mm strip that reads as the seam line. Topstitch and buttons are the design's own trims; none are added.

**Measured** (SwiftShader, no GPU, 4 CPUs shared with other work, so times are high and uneven).

| | time |
|---|---|
| Quick, 3 images (before and now) | 4 to 20 s |
| WebGL2 (cloth on the CPU), Final, finer, 3 images 2048 px: T-shirt / shirt / skirt / dress | 99 / 184 / 93 / 135 s |
| WebGPU, Final without finer cloth, T-shirt, 3 images 1024 px | 110 to 160 s |
| WebGPU, Final, finer, shift dress, 3 images 2048 px | 1541 s |
| WebGL2, Final video 1080 px, 180 frames | about 10 min by its own estimate, not run to the end |

SwiftShader runs compute shaders very slowly; a real GPU should take seconds for the images (assumed, not measured). The estimate in the dialog is from the rate so far; in the first seconds it can be 2 x too high.

The first load grew by 23 413 bytes after gzip (3 014 014 before, 3 037 427 now); the limit is now 3 045 000.

**The live view** uses the same pipelines and draws as before; its shaders are the same code with the light in small functions. A screenshot of the view (WebGL2) is byte for byte the same before and after. The quick stills are within 0.12 of 255 of the ticket 10 references (WebGPU). Frame time was not timed.

**How it looks**, before on the left (`pictures/32/`): [shirt](../pictures/32/shirt-front.jpg), [shirt near](../pictures/32/shirt-near.jpg), [shirt back](../pictures/32/shirt-back.jpg), [dress](../pictures/32/dress-front.jpg), [dress side](../pictures/32/dress-side.jpg), [skirt side](../pictures/32/skirt-side.jpg), [T-shirt](../pictures/32/tshirt-front.jpg), [window light](../pictures/32/tshirt-window.jpg), [dramatic light](../pictures/32/tshirt-dramatic.jpg), [silk satin, denim, cotton](../pictures/32/fabrics.jpg).

**Better than the mockups before:** the figure stands in a room and not on a white sheet; the body and the garment have shape; folds, darts, seams, collar, cuffs and hems read; satin shines; edges are smooth.

**Still worse than Clo3D** (from general knowledge, not compared side by side): no light bounced from cloth to cloth or skin; fabric has thickness only at its edges; weave and knit detail near is weak; the person's face, skin and hands are still simple and look like a model, not a photo; one pose only; no depth of field.

**Assumed.** 10 mm is fine enough; 3 s of settling is enough (the fine cloth starts from a settled drape); the light values suit the user (chosen by eye).

**Not met.**
- Not measured on the iPad or on any real GPU.
- From the side, the inside of an armhole can show as a dark sliver beside the arm (shift dress).
- A browser whose GPU cannot blend into 16-bit float textures gets a note and quick pictures only; this path was not run.
- The WebGL2 final pictures were run by a local script, not by the browser check.
- The Vietnamese words were not reviewed by a person.

