# 22: Verify the MVP on a real iPad

**What to build:** A person runs the MVP script on a real iPad (M1 or newer, iPadOS 26, Safari): draw a T-shirt pattern, sew it, put it on the avatar, change the fabric and export glTF. The results are recorded.

**Blocked by:** 06 Apple Pencil and touch gestures, 16 Sew in 3D, 17 Drag cloth in 3D, 18 Fabric library, 19 Edit the pattern while simulating, 20 Export glTF, 21 Install as an app (PWA)

**Status:** ready-for-agent

- [ ] The full script runs on a real iPad without a block.
- [ ] Recorded: frame rate with 20k to 50k vertices (target 30 fps), memory (target below 1 GB), first-load size after compression (target 5 to 8 MB).
- [ ] Each problem found is a new ticket.

## Results

**2026-12-17, first try:** iPad Pro 12.9-inch (5th generation, M1), iPadOS 17.5.1, Safari 17.5, https://toile-studio.pages.dev.

- The app shell, the menus, the tool rail, the theme switch and the "No project" empty state show and fit at 12.9 inch, landscape.
- The 2D pattern and the 3D view show "This browser does not have WebGPU". Safari 17 has no WebGPU (Safari 26, iPadOS 26, is the first with WebGPU on). The script cannot run until the iPad has iPadOS 26.
- Problem found and fixed: the message told the user to use Chrome or Edge, but on an iPad every browser uses the system's WebKit. On an iPad or an iPhone it now says "Update iPadOS to version 26 or later" (or iOS).
- The user keeps iPadOS 17.5.1. Tickets 40 (draw with WebGL2 without WebGPU) and 41 (the cloth on the CPU without WebGPU) make Toile run there. Next: run the script again on iPadOS 17.5.1 after 40 and 41.
