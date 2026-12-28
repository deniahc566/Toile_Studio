import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ClothInfo, ClothMotion, ClothSync, Engine, LabCantilever } from '../generated/toile_web.js';
import {
  Simulation,
  isSimulateShortcut,
  simulateShortcutLabel,
  type ClothCanvas,
  type SimulationHost,
} from '../viewport/simulation.svelte.js';

/** A wasm canvas stand-in: the cloth comes to rest after `restAfter` steps. */
class FakeCanvas implements ClothCanvas {
  hasCloth = false;
  clothStaging = false;
  sync: ClothSync = 'rebuild';
  busy = false;
  frames = 0;
  restAfter = 3;
  builds = 0;
  buildError: Error | null = null;
  vertices = 120;
  /** Without WebGPU (ticket 41): the cloth worker stopped; it has steps out; its frame time. */
  stopped = false;
  waits = false;
  cpuFrameMs: number | null = null;
  /** The state reads for a re-mesh (ticket 19): call `finish` to let one come back. */
  reads = 0;
  #state: 'none' | 'reading' | 'ready' = 'none';
  finish: (() => void) | null = null;

  buildCloth(): ClothInfo {
    if (this.buildError) throw this.buildError;
    this.builds += 1;
    this.hasCloth = this.vertices > 0;
    this.frames = 0;
    this.sync = 'current';
    const carried = this.#state === 'ready' ? { kept: 1, mapped: 1, outside: 0, fresh: 0 } : null;
    this.#state = 'none';
    return { vertices: this.vertices, triangles: 200, colors: 7, pieces: 1, seams: 0, meshing: 0, failed: 0, carried };
  }
  readClothState(): Promise<boolean> {
    this.reads += 1;
    this.#state = 'reading';
    return new Promise((resolve) => {
      this.finish = () => {
        this.#state = 'ready';
        resolve(true);
      };
    });
  }
  clothSync(): ClothSync {
    return this.sync;
  }
  /** The drapes kept (v2 ticket 12): call `kept` to let the read come back. */
  keeps = 0;
  kept: (() => void) | null = null;
  keepDrape(): Promise<boolean> {
    this.keeps += 1;
    return new Promise((resolve) => (this.kept = () => resolve(true)));
  }
  clearCloth(): void {
    this.hasCloth = false;
    if (this.sync === 'switch') this.sync = 'rebuild';
  }
  stepCloth(): boolean {
    if (this.busy || this.#state === 'reading') return false;
    this.#state = 'none';
    this.frames += 1;
    return true;
  }
  clothMotion(): ClothMotion {
    return {
      frames: this.frames,
      rmsSpeed: 0.1,
      maxSpeed: 0.2,
      atRest: this.frames >= this.restAfter,
      stopped: this.stopped,
      waits: this.waits,
      cpuFrameMs: this.cpuFrameMs,
    };
  }
  wakeCloth(): void {
    this.restAfter = this.frames + 3;
  }
  resetCloth(): void {
    this.frames = 0;
  }
  stepClothFrames(): void {}
  readClothPositions(): Promise<Float32Array> {
    return Promise.resolve(new Float32Array());
  }
  clothReference(): Float32Array {
    return new Float32Array();
  }
  clothReferenceContacts() {
    return { found: 0, touching: 0 };
  }
  labCantilever(): Promise<LabCantilever> {
    return Promise.reject(new Error('Not in this test'));
  }
  clothBodyDistances(): Float32Array {
    return new Float32Array();
  }
  clothSeamGaps(): Float32Array {
    return new Float32Array();
  }
  clothCollarOff(): number {
    return -1;
  }
}

class FakeHost implements SimulationHost {
  wasm: FakeCanvas | null = new FakeCanvas();
  beforeFrame: (() => { draw: boolean; more: boolean }) | null = null;
  requests = 0;
  prepared = 0;
  released = 0;
  pending = false;
  prepareSimulation(): void {
    this.prepared += 1;
  }
  releaseSimulation(): void {
    this.released += 1;
  }
  requestFrame(): void {
    this.requests += 1;
  }
  /** Runs animation frames until the simulation asks for no more (at most `max`). */
  frames(max = 100): number {
    let count = 0;
    while (count < max && this.beforeFrame?.().more) count += 1;
    return count;
  }
}

function setup() {
  const host = new FakeHost();
  const needed: boolean[] = [];
  const engine = {} as Engine;
  const simulation = new Simulation(host, () => engine, { setNeeded: (on) => needed.push(on) });
  const stop = simulation.attach();
  return { host, canvas: host.wasm!, simulation, needed, stop };
}

function setVisibility(value: DocumentVisibilityState) {
  Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => value });
  document.dispatchEvent(new Event('visibilitychange'));
}

