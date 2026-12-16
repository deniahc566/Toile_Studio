import { describe, expect, it } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import TreeList from '../lib/components/TreeList.svelte';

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
