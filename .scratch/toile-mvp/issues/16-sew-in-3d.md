# 16: Sew in 3D

**What to build:** When the user simulates, the seams from 2D pull the pieces together around the avatar. A front and a back with shoulder and side seams become a garment on the avatar.

**Blocked by:** 10 Sew in 2D, 15 Collide with the avatar

**Status:** ready-for-agent

- [x] Seams from 2D become sewing constraints in the simulation. Their stiffness increases until the edges meet.
- [x] The meshes of the two sides of a seam have matching vertices along the seam.
- [x] A seam with a length difference also sews (the difference is distributed).
- [x] A sample project with a front and a back bodice sews into a garment on the avatar.
- [x] Test: after rest, the seam gap is below a tolerance.

## Notes

- Seams: `toile_sim::cloth_seams` reads `Engine::seams` and keeps the seams whose two pieces are in the cloth (placed, with a current mesh). A seam whose span does not resolve is skipped. Nothing is saved.
- Matching vertices: `toile_mesher::mesh_inputs` puts the seam edge counts in `MeshInput.segment_edges`. Each seam gets the larger of its two sides' automatic counts, shared over the side's segments by length. M:N: the first seam's count stays. A folded piece: only real segments are sewn; their mirror images get the same count.
- Pairs: with the same count on the two sides, vertex k is sewn to vertex k. A length difference is then spread over all the edges. Otherwise (an M:N conflict), each vertex is sewn to the point at the same fraction of the other side's length.
- Springs: a new element kind (`KIND_SPRING`), zero rest length, with its own `springs` buffer (binding 13).
  - `solve` uses 7 of the 8 storage buffers (1 is free for 17). A new `sew` entry point uses 2.
  - The colouring takes the springs, so the two ends of a seam get different colours (7 colours on the sample).
  - The spring term comes after the hinges and before the contact.
- Stiffness ramp: a spring starts at 10⁻⁵ × its full stiffness (10⁵ N/m² × the length of seam it holds). After each step, while the gap is more than 0.5 mm and closes slower than 0.5 m/s, its stiffness doubles every 0.02 s, up to full. So the seams close at about 0.5 m/s, without a jerk. The stiffness and the last gap are GPU state; the CPU reference does the same.
- The first ramp (doubling while open, on time alone, from 10⁻³) closed the sample in 11 frames. Vertices reached 7 m/s and the cloth stayed crumpled near the hem (elastic energy at rest 0.009 J, now 0.0015 J). Slower time ramps were not clearly better.
- Pins: a piece sewn to another piece of the cloth has no pins and `gravity_start` 0. With 1, the bodice kept moving at about 0.1 m/s and did not come to rest. A piece with no seam to another keeps its two top pins. A seam on one piece (a dart) does not unpin.
- A seam added, deleted or flipped between placed pieces builds the cloth again.
- Sample: File > Open sample opens a copy of the sample bodice as a new stored project (`toile_engine::sample`, made with commands, no new file version). It has a front and a back on the torso points, with shoulder and side seams.
- Results on the sample (1509 vertices, 40 springs):
  - The shoulder seams start about 27 cm apart. The seams close (gap < 1 mm) at frame 30.
  - The fastest vertex reaches 2.8 m/s.
  - It comes to rest at frame 252 in the CPU test, 259 in the browser (the GPU reads the motion every 6 frames).
  - Largest seam gap at rest: 0.34 mm (CPU), 0.35 mm (GPU).
  - Nearest vertex to the body: 1.01 mm (CPU, the least over the run), 1.68 mm (GPU, at rest). It hangs on the shoulders, smooth, the hem at about 1.0 m.
  - GPU and CPU are equal after 40 frames on SwiftShader (max difference 0).
- Tests:
  - Native (`crates/sim/tests/sew.rs`): the bodice sews and rests; a 330 mm side is eased evenly onto a 300 mm one (each edge 4–5 % shorter); the pins policy.
  - Native (`crates/mesher/tests/seams.rs`): seam counts.
  - Browser (`browser-test-sim.mjs`): Open sample, Simulate, the seam gap at rest is < 1 mm, no vertex inside; GPU vs CPU with seams.
- Known:
  - The sample takes about 4.3 s of simulated time to come to rest (the CPU test allows 6 s).
  - The result depends on the mesh. With the back drawn at other places in 2D (other meshes), the elastic energy at rest was 0.0014–0.0054 J, the time to rest 3.9–5.6 s, and one of five meshes was not at rest after 6 s. The CPU test bounds the energy at 0.008 J (the first ramp: 0.009 J).
