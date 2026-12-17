# 47: Dart and pleat tools

**What to build:** Pattern makers draw darts and pleats all the time. Today Toile has internal lines, notches, grainlines and fold lines (ticket 08, 09), but no dart or pleat: the user has to draw them as outline points by hand, and the 3D garment does not close them. Add a Dart tool (D) and a Pleat tool, as in the design system's ToolIcons and ToolRail (Dart, Pleat), and sew them in 3D. The user asked for it (2026-12-17, the gap list against Clo3D).

**Blocked by:** None.

**Status:** ready-for-agent

- [ ] Dart tool: on an edge of a piece, the user places the dart (point on the edge, width, length or the apex point; a NumberField for each in the inspector, "every drag has a number"). The outline gets the dart's two legs (the "dart legs" meet at the apex); the seam allowance and the mesh follow. The dart can be moved, resized and deleted; one undo step each. Internal (fisheye) dart optional: say if you leave it out.
- [ ] Pleat tool: on an edge, a knife or box pleat with its depth (the fold lines and the direction mark on the piece, the outline at the top edge folded as the pattern maker cuts it). One undo step each.
- [ ] In 3D the dart's legs are sewn to each other (as a seam, ticket 16 and 31) and the pleat's fold lines fold (a fold angle on the hinge line, or the pleat's top edge sewn folded); the sample bodice gets a bust dart or a waist dart in a new sample (tests use it) that drapes closed on the avatar.
- [ ] The project file keeps darts and pleats (file version change with migration and fixture tests); the DXF export of ticket 48 can write them later (keep the model simple to export).
- [ ] UI in both languages (ticket 39 catalogs; "pen", "ly" are in the glossary), the tool rail and its shortcuts (D for Dart; choose one for Pleat and say it), touch and Pencil (tickets 06, 23, and ticket 43's draft buttons if it is merged).
- [ ] Tests (engine geometry, the tool, the mesh, the 3D sewing) and browser checks; README section.
