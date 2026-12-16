import { describe, expect, it } from 'vitest';
import { Navigation, type NavigationTarget, type PointerInput } from '../pattern/navigation.js';

/** A target that records what navigation asks for. */
function recorder() {
  const calls: (['pan', number, number] | ['zoom', number, number, number])[] = [];
  const target: NavigationTarget = {
    panBy: (dx, dy) => calls.push(['pan', dx, dy]),
    zoomAt: (x, y, factor) => calls.push(['zoom', x, y, factor]),
  };
  return { calls, navigation: new Navigation(target) };
}

const mouse = (x: number, y: number, button = 0): PointerInput => ({ pointerId: 1, pointerType: 'mouse', button, x, y });
const finger = (id: number, x: number, y: number): PointerInput => ({ pointerId: id, pointerType: 'touch', button: 0, x, y });
const pen = (x: number, y: number): PointerInput => ({ pointerId: 7, pointerType: 'pen', button: 0, x, y });

describe('wheel', () => {
  it('zooms in around the pointer for a wheel up, out for a wheel down', () => {
    const { calls, navigation } = recorder();
    expect(navigation.wheel({ x: 10, y: 20, deltaY: -100, deltaMode: 0, ctrlKey: false })).toBe(true);
    expect(navigation.wheel({ x: 10, y: 20, deltaY: 100, deltaMode: 0, ctrlKey: false })).toBe(true);
    expect(calls[0]?.slice(0, 3)).toEqual(['zoom', 10, 20]);
    const [zoomIn, zoomOut] = calls.map((c) => c[3] as number);
    expect(zoomIn).toBeCloseTo(Math.exp(0.2));
    expect(zoomIn! * zoomOut!).toBeCloseTo(1);
  });

  it('zooms faster for a trackpad pinch (ctrlKey) and reads lines and pages', () => {
    const { calls, navigation } = recorder();
    navigation.wheel({ x: 0, y: 0, deltaY: 10, deltaMode: 0, ctrlKey: true });
    navigation.wheel({ x: 0, y: 0, deltaY: 3, deltaMode: 1, ctrlKey: false });
    navigation.wheel({ x: 0, y: 0, deltaY: 1, deltaMode: 2, ctrlKey: false });
    expect(calls.map((c) => c[3])).toEqual([Math.exp(-0.1), Math.exp(-0.096), Math.exp(-0.8)]);
  });

  it('limits one event to a factor of e, and ignores a zero delta', () => {
    const { calls, navigation } = recorder();
    navigation.wheel({ x: 0, y: 0, deltaY: -1e6, deltaMode: 0, ctrlKey: true });
    expect(navigation.wheel({ x: 0, y: 0, deltaY: 0, deltaMode: 0, ctrlKey: false })).toBe(false);
    expect(calls).toEqual([['zoom', 0, 0, Math.E]]);
  });
});

describe('pointer pan', () => {
  it('pans with the middle mouse button', () => {
    const { calls, navigation } = recorder();
    expect(navigation.pointerDown(mouse(100, 100, 1))).toBe(true);
    expect(navigation.active).toBe(true);
    navigation.pointerMove(mouse(110, 95));
    navigation.pointerMove(mouse(110, 95));
    navigation.pointerUp(mouse(110, 95));
    expect(navigation.active).toBe(false);
    expect(calls).toEqual([['pan', 10, -5]]);
  });

  it('pans with Space + primary button (mouse or pen), not with the primary button alone', () => {
    const { calls, navigation } = recorder();
    expect(navigation.pointerDown(mouse(0, 0))).toBe(false);
    expect(navigation.pointerMove(mouse(5, 5))).toBe(false);
    expect(navigation.pointerDown(pen(0, 0))).toBe(false);
    navigation.spaceHeld = true;
    expect(navigation.pointerDown(pen(0, 0))).toBe(true);
    navigation.pointerMove(pen(3, 4));
    navigation.pointerUp(pen(3, 4));
    expect(calls).toEqual([['pan', 3, 4]]);
  });

  it('pans with one finger', () => {
    const { calls, navigation } = recorder();
    expect(navigation.pointerDown(finger(1, 50, 50))).toBe(true);
    navigation.pointerMove(finger(1, 40, 70));
    expect(calls).toEqual([['pan', -10, 20]]);
  });
});

describe('two-finger pinch', () => {
  it('zooms by the change of distance around the midpoint, and pans with the midpoint', () => {
    const { calls, navigation } = recorder();
    navigation.pointerDown(finger(1, 100, 100));
    navigation.pointerDown(finger(2, 200, 100));
    // The second finger moves away: distance 100 -> 200, midpoint 150 -> 200.
    navigation.pointerMove(finger(2, 300, 100));
    expect(calls).toEqual([
      ['pan', 50, 0],
      ['zoom', 200, 100, 2],
    ]);
  });

  it('continues as a one-finger pan when one finger lifts; a third finger does nothing', () => {
    const { calls, navigation } = recorder();
    navigation.pointerDown(finger(1, 0, 0));
    navigation.pointerDown(finger(2, 100, 0));
    navigation.pointerDown(finger(3, 50, 50));
    expect(navigation.pointerMove(finger(3, 60, 60))).toBe(false);
    navigation.pointerUp(finger(2, 100, 0));
    navigation.pointerUp(finger(3, 60, 60));
    navigation.pointerMove(finger(1, 5, 5));
    expect(calls).toEqual([['pan', 5, 5]]);
  });
});

describe('Safari gesture events', () => {
  it('zoom by the scale change around the gesture point', () => {
    const { calls, navigation } = recorder();
    expect(navigation.gestureStart()).toBe(true);
    navigation.gestureChange(1.5, 10, 10);
    navigation.gestureChange(3, 10, 10);
    // During the gesture, Safari's ctrl + wheel events for the same pinch do nothing.
    expect(navigation.wheel({ x: 0, y: 0, deltaY: 5, deltaMode: 0, ctrlKey: true })).toBe(true);
    navigation.gestureEnd();
    expect(calls).toEqual([
      ['zoom', 10, 10, 1.5],
      ['zoom', 10, 10, 2],
    ]);
  });

  it('are ignored while fingers touch the canvas (the pointers pinch)', () => {
    const { calls, navigation } = recorder();
    navigation.pointerDown(finger(1, 0, 0));
    expect(navigation.gestureStart()).toBe(false);
    expect(navigation.gestureChange(2, 0, 0)).toBe(false);
    expect(calls).toEqual([]);
  });
});

it('reset stops all gestures', () => {
  const { calls, navigation } = recorder();
  navigation.spaceHeld = true;
  navigation.pointerDown(mouse(0, 0));
  navigation.reset();
  expect(navigation.spaceHeld).toBe(false);
  expect(navigation.active).toBe(false);
  navigation.pointerMove(mouse(10, 10));
  expect(calls).toEqual([]);
});
