import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import Harness from './Harness.svelte';
import ToolRail from '../lib/components/ToolRail.svelte';
import SegmentedControl from '../lib/components/SegmentedControl.svelte';
import { DartIcon, NotchIcon, SelectIcon } from '../lib/icons/index.js';

describe('ToolRail', () => {
  const tools = [
    { id: 'select', label: 'Select', icon: SelectIcon, shortcut: 'V' },
    'separator' as const,
    { id: 'dart', label: 'Add dart', icon: DartIcon, shortcut: 'D' },
    { id: 'notch', label: 'Add notch', icon: NotchIcon, shortcut: 'N' },
  ];

  it('selects a tool with its shortcut key, but not while typing', async () => {
    const user = userEvent.setup();
    const onchange = vi.fn();
    render(Harness, { props: { component: ToolRail, props: { tools, value: 'select', label: '2D tools', onchange } } });
    await user.keyboard('d');
    expect(onchange).toHaveBeenLastCalledWith('dart');
    expect(screen.getByRole('radio', { name: 'Add dart' }).getAttribute('aria-checked')).toBe('true');
    await user.click(screen.getByRole('textbox', { name: 'Text' }));
    await user.keyboard('n');
    expect(onchange).toHaveBeenCalledTimes(1);
  });

  it('does not clear the tool when the active tool is clicked again', async () => {
    const user = userEvent.setup();
    const onchange = vi.fn();
    render(Harness, { props: { component: ToolRail, props: { tools, value: 'select', label: '2D tools', onchange } } });
    await user.click(screen.getByRole('radio', { name: 'Select' }));
    expect(onchange).not.toHaveBeenCalled();
    expect(screen.getByRole('radio', { name: 'Select' }).getAttribute('aria-checked')).toBe('true');
  });
});

describe('SegmentedControl', () => {
  it('always keeps one choice', async () => {
    const user = userEvent.setup();
    const onchange = vi.fn();
    render(SegmentedControl, {
      props: { label: 'View', value: '2d', onchange, items: [{ value: '2d', label: '2D' }, { value: '3d', label: '3D' }] },
    });
    await user.click(screen.getByRole('radio', { name: '2D' }));
    expect(onchange).not.toHaveBeenCalled();
    expect(screen.getByRole('radio', { name: '2D' }).getAttribute('aria-checked')).toBe('true');
    await user.click(screen.getByRole('radio', { name: '3D' }));
    expect(onchange).toHaveBeenCalledWith('3d');
  });
});

describe('ToolRail as a library (v2, ticket 03)', () => {
  const tabs = [
    { id: 'templates', label: 'Templates', icon: SelectIcon },
    { id: 'details', label: 'Details', icon: DartIcon },
  ];

  it('with toggle, a click on the active item clears the choice, and a click on another item chooses it', async () => {
    const user = userEvent.setup();
    const onchange = vi.fn();
    render(Harness, { props: { component: ToolRail, props: { tools: tabs, value: 'templates', label: 'Library', toggle: true, onchange } } });
    await user.click(screen.getByRole('radio', { name: 'Templates' }));
    expect(onchange).toHaveBeenLastCalledWith('');
    expect(screen.getByRole('radio', { name: 'Templates' }).getAttribute('aria-checked')).toBe('false');
    await user.click(screen.getByRole('radio', { name: 'Details' }));
    expect(onchange).toHaveBeenLastCalledWith('details');
    expect(screen.getByRole('radio', { name: 'Details' }).getAttribute('aria-checked')).toBe('true');
  });

  it('with labels="always", the bar has the labelled class (labels at both densities)', () => {
    render(Harness, { props: { component: ToolRail, props: { tools: tabs, value: '', label: 'Library', labels: 'always' } } });
    expect(screen.getByRole('toolbar', { name: 'Library' }).classList.contains('tl-rail--labelled')).toBe(true);
    expect(screen.getByRole('radio', { name: 'Templates' }).getAttribute('aria-checked')).toBe('false');
  });
});
