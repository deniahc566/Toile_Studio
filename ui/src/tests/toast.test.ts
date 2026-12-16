import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { MAX_TOASTS, ToastQueue } from '../lib/toast.svelte.js';

describe('ToastQueue', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('removes a message after its duration', () => {
    const q = new ToastQueue();
    q.show('Toile saved the pattern.', { tone: 'success' });
    expect(q.items).toHaveLength(1);
    vi.advanceTimersByTime(4999);
    expect(q.items).toHaveLength(1);
    vi.advanceTimersByTime(1);
    expect(q.items).toHaveLength(0);
  });

  it('keeps danger messages until they are closed', () => {
    const q = new ToastQueue();
    const id = q.show('Seam S2 is open.', { tone: 'danger' });
    vi.advanceTimersByTime(60_000);
    expect(q.items).toHaveLength(1);
    q.dismiss(id);
    expect(q.items).toHaveLength(0);
  });

  it('pauses the countdown and resumes with the time that is left', () => {
    const q = new ToastQueue();
    const id = q.show('Toile saved the pattern.');
    vi.advanceTimersByTime(3000);
    q.pause(id);
    vi.advanceTimersByTime(10_000);
    expect(q.items).toHaveLength(1);
    q.resume(id);
    vi.advanceTimersByTime(1999);
    expect(q.items).toHaveLength(1);
    vi.advanceTimersByTime(1);
    expect(q.items).toHaveLength(0);
  });

  it(`shows ${MAX_TOASTS} messages at most and drops the oldest non-danger one`, () => {
    const q = new ToastQueue();
    q.show('Error A', { tone: 'danger' });
    q.show('Info B');
    q.show('Info C');
    q.show('Info D');
    expect(q.items.map((t) => t.text)).toEqual(['Error A', 'Info C', 'Info D']);
  });
});
