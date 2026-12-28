# 48: Hair edges that look grown

**Why:** After ticket 45 the person's hair still looks made. The man's temple corner is square, the strands at his hair edge look like a comb and his front has little volume. The woman's hair edge looks bristly close up (the low bun is her default, so it is the most seen). Her ponytail is thin separate ribbons.

**What:** Hair only, one item at a time: (1) the man's temple, edge and front volume; (2) the hair edge of the pulled-back hair; (3) the ponytail. An item that does not get better stays as on main.

**Done when:**

- Pictures at 64 samples of each head (front, three-quarter, side, back, near the hairline), side by side with main's at the same camera: better, and no view worse.
- No cap or helmet look.
- The assets come byte for byte from `scripts/make-person.py`; the first load stays under 3 309 000 bytes after gzip; hair files and triangles stay inside the present limits.
- The live view looks right, and its frame is measured against main on this machine.

**Limits:** Made here or CC0, no likeness of a real person. At most 5 hours.

**Blocked by:** 45

**Status:** done; three points below are only partly met

## Result

Pictures are in `.scratch/toile-v2/pictures/48/`, main above and this ticket below, at 64 samples: `man.jpg`, `bun.jpg`, `pony.jpg` (front, three-quarter, side, back, the other three-quarter, back three-quarter), `man-near.jpg`, `bun-near.jpg` (the hairline), `tail.jpg`, `live.jpg` (live view: bun above the line, man below).

**Man.** The temple recedes in an M and runs into the sideburn in a soft curve. The front stands higher. Single hairs of their own lengths, angles and widths replace the comb. The crown's parts and the sideburn follow the new line, so the stubble painted on his skin changed too.

**Low bun and the pulled-back edge.** The hairs at the edge are shorter, thinner and follow the combing. The difference is small: it shows near the hairline, hardly at 0.75 m.

**Ponytail.** One tail: a core that is drawn in to a point, 25 locks that end at their own lengths, 56 loose hairs.

**Measured.** Hair files: bun 135 kB (main 110), ponytail 143 kB (96), man 145 kB (85), limit 160 KiB. Triangles: 9,480 (8,430), 9,570 (7,204), 8,229 (5,629). One body with its default hair: women 1.07 MB, men 1.00 MB, limit 1,536 KiB. First load 3,232,285 bytes after gzip, limit 3,309,000. The assets are the same byte for byte after a second run of the script.

**Live frame** (software renderer on a shared machine, medians of 30 frames, runs of the same build differ by up to 40 %): no difference for the whole figure that stands out of the noise. Near the ponytail 269 and 350 ms against main's 233 and 303 ms (about 15 % more). Near the bun and the man, two runs each gave no clear direction.

**Not met, or weak:**

- Man: a dark band with a fringe under it is still visible at the front edge from close up, the fringe is rather even, and the top outline is a little jagged.
- Woman: the pale strip of the cap's edge at the forehead is as on main; from close up it still reads as made. A few grey specks by the temple in front views.
- Ponytail: smooth and straight-sided, and its locks show as ribbons from close up. It does not move and is not fitted against the garment.

**Assumed.** "Better" is judged by eye from these pictures only; the user has not judged them.
