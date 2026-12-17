// Without WebGPU the cloth simulates on the CPU, in the cloth worker (ticket 41). The worker
// measures its time for one frame (frames 11 to 40 of each cloth); if that is too slow, the app
// proposes a larger mesh edge length for the pieces on the avatar, once a page load (a toast with
// a button). The time of a frame grows about as the vertex count, so as 1 / edge². The proposal
// is at most the longest edge that the pieces' fabrics drape well with (meshEdgeLimit, ticket 38):
// the app does not propose an edge length that its inspector warns about.
import { defaultFabricPreset, fabricPresets, type PieceId, type ProjectSnapshot } from '../generated/toile_web.js';
import { fabricById, meshEdgeLimit } from '../fabric/fabric.js';

/** A frame simulates 1/60 s. A CPU frame slower than this, ms, moves the cloth at less than half its speed. */
export const SLOW_FRAME_MS = 2000 / 60;
/** The proposed edge length aims for this frame time, ms (about the sample bodice at 20 mm in headless Chromium). */
export const TARGET_FRAME_MS = 20;

/** A piece on the avatar: its mesh edge length and the longest one its fabric drapes well with, mm. */
export interface EdgePiece {
  id: PieceId;
  meshEdgeLength: number;
  edgeLimit: number;
}

export interface EdgeProposal {
  /** The mesh edge length, mm (a whole number). */
  length: number;
  /** The pieces that get it (those with a smaller one). */
  pieces: PieceId[];
}

/** The pieces on the avatar, with the edge limit of each one's fabric (its project fabric, else the default fabric). */
export function placedEdgePieces(project: ProjectSnapshot): EdgePiece[] {
  const placed = project.pieces.filter((piece) => piece.placement);
  if (placed.length === 0) return [];
  const fallback = fabricPresets().find((preset) => preset.key === defaultFabricPreset())?.properties;
  return placed.map((piece) => {
    const properties = fabricById(project.fabrics, piece.fabric)?.properties ?? fallback;
    return { id: piece.id, meshEdgeLength: piece.meshEdgeLength, edgeLimit: properties ? meshEdgeLimit(properties) : Infinity };
  });
}

/** The mesh edge length to propose for `pieces` (the pieces on the avatar) when a CPU frame takes `frameMs`, or null. */
export function proposeEdgeLength(pieces: readonly EdgePiece[], frameMs: number): EdgeProposal | null {
  if (!(frameMs > SLOW_FRAME_MS) || pieces.length === 0) return null;
  const edge = Math.max(...pieces.map((piece) => piece.meshEdgeLength));
  const limit = Math.min(...pieces.map((piece) => piece.edgeLimit));
  const length = Math.min(limit, Math.ceil(edge * Math.sqrt(frameMs / TARGET_FRAME_MS)));
  if (!(length > edge)) return null;
  return { length, pieces: pieces.filter((piece) => piece.meshEdgeLength < length).map((piece) => piece.id) };
}
