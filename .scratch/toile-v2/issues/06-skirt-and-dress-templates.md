# 06: Skirt and dress templates

**What to build:** Two more templates in the template format:
- an A-line skirt with a waistband, a zip or an elastic waist (an option), and the length as a range;
- a shift dress, a bodice-and-skirt dress with darts (the dart model of MVP ticket 47), that takes the necklines and sleeves of ticket 05.

Each is drafted by a Vietnamese method with sources.

**Blocked by:** 01, 05

**Status:** done, with the limits in "Not met or not done"

- [x] Both templates at S–XL: closed outlines, seams of equal length, darts that close (native tests).
- [x] Each drapes and rests on the avatar with the seams closed (browser check); the skirt sits at the waist without sliding down (the waistband pins or the body holds it).
- [x] The dress takes each neckline and sleeve of ticket 05.
- [x] Sources listed; assumed values marked.

## Result

Two new templates, each with a card on the home screen and in the Templates panel, in both languages.

**A-line skirt** (`crates/engine/templates/a-line-skirt.json`). With a zip: a front on the fold, two back halves (the zip is in the centre back seam), a straight waistband. With an elastic waist: a front, a back and a casing, no darts; the skirt is gathered onto the casing. Options: the waist, and the skirt length (35 to 90 cm, default height × 0.35). It has no pins: the hips hold it. Fabric: cotton khaki; the elastic casing is cotton-spandex jersey.

**Shift dress** (`shift-dress.json`). A bodice with a bust dart and a waist dart in front and a waist dart at the back, a skirt with darts that continue them, a waist seam. It has the attach points `neckline` and `armhole`, so it takes each neckline and sleeve of ticket 05; no detail was copied. A new design starts with the round neck and no sleeves. Options: fit, skirt length (default height × 0.33). Fabric: cotton interlock. With long sleeves, cotton poplin left a seam 5 mm open, and stretch poplin left 1.03 mm on size S.

**Darts.** The dart of MVP ticket 47 was in the engine. The template format now has `"darts"` on a piece (start, apex, end) and `"when"` (a piece that is there for one choice only). The project file format did not change. A design that is made again now keeps the IDs of its darts: without that, each change of a skirt or a dress started the cloth from its placement.

**Numbers**

- Native (`template/tests.rs`): S to XL and the ends of the measurement ranges. Outlines are closed and do not cross themselves, seams without ease are equal within 1 mm, and the dart legs close. The dress was drafted with all 4 × 6 combinations of neckline and sleeve.
- Native drapes (`crates/sim/tests/skirts.rs`): all rest, with no vertex in the body and each seam under 1 mm (0.44 to 0.65 mm).

| Skirt, from its placement | Slides down until rest | Rests, against the waist line |
|---|---|---|
| S, M, XL with a zip | 17.3 to 18.0 mm | 0.4 to 1.6 mm below |
| S, XL with an elastic waist | 27.6 to 28.6 mm | 13.0 to 13.5 mm below |

- Browser (`ONLY="v2 ticket 06"`, 4 checks passed): GPU against CPU 0 m for both.

| Skirt in the browser, in this order | The cloth | Waistband (the waist line) |
|---|---|---|
| M, zip | from its placement | 1061 mm up (1063) |
| length 62 cm | goes on from the drape | 1062 (1063) |
| length 90 cm (end of the slider) | from its placement | 1061 (1063) |
| size XL | goes on from the drape | 1071 (1090) |
| elastic waist | from its placement | 1074 (1090) |

The dress (M) rests with the round neck and no sleeves (seams 0.46 mm), and with the boat neck and long sleeves (0.48 mm).

**Sources.** Vietnamese method: the skirt and dress pages of thietkerap.com.vn ("Thiết kế rập váy chữ A", "Bài 2: … đầm căn bản", "Công thức thiết kế rập váy … phần 3", "Thiết kế rập áo đầm có đường ráp ngang eo") and diendanmay.com (the back waist drop); for the dress also the four sources of the T-shirt (ticket 01). The file names the source of each value. **All were read in web search summaries only; no page was opened.** thietkerap.com.vn and diendanmay.com could not be reached from this session: allow them in the network settings to check the formulas.

**Assumed values** (marked `assumed` in the files)

- Skirt: waistband height 3.5 cm, dart lengths 9 cm in front and 12 cm at the back, the elastic 4 cm shorter than the waist, the shape of the side curve, the hips never narrower than the waist.
- Dress: armhole ease, extra neck width and depth, back neck depth, the distance between the bust points, the bust point depth, where the darts stop, the front side line and its waist level (drawn so that the front and back side seams are equal after the dart), the place of the bust dart, the waist dart lengths, the side curve, the cap trim, the length that the necklines use.
- The dress takes the same chest width in front and at the back; the source gives a narrower back.

**Not met or not done**

- The dress has no zip and no other opening. It is drafted and draped as a knit dress; in a woven fabric a person could not put it on.
- The pattern PDF's cutting line goes into each dart (no dart cap), as for a dart of the advanced editor (MVP ticket 47).
- Skirt size L was not draped (its drafting is tested). Not every neckline with every sleeve was draped: each detail was draped at least once.
- A large change of the skirt length starts the cloth from its placement (the rule of ticket 04 for a seam that would open more than 3 cm).
- After the change to XL from the drape, the waistband rests 19 mm below the waist line; from its placement, XL rests 1 mm below.
- No pattern maker has checked the two patterns. No garment was sewn from them.
