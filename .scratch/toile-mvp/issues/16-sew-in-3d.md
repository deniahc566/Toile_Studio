# 16: Sew in 3D

**What to build:** When the user simulates, the seams from 2D pull the pieces together around the avatar. A front and a back with shoulder and side seams become a garment on the avatar.

**Blocked by:** 10 Sew in 2D, 15 Collide with the avatar

**Status:** ready-for-agent

- [ ] Seams from 2D become sewing constraints in the simulation. Their stiffness increases until the edges meet.
- [ ] The meshes of the two sides of a seam have matching vertices along the seam.
- [ ] A seam with a length difference also sews (the difference is distributed).
- [ ] A sample project with a front and a back bodice sews into a garment on the avatar.
- [ ] Test: after rest, the seam gap is below a tolerance.
