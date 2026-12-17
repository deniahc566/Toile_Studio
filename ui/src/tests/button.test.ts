import { describe, expect, it, vi } from 'vitest';
import { createRawSnippet } from 'svelte';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import Harness from './Harness.svelte';
import Button from '../lib/components/Button.svelte';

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
