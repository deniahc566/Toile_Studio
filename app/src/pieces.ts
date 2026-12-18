// Helpers on the pieces of a snapshot.
import type { PieceSnapshot } from './generated/toile_web.js';

/** The value of `key` that all the given pieces have, or undefined if they differ (or there are no pieces). */
export function common<T>(pieces: PieceSnapshot[], key: (piece: PieceSnapshot) => T): T | undefined {
  const values = new Set(pieces.map(key));
  return values.size === 1 ? [...values][0] : undefined;
}
