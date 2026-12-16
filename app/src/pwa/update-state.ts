// "A new version is available": the update steps as a pure state machine (updates.svelte.ts runs
// the effects). The version of a waiting worker is compared with the version of the page:
//
//   current ──waiting(other version)──▶ available ──accept──▶ updating ──controllerchange──▶ reloading
//      ▲                                  │   │                   └──────timeout────────────▶ reloading
//      └──waiting(page version): activate ┘   └──dismiss──▶ dismissed (until another version waits)
//
// A waiting worker of the page's own build (the page came from the network, the worker installed
// after it) takes over without a message and without a reload.

export type UpdateState =
  /** Nothing to do. */
  | { kind: 'current' }
  /** A worker of another build waits. The message shows. `version` is null if the worker did not say. */
  | { kind: 'available'; version: string | null }
  /** The person closed the message. It shows again only for another version. */
  | { kind: 'dismissed'; version: string | null }
  /** Autosave flushes, then the waiting worker takes over. */
  | { kind: 'updating' }
  /** The page reloads (once). */
  | { kind: 'reloading' };

export type UpdateEvent =
  /** A new worker is installed and waits. `version`: its build, or null if it did not answer. */
  | { type: 'waiting'; version: string | null }
  /** "Reload to update". */
  | { type: 'accept' }
  /** The message is closed. */
  | { type: 'dismiss' }
  /** Another worker controls the page now. */
  | { type: 'controllerchange' }
  /** No worker took over in time (or none waits now): reload all the same. */
  | { type: 'timeout' };

export type UpdateEffect =
  /** Show "A new version is available." with "Reload to update". */
  | 'show'
  | 'hide'
  /** Tell the waiting worker to take over, with no reload. */
  | 'activate'
  /** Flush autosave, then tell the waiting worker to take over. */
  | 'update'
  | 'reload';

export interface UpdateStep {
  state: UpdateState;
  effects: UpdateEffect[];
}

export const INITIAL_UPDATE_STATE: UpdateState = { kind: 'current' };

export function stepUpdate(state: UpdateState, event: UpdateEvent, pageVersion: string | null): UpdateStep {
  const stay: UpdateStep = { state, effects: [] };
  if (state.kind === 'updating' || state.kind === 'reloading') {
    if (state.kind === 'updating' && (event.type === 'controllerchange' || event.type === 'timeout')) {
      return { state: { kind: 'reloading' }, effects: ['reload'] };
    }
    return stay;
  }
  switch (event.type) {
    case 'waiting': {
      if (event.version !== null && event.version === pageVersion) {
        return { state: { kind: 'current' }, effects: state.kind === 'available' ? ['hide', 'activate'] : ['activate'] };
      }
      if (state.kind !== 'current' && state.version === event.version) return stay;
      return { state: { kind: 'available', version: event.version }, effects: ['show'] };
    }
    case 'accept':
      return state.kind === 'available' ? { state: { kind: 'updating' }, effects: ['update'] } : stay;
    case 'dismiss':
      return state.kind === 'available' ? { state: { kind: 'dismissed', version: state.version }, effects: [] } : stay;
    case 'controllerchange':
    case 'timeout':
      return stay;
  }
}
