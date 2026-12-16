import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Autosave, type SaveJob } from '../autosave.svelte.js';

/** An autosave whose writes go to a list; `revision` is what the engine has now. */
function setup() {
  const written: number[] = [];
  const state = { revision: 0, fail: false, hold: null as Promise<void> | null };
  const autosave = new Autosave((): SaveJob => {
    const revision = state.revision;
    return {
      revision,
      write: async () => {
        if (state.hold) await state.hold;
        if (state.fail) throw new Error('disk full');
        written.push(revision);
      },
    };
  }, 500);
  /** The engine changes: a new revision. */
  const change = () => autosave.changed(++state.revision);
  return { autosave, written, state, change };
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe('Autosave', () => {
  it('writes 500 ms after the last change, once for many changes', async () => {
    const { autosave, written, change } = setup();
    autosave.start(0, true);
    expect(autosave.state).toBe('saved');
    change();
    expect(autosave.state).toBe('saving');
    await vi.advanceTimersByTimeAsync(300);
    change();
    await vi.advanceTimersByTimeAsync(300);
    change();
    await vi.advanceTimersByTimeAsync(499);
    expect(written).toEqual([]);
    expect(autosave.state).toBe('saving');
    await vi.advanceTimersByTimeAsync(1);
    expect(written).toEqual([3]);
    expect(autosave.state).toBe('saved');
    expect(autosave.pending).toBe(false);
  });

  it('does not write the revision that storage has', async () => {
    const { autosave, written } = setup();
    autosave.start(7, true);
    autosave.changed(7);
    await vi.runAllTimersAsync();
    expect(written).toEqual([]);
    expect(autosave.state).toBe('saved');
  });

  it('writes a new project at once', async () => {
    const { autosave, written, state } = setup();
    state.revision = 4;
    autosave.start(4, false);
    expect(autosave.state).toBe('saving');
    await vi.advanceTimersByTimeAsync(0);
    expect(written).toEqual([4]);
    expect(autosave.state).toBe('saved');
  });

  it('flush writes at once and resolves when the write is finished', async () => {
    const { autosave, written, change } = setup();
    autosave.start(0, true);
    change();
    await autosave.flush();
    expect(written).toEqual([1]);
    await vi.runAllTimersAsync();
    expect(written, 'the timer does not write again').toEqual([1]);
    await autosave.flush();
    expect(written, 'nothing to write').toEqual([1]);
  });

  it('a change during a write gives one more write after it', async () => {
    const { autosave, written, state, change } = setup();
    autosave.start(0, true);
    let release!: () => void;
    state.hold = new Promise((resolve) => (release = resolve));
    change();
    const first = autosave.flush();
    change();
    await vi.advanceTimersByTimeAsync(500);
    expect(written).toEqual([]);
    expect(autosave.state).toBe('saving');
    release();
    await first;
    await vi.runAllTimersAsync();
    expect(written).toEqual([1, 2]);
    expect(autosave.state).toBe('saved');
  });

  it('a failed write shows once; the next change writes again', async () => {
    const { autosave, written, state, change } = setup();
    const onerror = vi.fn();
    autosave.onerror = onerror;
    autosave.start(0, true);
    state.fail = true;
    change();
    await vi.runAllTimersAsync();
    expect(autosave.state).toBe('failed');
    expect(autosave.pending).toBe(true);
    change();
    await vi.runAllTimersAsync();
    expect(onerror).toHaveBeenCalledTimes(1);
    state.fail = false;
    await autosave.flush();
    expect(written).toEqual([2]);
    expect(autosave.state).toBe('saved');
  });

  it('stop cancels the timer, and an older write does not change the state', async () => {
    const { autosave, written, state, change } = setup();
    autosave.start(0, true);
    change();
    autosave.stop();
    await vi.runAllTimersAsync();
    expect(written).toEqual([]);
    expect(autosave.state).toBe('off');
    autosave.changed(5);
    expect(autosave.state).toBe('off');

    // A write of project A finishes after project B started.
    autosave.start(state.revision, true);
    let release!: () => void;
    state.hold = new Promise((resolve) => (release = resolve));
    change();
    const old = autosave.flush();
    autosave.start(state.revision + 10, true);
    state.fail = true;
    release();
    await old;
    expect(autosave.state).toBe('saved');
  });

  it('writes at once when the page goes to the background or closes', async () => {
    const { autosave, written, change } = setup();
    const stop = autosave.listen(window);
    autosave.start(0, true);
    change();
    let visibility: DocumentVisibilityState = 'visible';
    vi.spyOn(document, 'visibilityState', 'get').mockImplementation(() => visibility);
    document.dispatchEvent(new Event('visibilitychange'));
    await vi.advanceTimersByTimeAsync(0);
    expect(written, 'visible: the timer writes').toEqual([]);
    visibility = 'hidden';
    document.dispatchEvent(new Event('visibilitychange'));
    await vi.advanceTimersByTimeAsync(0);
    expect(written).toEqual([1]);
    change();
    window.dispatchEvent(new Event('pagehide'));
    await vi.advanceTimersByTimeAsync(0);
    expect(written).toEqual([1, 2]);
    stop();
    change();
    window.dispatchEvent(new Event('pagehide'));
    await vi.advanceTimersByTimeAsync(0);
    expect(written).toEqual([1, 2]);
    vi.restoreAllMocks();
  });
});