afterEach(() => setVisibility('visible'));

describe('Simulation', () => {
  it('waits for the meshes, builds the cloth, steps it in each frame until it is at rest', () => {
    const { host, canvas, simulation, needed } = setup();
    canvas.sync = 'meshing';
    simulation.play();
    expect(simulation.state).toBe('waiting');
    expect(needed).toEqual([true]);
    expect(canvas.builds).toBe(0);

    // The meshes came (App calls sync when the mesh status changes).
    canvas.sync = 'rebuild';
    simulation.sync();
    expect(simulation.state).toBe('running');
    expect(simulation.vertices).toBe(120);
    expect(host.requests).toBeGreaterThan(0);

    expect(host.frames()).toBe(2);
    expect(simulation.state).toBe('rest');
    expect(canvas.frames).toBe(3);
    // At rest: no more frames.
    expect(host.beforeFrame!()).toEqual({ draw: false, more: false });
    expect(canvas.frames).toBe(3);
  });

  it("waits for the avatar's collision field; a frame of the 3D view builds the cloth when it comes", () => {
    const { host, canvas, simulation } = setup();
    canvas.sync = 'body';
    simulation.play();
    expect(simulation.state).toBe('waiting');
    expect(host.beforeFrame!()).toEqual({ draw: false, more: false });
    expect(canvas.builds).toBe(0);
    // ViewportView set the field (setBody) and asks for a frame.
    canvas.sync = 'rebuild';
    host.beforeFrame!();
    expect(canvas.builds).toBe(1);
    expect(simulation.state).toBe('running');
  });

  it('asks for the field at Simulate and says "waits for the avatar" while it waits', () => {
    const { host, canvas, simulation } = setup();
    canvas.sync = 'body';
    host.pending = true;
    simulation.play();
    expect(host.prepared).toBeGreaterThan(0);
    expect(simulation.label).toBe('waits for the avatar');
    host.pending = false;
    expect(simulation.label).toBe('waits for the mesh');
  });

  it('draws only after a step: a busy GPU skips the frame', () => {
    const { host, canvas, simulation } = setup();
    simulation.play();
    canvas.busy = true;
    expect(host.beforeFrame!()).toEqual({ draw: false, more: true });
    canvas.busy = false;
    expect(host.beforeFrame!()).toEqual({ draw: true, more: true });
  });

  it('pauses and goes on; Reset puts the cloth back, paused', () => {
    const { host, canvas, simulation } = setup();
    simulation.toggle();
    host.beforeFrame!();
    simulation.toggle();
    expect(simulation.state).toBe('paused');
    expect(host.beforeFrame!().more).toBe(false);
    expect(canvas.frames).toBe(1);
    simulation.toggle();
    expect(simulation.state).toBe('running');
    expect(canvas.builds).toBe(1);
    host.frames();
    expect(simulation.state).toBe('rest');
    // Simulate at rest: it runs again (and stops again).
    simulation.play();
    expect(simulation.state).toBe('running');
    simulation.reset();
    expect(simulation.state).toBe('paused');
    expect(canvas.frames).toBe(0);
  });

  it('steps nothing while the page is hidden', () => {
    const { host, canvas, simulation } = setup();
    simulation.play();
    setVisibility('hidden');
    expect(host.beforeFrame!()).toEqual({ draw: false, more: false });
    expect(canvas.frames).toBe(0);
    const requests = host.requests;
    setVisibility('visible');
    expect(host.requests).toBe(requests + 1);
    expect(host.beforeFrame!().draw).toBe(true);
  });

  it('builds the cloth again when the meshes change, and keeps it paused', () => {
    const { canvas, simulation } = setup();
    simulation.play();
    simulation.pause();
    canvas.sync = 'meshing';
    simulation.sync();
    expect(simulation.state).toBe('paused');
    expect(canvas.builds).toBe(1);
    canvas.sync = 'rebuild';
    canvas.vertices = 300;
    simulation.sync();
    expect(canvas.builds).toBe(2);
    expect(simulation.state).toBe('paused');
    expect(simulation.vertices).toBe(300);
  });

  it('goes on from the cloth after a re-mesh: it reads its state once, then builds the cloth from it (ticket 19)', async () => {
    const { host, canvas, simulation } = setup();
    simulation.play();
    host.beforeFrame!();
    expect(canvas.frames).toBe(1);
    // A piece was meshed again.
    canvas.sync = 'remesh';
    simulation.sync();
    simulation.sync();
    expect(canvas.reads).toBe(1);
    expect(canvas.builds).toBe(1);
    // The cloth holds still while its state is read.
    expect(host.beforeFrame!()).toEqual({ draw: false, more: true });
    canvas.finish!();
    await Promise.resolve();
    await Promise.resolve();
    expect(canvas.builds).toBe(2);
    expect(simulation.state).toBe('running');
    expect((globalThis as { __toileSimulation?: { info(): { carried: unknown } } }).__toileSimulation!.info().carried).toEqual({
      kept: 1,
      mapped: 1,
      outside: 0,
      fresh: 0,
    });

    // At rest, a re-mesh simulates again; paused, it stays paused.
    host.frames();
    expect(simulation.state).toBe('rest');
    canvas.sync = 'remesh';
    simulation.sync();
    canvas.finish!();
    await Promise.resolve();
    await Promise.resolve();
    expect(canvas.builds).toBe(3);
    expect(simulation.state).toBe('running');
    simulation.pause();
    canvas.sync = 'remesh';
    simulation.sync();
    canvas.finish!();
    await Promise.resolve();
    await Promise.resolve();
    expect(canvas.builds).toBe(4);
    expect(simulation.state).toBe('paused');

    // Another edit meanwhile: the piece is being meshed when the state comes back; no build (the
    // cloth goes on until the mesh comes).
    simulation.play();
    canvas.sync = 'remesh';
    simulation.sync();
    canvas.sync = 'meshing';
    const requests = host.requests;
    canvas.finish!();
    await Promise.resolve();
    await Promise.resolve();
    expect(canvas.builds).toBe(4);
    // A frame is asked for: without WebGPU no frame of the worker would wake the loop.
    expect(host.requests).toBe(requests + 1);
    expect(host.beforeFrame!().draw).toBe(true);
  });

  it('goes on from the cloth after a fabric or grainline change, running, paused or at rest (ticket 30)', async () => {
    const { host, canvas, simulation } = setup();
    simulation.play();
    host.beforeFrame!();
    canvas.sync = 'refabric';
    simulation.sync();
    simulation.sync();
    expect(canvas.reads).toBe(1);
    expect(host.beforeFrame!()).toEqual({ draw: false, more: true });
    canvas.finish!();
    await Promise.resolve();
    await Promise.resolve();
    expect(canvas.builds).toBe(2);
    expect(simulation.state).toBe('running');

    host.frames();
    expect(simulation.state).toBe('rest');
    canvas.sync = 'refabric';
    simulation.sync();
    canvas.finish!();
    await Promise.resolve();
    await Promise.resolve();
    expect(canvas.builds).toBe(3);
    expect(simulation.state).toBe('running');
    simulation.pause();
    canvas.sync = 'refabric';
    simulation.sync();
    canvas.finish!();
    await Promise.resolve();
    await Promise.resolve();
    expect(canvas.builds).toBe(4);
    expect(simulation.state).toBe('paused');
  });

  it('turns off when no piece is left, or when Pause comes before the meshes; off, it wants no field (ticket 44)', () => {
    const { host, canvas, simulation, needed } = setup();
    simulation.play();
    canvas.vertices = 0;
    canvas.sync = 'rebuild';
    simulation.sync();
    expect(simulation.state).toBe('off');
    expect(simulation.vertices).toBe(0);
    expect(needed).toEqual([true, false]);
    expect(host.released).toBe(1);

    canvas.sync = 'meshing';
    simulation.play();
    expect(simulation.state).toBe('waiting');
    simulation.toggle();
    expect(simulation.state).toBe('off');
    expect(host.released).toBe(2);
  });

  it('shows why the GPU cannot simulate', () => {
    const { canvas, simulation } = setup();
    canvas.buildError = new Error('This GPU cannot run the cloth simulation: it allows no dynamic uniform buffer');
    simulation.play();
    expect(simulation.state).toBe('off');
    expect(simulation.error).toBe('This GPU cannot run the cloth simulation.');
  });

  it('asks for no animation frame while the cloth worker has both steps out: its frame wakes the loop (ticket 41)', () => {
    const { host, canvas, simulation } = setup();
    canvas.restAfter = 100;
    simulation.play();
    canvas.waits = true;
    expect(host.beforeFrame!()).toEqual({ draw: true, more: false });
    canvas.busy = true;
    expect(host.beforeFrame!()).toEqual({ draw: false, more: false });
    canvas.waits = false;
    expect(host.beforeFrame!()).toEqual({ draw: false, more: true });
    expect(simulation.state).toBe('running');
  });

  it('stops when the cloth worker stops, and says why (ticket 41)', () => {
    const { host, canvas, simulation } = setup();
    canvas.restAfter = 100;
    simulation.play();
    expect(host.frames(2)).toBe(2);
    canvas.stopped = true;
    expect(host.beforeFrame!()).toEqual({ draw: true, more: false });
    expect(simulation.state).toBe('off');
    expect(simulation.error).toBe('The simulation stopped because of an error. Reload the page.');
    expect(canvas.hasCloth).toBe(false);
  });

  it("keeps the CPU's frame time of a cloth once it is measured; a new cloth measures again (ticket 41)", () => {
    const { host, canvas, simulation } = setup();
    canvas.restAfter = 100;
    simulation.play();
    host.frames(2);
    expect(simulation.cpuFrameMs).toBeNull();
    canvas.cpuFrameMs = 41.5;
    host.frames(1);
    expect(simulation.cpuFrameMs).toBe(41.5);
    canvas.cpuFrameMs = 60;
    host.frames(1);
    expect(simulation.cpuFrameMs).toBe(41.5);
    canvas.cpuFrameMs = null;
    canvas.sync = 'rebuild';
    simulation.sync();
    expect(simulation.cpuFrameMs).toBeNull();
  });

  it('keeps the drape of the design left behind, then builds the cloth of the design on screen (v2 ticket 12)', async () => {
    const { host, canvas, simulation } = setup();
    canvas.restAfter = 100;
    simulation.play();
    expect(canvas.builds).toBe(1);
    canvas.sync = 'switch';
    simulation.sync();
    expect([canvas.keeps, canvas.builds, canvas.hasCloth, simulation.state]).toEqual([1, 1, false, 'waiting']);
    // The next cloth waits for the drape: it may be of the same design.
    simulation.sync();
    expect(canvas.builds).toBe(1);
    canvas.kept!();
    await new Promise((resolve) => setTimeout(resolve));
    expect([canvas.builds, simulation.state]).toEqual([2, 'running']);
    expect(host.frames(1)).toBe(1);
  });

  it('builds the cloth on a new canvas (the 3D pane shown again)', () => {
    const { host, simulation } = setup();
    simulation.play();
    const next = new FakeCanvas();
    host.wasm = next;
    expect(host.beforeFrame!().more).toBe(false);
    expect(next.builds).toBe(1);
    expect(simulation.state).toBe('running');
  });

  it('has a test hook only while attached', () => {
    const { stop } = setup();
    expect((globalThis as { __toileSimulation?: unknown }).__toileSimulation).toBeDefined();
    stop();
    expect((globalThis as { __toileSimulation?: unknown }).__toileSimulation).toBeUndefined();
  });
});

