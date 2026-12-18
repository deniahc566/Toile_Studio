import { describe, expect, it, vi } from 'vitest';
import { createRawSnippet } from 'svelte';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import Harness from './Harness.svelte';
import Button from '../lib/components/Button.svelte';
import IconButton from '../lib/components/IconButton.svelte';
import Scan from '@lucide/svelte/icons/scan';

const text = (label: string) => createRawSnippet(() => ({ render: () => `<span>${label}</span>` }));

describe('Button', () => {
  it('with a tooltip it is the tooltip trigger, and its click still runs once; dense is a class', async () => {
    const user = userEvent.setup();
    const onclick = vi.fn();
    render(Harness, {
      props: { component: Button, props: { tooltip: 'Cancel', shortcut: 'Esc', size: 'dense', variant: 'ghost', onclick, children: text('Cancel') } },
    });
    const button = screen.getByRole('button', { name: 'Cancel' });
    expect(button.getAttribute('data-state'), 'a tooltip trigger').toBe('closed');
    expect([...button.classList]).toEqual(['tl-btn', 'tl-btn--ghost', 'tl-btn--dense']);
    await user.click(button);
    expect(onclick).toHaveBeenCalledTimes(1);
  });

  it('without a tooltip it is a plain button', () => {
    render(Harness, { props: { component: Button, props: { children: text('Export') } } });
    const button = screen.getByRole('button', { name: 'Export' });
    expect(button.hasAttribute('data-state')).toBe(false);
    expect([...button.classList]).toEqual(['tl-btn']);
  });
});

describe('IconButton (ticket 62)', () => {
  it('a caption is a word under the icon at touch density, hidden from screen readers (the label has it)', () => {
    render(Harness, { props: { component: IconButton, props: { icon: Scan, label: 'Zoom to fit', caption: 'Fit' } } });
    const button = screen.getByRole('button', { name: 'Zoom to fit' });
    expect(button.classList.contains('tl-btn--captioned')).toBe(true);
    const caption = button.querySelector('.tl-btn__caption')!;
    expect([caption.textContent, caption.getAttribute('aria-hidden')]).toEqual(['Fit', 'true']);
  });

  it('a long press with a finger shows the tooltip and does not press the button; a tap presses it', async () => {
    vi.useFakeTimers();
    try {
      const onclick = vi.fn();
      render(Harness, { props: { component: IconButton, props: { icon: Scan, label: 'Zoom to fit', shortcut: '⇧1', onclick } } });
      const button = screen.getByRole('button', { name: 'Zoom to fit' });
      const press = (type: string) => button.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerType: 'touch', isPrimary: true, pointerId: 3 }));
      press('pointerdown');
      await vi.advanceTimersByTimeAsync(600);
      expect(button.getAttribute('data-state'), 'the tooltip is open').not.toBe('closed');
      press('pointerup');
      button.click();
      expect(onclick, 'the long press did not press it').not.toHaveBeenCalled();
      // A tap (no long press) presses it.
      press('pointerdown');
      await vi.advanceTimersByTimeAsync(100);
      press('pointerup');
      button.click();
      expect(onclick).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });
});
