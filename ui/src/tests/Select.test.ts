// The Select's search field (ticket 45): over 12 items the open list has a search field at its top
// (Bits UI's Popover and Command behind the closed field).
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import Select from '../lib/components/Select.svelte';
import Harness from './Harness.svelte';

const names = ['Silk organza', 'Polyester chiffon', 'Cotton voile', 'Silk satin', 'Cotton poplin', 'Vải lanh', 'Linen', 'Denim', 'Canvas', 'Wool crepe', 'Wool suiting', 'Cotton jersey', 'Fleece'];
const items = names.map((label, i) => ({ value: `f${i}`, label, group: i < 4 ? 'Light wovens' : i < 9 ? 'Shirt and heavy wovens' : 'Wool and knits' }));
/** jsdom takes the open list for hidden until Bits UI places it: find by role with hidden. */
const options = () => screen.queryAllByRole('option', { hidden: true }).map((el) => el.textContent?.trim());
const field = () => screen.queryAllByRole('combobox', { hidden: true }).find((el) => el.tagName === 'INPUT') as HTMLInputElement | undefined;
const trigger = () => screen.getAllByRole('combobox').find((el) => el.tagName === 'BUTTON') as HTMLElement;

describe('Select search (ticket 45)', () => {
  it('has no search field with 12 items or fewer', async () => {
    const user = userEvent.setup();
    render(Harness, { props: { component: Select, props: { items: items.slice(0, 12), label: 'Fabric' } } });
    await user.click(screen.getByRole('combobox'));
    await waitFor(() => expect(options()).toHaveLength(12));
    expect(field()).toBeUndefined();
  });

  it('over 12 items: the field takes the focus and keeps the items that have every word', async () => {
    const user = userEvent.setup();
    const onchange = vi.fn();
    render(Harness, { props: { component: Select, props: { items, label: 'Fabric', onchange } } });
    await user.click(trigger());
    await waitFor(() => expect(document.activeElement).toBe(field()));
    expect(field()!.getAttribute('aria-label')).toBe('Search');
    expect(options()).toHaveLength(13);
    // Letter case and Vietnamese marks do not count; the group heading counts too.
    await user.keyboard('VAI');
    await waitFor(() => expect(options()).toEqual(['Vải lanh']));
    await user.clear(field()!);
    await user.keyboard('cotton');
    await waitFor(() => expect(options()).toEqual(['Cotton voile', 'Cotton poplin', 'Cotton jersey']));
    await user.clear(field()!);
    await user.keyboard('wool and');
    await waitFor(() => expect(options()).toEqual(['Wool crepe', 'Wool suiting', 'Cotton jersey', 'Fleece']));
    // The first item left has the highlight: the arrows move from it and Enter chooses.
    await waitFor(() => expect(field()!.getAttribute('aria-activedescendant')).toBeTruthy());
    await user.keyboard('{ArrowDown}{Enter}');
    expect(onchange).toHaveBeenCalledWith('f10');
    await waitFor(() => expect(field()).toBeUndefined());
    expect(trigger().textContent).toMatch(/Wool suiting/);
  });

  it('says so when no item has the text, and opens again with all items', async () => {
    const user = userEvent.setup();
    render(Harness, { props: { component: Select, props: { items, label: 'Fabric' } } });
    await user.click(trigger());
    await waitFor(() => expect(document.activeElement).toBe(field()));
    await user.keyboard('xyz');
    await waitFor(() => expect(options()).toEqual([]));
    expect(document.querySelector('.tl-select__empty')?.textContent).toBe('No option has "xyz".');
    await user.keyboard('{Escape}');
    await waitFor(() => expect(field()).toBeUndefined());
    await user.click(trigger());
    await waitFor(() => expect(options()).toHaveLength(13));
  });

  it('a touch opens the list without the focus in the field (no screen keyboard)', async () => {
    render(Harness, { props: { component: Select, props: { items, label: 'Fabric' } } });
    const button = trigger();
    await fireEvent.pointerDown(button, { pointerType: 'touch' });
    await fireEvent.click(button);
    await waitFor(() => expect(options()).toHaveLength(13));
    expect(document.activeElement).not.toBe(field());
  });
});
