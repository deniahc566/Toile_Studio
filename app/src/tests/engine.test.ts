import { describe, expect, it } from 'vitest';
import type { Command } from '../engine.svelte.js';
import { openNodeEngine } from './wasm-node.js';

describe('the wasm engine bridge (crates/web)', () => {
  it('starts with no project', () => {
    expect(openNodeEngine().snapshot()).toEqual({ revision: 0, project: null });
  });

  it('gives an empty project for newProject', () => {
    const engine = openNodeEngine();
    const snapshot = engine.dispatch({ type: 'newProject' });
    expect(snapshot).toEqual({ revision: 1, project: { name: 'Untitled', pieceCount: 0 } });
    expect(engine.snapshot()).toEqual(snapshot);
  });

  it('throws an Error for an unknown command and keeps the state', () => {
    const engine = openNodeEngine();
    engine.dispatch({ type: 'newProject' });
    expect(() => engine.dispatch({ type: 'makeCoffee' } as unknown as Command)).toThrow(/cannot read the command/);
    expect(engine.snapshot().revision).toBe(1);
  });
});
