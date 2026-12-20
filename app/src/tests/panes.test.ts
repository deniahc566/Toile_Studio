// The 2D and 3D panes in the app: the split, the tabs, the 3D pane without WebGPU, and the camera
// commands. jsdom has no WebGPU; the browser test (scripts/browser-test.mjs) draws.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { toasts } from '@toile/ui';
import App from '../App.svelte';
import { EngineStore } from '../engine.svelte.js';
import type { Gpu } from '../generated/toile_web.js';
import { GpuStore } from '../gpu.svelte.js';
import { openWasmGpu } from '../wasm-gpu.js';
import { openNodeEngine } from './wasm-node.js';
import { Route } from '../route.svelte.js';

/** The advanced editor (the MVP's window, v2 ticket 03): these tests are about it. */
function advanced(): Route {
  const route = new Route(null);
  route.go('advanced');
  return route;
}

async function renderApp(open: () => Promise<Gpu> = openWasmGpu) {
  const engine = new EngineStore();
  const gpu = new GpuStore();
  render(App, { props: { engine, gpu, route: advanced() } });
  await engine.load(async () => openNodeEngine());
  await gpu.load(open);
}

/** Makes `(orientation: portrait), …` match, as on an iPad held upright. */
function portrait() {
  const original = window.matchMedia;
  vi.spyOn(window, 'matchMedia').mockImplementation((query: string) => {
    const list = original(query);
    return Object.assign(Object.create(list), { matches: query.includes('portrait'), media: query });
  });
}

afterEach(() => {
  vi.restoreAllMocks();
  toasts.clear();
});

describe('panes', () => {
  it('shows the 2D and 3D panes side by side with a separator in a wide window', async () => {
    const user = userEvent.setup();
    await renderApp();
    expect(screen.getByRole('region', { name: '2D pattern' })).toBeTruthy();
    expect(screen.getByRole('region', { name: '3D view' })).toBeTruthy();
    expect(screen.queryByRole('tablist')).toBeNull();
    const separator = screen.getByRole('separator', { name: 'Pane split' });
    expect(separator.getAttribute('aria-valuenow')).toBe('50');
    expect(separator.getAttribute('aria-orientation')).toBe('vertical');
    const controlled = document.getElementById(separator.getAttribute('aria-controls')!);
    expect(controlled?.contains(screen.getByRole('region', { name: '2D pattern' }))).toBe(true);
    // jsdom has no layout (width 0): the split cannot move, but the keys are handled.
    separator.focus();
    await user.keyboard('{ArrowRight}');
    expect(separator.getAttribute('aria-valuenow')).toBe('50');
  });

  it('shows tabs in portrait, and switches between the panes', async () => {
    portrait();
    const user = userEvent.setup();
    await renderApp();
    expect(screen.queryByRole('separator')).toBeNull();
    const tabs = within(screen.getByRole('tablist', { name: 'Panes' }));
    expect(tabs.getByRole('tab', { name: '2D pattern' }).getAttribute('aria-selected')).toBe('true');
    expect(screen.getByRole('region', { name: '2D pattern' })).toBeTruthy();
    expect(screen.queryByRole('region', { name: '3D view' })).toBeNull();
    await user.click(tabs.getByRole('tab', { name: '3D view' }));
    expect(screen.getByRole('region', { name: '3D view' })).toBeTruthy();
    expect(screen.queryByRole('region', { name: '2D pattern' })).toBeNull();
  });

  it('shows a message in the 3D pane without WebGPU, and the camera commands are off', async () => {
    const user = userEvent.setup();
    await renderApp();
    const pane = within(screen.getByRole('region', { name: '3D view' }));
    expect(pane.getByText('The 3D view cannot show.')).toBeTruthy();
    expect(pane.getByText(/This browser does not have WebGPU/)).toBeTruthy();
    expect(pane.queryByRole('button', { name: 'Reset camera' })).toBeNull();
    expect(document.querySelector('canvas')).toBeNull();

    await user.click(screen.getByRole('button', { name: 'View' }));
    const menu = within(await screen.findByRole('menu', { hidden: true }));
    for (const [label, shortcut] of [
      ['Reset camera', '0'],
      ['Front view', '1'],
      ['Back view', '2'],
      ['Left view', '3'],
      ['Right view', '4'],
    ]) {
      const item = menu.getByText(label!).closest('[role="menuitem"]') as HTMLElement;
      expect(item.getAttribute('aria-disabled')).toBe('true');
      expect(within(item).getByText(shortcut!)).toBeTruthy();
    }
  });

  it('names WebGL2 in the status bar, and has the fit map with it (tickets 40 and 41)', async () => {
    // jsdom cannot draw: the canvases fail with this stand-in device, and show their notices.
    vi.spyOn(console, 'error').mockImplementation(() => {});
    const user = userEvent.setup();
    await renderApp(async () => ({ api: 'webgl2', adapter: 'test', onLost: () => {} }) as unknown as Gpu);
    expect(screen.getByTestId('graphics-status').textContent).toBe('Graphics WebGL2');
    await user.click(screen.getByRole('button', { name: 'View' }));
    const menu = within(await screen.findByRole('menu', { hidden: true }));
    expect(menu.getByText('Fit map')).toBeTruthy();
    expect(menu.getByText('Reset camera')).toBeTruthy();
  });

  it('shows no graphics item with WebGPU or without a device', async () => {
    await renderApp();
    expect(screen.queryByTestId('graphics-status')).toBeNull();
  });
});
