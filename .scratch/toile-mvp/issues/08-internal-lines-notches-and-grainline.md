# 08: Internal lines, notches and grainline

**What to build:** The user adds internal lines, notches and a grainline to a piece. These marks stay in their correct positions when the pattern changes.

**Blocked by:** 05 Edit points and curves

**Status:** done

- [x] Draw an internal line (straight or curve) inside a piece.
- [x] Put a notch on the outline. It keeps its relative position when the outline changes.
- [x] Each piece has a grainline with an angle, drawn in the warp color. The default is vertical.
- [x] Saved with the project and can be undone.

## Notes

- Internal lines are owned by a piece: an open path of the piece's own points (not outline points), with `Curve::Line` or `Curve::Cubic` segments. The Internal line tool (I) places straight segments; a segment becomes a curve with the Select tool and the segment inspector (Type: Curve), as for outlines. Every edit (also an outline edit) that would put a line outside the piece is refused.
- Notches are `(segment start PointId, arc-length fraction 0..1)`. Decision: an outline edit never removes a notch; when a point of its segment is deleted, the notch goes to the nearest place on the joined segment. `insertPoint` before or after a notch keeps its place on the page.
- Grain angle: degrees in (-90, 90], 0 = pattern +y (warp vertical), `warp = (-sin a, cos a)`, positive turns clockwise on screen (45° is "/"). The grainline is automatic (center of the piece, 60 % of its length along the grain) until drawn with the Grainline tool (G); "Center grainline" makes it automatic again.
- File version 3 after the merge with ticket 10 (seams are version 2): migration step 2 → 3 `no_change`; old files load with no marks and a vertical grainline. Styles 13–16 (seams use 32–47; the table has 48 entries).
- Rust API for tickets 11, 18, 20: `Piece::internal_polylines(tolerance)`, `Piece::line_path`, `Piece::grain_direction()`, `Grainline::warp()/weft()/angle()`, `Piece::notches()`, `Piece::notch_frame`. See README "Internal lines, notches and grainline".