describe('the live cloth of the design editor (v2 ticket 04)', () => {
  it('starts the cloth, goes on from the drape after a change, and asks for no frame at rest', async () => {
    const { host, canvas, simulation } = setup();
    simulation.live();
    expect(simulation.state).toBe('running');
    host.frames();
    expect(simulation.state).toBe('rest');
    const requests = host.requests;
    // At rest a change of the project that changes nothing asks for nothing.
    simulation.live();
    simulation.sync();
    expect(host.requests).toBe(requests);
    expect(host.beforeFrame!()).toEqual({ draw: false, more: false });
    // A design made again: its meshes change ("remesh"); the state is read and the cloth goes on.
    canvas.sync = 'remesh';
    simulation.sync();
    expect(canvas.reads).toBe(1);
    canvas.finish!();
    await Promise.resolve();
    await Promise.resolve();
    expect(canvas.builds).toBe(2);
    expect(simulation.state).toBe('running');
    // Paused in the advanced editor: the design editor starts it again.
    simulation.pause();
    simulation.live();
    expect(simulation.state).toBe('running');
  });

  it('runs a cloth at rest that is built again from its placement (another detail); in the advanced editor it waits', () => {
    const { host, canvas, simulation } = setup();
    simulation.live();
    host.frames();
    expect(simulation.state).toBe('rest');
    canvas.sync = 'rebuild';
    simulation.sync();
    expect(canvas.builds).toBe(2);
    expect(simulation.state).toBe('running');
    host.frames();
    expect(simulation.state).toBe('rest');
    simulation.live(false);
    canvas.sync = 'rebuild';
    simulation.sync();
    expect(simulation.state).toBe('paused');
  });

  it('does not start again after the device failed', () => {
    const { canvas, simulation } = setup();
    canvas.buildError = new Error('no solver');
    simulation.live();
    expect(simulation.state).toBe('off');
    expect(simulation.errorKey).toBe('simulation.cannotRun');
    canvas.buildError = null;
    simulation.live();
    expect(simulation.state).toBe('off');
  });
});

