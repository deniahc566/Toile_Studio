# 20: A smaller first load

**What to build:** The first load grew with each ticket of v2, by about 240 KB after gzip (the tickets' Results have the parts: 11 +66, 02 +30, 14 +24, 08 +16, 17 +57, 12 +34 and smaller ones). On a phone network a visitor waits for it before the first design shows. Make it smaller without taking anything away.

**Blocked by:** nothing. Ticket 07, 13 and 18 add more later: leave a check that holds the line.

**Status:** ready-for-agent

- [ ] A table of the first load now (gzip and brotli): the wasm by crate and by the biggest functions and data, the JavaScript by part, the CSS, the fonts, the avatar; and what the first screen needs of it.
- [ ] The first load is smaller by 200 KB gzip or more against 33c3b1f, or the Result says plainly what stops it.
- [ ] Nothing gets slower that a person feels: the time to the first design, the time of a cloth frame on the CPU path, the meshing, the shape of the body; measured before and after.
- [ ] CPU = GPU difference 0 m still holds (the browser check), on WebGPU and on the CPU path.
- [ ] A check in CI fails when the first load passes a limit that is written in one place, with the size in its message.
