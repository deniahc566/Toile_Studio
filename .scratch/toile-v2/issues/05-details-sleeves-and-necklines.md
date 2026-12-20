# 05: Details: sleeves and necklines that fit any template

**What to build:** The user adds details to a design from the Details list: necklines (round, V, boat, square) and sleeves (sleeveless, cap, short, three-quarter, long, puff). A detail fits where it goes:
- a sleeve is drafted from the armhole it goes into;
- a neckline cuts the front and back pieces and gets its own facing or band;
- the seams sew themselves.

The T-shirt's sleeves and neckline become details. Details are data in the template format (ticket 01), with attach points (neckline, armhole, hem, waist). A detail that does not fit a template is not offered for it. Drag-and-drop onto the 3D garment comes in ticket 08; here a tap in the list applies it.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] The detail format (attach points, what the detail needs from the template, its options and formulas) is documented in the README and tested.
- [ ] Each neckline and sleeve gives closed outlines and matching seams on the T-shirt at S–XL (native tests); the sleeve cap ease stays within the method's range.
- [ ] Applying, changing and removing a detail is one undo step each; the 3D garment sews and rests (browser check for one neckline and one sleeve).
- [ ] The recipe in the file keeps the details; fixture tests.
