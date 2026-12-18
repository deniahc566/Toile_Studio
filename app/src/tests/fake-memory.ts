// A place that remembers small values (localStorage) for the tests: the view settings, the storage
// warning, the language. `items` shows what was kept; `blocked()` throws as a private mode can.
import type { Memory } from '../pwa/persistence.svelte.js';

export function memory(items = new Map<string, string>()): Memory & { items: Map<string, string> } {
  return { items, getItem: (key) => items.get(key) ?? null, setItem: (key, value) => void items.set(key, value) };
}

/** localStorage that the browser blocks (some private modes). */
export function blocked(): Memory {
  const deny = () => {
    throw new DOMException('denied', 'SecurityError');
  };
  return { getItem: deny, setItem: deny };
}
