import { describe, expect, it } from 'vitest';
import type { PieceId, Placement } from '../generated/toile_web.js';
import { InputSession, PointerPolicy, type PointerRoute } from '../input/pointer-policy.svelte.js';
import type { ArrangeCanvas, ArrangeInput } from '../viewport/arrange-input.js';
import { OrbitNavigation } from '../viewport/orbit-navigation.js';
import { ViewportInput, clothTolerance, type ClothDragCanvas, type ViewportPointer } from '../viewport/viewport-input.js';

/** A canvas with the cloth at 100 ≤ x ≤ 200 (no placed piece). Picks resolve when the test says. */
class FakeCanvas implements ArrangeCanvas, ClothDragCanvas {
  calls: string[] = [];
  #pending: { x: number; resolve: () => void } | null = null;
  #picked: number | null = null;
  pieceAt(): PieceId | undefined {
    return undefined;
  }
  placementPointAt(): string | undefined {
    return undefined;
  }
  beginPlacementDrag(): boolean {
    return false;
  }
  placementDragTo(): Placement | null {
    return null;
  }
  draggedPiece(): PieceId | undefined {
    return undefined;
  }
  endPlacementDrag(): void {}
  pickCloth(x: number, y: number, tolerance: number): Promise<void> {
    this.calls.push(`pick ${x},${y} ±${tolerance}`);
    return new Promise((resolve) => (this.#pending = { x, resolve }));
  }
  /** The positions came back from the GPU. */
  async answer(): Promise<void> {
    const pending = this.#pending;
    this.#pending = null;
    if (!pending) throw new Error('no pick');
    this.#picked = pending.x;
    pending.resolve();
    await new Promise((resolve) => setTimeout(resolve));
  }
  takeCloth(): boolean {
    const x = this.#picked;
    this.#picked = null;
    const taken = x !== null && x >= 100 && x <= 200;
    this.calls.push(`take ${taken}`);
    return taken;
  }
  clothHit(): number | null | undefined {
    const x = this.#picked;
    return x !== null && x >= 100 && x <= 200 ? 7 : undefined;
  }
  dragClothTo(x: number, y: number): boolean {
    this.calls.push(`drag ${x},${y}`);
    return true;
  }
  releaseCloth(): void {
    this.calls.push('release');
  }
}

function setup({ simulating = true, selects = false } = {}) {
  const taps: string[] = [];
  const camera: string[] = [];
  const navigation = new OrbitNavigation({
    orbitBy: (dx, dy) => camera.push(`orbit ${dx},${dy}`),
    panBy: (dx, dy) => camera.push(`pan ${dx},${dy}`),
    zoomAt: (_x, _y, factor) => camera.push(`zoom ${factor.toFixed(2)}`),
  });
  const canvas = new FakeCanvas();
  const state = { simulating, moved: 0 };
  const input = new ViewportInput(navigation, {
    canvas: () => canvas,
    arrange: () =>
      selects
        ? ({ pointerDown: () => false, tapPiece: (piece: number) => taps.push(`piece ${piece}`), tap: () => taps.push('empty') } as unknown as ArrangeInput)
        : null,
    tapSelects: () => selects,
    clothDraggable: () => state.simulating,
    clothMoved: () => (state.moved += 1),
    guard: (run) => run(),
    changed: () => {},
  });
  return { input, canvas, camera, state, taps };
}

const at = (pointerType: string, pointerId: number, x: number, y: number, more: Partial<ViewportPointer> = {}): ViewportPointer => ({
  pointerId,
  pointerType,
  button: 0,
  shiftKey: false,
  modKey: false,
  x,
  y,
  ...more,
});
const mouse = (x: number, y: number, more: Partial<ViewportPointer> = {}) => at('mouse', 1, x, y, more);
const finger = (id: number, x: number, y: number) => at('touch', id, x, y);
const pen = (x: number, y: number) => at('pen', 7, x, y);
const tools: PointerRoute = 'tools';

describe('ViewportInput: the cloth (ticket 17)', () => {
  it('a press on the cloth takes it after one read; the drag moves it; the release lets it go', async () => {
    const { input, canvas, camera, state } = setup();
    expect(input.down(mouse(150, 50), tools)).toBe(true);
    input.move(mouse(160, 50), tools); // before the answer: it catches up
    expect(canvas.calls).toEqual([`pick 150,50 ±${clothTolerance('mouse')}`]);
    await canvas.answer();
    expect(input.dragging).toBe('cloth');
    input.move(mouse(170, 40), tools);
    input.up(mouse(170, 40), tools);
    expect(canvas.calls.slice(1)).toEqual(['take true', 'drag 160,50', 'drag 170,40', 'release']);
    expect(camera).toEqual([]);
    expect(state.moved).toBe(3);
    expect(input.dragging).toBeNull();
  });

  it('a press beside the cloth orbits from where it went down, the moves before the answer included', async () => {
    const { input, canvas, camera } = setup();
    input.down(mouse(20, 50), tools);
    input.move(mouse(30, 50), tools);
    input.move(mouse(35, 45), tools);
    expect(camera).toEqual([]);
    await canvas.answer();
    expect(input.dragging).toBe('orbit');
    input.move(mouse(40, 45), tools);
    input.up(mouse(40, 45), tools);
    expect(canvas.calls).toEqual([`pick 20,50 ±6`, 'take false']);
    expect(camera).toEqual(['orbit 15,-5', 'orbit 5,0']);
  });

  it('without the simulation, with Shift or with another button: no pick, the camera moves at once', () => {
    const { input, canvas, camera, state } = setup({ simulating: false });
    input.down(mouse(150, 50), tools);
    input.move(mouse(160, 50), tools);
    input.up(mouse(160, 50), tools);
    state.simulating = true;
    input.down(mouse(150, 50, { shiftKey: true }), tools);
    input.move(mouse(150, 60, { shiftKey: true }), tools);
    input.up(mouse(150, 60), tools);
    input.down(mouse(150, 50, { button: 2 }), tools);
    input.move(mouse(140, 50), tools);
    input.up(mouse(140, 50), tools);
    expect(canvas.calls).toEqual([]);
    expect(camera).toEqual(['orbit 10,0', 'pan 0,10', 'pan -10,0']);
  });

  it('a finger in pen mode (route navigate) only moves the camera', () => {
    const { input, canvas, camera } = setup();
    input.down(finger(1, 150, 50), 'navigate');
    input.move(finger(1, 160, 50), 'navigate');
    expect(canvas.calls).toEqual([]);
    expect(camera).toEqual(['orbit 10,0']);
  });

  it('a second finger lets the cloth go; the two fingers then pinch', async () => {
    const { input, canvas, camera } = setup();
    input.down(finger(1, 150, 50), tools);
    await canvas.answer();
    input.move(finger(1, 160, 50), tools);
    input.down(finger(2, 260, 50), tools);
    expect(canvas.calls).toEqual(['pick 150,50 ±16', 'take true', 'drag 160,50', 'release']);
    expect(input.dragging).toBe('pan');
    input.move(finger(2, 360, 50), tools);
    expect(camera).toEqual(['pan 50,0', 'zoom 2.00']);
  });

  it('the pen lets a finger’s cloth go: the finger is a palm, the pen takes the cloth', async () => {
    const { input, canvas, camera } = setup();
    input.down(finger(1, 150, 50), tools);
    await canvas.answer();
    input.down(pen(120, 80), tools);
    input.move(finger(1, 190, 50), tools);
    await canvas.answer();
    input.move(pen(125, 80), tools);
    expect(canvas.calls).toEqual(['pick 150,50 ±16', 'take true', 'release', 'pick 120,80 ±8', 'take true', 'drag 125,80']);
    expect(camera).toEqual([]);
  });

  it('a press that ends before the answer: beside the cloth a drag still orbits; on the cloth nothing', async () => {
    const { input, canvas, camera } = setup();
    input.down(mouse(20, 50), tools);
    input.move(mouse(40, 50), tools);
    input.up(mouse(40, 50), tools);
    await canvas.answer();
    expect(camera).toEqual(['orbit 20,0']);
    input.down(mouse(150, 50), tools);
    input.move(mouse(170, 50), tools);
    input.up(mouse(170, 50), tools);
    await canvas.answer();
    expect(camera).toEqual(['orbit 20,0']);
    expect(canvas.calls.slice(-2)).toEqual(['take true', 'release']);
  });

  it('Esc and a reset let the cloth go', async () => {
    const { input, canvas } = setup();
    input.down(mouse(150, 50), tools);
    await canvas.answer();
    expect(input.escape()).toBe(true);
    input.move(mouse(170, 50), tools);
    input.up(mouse(170, 50), tools);
    expect(canvas.calls).toEqual(['pick 150,50 ±6', 'take true', 'release']);
    expect(input.escape()).toBe(false);
    input.down(mouse(150, 50), tools);
    await canvas.answer();
    input.reset();
    expect(canvas.calls.slice(-1)).toEqual(['release']);
    expect(input.dragging).toBeNull();
  });
});

describe('ViewportInput: a tap or a drag where a tap selects (v2 ticket 08)', () => {
  it('a press that stays within the slop selects the piece and never takes the cloth', async () => {
    const { input, canvas, camera, taps, state } = setup({ selects: true });
    input.down(mouse(150, 50), tools);
    await canvas.answer();
    input.move(mouse(154, 50), tools);
    expect(input.dragging).not.toBe('cloth');
    input.up(mouse(154, 50), tools);
    expect(canvas.calls).toEqual([`pick 150,50 ±${clothTolerance('mouse')}`, 'release']);
    expect(taps).toEqual(['piece 7']);
    expect(state.moved).toBe(0);
    expect(camera).toEqual([]);
  });

  it('a drag from the cloth takes it where the press went down, for a finger past 10 px', async () => {
    const { input, canvas, taps } = setup({ selects: true });
    input.down(finger(1, 150, 50), tools);
    await canvas.answer();
    input.move(finger(1, 158, 50), tools);
    expect(canvas.calls).toHaveLength(1);
    input.move(finger(1, 162, 50), tools);
    expect(input.dragging).toBe('cloth');
    input.up(finger(1, 162, 50), tools);
    expect(canvas.calls.slice(1)).toEqual(['take true', 'drag 162,50', 'release']);
    expect(taps).toEqual([]);
  });

  it('a tap that ends before the answer selects when it comes; beside the cloth it clears', async () => {
    const { input, canvas, taps } = setup({ selects: true });
    input.down(pen(150, 50), tools);
    input.up(pen(150, 50), tools);
    await canvas.answer();
    expect(taps).toEqual(['piece 7']);
    input.down(mouse(20, 50), tools);
    input.up(mouse(20, 50), tools);
    await canvas.answer();
    expect(taps).toEqual(['piece 7', 'empty']);
    input.down(mouse(20, 50), tools);
    await canvas.answer(); // beside the cloth: the camera's press
    input.up(mouse(20, 50), tools);
    expect(taps).toEqual(['piece 7', 'empty', 'empty']);
  });

  it('a second finger makes it a camera gesture, not a tap', async () => {
    const { input, canvas, taps } = setup({ selects: true });
    input.down(finger(1, 150, 50), tools);
    await canvas.answer();
    input.down(finger(2, 180, 80), tools);
    input.up(finger(2, 180, 80), tools);
    input.up(finger(1, 150, 50), tools);
    expect(taps).toEqual([]);
  });
});

describe('ViewportInput behind the pointer policy', () => {
  it('the pen is held until it drags; then it takes the cloth from where it went down', async () => {
    const { input, canvas } = setup();
    const policy = new PointerPolicy(new InputSession(), input);
    expect(policy.down(pen(150, 50))).toBe('held');
    policy.move(pen(153, 50));
    expect(canvas.calls).toEqual([]);
    policy.move(pen(160, 50));
    expect(canvas.calls).toEqual(['pick 150,50 ±8']);
    await canvas.answer();
    policy.up(pen(160, 50));
    expect(canvas.calls).toEqual(['pick 150,50 ±8', 'take true', 'drag 160,50', 'release']);
  });

  it('in pen mode a finger on the cloth orbits; a palm does nothing', async () => {
    const { input, canvas, camera } = setup();
    const session = new InputSession();
    const policy = new PointerPolicy(session, input);
    policy.down(pen(150, 50));
    policy.up(pen(150, 50));
    await canvas.answer(); // the pen's tap asked for the cloth
    expect(session.penMode).toBe(true);
    expect(policy.down(finger(1, 150, 60)), 'a palm right after the pen').toBe('ignored');
    policy.up(finger(1, 150, 60));
    // Later, in pen mode: a finger only moves the camera.
    const later = new PointerPolicy(new InputSession(), input);
    later.session.penMode = true;
    later.down(finger(2, 150, 60));
    later.move(finger(2, 170, 60));
    expect(camera).toEqual(['orbit 20,0']);
    expect(canvas.calls).toEqual(['pick 150,50 ±8', 'take true', 'release']);
  });
});
