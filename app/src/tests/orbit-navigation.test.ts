import { describe, expect, it } from 'vitest';
import {
  KEY_ORBIT_STEP,
  KEY_PAN_STEP,
  KEY_ZOOM_STEP,
  OrbitNavigation,
  keyAction,
  type OrbitPointer,
  type OrbitTarget,
} from '../viewport/orbit-navigation.js';

type Call = ['orbit' | 'pan', number, number] | ['zoom', number, number, number];

/** A target that records what navigation asks for. */
function recorder() {
  const calls: Call[] = [];
  const target: OrbitTarget = {
    orbitBy: (dx, dy) => calls.push(['orbit', dx, dy]),
    panBy: (dx, dy) => calls.push(['pan', dx, dy]),
    zoomAt: (x, y, factor) => calls.push(['zoom', x, y, factor]),
  };
  return { calls, navigation: new OrbitNavigation(target) };
}

const mouse = (x: number, y: number, button = 0, shiftKey = false): OrbitPointer => ({
  pointerId: 1,
  pointerType: 'mouse',
  button,
  shiftKey,
  x,
  y,
});
const finger = (id: number, x: number, y: number): OrbitPointer => ({
  pointerId: id,
  pointerType: 'touch',
  button: 0,
  shiftKey: false,
  x,
  y,
});
const pen = (x: number, y: number): OrbitPointer => ({ pointerId: 7, pointerType: 'pen', button: 0, shiftKey: false, x, y });

describe('mouse', () => {
  it('orbits with a left drag', () => {
    const { calls, navigation } = recorder();
    expect(navigation.pointerDown(mouse(100, 100))).toBe(true);
    expect(navigation.mode).toBe('orbit');
    expect(navigation.pointerMove(mouse(110, 95))).toBe(true);
    expect(navigation.pointerMove(mouse(110, 95))).toBe(false);
    navigation.pointerUp(mouse(110, 95));
    expect(navigation.mode).toBeNull();
    expect(navigation.pointerMove(mouse(200, 200))).toBe(false);
    expect(calls).toEqual([['orbit', 10, -5]]);
  });

  it('pans with Shift + left drag, the middle and the right button', () => {
    for (const [button, shift] of [
      [0, true],
      [1, false],
      [2, false],
    ] as const) {
      const { calls, navigation } = recorder();
      expect(navigation.pointerDown(mouse(0, 0, button, shift))).toBe(true);
      expect(navigation.mode).toBe('pan');
      navigation.pointerMove(mouse(3, 4));
      expect(calls).toEqual([['pan', 3, 4]]);
    }
  });

  it('ignores other buttons and a second button during a drag', () => {
    const { calls, navigation } = recorder();
    expect(navigation.pointerDown(mouse(0, 0, 3))).toBe(false);
    expect(navigation.pointerDown(mouse(0, 0))).toBe(true);
    expect(navigation.pointerDown({ ...mouse(0, 0, 2), pointerId: 2 })).toBe(false);
    navigation.pointerMove(mouse(1, 0));
    expect(calls).toEqual([['orbit', 1, 0]]);
  });
});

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

  it('zooms faster for a trackpad pinch (ctrlKey), reads lines and pages, and limits one event', () => {
    const { calls, navigation } = recorder();
    navigation.wheel({ x: 0, y: 0, deltaY: 10, deltaMode: 0, ctrlKey: true });
    navigation.wheel({ x: 0, y: 0, deltaY: 3, deltaMode: 1, ctrlKey: false });
    navigation.wheel({ x: 0, y: 0, deltaY: 1, deltaMode: 2, ctrlKey: false });
    navigation.wheel({ x: 0, y: 0, deltaY: -1e6, deltaMode: 0, ctrlKey: true });
    expect(navigation.wheel({ x: 0, y: 0, deltaY: 0, deltaMode: 0, ctrlKey: false })).toBe(false);
    expect(calls.map((c) => c[3])).toEqual([Math.exp(-0.1), Math.exp(-0.096), Math.exp(-0.8), Math.E]);
  });
});

