# 10: Mockup images and a turntable video

**What to build:** Export › Mockup makes images to show and sell:
- front, back and side views of the design on the avatar, or without the avatar (a ghost mannequin);
- a size of up to 2048 px;
- a background from the theme, white, or transparent;
- each colorway.

Export › Video makes a 360° turnaround (MP4 where the browser can make it, else WebM). It uses the look of ticket 11. This replaces MVP ticket 59 (render, snapshots, video, export formats) and the poses of 57: read them; a few poses for mockups (standing, walking, hand on hip) are in scope if the cloth stays stable.

**Blocked by:** 04, 11

**Status:** ready-for-agent

- [ ] PNG export of front, back and side at 2048 px, with the avatar or as a ghost mannequin, on white, themed or transparent; a browser check compares the views to references.
- [ ] A turntable video of about 6 s at 30 fps plays in Safari and Chrome; on Safari 17 it is MP4.
- [ ] Works on WebGPU and WebGL2; the drape is at rest before the capture.
- [ ] One image per colorway when the design has several.
