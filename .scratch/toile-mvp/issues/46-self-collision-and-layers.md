# 46: Cloth collides with itself, and layers

**What to build:** Today the cloth collides only with the body (ticket 15): a fold can pass through itself and close flat, and two pieces that lie on each other (a lining under a front, a pocket on a front, a collar on a neckline, a jacket over a shirt) go through each other. The cloth collides with itself and with the other pieces, and each piece has a layer, so that a piece of a higher layer stays outside a lower one where they overlap. The user asked for it (2026-12-17, the gap list against Clo3D: first priority).

**Blocked by:** None. Do it before 27 (both change the solver).

**Status:** ready-for-agent

- [ ] Self- and cloth–cloth collision in the VBD solver: vertex–triangle and edge–edge contact (Chen et al. 2024, the VBD paper's collision energies, or an equal method that fits the block solve), with a contact distance from the fabrics' thickness, friction from the fabrics, and a broad phase that runs on the GPU (and the same on the CPU). Say what you chose and why.
- [ ] Layers: each piece has a layer (0 by default; saved in the project, file version change with migration and fixture tests; one undo step; in the inspector and the pieces list menu). Where pieces of two layers overlap, the higher one stays on the outside of the lower one (on the side away from the body), also at the start of a simulation when they are placed on each other.
- [ ] The CPU solver and `solver.wgsl` stay equal operation by operation (the browser test's max difference 0 m, with collisions happening); the cloth worker of ticket 41 runs the same code.
- [ ] Tests: a sheet folded onto itself does not pass through (no vertex on the wrong side, a gap of at least the contact distance less a tolerance); two sheets dropped on each other stay apart; the sample bodice with a pocket or a facing on layer 1 rests with the layer outside; the lab tests (ticket 25, 38, 42) and the sew, body, drag and remesh tests still pass; the drape at 10 mm no longer folds through itself (README "Found, not fixed").
- [ ] Speed: the frame time of the sample bodice on SwiftShader (paired runs, as ticket 42 did) and of the CPU path (ticket 41) — measure and write them in the README; say what the collision costs. If it is more than 50 %, make the collision switchable per project (on by default) and say so.
- [ ] README: a section with the method, the numbers and what is left.
