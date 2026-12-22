// Direct manipulation on the 3D garment (v2 ticket 08), the parts with no canvas: what a tap
// selects, the part's toolbar, where the handles go and what a drop takes.
import { describe, expect, it } from 'vitest';
import { partOfSelection, partsOf, tapSelection } from '../design/parts.js';
import type { DesignSnapshot, GarmentPlace } from '../generated/toile_web.js';
import { placeHandles, snapValue } from '../viewport/handle-layout.js';
import { nearestPlace, visibleRuns } from '../viewport/places.js';

/** A T-shirt's design: the body 1 and 2, the neckband 3 and 4, the sleeves 5 and 6. */
const design = {
  id: 1,
  live: true,
  pieces: [1, 2, 3, 4, 5, 6],
  attach: [
    { kind: 'neckline', pieces: [3, 4] },
    { kind: 'armhole', pieces: [5, 6] },
  ],
} as unknown as DesignSnapshot;

describe('the parts of a design', () => {
  it('are the pieces of each detail and the body', () => {
    expect(partsOf(design).map((p) => [p.kind, p.pieces])).toEqual([
      ['body', [1, 2]],
      ['neckline', [3, 4]],
      ['armhole', [5, 6]],
    ]);
    expect(partOfSelection(design, [5])?.kind).toBe('armhole');
    expect(partOfSelection(design, [2, 5])).toBeNull();
    expect(partOfSelection({ ...design, live: false }, [5])).toBeNull();
  });

  it('are what a tap selects: the part, then the piece, then the part again', () => {
    expect(tapSelection(design, [], 5, false)).toEqual([5, 6]);
    expect(tapSelection(design, [5, 6], 5, false)).toEqual([5]);
    expect(tapSelection(design, [5], 5, false)).toEqual([5, 6]);
    expect(tapSelection(design, [1, 2], 3, false)).toEqual([3, 4]);
    expect(tapSelection(design, [1, 2], 3, true)).toEqual([1, 2, 3, 4]);
    expect(tapSelection(design, [1, 2, 3, 4], 4, true)).toEqual([1, 2]);
    // A detached design has no parts: the piece.
    expect(tapSelection({ ...design, live: false }, [], 5, false)).toEqual([5]);
  });
});

describe('the handles on the garment', () => {
  const size = { width: 400, height: 300 };

  it('stay inside the view, apart from each other and clear of the view’s own things', () => {
    expect(placeHandles([{ x: -5, y: 500 }], size)).toEqual([{ x: 30, y: 270 }]);
    const [a, b] = placeHandles(
      [
        { x: 100, y: 100 },
        { x: 110, y: 104 },
      ],
      size,
    );
    expect(Math.abs(b.y - a.y)).toBeGreaterThanOrEqual(52);
    const [clear] = placeHandles([{ x: 350, y: 250 }], size, [{ left: 200, top: 220, right: 400, bottom: 300 }]);
    expect(clear.y).toBe(220 - 22 - 8);
  });

  it('take values in the option’s range and steps', () => {
    const option = { min: 40, max: 80, step: 0.5 };
    expect(snapValue(61.3, option)).toBe(61.5);
    expect(snapValue(12, option)).toBe(40);
    expect(snapValue(99, option)).toBe(80);
    expect(snapValue(8.14, { min: 6, max: 12, step: 0.1 })).toBe(8.1);
  });
});

describe('a dropped detail', () => {
  const place = (line: GarmentPlace['line']): GarmentPlace => ({ design: 1, kind: 'neckline', piece: 1, line });

  it('goes to the nearest place that the camera sees, within reach', () => {
    const near = place([
      [0, 0],
      [100, 0],
    ]);
    const hidden = place([[50, 50], null, [60, 50]]);
    expect(visibleRuns(hidden.line)).toEqual([]);
    expect(nearestPlace([hidden, near], { x: 50, y: 40 })).toBe(near);
    expect(nearestPlace([near], { x: 50, y: 97 })).toBeNull();
  });
});
