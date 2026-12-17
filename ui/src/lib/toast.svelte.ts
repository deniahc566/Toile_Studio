/**
 * Messages that come and go at the top centre of the window (ticket 62). Show them with `toast()`; render them
 * once with <Toaster /> (ToileProvider does this). Danger messages stay until the person closes them.
 */

export type ToastTone = 'info' | 'success' | 'warning' | 'danger';

export interface ToastAction {
  label: string;
  run: () => void;
}

export interface ToastOptions {
  tone?: ToastTone;
  action?: ToastAction;
  /** Milliseconds before the message goes. 0 keeps it. Default: 5000, or 0 for danger. */
  duration?: number;
}

export interface ToastItem {
  id: number;
  text: string;
  tone: ToastTone;
  action?: ToastAction;
  duration: number;
}

interface Timer {
  handle: ReturnType<typeof setTimeout> | undefined;
  remaining: number;
  startedAt: number;
}

export const MAX_TOASTS = 3;

export class ToastQueue {
  items = $state<ToastItem[]>([]);
  #next = 1;
  #timers = new Map<number, Timer>();

  show(text: string, options: ToastOptions = {}): number {
    const tone = options.tone ?? 'info';
    const duration = options.duration ?? (tone === 'danger' ? 0 : 5000);
    const item: ToastItem = { id: this.#next++, text, tone, action: options.action, duration };
    this.items = [...this.items, item];
    while (this.items.length > MAX_TOASTS) {
      const oldest = this.items.find((t) => t.tone !== 'danger') ?? this.items[0];
      this.dismiss(oldest.id);
    }
    if (duration > 0) {
      this.#timers.set(item.id, { handle: undefined, remaining: duration, startedAt: 0 });
      this.resume(item.id);
    }
    return item.id;
  }

  dismiss(id: number): void {
    const timer = this.#timers.get(id);
    if (timer?.handle) clearTimeout(timer.handle);
    this.#timers.delete(id);
    this.items = this.items.filter((t) => t.id !== id);
  }

  clear(): void {
    for (const id of [...this.#timers.keys()]) this.dismiss(id);
    this.items = [];
  }

  /** Stops the countdown while the pointer or focus is on the message. */
  pause(id: number): void {
    const timer = this.#timers.get(id);
    if (!timer?.handle) return;
    clearTimeout(timer.handle);
    timer.handle = undefined;
    timer.remaining -= Date.now() - timer.startedAt;
  }

  resume(id: number): void {
    const timer = this.#timers.get(id);
    if (!timer || timer.handle) return;
    timer.startedAt = Date.now();
    timer.handle = setTimeout(() => this.dismiss(id), Math.max(0, timer.remaining));
  }
}

export const toasts = new ToastQueue();

/** Shows a message. Write it in STE: "Toile saved the pattern as tee-v3.dxf." */
export function toast(text: string, options?: ToastOptions): number {
  return toasts.show(text, options);
}
