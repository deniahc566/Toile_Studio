import { afterEach, describe, expect, it, vi } from 'vitest';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import { AppUpdates, updateAction, UPDATE_CHECK_INTERVAL, updateMessage, type WorkerContainer } from '../pwa/updates.svelte.js';

/** A service worker that answers the version question like sw.ts. */
class FakeWorker extends EventTarget {
  messages: unknown[] = [];
  constructor(
    public state: ServiceWorkerState,
    public version: string | null,
  ) {
    super();
  }
  postMessage(message: { type: string }, transfer: MessagePort[] = []) {
    this.messages.push(message.type);
    const port = transfer[0];
    if (message.type === 'version' && port && this.version !== null) {
      port.postMessage({ version: this.version });
      port.close();
    }
  }
  /** The browser moves the worker to another state. */
  become(state: ServiceWorkerState) {
    this.state = state;
    this.dispatchEvent(new Event('statechange'));
  }
}

class FakeRegistration extends EventTarget {
  installing: FakeWorker | null = null;
  waiting: FakeWorker | null = null;
  active: FakeWorker | null = null;
  update = vi.fn(async () => {});
}

class FakeContainer extends EventTarget {
  controller: FakeWorker | null = null;
  registration = new FakeRegistration();
  register = vi.fn(async () => this.registration as unknown as ServiceWorkerRegistration);
}

const updates: AppUpdates[] = [];

function setup(pageVersion = 'v1') {
  const container = new FakeContainer();
  const flushed: string[] = [];
  const reload = vi.fn();
  let now = 1_000_000;
  const app = new AppUpdates(container as unknown as WorkerContainer, {
    pageVersion,
    flush: async () => {
      flushed.push('flush');
    },
    reload,
    now: () => now,
  });
  updates.push(app);
  return { container, registration: container.registration, app, flushed, reload, later: (ms: number) => (now += ms) };
}

const messages = () => toasts.items.map((t) => t.text);
const updateToast = () => toasts.items.find((t) => t.text === updateMessage());

afterEach(() => {
  for (const app of updates.splice(0)) app.dispose();
  toasts.clear();
  vi.restoreAllMocks();
});

describe('AppUpdates', () => {
  it('a waiting worker of another build: "Reload to update" flushes, lets it take over, and reloads once', async () => {
    const { container, registration, app, flushed, reload } = setup();
    registration.active = new FakeWorker('activated', 'v1');
    registration.waiting = new FakeWorker('installed', 'v2');
    await app.register('./sw.js');
    expect(container.register).toHaveBeenCalledWith('./sw.js');
    await vi.waitFor(() => expect(app.state).toEqual({ kind: 'available', version: 'v2' }));
    const item = updateToast()!;
    expect(item.action?.label).toBe(updateAction());
    expect(item.duration).toBe(0);

    item.action!.run();
    expect(app.state).toEqual({ kind: 'updating' });
    await vi.waitFor(() => expect(registration.waiting!.messages).toContain('skip-waiting'));
    expect(flushed).toEqual(['flush']);
    expect(reload).not.toHaveBeenCalled();
    container.dispatchEvent(new Event('controllerchange'));
    container.dispatchEvent(new Event('controllerchange'));
    expect(reload).toHaveBeenCalledTimes(1);
  });

  it('a worker that installs while the page is open shows the message; the first worker does not', async () => {
    const { registration, app } = setup();
    await app.register('./sw.js');
    // First visit: no active worker, the new one activates by itself.
    const first = new FakeWorker('installing', 'v1');
    registration.installing = first;
    registration.dispatchEvent(new Event('updatefound'));
    first.become('installed');
    first.become('activated');
    registration.installing = null;
    registration.active = first;
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(messages()).toEqual([]);

    // A new build on the server.
    const next = new FakeWorker('installing', 'v2');
    registration.installing = next;
    registration.dispatchEvent(new Event('updatefound'));
    registration.installing = null;
    registration.waiting = next;
    next.become('installed');
    await vi.waitFor(() => expect(messages()).toEqual([updateMessage()]));
  });

  it('a waiting worker of the page build takes over without a message and without a reload', async () => {
    const { container, registration, app, reload } = setup('v2');
    registration.active = new FakeWorker('activated', 'v1');
    registration.waiting = new FakeWorker('installed', 'v2');
    await app.register('./sw.js');
    await vi.waitFor(() => expect(registration.waiting!.messages).toEqual(['version', 'skip-waiting']));
    container.dispatchEvent(new Event('controllerchange'));
    expect(messages()).toEqual([]);
    expect(reload).not.toHaveBeenCalled();
    expect(app.state).toEqual({ kind: 'current' });
  });

  it('closed message: no update', async () => {
    const { registration, app, reload } = setup();
    registration.active = new FakeWorker('activated', 'v1');
    registration.waiting = new FakeWorker('installed', 'v2');
    await app.register('./sw.js');
    await vi.waitFor(() => expect(updateToast()).toBeDefined());
    toasts.dismiss(updateToast()!.id);
    flushSync();
    expect(app.state).toEqual({ kind: 'dismissed', version: 'v2' });
    expect(messages()).toEqual([]);
    expect(registration.waiting!.messages).not.toContain('skip-waiting');
    expect(reload).not.toHaveBeenCalled();
  });

  it('a worker that does not answer still gives the message', async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    try {
      const { registration, app } = setup();
      registration.active = new FakeWorker('activated', 'v1');
      registration.waiting = new FakeWorker('installed', null);
      await app.register('./sw.js');
      await vi.advanceTimersByTimeAsync(3000);
      expect(app.state).toEqual({ kind: 'available', version: null });
    } finally {
      vi.useRealTimers();
    }
  });

  it('reloads if no worker waits any more (another window updated)', async () => {
    const { registration, app, reload } = setup();
    registration.active = new FakeWorker('activated', 'v1');
    registration.waiting = new FakeWorker('installed', 'v2');
    await app.register('./sw.js');
    await vi.waitFor(() => expect(updateToast()).toBeDefined());
    registration.waiting = null;
    app.accept();
    await vi.waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
  });

  it('a failed registration only gives a console warning', async () => {
    const { container, app } = setup();
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    container.register.mockRejectedValueOnce(new DOMException('The operation is insecure.', 'SecurityError'));
    await app.register('./sw.js');
    expect(warn).toHaveBeenCalledOnce();
    expect(app.registration).toBeNull();
    expect(messages()).toEqual([]);
  });

  it('checks for a new version when the app comes back to the front after an hour', async () => {
    const { registration, app, later } = setup();
    await app.register('./sw.js');
    const stop = app.listen(window);
    const visible = () => document.dispatchEvent(new Event('visibilitychange'));
    visible();
    expect(registration.update).not.toHaveBeenCalled();
    later(UPDATE_CHECK_INTERVAL);
    visible();
    expect(registration.update).toHaveBeenCalledTimes(1);
    visible();
    expect(registration.update).toHaveBeenCalledTimes(1);
    registration.update.mockRejectedValueOnce(new TypeError('Failed to fetch'));
    later(UPDATE_CHECK_INTERVAL);
    await expect(app.check()).resolves.toBeUndefined();
    stop();
  });
});
