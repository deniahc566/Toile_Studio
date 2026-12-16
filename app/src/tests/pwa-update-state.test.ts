import { describe, expect, it } from 'vitest';
import { INITIAL_UPDATE_STATE, stepUpdate, type UpdateEvent, type UpdateState } from '../pwa/update-state.js';

const PAGE = 'v1';

/** Runs events from the start; gives the last state and all the effects in order. */
function run(...events: UpdateEvent[]) {
  let state: UpdateState = INITIAL_UPDATE_STATE;
  const effects: string[] = [];
  for (const event of events) {
    const step = stepUpdate(state, event, PAGE);
    state = step.state;
    effects.push(...step.effects);
  }
  return { state, effects };
}

describe('update state machine', () => {
  it('a waiting worker of another build shows the message', () => {
    expect(run({ type: 'waiting', version: 'v2' })).toEqual({ state: { kind: 'available', version: 'v2' }, effects: ['show'] });
  });

  it('a waiting worker that does not tell its version also shows the message', () => {
    expect(run({ type: 'waiting', version: null })).toEqual({ state: { kind: 'available', version: null }, effects: ['show'] });
  });

  it('a waiting worker of the page build takes over without a message and without a reload', () => {
    expect(run({ type: 'waiting', version: PAGE })).toEqual({ state: { kind: 'current' }, effects: ['activate'] });
    expect(run({ type: 'waiting', version: 'v2' }, { type: 'waiting', version: PAGE })).toEqual({
      state: { kind: 'current' },
      effects: ['show', 'hide', 'activate'],
    });
  });

  it('"Reload to update": update, then one reload when the new worker controls the page', () => {
    const result = run({ type: 'waiting', version: 'v2' }, { type: 'accept' }, { type: 'controllerchange' }, { type: 'controllerchange' });
    expect(result).toEqual({ state: { kind: 'reloading' }, effects: ['show', 'update', 'reload'] });
  });

  it('reloads after the timeout if no worker takes over, and only once', () => {
    const result = run({ type: 'waiting', version: 'v2' }, { type: 'accept' }, { type: 'timeout' }, { type: 'controllerchange' });
    expect(result).toEqual({ state: { kind: 'reloading' }, effects: ['show', 'update', 'reload'] });
  });

  it('the first worker of a page (controllerchange without an update) does not reload', () => {
    expect(run({ type: 'controllerchange' })).toEqual({ state: { kind: 'current' }, effects: [] });
    expect(run({ type: 'waiting', version: 'v2' }, { type: 'controllerchange' })).toEqual({
      state: { kind: 'available', version: 'v2' },
      effects: ['show'],
    });
  });

  it('closed: the message does not show again for the same version, but shows for a newer one', () => {
    expect(run({ type: 'waiting', version: 'v2' }, { type: 'dismiss' }, { type: 'waiting', version: 'v2' })).toEqual({
      state: { kind: 'dismissed', version: 'v2' },
      effects: ['show'],
    });
    expect(run({ type: 'waiting', version: 'v2' }, { type: 'dismiss' }, { type: 'waiting', version: 'v3' })).toEqual({
      state: { kind: 'available', version: 'v3' },
      effects: ['show', 'show'],
    });
  });

  it('accept and dismiss do nothing without a message; nothing changes while it updates', () => {
    expect(run({ type: 'accept' }, { type: 'dismiss' }, { type: 'timeout' })).toEqual({ state: { kind: 'current' }, effects: [] });
    expect(run({ type: 'waiting', version: 'v2' }, { type: 'accept' }, { type: 'dismiss' }, { type: 'waiting', version: 'v3' }, { type: 'accept' })).toEqual({
      state: { kind: 'updating' },
      effects: ['show', 'update'],
    });
  });
});
