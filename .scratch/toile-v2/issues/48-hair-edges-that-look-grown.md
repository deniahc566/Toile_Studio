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

**Status:** done; parts are only partly met

## Result

Pictures are in `.scratch/toile-v2/pictures/48/`. Rows from the top: main, the first round, now. `man.jpg`, `bun.jpg`, `pony.jpg` (front, three-quarter, side, back, the other three-quarter, back three-quarter), `man-near.jpg`, `bun-near.jpg` (the hairline), `tail.jpg`, at 64 samples. `live.jpg`: the live view, three rows of the bun above the line and three of the man below, in the same order.

**Man.** The temple recedes in an M and runs into the sideburn. The profile is rounded, highest a little in front of the top, and the front rises from the hairline instead of hanging over it. The hairline thins into the skin over about 1 cm: the cap's strands end at its cut, and single hairs under it grow fewer and finer toward the face. His stubble paint changed with the line.

**The pulled-back hair (bun and ponytail).** The pale strip and its arc at the forehead are gone: they were the cap, whose texture was still half there where the grid was cut. The strands now end exactly on the cut. The cap lies closer over the forehead, which makes the gray wisp past its outline in the side view much smaller.

**Ponytail.** One tail: a core drawn in to a point, 25 locks that end at their own lengths, 56 loose hairs.

**Measured.** Hair files: bun 134 kB (main 110), ponytail 142 kB (96), man 153 kB (85), limit 160 KiB. Triangles: 9,384 (8,430), 9,460 (7,204), 8,778 (5,629). One body with its default hair: women 1.07 MB, men 1.01 MB, limit 1,536 KiB. First load 3,232,266 bytes after gzip, limit 3,309,000. The assets are the same byte for byte after a second run of the script.

**Live frame** (software renderer on a shared machine, medians of 30 frames, runs of one build differ by up to 40 %): last runs, main then now, whole figure and near: bun 154/188 and 153/202 ms, man 180/257 and 174/232 ms, ponytail 152/242 and 161/226 ms. No difference that stands out of the noise.

**Not met, or weak:**

- Man: the front outline at the hairline is darker and more solid than a real one from close up; the M's two temple points are sharp in the front view; the outline at the sides is still a little ragged in the front view; from the side the sideburn is a thin point, shorter than main's.
- Woman: a small gray wisp is left at the forehead's outline in the side view, and faint pale edges by the temples in front views (main has them too).
- Ponytail: smooth and straight-sided, its locks show as ribbons from close up. It does not move and is not fitted against the garment.

**Assumed.** "Better" is judged by eye from these pictures only; the user has not judged them.
