# 22: Verify the MVP on a real iPad

**What to build:** A person runs the MVP script on a real iPad (M1 or newer, iPadOS 26, Safari): draw a T-shirt pattern, sew it, put it on the avatar, change the fabric and export glTF. The results are recorded.

**Blocked by:** 06 Apple Pencil and touch gestures, 16 Sew in 3D, 17 Drag cloth in 3D, 18 Fabric library, 19 Edit the pattern while simulating, 20 Export glTF, 21 Install as an app (PWA)

**Status:** ready-for-agent

- [ ] The full script runs on a real iPad without a block.
- [ ] Recorded: frame rate with 20k to 50k vertices (target 30 fps), memory (target below 1 GB), first-load size after compression (target 5 to 8 MB).
- [ ] Each problem found is a new ticket.
