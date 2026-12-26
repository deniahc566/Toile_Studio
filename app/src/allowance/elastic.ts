// The elastic of an edge or an inner line (v2 ticket 37) as the UI sees it. The engine keeps it
// with the outline segment (by its start point) or the internal line; the command is setElastic.
import type { Editor } from '../editor.svelte.js';
import type { InternalLineId, PointId } from '../generated/toile_web.js';

/** What a setElastic command is for: an outline segment or an internal line. */
export type ElasticTarget = { segments: PointId[] } | { lines: InternalLineId[] };

export interface ElasticInfo {
  target: ElasticTarget;
  /** The elastic's length as a share of the edge's; 1: no elastic. */
  ratio: number;
  /** With an elastic: the length of the edge on the full piece, mm (on a fold: both halves). */
  length: number;
}

/** The elastic of the edge of `segment` (or of its internal line); null for the fold line. */
export function elasticOf(editor: Editor, segment: PointId): ElasticInfo | null {
  const info = editor.segment(segment);
  if (!info) return null;
  const piece = editor.pieces.find((p) => p.id === info.piece);
  if (!piece || piece.fold === segment) return null;
  const line = info.line === undefined ? undefined : piece.internalLines.find((l) => l.id === info.line);
  const own = piece.elastics?.find((e) => (line ? e.line === line.id : e.segment === segment));
  return {
    target: line ? { lines: [line.id] } : { segments: [segment] },
    ratio: own?.ratio ?? 1,
    length: own?.length ?? line?.length ?? info.length,
  };
}
