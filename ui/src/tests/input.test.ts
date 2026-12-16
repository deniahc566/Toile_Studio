import { afterEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import ContextMenuHarness from './ContextMenuHarness.svelte';
import Harness from './Harness.svelte';
import Button from '../lib/components/Button.svelte';
import { longPress } from '../lib/long-press.js';

const press = (type: string, init: PointerEventInit) =>
  new PointerEvent(type, { bubbles: true, cancelable: true, pointerId: 1, pointerType: 'touch', isPrimary: true, ...init });

describe('ToileProvider density', () => {
  const original = window.matchMedia;
  afterEach(() => {
    window.matchMedia = original;
  });

  it('auto: touch density when any pointer is coarse (iPad, also with a trackpad), else compact', () => {
    for (const [coarse, density] of [
      ['(any-pointer: coarse)', 'touch'],
      ['none', 'compact'],
    ]) {
      window.matchMedia = (query: string) => ({ ...original(query), matches: query === coarse });
      const { unmount } = render(Harness, { props: { component: Button, props: { children: undefined } } });
      expect(document.documentElement.dataset.density).toBe(density);
      unmount();
    }
  });
});

describe('longPress attachment', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  function attach() {
    vi.useFakeTimers();
    const node = document.createElement('div');
    document.body.append(node);
    const menus: { x: number; y: number }[] = [];
    node.addEventListener('contextmenu', (e) => menus.push({ x: e.clientX, y: e.clientY }));
    const stop = longPress(500, 8)(node) as () => void;
    return { node, menus, stop };
  }

  it('a finger or pen that stays 500 ms sends contextmenu at the press point; the mouse does not', () => {
    const { node, menus, stop } = attach();
    node.dispatchEvent(press('pointerdown', { clientX: 10, clientY: 20 }));
    node.dispatchEvent(press('pointermove', { clientX: 15, clientY: 20 }));
    vi.advanceTimersByTime(499);
    expect(menus).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(menus).toEqual([{ x: 10, y: 20 }]);
    node.dispatchEvent(press('pointerdown', { pointerType: 'mouse', clientX: 0, clientY: 0 }));
    vi.advanceTimersByTime(1000);
    expect(menus).toHaveLength(1);
    stop();
  });

  it('a move beyond the tolerance, an up, or a second finger (pinch) cancels it', () => {
    const { node, menus, stop } = attach();
    node.dispatchEvent(press('pointerdown', { clientX: 10, clientY: 20 }));
    node.dispatchEvent(press('pointermove', { clientX: 19, clientY: 20 }));
    vi.advanceTimersByTime(600);
    node.dispatchEvent(press('pointerdown', { clientX: 10, clientY: 20 }));
    node.dispatchEvent(press('pointerup', { clientX: 10, clientY: 20 }));
    vi.advanceTimersByTime(600);
    node.dispatchEvent(press('pointerdown', { clientX: 10, clientY: 20 }));
    node.dispatchEvent(press('pointerdown', { pointerId: 2, isPrimary: false, clientX: 90, clientY: 20 }));
    vi.advanceTimersByTime(600);
    expect(menus).toEqual([]);
    stop();
  });
});

describe('ContextMenu long press', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('opens once for a finger press (500 ms; the Bits UI 700 ms press is off)', async () => {
    vi.useFakeTimers();
    const opened = vi.fn();
    render(ContextMenuHarness, { props: { opened } });
    const area = screen.getByTestId('area');
    area.dispatchEvent(press('pointerdown', { clientX: 10, clientY: 10 }));
    await vi.advanceTimersByTimeAsync(500);
    expect(opened).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(500);
    expect(opened).toHaveBeenCalledTimes(1);
  });

  it('longPress={false}: a press does not open it, a contextmenu event (the canvas sends it) does', async () => {
    vi.useFakeTimers();
    const opened = vi.fn();
    render(ContextMenuHarness, { props: { opened, longPress: false } });
    const area = screen.getByTestId('area');
    area.dispatchEvent(press('pointerdown', { clientX: 10, clientY: 10 }));
    await vi.advanceTimersByTimeAsync(1000);
    expect(opened).not.toHaveBeenCalled();
    area.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 10, clientY: 10, button: 2 }));
    await vi.advanceTimersByTimeAsync(10);
    expect(opened).toHaveBeenCalledTimes(1);
  });
});
