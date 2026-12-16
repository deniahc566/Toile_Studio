# 15: Collide with the avatar

**What to build:** A piece on an arrangement point falls onto the avatar and stays on the body. It does not go through the avatar.

**Blocked by:** 13 Hanging cloth: first GPU solver, 14 Arrangement

**Status:** ready-for-agent

- [ ] A signed distance field (SDF) of the avatar is made once, off the main thread.
- [ ] Cloth vertices stay outside the avatar. Cloth thickness and friction have an effect.
- [ ] The SDF uses only WebGPU default features (r16float, or r32float with manual trilinear filtering).
- [ ] Test: after the cloth comes to rest, no vertex is inside the avatar.
