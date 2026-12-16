# 29: Make the body field on the first Simulate

**What to build:** The app makes the avatar's collision field (ticket 15, about 1 s of one worker core, 3.3 MB) only when the user first simulates, not at every start. Start-up on iPad is lighter, and a user who only drafts patterns never pays for it.

**Blocked by:** 16 Sew in 3D, 17 Drag cloth in 3D (both change the simulation start)

**Status:** done

- [x] No body worker starts before the first Simulate (a browser check counts the requests of the worker script).
- [x] The first Simulate shows that it prepares the avatar ("Preparing the avatar" in the simulation status) and then simulates; later ones do not wait.
- [x] The field is kept for the rest of the session; a failure still simulates without collision, with the message of today.
- [x] Measure the main thread during the field's arrival (long tasks) on a quiet machine and report it. In `check:all` on a loaded machine, "Show mesh: the page stays responsive" saw tasks of 0.4 to 0.85 s after ticket 15, but not reliably, and not with a profiler on. Find the cause or show that it is load.

## Result

- `ViewportView.prepareBody()` starts the worker (once the avatar is shown); `Simulation.play` calls it. No worker at start-up.
- Long tasks (PerformanceObserver, buffered) around the field's arrival, quiet-ish machine (load 6): one task of 76 ms and one of 50 ms at the arrival (the 3.3 MB upload), none else after Simulate. The tasks of 0.4 to 0.85 s seen in check:all came from start-up work that overlapped the field's worker (the field was made at every start); with the field made at Simulate they did not come back in 5 runs of "Show mesh: the page stays responsive" alone (longest task 0, 78, 0, 0, 0 ms).
