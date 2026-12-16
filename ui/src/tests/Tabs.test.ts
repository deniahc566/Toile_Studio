import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import TabsHarness from './TabsHarness.svelte';

describe('Tabs', () => {
  it('shows one panel at a time', async () => {
    const user = userEvent.setup();
    render(TabsHarness);
    expect(screen.getByRole('tablist', { name: 'Views' })).toBeTruthy();
    expect(screen.getByRole('tabpanel').contains(screen.getByRole('textbox', { name: 'Field 2d' }))).toBe(true);
    expect(screen.queryByRole('textbox', { name: 'Field 3d' })).toBeNull();
    await user.click(screen.getByRole('tab', { name: '3D' }));
    expect(screen.getByRole('textbox', { name: 'Field 3d' })).toBeTruthy();
    expect(screen.queryByRole('textbox', { name: 'Field 2d' })).toBeNull();
  });

  it('shows every panel and no tab list with showAll, and keeps the panels mounted', async () => {
    const user = userEvent.setup();
    const { rerender } = render(TabsHarness, { props: { showAll: false } });
    await user.type(screen.getByRole('textbox', { name: 'Field 2d' }), 'kept');
    const field = screen.getByRole('textbox', { name: 'Field 2d' });

    await rerender({ showAll: true });
    expect(screen.queryByRole('tablist')).toBeNull();
    expect(screen.queryByRole('tabpanel')).toBeNull();
    expect(screen.getByRole('textbox', { name: 'Field 3d' })).toBeTruthy();
    expect(screen.getByRole('textbox', { name: 'Field 2d' })).toBe(field);
    for (const panel of document.querySelectorAll('.tl-tabpanel')) {
      expect(panel.hasAttribute('hidden')).toBe(false);
      expect(panel.hasAttribute('tabindex')).toBe(false);
    }

    await rerender({ showAll: false });
    expect(screen.getByRole('tab', { name: '2D' }).getAttribute('aria-selected')).toBe('true');
    expect(screen.getByRole('textbox', { name: 'Field 2d' })).toBe(field);
    expect((field as HTMLInputElement).value).toBe('kept');
    expect(screen.queryByRole('textbox', { name: 'Field 3d' })).toBeNull();
  });
});
