// The Select's search field (ticket 45): over 12 items the open list has a search field at its top.
import { describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import Select from '../lib/components/Select.svelte';
import Harness from './Harness.svelte';

const names = ['Silk organza', 'Polyester chiffon', 'Cotton voile', 'Silk satin', 'Cotton poplin', 'Vải lanh', 'Linen', 'Denim', 'Canvas', 'Wool crepe', 'Wool suiting', 'Cotton jersey', 'Fleece'];
const items = names.map((label, i) => ({ value: `f${i}`, label, group: i < 4 ? 'Light wovens' : i < 9 ? 'Shirt and heavy wovens' : 'Wool and knits' }));
const options = () => screen.queryAllByRole('option', { hidden: true }).map((el) => el.textContent?.trim());

describe('Select search (ticket 45)', () => {
  it('has no search field with 12 items or fewer', async () => {
    const user = userEvent.setup();
    render(Harness, { props: { component: Select, props: { items: items.slice(0, 12), label: 'Fabric' } } });
    await user.click(screen.getByRole('combobox'));
    await waitFor(() => expect(options()).toHaveLength(12));
    expect(screen.queryByRole('searchbox', { hidden: true })).toBeNull();
  });

  it('over 12 items: the field takes the focus and keeps the items that have the text', async () => {
    const user = userEvent.setup();
    const onchange = vi.fn();
    render(Harness, { props: { component: Select, props: { items, label: 'Fabric', onchange } } });
    await user.click(screen.getByRole('combobox'));
    // jsdom takes the list for hidden until Bits UI places it: find the field by its role.
    const field = await screen.findByRole('searchbox', { hidden: true });
    expect(field.getAttribute('aria-label')).toBe('Search');
    await waitFor(() => expect(document.activeElement).toBe(field));
    expect(options()).toHaveLength(13);
    // Letter case and Vietnamese marks do not count; the group heading counts too.
    await user.keyboard('VAI');
    await waitFor(() => expect(options()).toEqual(['Vải lanh']));
    await user.clear(field);
    await user.keyboard('cotton');
    await waitFor(() => expect(options()).toEqual(['Cotton voile', 'Cotton poplin', 'Cotton jersey']));
    await user.clear(field);
    await user.keyboard('wool and');
    await waitFor(() => expect(options()).toEqual(['Wool crepe', 'Wool suiting', 'Cotton jersey', 'Fleece']));
    // The first item left has the highlight: the arrows move from it and Enter chooses.
    await user.keyboard('{ArrowDown}{Enter}');
    expect(onchange).toHaveBeenCalledWith('f10');
    await waitFor(() => expect(options()).toHaveLength(0));
    expect(screen.getByRole('combobox').textContent).toMatch(/Wool suiting/);
  });

  it('says so when no item has the text, and opens again with all items', async () => {
    const user = userEvent.setup();
    render(Harness, { props: { component: Select, props: { items, label: 'Fabric' } } });
    await user.click(screen.getByRole('combobox'));
    await screen.findByRole('searchbox', { hidden: true });
    await user.keyboard('xyz');
    await waitFor(() => expect(options()).toEqual([]));
    expect(screen.getByRole('status', { hidden: true }).textContent).toBe('No option has "xyz".');
    await user.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('searchbox', { hidden: true })).toBeNull());
    await user.click(screen.getByRole('combobox'));
    await waitFor(() => expect(options()).toHaveLength(13));
  });
});
