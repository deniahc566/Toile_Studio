// The names of the placement points (ticket 62): no two over each other, inside the pane, the
// selected piece's point first, dots only in a narrow pane.
import { describe, expect, it } from 'vitest';
import { LABEL_HEIGHT, NARROW_PANE, layoutLabels, type MarkerLabel, type PlacedLabel } from '../viewport/marker-labels.js';

/** The placement points of the avatar seen from the front in a 420 × 700 pane (as the user's photo: close together). */
const FRONT: MarkerLabel[] = [
  { key: 'arm-right', x: 120, y: 230, width: 70 },
  { key: 'arm-left', x: 300, y: 230, width: 64 },
  { key: 'torso-front', x: 210, y: 238, width: 110 },
  { key: 'hips-front', x: 210, y: 345, width: 116 },
  { key: 'thigh-right-front', x: 190, y: 410, width: 130 },
  { key: 'thigh-left-front', x: 228, y: 410, width: 124 },
];
const AREA = { width: 420, height: 700 };

type Label = PlacedLabel<MarkerLabel>;
const overlap = (a: Label, b: Label) => a.left < b.left + b.width && b.left < a.left + a.width && a.top < b.top + LABEL_HEIGHT && b.top < a.top + LABEL_HEIGHT;

function check(boxes: Label[], area = AREA) {
  for (const box of boxes) {
    expect(box.left, box.key).toBeGreaterThanOrEqual(0);
    expect(box.top, box.key).toBeGreaterThanOrEqual(0);
    expect(box.left + box.width, box.key).toBeLessThanOrEqual(area.width);
    expect(box.top + LABEL_HEIGHT, box.key).toBeLessThanOrEqual(area.height);
  }
  for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) expect(overlap(boxes[i], boxes[j]), `${boxes[i].key} / ${boxes[j].key}`).toBe(false);
}

describe('layoutLabels', () => {
  it('places every name without overlap, inside the pane; a moved name gets a leader line', () => {
    const boxes = layoutLabels(FRONT, AREA);
    check(boxes);
    expect(boxes.map((box) => box.key).sort()).toEqual(FRONT.map((m) => m.key).sort());
    // The two thighs are 38 px apart: one name goes to each side, beside its dot.
    const right = boxes.find((box) => box.key === 'thigh-right-front')!;
    const left = boxes.find((box) => box.key === 'thigh-left-front')!;
    expect(right.left + right.width).toBeLessThanOrEqual(190);
    expect(left.left).toBeGreaterThanOrEqual(228);
    // The torso's name would cover the arm's: it moves and has a leader.
    expect(boxes.some((box) => box.leader)).toBe(true);
    for (const box of boxes) {
      const marker = FRONT.find((m) => m.key === box.key)!;
      // Each label keeps its marker's own fields.
      expect([box.x, box.y]).toEqual([marker.x, marker.y]);
      if (!box.leader) {
        expect(box.top + LABEL_HEIGHT / 2).toBe(marker.y);
        continue;
      }
      // The leader goes from the dot to the middle of the label's near edge.
      const right = box.left > marker.x;
      expect(box.leader).toEqual({ from: [marker.x, marker.y], to: [right ? box.left : box.left + box.width, box.top + LABEL_HEIGHT / 2] });
    }
  });

  it('a name at the edge of the pane goes to the other side of its dot, never outside', () => {
    const boxes = layoutLabels([{ key: 'arm-left', x: 410, y: 5, width: 64 }, { key: 'arm-right', x: 8, y: 695, width: 70 }], AREA);
    check(boxes);
    expect(boxes).toHaveLength(2);
  });

  it("the selected piece's point is placed first; a name without room is left out (its dot stays)", () => {
    // Twenty points on one spot: not all names fit around it (14 places).
    const crowd = Array.from({ length: 20 }, (_, i) => ({ key: `p${i}`, x: 200, y: 300, width: 120 }));
    const boxes = layoutLabels(crowd, AREA, 'p19');
    check(boxes);
    expect(boxes[0].key).toBe('p19');
    expect(boxes.length).toBeLessThan(crowd.length);
  });

  it('a narrow pane shows the selected name only', () => {
    const narrow = { width: NARROW_PANE - 1, height: 700 };
    expect(layoutLabels(FRONT, narrow)).toEqual([]);
    expect(layoutLabels(FRONT, narrow, 'hips-front').map((box) => box.key)).toEqual(['hips-front']);
  });
});
