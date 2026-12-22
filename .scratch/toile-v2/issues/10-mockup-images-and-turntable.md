# 10: Mockup images and a turntable video

**What to build:** Export › Mockup makes images to show and sell:
- front, back and side views of the design on the avatar, or without the avatar (a ghost mannequin);
- a size of up to 2048 px;
- a background from the theme, white, or transparent;
- each colorway.

Export › Video makes a 360° turnaround (MP4 where the browser can make it, else WebM). It uses the look of ticket 11. This replaces MVP ticket 59 (render, snapshots, video, export formats) and the poses of 57: read them; a few poses for mockups (standing, walking, hand on hip) are in scope if the cloth stays stable.

**Blocked by:** 04, 11

**Status:** done except Safari (not run) and the poses (left)

- [x] PNG export of front, back and side at 2048 px, with the avatar or as a ghost mannequin, on white, themed or transparent; a browser check compares the views to references.
- [ ] A turntable video of about 6 s at 30 fps plays in Safari and Chrome; on Safari 17 it is MP4.
- [x] Works on WebGPU and WebGL2; the drape is at rest before the capture.
- [x] One image per colorway when the design has several.

## Result (2026-12-22)

**Export mockup images** and **Export 360° video** are in the Export menu of the design editor. They are off until a piece is on the avatar. Their code (7.6 kB JavaScript and 0.6 kB CSS, gzip) loads when a menu item asks for it.

**Images.** Front, back and side as square PNG files of 2048 or 1024 px; on the avatar or as a ghost mannequin; on white, the theme's color (`--surface-app`) or nothing; in each colorway, or only the look now. The export waits until the cloth is at rest (it starts a cloth that does not run), shows "Image n of m" and can be stopped. One camera distance for the whole set; without the avatar it frames the garment alone. White and theme images have a soft shadow under the avatar; transparent and ghost images have none. The result shows each picture, then:
- on a touch device whose share sheet takes files (iPad): **Share** gives every file at once (Save Image, Save to Files), and **Download zip** is there too;
- else one **Download**: several files are one zip with stored entries, written by `app/src/mockup/zip.ts` (no dependency; PNG is compressed already).

The share sheet needs a tap, and the images take seconds, so nothing is saved by itself.

**How a picture is drawn.** `ViewportRenderer::render_still` (`crates/render/src/still.rs`) draws with the view's own draw code into targets of its own (4x antialiasing), then reads the pixels back. So a new thing that the view draws this way (the trims of ticket 17) is in a mockup with no more work; ticket 17 was not merged into this branch, so that was not tried. The view, its camera and its targets do not change, and the cloth is not built again. A colorway is put on for the draw only: no command, no undo step. All the colorways use the same drape, that of the active one (the fabric of the other colorway changes its look, not how it hangs).

**Ghost mannequin.** The avatar is not drawn. The inside of the garment then shows through the neck and the sleeves. In every mockup (not in the view) an inside face is 42 % darker, has no logo, and shows only 30 % of the print, so it reads as the inside of the fabric.

**Video.** One turn in 6 s at 30 frames a second (180 frames, 2° each), 1080 or 720 px square, on white or the theme's color, in the look now (not one video for each colorway), with the avatar or as a ghost. Each frame is drawn and then encoded with WebCodecs `VideoEncoder`, so a slow device makes a smooth video, only later. MP4 with H.264 where the browser can encode it, else WebM with VP9 or VP8, else a message. The files are written by code of our own (`app/src/mockup/video/mp4.ts` 1.0 kB and `webm.ts` 0.8 kB, minified and gzipped). The library `mp4-muxer` 5.2.2 is 8.9 kB the same way, writes only MP4, and its author replaced it with `mediabunny`.

**Why not `MediaRecorder`.** It records a stream in real time, so a slow device drops frames. Safari has it with MP4 and H.264 (webkit.org/blog/11353/mediarecorder-api), with a bug report on a canvas capture that gave a blank video (bugs.webkit.org/show_bug.cgi?id=229611). `VideoEncoder` is in Safari from 16.4 (video only; caniuse.com/webcodecs) and in Chrome from 94. These are from search summaries: the pages themselves could not be opened from the session.

**Numbers** (this machine: 4 CPUs shared with other agents, Chromium 158, SwiftShader in place of a GPU):
- 6 images of 2048 px: 8 to 12 s.
- A video of 720 px: 40 to 65 s with WebGPU on SwiftShader, 34 s with WebGL2 and the wait for the cloth (a probe, not a check); 6.00 s long, 180 frames, H.264 High, 1.4 MB (ffprobe).
- WebGL2 against the WebGPU reference pictures: 0.07 to 0.14 of 255 on average.
- The first load (gzip): the main JavaScript +1.8 kB (281.96 to 283.76, mostly the new texts in two languages), the engine's wasm +6.5 kB (1683.74 to 1690.19). No new dependency.

**Tests.** Native: `still.rs` (the framing, the scene of each background, the unpremultiply, the row padding). App: `mockup.test.ts` (the plan, the wait, the images from a fake canvas, Cancel, the zip, the share sheet, the MP4 and WebM structure, the choice of format). Browser: `browser-test-mockup.mjs` (`ONLY="v2 ticket 10"`): the views against `app/scripts/references/` (64 x 64 averages; `UPDATE_REFERENCES=1` writes them again), white and alpha 0 backgrounds, the rim of a transparent image, denim in the second colorway, a video that plays, the view unchanged, targets of 44 px and Share at touch density, axe.

**Not met or not done.**
- **Safari was not run**, so the second box is open. In Chromium the MP4 is made and plays. On Safari 17 the code takes the MP4 path if `VideoEncoder.isConfigSupported` accepts H.264; that is expected, not seen. The share sheet of a real iPad was not run either (the check uses a stand-in).
- **No real GPU was used.**
- WebM was not made in a browser (this Chromium encodes H.264); its writer has only the structure test.
- **Poses (standing, walking, hand on hip) are left.** The avatar has one pose. A pose needs a rigged body, a new signed distance field for the cloth and a new drape for each pose, and the cloth's stability in each: a ticket of its own.
- One video for the look now; no video for each colorway.
