import { describe, expect, it } from 'vitest';
import type { PieceSnapshot } from '../generated/toile_web.js';
import { stripAt } from '../interfacing/interfacing.js';
import { withoutLinings } from '../pieces.js';

describe('interfacing and lining in the inspector', () => {
  it('finds the strip from each segment that it covers', () => {
    const strip = { from: 4, to: 2, width: 30, weight: 'light' };
    const piece = { points: [1, 2, 3, 4].map((id) => ({ id })), interfacedEdges: [strip] } as unknown as PieceSnapshot;
    // From point 4 round to point 2: the segments that start at 4 and at 1.
    expect([1, 2, 3, 4].map((id) => stripAt(piece, id) !== null)).toEqual([true, false, false, true]);
  });

  it('keeps a lining out of a choice of fabric for the garment', () => {
    const outer = { id: 1, lining: false };
    const lining = { id: 2, lining: true };
    expect(withoutLinings([outer, lining])).toEqual([outer]);
    expect(withoutLinings([lining])).toEqual([lining]);
  });
});
