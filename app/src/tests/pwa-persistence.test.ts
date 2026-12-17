import { afterEach, describe, expect, it, vi } from 'vitest';
import { flushSync } from 'svelte';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { toasts } from '@toile/ui';
import { EngineStore } from '../engine.svelte.js';
import { ProjectSession } from '../projects.svelte.js';
import StorageNote from '../pwa/StorageNote.svelte';
import { persistenceMessage, StoragePersistence, WARNING_KEY, type Memory, type PersistenceManager } from '../pwa/persistence.svelte.js';
import { MemoryStorage } from './memory-storage.js';
import { openNodeEngine } from './wasm-node.js';

const KEPT = 'Projects are kept on this device.';
const WARNING = 'The browser can delete projects on this device. Add Toile to the Home Screen and export your projects.';
const WARNING_APP = 'The browser can delete projects on this device. Export your projects to keep a copy.';

/** A StorageManager that gives `persisted` now and `grant` when asked. */
function manager(persisted: boolean, grant: boolean) {
  return {
    persisted: vi.fn(async () => persisted),
    persist: vi.fn(async () => grant),
  } satisfies PersistenceManager;
}

function memory(): Memory & { items: Map<string, string> } {
  const items = new Map<string, string>();
  return { items, getItem: (key) => items.get(key) ?? null, setItem: (key, value) => void items.set(key, value) };
}

const messages = () => toasts.items.map((t) => [t.tone, t.text, t.action?.label]);

afterEach(() => toasts.clear());

describe('persistenceMessage', () => {
  it('says whether the projects are kept, and what to do if not', () => {
    expect(persistenceMessage('unknown', false)).toBeNull();
    expect(persistenceMessage('persisted', false)).toEqual({ tone: 'success', text: KEPT });
    expect(persistenceMessage('not-persisted', false)).toEqual({ tone: 'warning', text: WARNING });
    expect(persistenceMessage('unsupported', false)).toEqual({ tone: 'warning', text: WARNING });
    // Already on the Home Screen: only export helps.
    expect(persistenceMessage('not-persisted', true)).toEqual({ tone: 'warning', text: WARNING_APP });
  });
});

describe('StoragePersistence', () => {
  it('asks once per session; a site that has persistent storage already is not asked again', async () => {
    const already = manager(true, true);
    const persistence = new StoragePersistence(already, { memory: memory() });
    expect(await persistence.request()).toBe('persisted');
    expect(await persistence.request()).toBe('persisted');
    expect(already.persisted).toHaveBeenCalledTimes(1);
    expect(already.persist).not.toHaveBeenCalled();
    expect(messages()).toEqual([]);
  });

  it('given: no message', async () => {
    const browser = manager(false, true);
    const persistence = new StoragePersistence(browser, { memory: memory() });
    expect(await persistence.request()).toBe('persisted');
    expect(browser.persist).toHaveBeenCalledTimes(1);
    expect(persistence.message?.text).toBe(KEPT);
    expect(messages()).toEqual([]);
  });

  it('refused: no message over the canvases; the Settings mark, once on this device, until Settings opens (ticket 62)', async () => {
    const remembered = memory();
    const first = new StoragePersistence(manager(false, false), { memory: remembered });
    expect(await first.request()).toBe('not-persisted');
    expect(messages()).toEqual([]);
    expect(first.attention).toBe(true);
    expect(first.message?.text).toBe(WARNING);
    expect(remembered.items.has(WARNING_KEY), 'not seen yet').toBe(false);
    first.seen();
    expect(first.attention).toBe(false);
    expect(remembered.items.has(WARNING_KEY)).toBe(true);

    // The next session (a reload): asks again, but no mark (the warning stays in the Open project dialog and Settings).
    const browser = manager(false, false);
    const next = new StoragePersistence(browser, { memory: remembered });
    expect(await next.request()).toBe('not-persisted');
    expect(browser.persist).toHaveBeenCalledTimes(1);
    expect(next.attention).toBe(false);
    expect(next.message?.text).toBe(WARNING);
  });

  it('a browser without persist(), or an error: the mark', async () => {
    const none = new StoragePersistence(undefined, { memory: memory() });
    expect(await none.request()).toBe('unsupported');
    expect(none.attention).toBe(true);
    const failing = new StoragePersistence({ persisted: async () => false, persist: () => Promise.reject(new Error('no')) }, { memory: memory() });
    expect(await failing.request()).toBe('not-persisted');
    expect(failing.attention).toBe(true);
  });

  it('without localStorage, the mark shows once per session', async () => {
    const blocked: Memory = {
      getItem: () => {
        throw new DOMException('denied', 'SecurityError');
      },
      setItem: () => {
        throw new DOMException('denied', 'SecurityError');
      },
    };
    const persistence = new StoragePersistence(manager(false, false), { memory: blocked });
    await persistence.request();
    expect(persistence.attention).toBe(true);
    persistence.seen();
    await persistence.request();
    expect(persistence.attention).toBe(false);
  });

  it('check() reads the state without asking', async () => {
    const browser = manager(false, true);
    const persistence = new StoragePersistence(browser);
    expect(await persistence.check()).toBe('not-persisted');
    expect(browser.persist).not.toHaveBeenCalled();
    expect(await persistence.request()).toBe('persisted');
    expect(await persistence.check()).toBe('persisted');
  });
});

describe('StorageNote', () => {
  it('shows "kept", or the warning with Export project', async () => {
    const user = userEvent.setup();
    const kept = render(StorageNote, { props: { persistence: new StoragePersistence(manager(true, true)), onExport: null } });
    expect(await screen.findByText(KEPT)).toBeTruthy();
    expect(screen.getByTestId('storage-note').dataset.tone).toBe('success');
    kept.unmount();

    const onExport = vi.fn();
    render(StorageNote, { props: { persistence: new StoragePersistence(manager(false, false)), onExport } });
    expect(await screen.findByText(WARNING)).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Export project' }));
    expect(onExport).toHaveBeenCalledOnce();
  });
});

describe('ProjectSession asks for persistent storage', () => {
  it('at the first write of the session (not at the start), once', async () => {
    const storage = new MemoryStorage();
    const first = new EngineStore();
    await first.load(async () => openNodeEngine());
    first.dispatch({ type: 'newProject', name: 'Untitled' });
    await storage.write('pa', 'Shirt', first.save()!);
    storage.last = 'pa';

    const browser = manager(false, false);
    const engine = new EngineStore();
    const ready = engine.load(async () => openNodeEngine());
    const session = new ProjectSession(engine, storage, { scratch: openNodeEngine, delay: 10, persistence: new StoragePersistence(browser, { memory: memory() }) });
    try {
      await session.restore(ready);
      flushSync();
      expect(browser.persisted, 'opening the last project is not a change').not.toHaveBeenCalled();
      engine.dispatch({ type: 'addPiece', name: 'Piece', points: [{ x: 0, y: 0 }, { x: 100, y: 0 }, { x: 100, y: 100 }] });
      flushSync();
      await vi.waitFor(() => expect(session.autosave.state).toBe('saved'));
      await vi.waitFor(() => expect(session.persistence?.attention).toBe(true));
      expect(messages()).toEqual([]);
      expect(browser.persist).toHaveBeenCalledTimes(1);
      expect(session.newProject()).toBe(true);
      await vi.waitFor(() => expect(session.autosave.state).toBe('saved'));
      expect(browser.persisted).toHaveBeenCalledTimes(1);
      expect(browser.persist).toHaveBeenCalledTimes(1);
      expect(messages()).toEqual([]);
    } finally {
      session.dispose();
    }
  });
});
