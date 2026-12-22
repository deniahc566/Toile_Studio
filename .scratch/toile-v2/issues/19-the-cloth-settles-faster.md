# 19: The cloth settles faster after a change

**What to build:** Ticket 04 left its first box open: after a change the cloth takes too long to rest. Split from it on 2026-12-22.

| Change on the T-shirt (WebGPU path) | Frames to rest now | At 60 frames a second |
|---|---|---|
| short → long sleeves (starts from the placement) | 222 | 3.7 s |
| body length 60 → 64 cm (from the drape) | 88 | 1.5 s |
| size M → L (from the drape) | 191 | 3.2 s |

The user watches the garment move for that time after each tap. The goal is a cloth that looks settled soon and stops, with the same final drape.

**Blocked by:** 04

**Status:** ready-for-agent

- [ ] Short → long sleeves on the T-shirt: at rest in 120 frames or fewer (2 s at 60 frames a second), seams under 1 mm, no vertex inside the body; the size and the body length sooner than now. The numbers for the skirt and the dress too.
- [ ] The final drape is the same as today within the difference between two runs of today (say how it was measured), and the fabric lab (`lab`), the sewn bodice (`sew`), the sized bodies and the skirts pass with no limit changed.
- [ ] The drag of the cloth (MVP tickets 17 and 34) feels as now: its tests pass; a damped settle does not slow a drag down.
- [ ] The CPU and the GPU solver stay the same operation by operation (difference 0 m in the browser check).
- [ ] The time of a frame does not grow by more than 5 %.
- [ ] The rest watch does not stop a cloth that still moves in a way that a person sees.
