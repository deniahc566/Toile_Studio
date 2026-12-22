import { describe, expect, it } from 'vitest';
import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import ContextToolbar from '../studio/ContextToolbar.svelte';
import type { ToolbarSubject } from '../studio/toolbar.js';

describe('the design toolbar (v2 ticket 05)', () => {
  it('an option marked more is in the More menu, with its label and its control; the row keeps the others', async () => {
    const sent: number[] = [];
    const subject: ToolbarSubject = {
      kind: 'design',
      title: 'Design',
      options: [
        { kind: 'choice', id: 'size', label: 'Size', value: 'M', items: [{ value: 'S', label: 'S' }, { value: 'M', label: 'M' }], onchange: () => {} },
        { kind: 'number', id: 'detail:a:neckDepth', label: 'Neck depth', value: 3.5, unit: 'cm', min: 1.5, max: 7, step: 0.5, precision: 1, more: true, onchange: (v) => sent.push(v) },
      ],
    };
    const user = userEvent.setup();
    const { container } = render(ContextToolbar, { props: { subject } });
    expect([...container.querySelectorAll('.option')].map((o) => (o as HTMLElement).dataset.option)).toEqual(['size']);
    expect(screen.queryByRole('spinbutton', { name: 'Neck depth' })).toBeNull();
    await user.click(screen.getByRole('button', { name: 'More' }));
    // jsdom has no layout, so the popover is never placed and stays `visibility: hidden`.
    const field = await waitFor(() => {
      const input = document.querySelector<HTMLInputElement>('[role="dialog"] [data-option="detail:a:neckDepth"] input[aria-label="Neck depth"]');
      if (!input) throw new Error('the More menu has no Neck depth field');
      return input;
    });
    await user.clear(field);
    await user.type(field, '5{Enter}');
    expect(sent).toEqual([5]);
  });
});
