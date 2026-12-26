// Helpers on the pieces of a snapshot.
import type { PieceSnapshot } from './generated/toile_web.js';

/** The value of `key` that all the given pieces have, or undefined if they differ (or there are no pieces). */
export function common<T>(pieces: PieceSnapshot[], key: (piece: PieceSnapshot) => T): T | undefined {
  const values = new Set(pieces.map(key));
  return values.size === 1 ? [...values][0] : undefined;
}

/**
 * The pieces that a choice of fabric for `pieces` goes to: a lining keeps its own fabric unless
 * only linings are chosen (v2 ticket 27).
 */
export function withoutLinings<T extends { lining?: boolean }>(pieces: readonly T[]): readonly T[] {
  const own = pieces.filter((piece) => !piece.lining);
  return own.length > 0 ? own : pieces;
}
