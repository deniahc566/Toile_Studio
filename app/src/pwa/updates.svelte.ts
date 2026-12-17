// The page side of the service worker: registers sw.js, finds a new version that waits, and shows
// "A new version is available." with "Reload to update" (update-state.ts has the rules).
// "Reload to update" flushes autosave, tells the waiting worker to take over, and reloads once
// when it controls the page.
import { toast, toasts } from '@toile/ui';
import { t } from '../i18n/i18n.svelte.js';
import type { VersionAnswer, WorkerMessage } from './build-info.js';
import { INITIAL_UPDATE_STATE, stepUpdate, type UpdateEffect, type UpdateEvent, type UpdateState } from './update-state.js';

/** "A new version is available.", in the language in use. */
export const updateMessage = (): string => t('pwa.update');
/** "Reload to update", in the language in use. */
export const updateAction = (): string => t('pwa.reload');

/** How long a worker has to tell its version, and to take over after "Reload to update". */
const ANSWER_TIMEOUT = 3000;
const TAKEOVER_TIMEOUT = 5000;
/** The least time between two update checks when the app comes back to the front. */
export const UPDATE_CHECK_INTERVAL = 60 * 60 * 1000;

/** What this file uses of navigator.serviceWorker (tests give a fake). */
export interface WorkerContainer {
  readonly controller: ServiceWorker | null;
  register(url: string): Promise<ServiceWorkerRegistration>;
  addEventListener(type: 'controllerchange', listener: () => void): void;
}

export interface UpdateOptions {
  /** The build of this page (<meta name="toile-version">). */
  pageVersion: string | null;
  /** Writes the open project now (autosave). */
  flush: () => Promise<void>;
  reload?: () => void;
  now?: () => number;
}

export class AppUpdates {
  state: UpdateState = $state(INITIAL_UPDATE_STATE);
  /** The registration after register(). */
  registration: ServiceWorkerRegistration | null = null;

  #container: WorkerContainer;
  #options: UpdateOptions;
  #reload: () => void;
  #now: () => number;
  #toast: number | null = null;
  #lastCheck = 0;
  #stop: () => void;

  constructor(container: WorkerContainer, options: UpdateOptions) {
    this.#container = container;
    this.#options = options;
    this.#reload = options.reload ?? (() => location.reload());
    this.#now = options.now ?? Date.now;
    // The close button of the message: the person does not want the update now.
    this.#stop = $effect.root(() => {
      $effect(() => {
        const items = toasts.items;
        if (this.#toast !== null && !items.some((item) => item.id === this.#toast)) {
          this.#toast = null;
          this.#dispatch({ type: 'dismiss' });
        }
      });
    });
  }

  /** Registers the worker. A failure (for example, private browsing) only means no offline use. */
  async register(url: string): Promise<void> {
    let registration: ServiceWorkerRegistration;
    try {
      registration = await this.#container.register(url);
    } catch (error) {
      console.warn('Toile cannot work offline in this browser:', error);
      return;
    }
    this.registration = registration;
    this.#lastCheck = this.#now();
    this.#container.addEventListener('controllerchange', () => this.#dispatch({ type: 'controllerchange' }));
    registration.addEventListener('updatefound', () => {
      if (registration.installing) this.#follow(registration.installing);
    });
    if (registration.installing) this.#follow(registration.installing);
    if (registration.waiting && registration.active) void this.#found(registration.waiting);
  }

  /** Asks the server for a new sw.js (the browser also does this at each page load). */
  async check(): Promise<void> {
    this.#lastCheck = this.#now();
    try {
      await this.registration?.update();
    } catch {
      // Offline, or the server is not available: the next check tries again.
    }
  }

  /** Checks for a new version when the app comes back to the front after a long time (an iPad app can stay open for days). */
  listen(win: Window = window): () => void {
    const document = win.document;
    const onVisibility = () => {
      if (document.visibilityState === 'visible' && this.#now() - this.#lastCheck >= UPDATE_CHECK_INTERVAL) void this.check();
    };
    document.addEventListener('visibilitychange', onVisibility);
    return () => document.removeEventListener('visibilitychange', onVisibility);
  }

  /** "Reload to update". */
  accept(): void {
    this.#dispatch({ type: 'accept' });
  }

  dispose(): void {
    this.#stop();
  }

  #follow(worker: ServiceWorker): void {
    worker.addEventListener('statechange', () => {
      // Installed while another worker is active: it waits. (The first worker activates at once.)
      if (worker.state === 'installed' && this.registration?.active) void this.#found(worker);
    });
  }

  async #found(worker: ServiceWorker): Promise<void> {
    const version = await askVersion(worker, ANSWER_TIMEOUT);
    if (this.registration?.waiting !== worker) return;
    this.#dispatch({ type: 'waiting', version });
  }

  #dispatch(event: UpdateEvent): void {
    const step = stepUpdate(this.state, event, this.#options.pageVersion);
    this.state = step.state;
    for (const effect of step.effects) this.#run(effect);
  }

  #run(effect: UpdateEffect): void {
    switch (effect) {
      case 'show':
        if (this.#toast === null) {
          this.#toast = toast(updateMessage(), { tone: 'info', duration: 0, action: { label: updateAction(), run: () => this.accept() } });
        }
        break;
      case 'hide':
        if (this.#toast !== null) {
          const id = this.#toast;
          this.#toast = null;
          toasts.dismiss(id);
        }
        break;
      case 'activate':
        post(this.registration?.waiting, { type: 'skip-waiting' });
        break;
      case 'update':
        void this.#update();
        break;
      case 'reload':
        this.#reload();
        break;
    }
  }

  async #update(): Promise<void> {
    try {
      await this.#options.flush();
    } catch (error) {
      // Autosave shows its own message; the update continues.
      console.warn(error);
    }
    const waiting = this.registration?.waiting;
    if (!waiting) {
      // Another window let the new worker take over already: a reload gets the new version.
      this.#dispatch({ type: 'timeout' });
      return;
    }
    post(waiting, { type: 'skip-waiting' });
    setTimeout(() => this.#dispatch({ type: 'timeout' }), TAKEOVER_TIMEOUT);
  }
}

function post(worker: ServiceWorker | null | undefined, message: WorkerMessage): void {
  worker?.postMessage(message);
}

/** The build version of a worker, or null if it does not answer in time. */
export function askVersion(worker: ServiceWorker, timeout: number): Promise<string | null> {
  return new Promise((resolve) => {
    const channel = new MessageChannel();
    const timer = setTimeout(() => {
      channel.port1.close();
      resolve(null);
    }, timeout);
    channel.port1.onmessage = (event: MessageEvent<VersionAnswer | null>) => {
      clearTimeout(timer);
      channel.port1.close();
      resolve(typeof event.data?.version === 'string' ? event.data.version : null);
    };
    const message: WorkerMessage = { type: 'version' };
    worker.postMessage(message, [channel.port2]);
  });
}
