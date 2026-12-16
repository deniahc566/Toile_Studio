// The seam allowance (ticket 07), as the UI sees it. A piece has one width (`allowance.width`,
// default 10 mm, 0: no allowance), and an outline segment can have a width of its own
// (`allowance.segments`, by its start point). The engine makes the cutting line and draws it; the
// snapshot says why a piece has none (`allowance.error`). Commands: setAllowance,
// setSegmentAllowance. The fold segment of a folded piece (ticket 09) is not an edge: it has no
// allowance.
import type { Editor } from '../editor.svelte.js';
import type { PieceId, PointId } from '../generated/toile_web.js';

/** The engine's largest seam allowance, mm (toile_engine::MAX_ALLOWANCE). */
export const MAX_ALLOWANCE = 100;

/** The seam allowance of an outline segment: null for a segment of an internal line, the fold segment, or no segment. */
export interface SegmentAllowanceInfo {
  piece: PieceId;
  /** The width that the segment has, mm: its own, or its piece's. */
  width: number;
  /** The segment has a width of its own. */
  own: boolean;
}

export function segmentAllowance(editor: Editor, segment: PointId): SegmentAllowanceInfo | null {
  const info = editor.segment(segment);
  if (!info || info.line !== undefined) return null;
  const piece = editor.pieces.find((p) => p.id === info.piece);
  if (!piece || piece.fold === segment) return null;
  const own = piece.allowance.segments.find((s) => s.segment === segment);
  return { piece: piece.id, width: own?.width ?? piece.allowance.width, own: own !== undefined };
}
