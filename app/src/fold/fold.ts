// The fold line of a symmetric piece (ticket 09), as the UI sees it. A piece can have one fold
// line: a straight segment of its outline. The engine shows and measures the whole piece (the
// drawn half and its mirror); the snapshot has the drawn half's points and the fold (`fold`, a
// segment by its start point). Commands: setFold, clearFold, unfold.
import type { Editor } from '../editor.svelte.js';
import type { Command, PointId, Snapshot } from '../generated/toile_web.js';

/** The fold line state of a segment: null for a segment of an internal line (or no segment). */
export interface SegmentFold {
  /** The segment is the fold line of its piece. */
  on: boolean;
  /** The segment can be a fold line: it is straight. */
  straight: boolean;
}

export function segmentFold(editor: Editor, segment: PointId): SegmentFold | null {
  const info = editor.segment(segment);
  if (!info || info.line !== undefined) return null;
  const piece = editor.pieces.find((p) => p.id === info.piece);
  return { on: piece?.fold === segment, straight: info.kind === 'line' };
}

/** The message when an edit removed fold lines: a curve, a point added on the fold line, or one of its points deleted. Null if none was removed (or the command was about folds, undo, redo). */
export function removedFoldsMessage(command: Command, before: Snapshot | null, after: Snapshot | null): string | null {
  if (['undo', 'redo', 'newProject', 'setFold', 'clearFold', 'unfold'].includes(command.type)) return null;
  const now = new Map((after?.project?.pieces ?? []).map((piece) => [piece.id, piece.fold]));
  const removed = (before?.project?.pieces ?? []).filter((piece) => piece.fold != null && now.get(piece.id) === null).length;
  if (removed === 0) return null;
  const rule = 'A fold line must be a straight segment.';
  return removed === 1 ? `The fold line was removed. ${rule}` : `${removed} fold lines were removed. ${rule}`;
}
