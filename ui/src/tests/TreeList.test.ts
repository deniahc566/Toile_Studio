import { describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import TreeList from '../lib/components/TreeList.svelte';
import TreeMenuHarness from './TreeMenuHarness.svelte';

const items = [
  { id: 'front', label: 'Front', children: [{ id: 'fl', label: 'Front left' }, { id: 'fr', label: 'Front right' }] },
  { id: 'back', label: 'Back' },
  { id: 'sleeve', label: 'Sleeve' },
];

const selectedNames = () =>
  screen
    .getAllByRole('treeitem')
    .filter((el) => el.getAttribute('aria-selected') === 'true')
    .map((el) => el.textContent?.trim());

describe('TreeList', () => {
  it('renders the open rows with tree semantics', () => {
    render(TreeList, { props: { items, label: 'Pieces', expanded: ['front'] } });
    const rows = screen.getAllByRole('treeitem');
    expect(rows.map((r) => r.textContent?.trim())).toEqual(['Front', 'Front left', 'Front right', 'Back', 'Sleeve']);
    expect(rows[0].getAttribute('aria-expanded')).toBe('true');
    expect(rows[1].getAttribute('aria-level')).toBe('2');
    expect(rows[1].getAttribute('aria-posinset')).toBe('1');
    expect(rows[1].getAttribute('aria-setsize')).toBe('2');
    expect(rows.filter((r) => r.tabIndex === 0)).toHaveLength(1);
  });

  it('moves and selects with the arrow keys, opens and closes with Right and Left', async () => {
    const user = userEvent.setup();
    render(TreeList, { props: { items, label: 'Pieces' } });
    await user.click(screen.getByRole('treeitem', { name: 'Front' }));
    expect(selectedNames()).toEqual(['Front']);
    await user.keyboard('{ArrowRight}');
    expect(screen.getAllByRole('treeitem')).toHaveLength(5);
    await user.keyboard('{ArrowRight}');
    expect(selectedNames()).toEqual(['Front left']);
    await user.keyboard('{ArrowLeft}');
    expect(selectedNames()).toEqual(['Front']);
    await user.keyboard('{ArrowLeft}');
    expect(screen.getAllByRole('treeitem')).toHaveLength(3);
    await user.keyboard('{End}');
    expect(selectedNames()).toEqual(['Sleeve']);
    expect(document.activeElement?.textContent?.trim()).toBe('Sleeve');
  });

  it('extends the selection with Shift and toggles with Ctrl', async () => {
    const user = userEvent.setup();
    render(TreeList, { props: { items, label: 'Pieces' } });
    await user.click(screen.getByRole('treeitem', { name: 'Front' }));
    await user.keyboard('{Shift>}{ArrowDown}{ArrowDown}{/Shift}');
    expect(selectedNames()).toEqual(['Front', 'Back', 'Sleeve']);
    await user.keyboard('{Control>}');
    await user.click(screen.getByRole('treeitem', { name: 'Back' }));
    await user.keyboard('{/Control}');
    expect(selectedNames()).toEqual(['Front', 'Sleeve']);
  });
});

describe('TreeList swatch and context menu', () => {
  const contextmenu = (el: Element) =>
    el.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 10, clientY: 10, button: 2 }));

  it('names the fabric in the row name and hides the chip from assistive tech', () => {
    render(TreeMenuHarness);
    expect(screen.getByRole('treeitem', { name: 'Front, Denim' })).toBeTruthy();
    expect(screen.getByRole('treeitem', { name: 'Sleeve' })).toBeTruthy();
    const chip = screen.getByRole('treeitem', { name: 'Front, Denim' }).querySelector('.tl-tree__swatch') as HTMLElement;
    expect(chip.getAttribute('aria-hidden')).toBe('true');
  });

  it('right click on an unselected row selects it; the submenu opens with the Right arrow and acts on the selection', async () => {
    const user = userEvent.setup();
    const picked = vi.fn();
    render(TreeMenuHarness, { props: { picked } });
    await user.click(screen.getByRole('treeitem', { name: 'Front, Denim' }));
    await user.keyboard('{Control>}');
    await user.click(screen.getByRole('treeitem', { name: 'Back, Cotton poplin' }));
    await user.keyboard('{/Control}');
    contextmenu(screen.getByRole('treeitem', { name: 'Back, Cotton poplin' }));
    const trigger = await screen.findByRole('menuitem', { name: 'Fabric' });
    expect(trigger.getAttribute('aria-haspopup')).toBe('menu');
    // Bits UI moves the focus into the menu a moment after it opens.
    await waitFor(() => expect(document.activeElement?.closest('[role="menu"]')).toBeTruthy());
    await user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(trigger);
    await user.keyboard('{ArrowRight}');
    // jsdom takes the submenu for hidden until Bits UI places it: find its items by text.
    const item = (text: string) =>
      screen.getAllByRole('menuitem', { hidden: true }).find((el) => el.textContent?.trim() === text) as HTMLElement;
    await waitFor(() => expect(item('Denim')).toBeTruthy());
    const denim = item('Denim');
    await user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(item('Linen'));
    await user.keyboard('{ArrowUp}{Enter}');
    expect(denim).toBeTruthy();
    expect(picked).toHaveBeenCalledWith(['a', 'b'], 'Denim');
  });

  it('a right click on a row outside the selection selects that row only', async () => {
    const user = userEvent.setup();
    const picked = vi.fn();
    render(TreeMenuHarness, { props: { picked } });
    await user.click(screen.getByRole('treeitem', { name: 'Front, Denim' }));
    contextmenu(screen.getByRole('treeitem', { name: 'Sleeve' }));
    await screen.findByRole('menuitem', { name: 'Fabric' });
    expect(screen.getByRole('treeitem', { name: 'Sleeve' }).getAttribute('aria-selected')).toBe('true');
    expect(screen.getByRole('treeitem', { name: 'Front, Denim' }).getAttribute('aria-selected')).toBe('false');
  });
});