describe('the Simulate shortcut', () => {
  const key = (init: KeyboardEventInit, target: EventTarget = document.body) => {
    const event = new KeyboardEvent('keydown', init);
    Object.defineProperty(event, 'target', { value: target });
    return event;
  };

  it('is Shift+Space on the page or a canvas', () => {
    expect(isSimulateShortcut(key({ code: 'Space', key: ' ', shiftKey: true }))).toBe(true);
    expect(isSimulateShortcut(key({ code: 'Space', key: ' ', shiftKey: true }, document.createElement('canvas')))).toBe(true);
    expect(isSimulateShortcut(key({ code: 'Space', key: ' ' }))).toBe(false);
    expect(isSimulateShortcut(key({ code: 'Space', key: ' ', shiftKey: true, metaKey: true }))).toBe(false);
    // On a button, Space presses the button.
    expect(isSimulateShortcut(key({ code: 'Space', key: ' ', shiftKey: true }, document.createElement('button')))).toBe(false);
    expect(simulateShortcutLabel(true)).toBe('⇧Space');
    expect(simulateShortcutLabel(false)).toBe('Shift+Space');
  });
});


describe('the garment underneath drapes first (v2 ticket 34)', () => {
  const INNER = 1;
  const OUTER = 2;

  /** The outer design on screen, over an inner one without a drape. `usable`: whether its drape can be used once made. */
  function outfit(usable = true) {
    const host = new FakeHost();
    const canvas = host.wasm!;
    let shown = OUTER;
    let revision = 1;
    let waits = true;
    const shows: number[] = [];
    const engine = { outfitWaits: () => (shown === OUTER && waits ? INNER : undefined) } as unknown as Engine;
    const simulation: Simulation = new Simulation(host, () => engine, { setNeeded: () => {} }, {
      shown: () => ({ id: shown, name: shown === INNER ? 'Tee' : 'Skirt' }),
      name: (id) => (id === INNER ? 'Tee' : 'Skirt'),
      revision: () => revision,
      show: (design) => {
        shown = design;
        revision += 1;
        shows.push(design);
        canvas.hasCloth = false;
        if (design === OUTER) waits = !usable;
        canvas.sync = shown === OUTER && waits ? 'under' : 'rebuild';
        simulation.sync();
      },
    });
    const stop = simulation.attach();
    canvas.sync = 'under';
    /** Lets the inner cloth run to rest and its drape be kept. */
    const run = () =>
      vi.waitFor(() => {
        host.frames();
        canvas.kept?.();
        expect(simulation.under).toBeNull();
      }, { timeout: 2000, interval: 20 });
    return { host, canvas, simulation, shows, run, stop, edit: () => (revision += 1) };
  }

  it('shows the inner design until it rests, then comes back', async () => {
    const { simulation, shows, run, stop } = outfit();
    simulation.play();
    expect(simulation.under).toBe('Tee');
    await run();
    expect(shows).toEqual([INNER, OUTER]);
    expect(simulation.underFailed).toBeNull();
    stop();
  });

  it('says that the inner design does not drape, and does not show it again and again', async () => {
    const { simulation, shows, run, stop } = outfit(false);
    simulation.play();
    await run();
    simulation.sync();
    expect(shows).toEqual([INNER, OUTER]);
    expect(simulation.underFailed).toBe('Tee');
    expect(simulation.label).toContain('Tee');
    stop();
  });

  it('does not come back after a change by the person', async () => {
    const { simulation, shows, run, edit, stop } = outfit();
    simulation.play();
    await Promise.resolve();
    await Promise.resolve();
    edit();
    await run();
    expect(shows).toEqual([INNER]);
    stop();
  });

  it('does not come back, and stays paused, after Pause', async () => {
    const { simulation, shows, run, stop } = outfit();
    simulation.play();
    await Promise.resolve();
    await Promise.resolve();
    simulation.pause();
    await run();
    expect(shows).toEqual([INNER]);
    expect(simulation.state).toBe('paused');
    stop();
  });

  it('does not come back after a touch on a view', async () => {
    const { simulation, shows, run, stop } = outfit();
    const view = document.body.appendChild(document.createElement('div'));
    view.className = 'view';
    simulation.play();
    await Promise.resolve();
    view.dispatchEvent(new Event('pointerdown', { bubbles: true }));
    await run();
    expect(shows).toEqual([INNER]);
    view.remove();
    stop();
  });
});
