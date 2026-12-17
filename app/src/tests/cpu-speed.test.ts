import { describe, expect, it } from 'vitest';
import { MAX_PROPOSED_EDGE, SLOW_FRAME_MS, proposeEdgeLength, slowMessage, useEdgeLabel } from '../viewport/cpu-speed.js';

const piece = (id: number, meshEdgeLength: number) => ({ id, meshEdgeLength });

describe('the mesh edge length proposed for a slow CPU (ticket 41)', () => {
  it('proposes nothing while a frame takes at most two frames of time (1/30 s)', () => {
    expect(SLOW_FRAME_MS).toBeCloseTo(33.33, 2);
    expect(proposeEdgeLength([piece(1, 20)], 22)).toBeNull();
    expect(proposeEdgeLength([piece(1, 20)], 33.3)).toBeNull();
    expect(proposeEdgeLength([], 80)).toBeNull();
    expect(proposeEdgeLength([piece(1, 20)], Number.NaN)).toBeNull();
  });

  it('scales the longest edge by the square root of the time over 20 ms, up to 40 mm', () => {
    // 20 × √(36 / 20) = 26.8.
    expect(proposeEdgeLength([piece(1, 20), piece(2, 20)], 36)).toEqual({ length: 27, pieces: [1, 2] });
    // Only the pieces with a shorter edge change.
    expect(proposeEdgeLength([piece(1, 10), piece(2, 20)], 45)).toEqual({ length: 30, pieces: [1, 2] });
    expect(proposeEdgeLength([piece(1, 30), piece(2, 35)], 40)).toEqual({ length: MAX_PROPOSED_EDGE, pieces: [1, 2] });
    expect(proposeEdgeLength([piece(1, 35), piece(2, 50)], 40)).toBeNull();
  });

  it('says why, with the time of a frame', () => {
    expect(slowMessage(36.4)).toBe(
      'The simulation is slow on this device: 36 ms for each frame. A larger mesh edge length makes it faster.',
    );
    expect(useEdgeLabel(27)).toBe('Use 27 mm');
  });
});