describe('touch', () => {
  it('orbits with one finger', () => {
    const { calls, navigation } = recorder();
    expect(navigation.pointerDown(finger(1, 50, 50))).toBe(true);
    navigation.pointerMove(finger(1, 40, 60));
    expect(calls).toEqual([['orbit', -10, 10]]);
  });

  it('pans the midpoint and zooms by the pinch with two fingers', () => {
    const { calls, navigation } = recorder();
    navigation.pointerDown(finger(1, 0, 0));
    navigation.pointerDown(finger(2, 100, 0));
    expect(navigation.mode).toBe('pan');
    // The second finger moves 100 px right: midpoint 50 → 100, distance 100 → 200.
    navigation.pointerMove(finger(2, 200, 0));
    expect(calls).toEqual([
      ['pan', 50, 0],
      ['zoom', 100, 0, 2],
    ]);
    // One finger up: the other one orbits again, from where it is.
    navigation.pointerUp(finger(2, 200, 0));
    navigation.pointerMove(finger(1, 5, 0));
    expect(calls.at(-1)).toEqual(['orbit', 5, 0]);
  });

  it('ignores a third finger', () => {
    const { calls, navigation } = recorder();
    navigation.pointerDown(finger(1, 0, 0));
    navigation.pointerDown(finger(2, 100, 0));
    navigation.pointerDown(finger(3, 50, 50));
    expect(navigation.pointerMove(finger(3, 60, 60))).toBe(false);
    expect(calls).toEqual([]);
  });

  it('ignores fingers while the pen touches, and the pen wins over the palm', () => {
    const { calls, navigation } = recorder();
    navigation.pointerDown(finger(1, 0, 0)); // the palm lands first
    expect(navigation.pointerDown(pen(10, 10))).toBe(true);
    expect(navigation.pointerDown(finger(2, 0, 0))).toBe(false);
    navigation.pointerMove(finger(1, 30, 30));
    navigation.pointerMove(pen(12, 10));
    expect(calls).toEqual([['orbit', 2, 0]]);
  });
});

describe('Safari gestures', () => {
  it('zooms by the change of scale and wins over ctrl + wheel', () => {
    const { calls, navigation } = recorder();
    expect(navigation.gestureStart()).toBe(true);
    navigation.gestureChange(1.5, 10, 10);
    navigation.gestureChange(3, 10, 10);
    expect(navigation.wheel({ x: 0, y: 0, deltaY: 10, deltaMode: 0, ctrlKey: true })).toBe(true);
    navigation.gestureEnd();
    expect(calls).toEqual([
      ['zoom', 10, 10, 1.5],
      ['zoom', 10, 10, 2],
    ]);
  });

  it('leaves the pinch to the pointers while fingers touch the canvas', () => {
    const { calls, navigation } = recorder();
    navigation.pointerDown(finger(1, 0, 0));
    expect(navigation.gestureStart()).toBe(false);
    expect(navigation.gestureChange(2, 0, 0)).toBe(false);
    expect(calls).toEqual([]);
  });

  it('reset stops every gesture', () => {
    const { calls, navigation } = recorder();
    navigation.pointerDown(mouse(0, 0));
    navigation.gestureStart();
    navigation.reset();
    expect(navigation.mode).toBeNull();
    expect(navigation.pointerMove(mouse(5, 5))).toBe(false);
    expect(navigation.gestureChange(2, 0, 0)).toBe(false);
    expect(calls).toEqual([]);
  });
});

describe('keys on the focused canvas', () => {
  const key = (k: string, mods: Partial<KeyboardEvent> = {}) =>
    keyAction({ key: k, shiftKey: false, ctrlKey: false, metaKey: false, altKey: false, ...mods });

  it('orbits with the arrows, pans with Shift + arrows, zooms with + and −', () => {
    expect(key('ArrowLeft')).toEqual({ kind: 'orbit', dx: -KEY_ORBIT_STEP, dy: 0 });
    expect(key('ArrowDown')).toEqual({ kind: 'orbit', dx: 0, dy: KEY_ORBIT_STEP });
    expect(key('ArrowUp', { shiftKey: true })).toEqual({ kind: 'pan', dx: 0, dy: -KEY_PAN_STEP });
    expect(key('+', { shiftKey: true })).toEqual({ kind: 'zoom', factor: KEY_ZOOM_STEP });
    expect(key('=')).toEqual({ kind: 'zoom', factor: KEY_ZOOM_STEP });
    expect(key('-')).toEqual({ kind: 'zoom', factor: 1 / KEY_ZOOM_STEP });
  });

  it('leaves other keys and modifier shortcuts to the app', () => {
    expect(key('a')).toBeNull();
    expect(key('ArrowLeft', { metaKey: true })).toBeNull();
    expect(key('-', { ctrlKey: true })).toBeNull();
    expect(key('ArrowRight', { altKey: true })).toBeNull();
  });
});
