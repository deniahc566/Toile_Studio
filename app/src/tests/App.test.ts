import { afterEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { toasts } from '@toile/ui';
import App from '../App.svelte';
import { EngineStore, type EngineCore } from '../engine.svelte.js';
import { GpuStore } from '../gpu.svelte.js';
import { openWasmGpu } from '../wasm-gpu.js';
import { openNodeEngine } from './wasm-node.js';

/** The app as main.ts starts it. jsdom has no WebGPU, so the 2D pane shows its message. */
async function renderApp(open: () => Promise<EngineCore> = async () => openNodeEngine()) {
  const engine = new EngineStore();
  const gpu = new GpuStore();
  render(App, { props: { engine, gpu } });
  await engine.load(open);
  await gpu.load(openWasmGpu);
  return engine;
}

const statusBar = () => screen.getByRole('contentinfo');

/** The open menu. jsdom cannot place floating content, so Testing Library sees it as hidden. */
async function openMenu() {
  return within(await screen.findByRole('menu', { hidden: true }));
}

afterEach(() => toasts.clear());

describe('App', () => {
  it('shows the Toile window with its landmarks', async () => {
    await renderApp();
    expect(screen.getByRole('heading', { level: 1, name: 'Toile' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'File' })).toBeTruthy();
    expect(screen.getByRole('navigation', { name: 'Tools' })).toBeTruthy();
    expect(screen.getByRole('toolbar', { name: '2D tools' })).toBeTruthy();
    expect(screen.getByRole('main')).toBeTruthy();
    expect(screen.getByRole('region', { name: '2D pattern' })).toBeTruthy();
    expect(screen.getByRole('region', { name: '3D view' })).toBeTruthy();
    expect(screen.getByRole('complementary', { name: 'Properties' })).toBeTruthy();
    expect(statusBar().textContent).toContain('No project');
  });

  it('starts a new project from the 2D pane', async () => {
    const user = userEvent.setup();
    const engine = await renderApp();
    await user.click(await screen.findByRole('button', { name: 'New project' }));
    expect(statusBar().textContent).toContain('0 pieces');
    expect(screen.getByText('The project has no pieces.')).toBeTruthy();
    expect(engine.snapshot).toEqual({ revision: 1, project: { name: 'Untitled', pieceCount: 0 } });
  });

  it('starts a new project from File > New project', async () => {
    const user = userEvent.setup();
    await renderApp();
    await user.click(screen.getByRole('button', { name: 'File' }));
    const item = (await openMenu()).getByText('New project').closest('[role="menuitem"]') as HTMLElement;
    expect(within(item).getByText('Ctrl+N')).toBeTruthy();
    await user.click(item);
    expect(statusBar().textContent).toContain('0 pieces');
  });

  it('starts a new project with Ctrl+N, but not from an open menu', async () => {
    const user = userEvent.setup();
    const engine = await renderApp();
    await user.keyboard('{Control>}n{/Control}');
    expect(engine.snapshot?.revision).toBe(1);
    expect(statusBar().textContent).toContain('0 pieces');

    await user.click(screen.getByRole('button', { name: 'File' }));
    await openMenu();
    await waitFor(() => expect(document.activeElement?.getAttribute('role')).toBe('menu'));
    await user.keyboard('{Control>}n{/Control}');
    expect(engine.snapshot?.revision).toBe(1);
  });

  it('shows a message in the 2D pane without WebGPU; the rest works', async () => {
    const user = userEvent.setup();
    await renderApp();
    const pane = within(screen.getByRole('region', { name: '2D pattern' }));
    expect(pane.getByText('The 2D pattern cannot show.')).toBeTruthy();
    expect(pane.getByText(/This browser does not have WebGPU/)).toBeTruthy();
    expect(pane.queryByRole('button', { name: 'Zoom to fit' })).toBeNull();
    expect(document.querySelector('canvas')).toBeNull();
    await user.click(await screen.findByRole('button', { name: 'New project' }));
    expect(statusBar().textContent).toContain('0 pieces');
    // No zoom in the status bar, and the zoom commands are off.
    expect(statusBar().textContent).not.toContain('Zoom');
    await user.click(screen.getByRole('button', { name: 'View' }));
    const fit = (await openMenu()).getByText('Zoom to fit').closest('[role="menuitem"]') as HTMLElement;
    expect(fit.getAttribute('aria-disabled')).toBe('true');
  });

  it('shows an error when the engine does not start', async () => {
    const spy = vi.spyOn(console, 'error').mockImplementation(() => {});
    await renderApp(() => Promise.reject(new Error('no wasm')));
    expect(statusBar().textContent).toContain('Engine stopped');
    expect(screen.getByText('The engine stopped. Reload the page.')).toBeTruthy();
    expect(toasts.items.map((t) => [t.tone, t.text])).toEqual([['danger', 'The engine did not start. Reload the page.']]);
    expect(spy).toHaveBeenCalled();
    spy.mockRestore();
  });
});
