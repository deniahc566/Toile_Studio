# 29: Make the body field on the first Simulate

**What to build:** The app makes the avatar's collision field (ticket 15, about 1 s of one worker core, 3.3 MB) only when the user first simulates, not at every start. Start-up on iPad is lighter, and a user who only drafts patterns never pays for it.

**Blocked by:** 16 Sew in 3D, 17 Drag cloth in 3D (both change the simulation start)

**Status:** ready-for-agent

- [ ] No body worker starts before the first Simulate (a browser check counts the requests of the worker script).
- [ ] The first Simulate shows that it prepares the avatar ("Preparing the avatar" in the simulation status) and then simulates; later ones do not wait.
- [ ] The field is kept for the rest of the session; a failure still simulates without collision, with the message of today.
- [ ] Measure the main thread during the field's arrival (long tasks) on a quiet machine and report it. In `check:all` on a loaded machine, "Show mesh: the page stays responsive" saw tasks of 0.4 to 0.85 s after ticket 15, but not reliably, and not with a profiler on. Find the cause or show that it is load.
