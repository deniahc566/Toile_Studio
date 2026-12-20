# 11: Fabric look: weave, prints, logos and colorways

**What to build:** Fabrics look like fabrics, and designs can have prints and logos:
- each fabric preset has a look (weave or knit texture, sheen, how it takes light) on WebGPU and on WebGL2;
- the user uploads a print (an image), sets its scale and angle, and it repeats on the pieces along the grain;
- a logo or a graphic is placed on a piece;
- a design has colorways (fabric and print sets) and the user switches between them.

Uploads are kept in the project (OPFS), with a size limit and a clear message. The glTF export carries the textures. This replaces MVP ticket 55: read it for its research.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] Each fabric preset has a look that a person can tell apart in the 3D view (cotton, silk, denim, jersey); a browser check compares pixels on WebGPU and WebGL2.
- [ ] A print repeats along the grain with its scale and angle, and matches across a seam where the pieces line up; a logo stays where it was placed after a change.
- [ ] Colorways: add, rename, switch; one undo step each; kept in the file.
- [ ] Uploads over the limit are refused with a message; projects with uploads export and open again; glTF has the textures and passes the glTF validator.
