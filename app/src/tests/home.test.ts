// The home screen and the design editor (v2, ticket 03), as main.ts starts the app: it opens on the
// home screen (the template cards and the recent projects); a card makes a new design in a new
// project and opens it in the design editor (library, toolbar, views, strip, Export); Home goes
// back; a recent project opens in the design editor; Advanced opens the MVP's window. jsdom has no
// WebGPU, so the views show their messages; the browser test draws.
import { afterEach, describe, expect, it } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { toasts } from '@toile/ui';
import App from '../App.svelte';
import { EngineStore } from '../engine.svelte.js';
import { GpuStore } from '../gpu.svelte.js';
import { setLocale } from '../i18n/i18n.svelte.js';
import { ProjectSession } from '../projects.svelte.js';
import { Route } from '../route.svelte.js';
import { openWasmGpu } from '../wasm-gpu.js';
import { MemoryStorage } from './memory-storage.js';
import { openNodeEngine } from './wasm-node.js';

const sessions: ProjectSession[] = [];

afterEach(() => {
  for (const session of sessions.splice(0)) session.dispose();
  toasts.clear();
  setLocale('en', null);
});

/** One stored project, "Shirt" (one piece). */
async function storage(): Promise<MemoryStorage> {
  const core = openNodeEngine();
  core.dispatch({ type: 'newProject', name: 'Shirt' });
  core.dispatch({ type: 'addPiece', name: 'Piece', points: [{ x: 0, y: 0 }, { x: 100, y: 0 }, { x: 0, y: 100 }] });
  const stored = new MemoryStorage();
  await stored.write('shirt', 'Shirt', core.save()!);
  stored.last = 'shirt';
  return stored;
}

async function renderApp(route = new Route(null)) {
  const engine = new EngineStore();
  const gpu = new GpuStore();
  const projects = new ProjectSession(engine, await storage(), { scratch: openNodeEngine });
  sessions.push(projects);
  render(App, { props: { engine, gpu, projects, route } });
  await projects.restore(engine.load(async () => openNodeEngine()));
  await gpu.load(openWasmGpu);
  return { engine, projects, route };
}

describe('the home screen and the design editor (v2, ticket 03)', () => {
  it('opens on the home screen: the template cards and the recent projects', async () => {
    await renderApp();
    expect(screen.getByRole('heading', { level: 1, name: 'Toile' })).toBeTruthy();
    expect(screen.getByRole('heading', { level: 2, name: 'Start a design' })).toBeTruthy();
    const cards = within(screen.getByRole('list', { name: 'Templates' })).getAllByRole('button');
    expect(cards.map((card) => [card.querySelector('.name')?.textContent?.replace(/\s+/g, ' ').trim(), (card as HTMLButtonElement).disabled])).toEqual([
      ['T-shirt', false],
      ['Shirt', false],
      ['A-line skirt', false],
      ['Shift dress', false],
      ['Leggings', false],
      ['Waistcoat', false],
      ['Collarless jacket', false],
      ['Sample bodice', false],
      ['Blank pattern', false],
    ]);
    // Each card has its description.
    expect(cards[7].getAttribute('aria-describedby')).toBeTruthy();
    expect(document.getElementById(cards[7].getAttribute('aria-describedby')!)?.textContent).toBe('Front and back on the avatar. A sample project to try Toile.');
    const recent = screen.getByRole('list', { name: 'Recent projects' });
    expect(within(recent).getByRole('button', { name: /Shirt/ })).toBeTruthy();
    // Not the MVP's window.
    expect(screen.queryByRole('button', { name: 'File' })).toBeNull();
  });

  it('a template card makes a new design in a new project and opens the design editor', async () => {
    const user = userEvent.setup();
    const { engine, projects, route } = await renderApp();
    await user.click(screen.getByRole('button', { name: /Sample bodice/ }));
    expect(route.screen).toBe('design');
    expect(engine.snapshot?.project?.name).toBe('Sample bodice');
    expect(projects.current?.name).toBe('Sample bodice');
    expect(projects.projects.map((project) => project.name)).toContain('Shirt');
    // The top bar: Home, the name, Undo and Redo, Advanced, Settings, Export.
    expect(screen.getByRole('heading', { level: 1, name: 'Sample bodice' })).toBeTruthy();
    for (const name of ['Home', 'Undo', 'Redo', 'Advanced', 'Settings', 'Export']) expect(screen.getByRole('button', { name }), name).toBeTruthy();
    // The library: six tabs.
    const library = screen.getByRole('toolbar', { name: 'Library' });
    expect(within(library).getAllByRole('radio').map((tab) => tab.getAttribute('aria-label'))).toEqual([
      'Templates',
      'Details',
      'Fabrics',
      'Prints',
      'Avatar',
      'Uploads',
    ]);
    // The toolbar: the design's options; the 3D | Pattern switch.
    const toolbar = screen.getByRole('region', { name: 'Options: Design' });
    expect(within(toolbar).getByRole('combobox', { name: 'Fabric' })).toBeTruthy();
    const views = within(toolbar).getByRole('group', { name: 'Show' });
    expect(within(views).getAllByRole('radio').map((radio) => radio.textContent?.trim())).toEqual(['3D', 'Pattern']);
    // The views: the 3D view shows, the pattern is mounted and hidden.
    expect(screen.getByRole('region', { name: '3D view' })).toBeTruthy();
    expect(document.querySelector<HTMLElement>('[data-view="pattern"]')?.hidden).toBe(true);
    await user.click(within(views).getByRole('radio', { name: 'Pattern' }));
    expect(document.querySelector<HTMLElement>('[data-view="3d"]')?.hidden).toBe(true);
    expect(document.querySelector<HTMLElement>('[data-view="pattern"]')?.hidden).toBe(false);
    // The strip: one design, the current one.
    const strip = screen.getByRole('region', { name: 'Designs in this project' });
    expect(within(strip).getByRole('listitem').getAttribute('aria-current')).toBe('true');
    expect(within(strip).getByRole('listitem').textContent).toContain('Sample bodice');
  });

  it('the library opens a tab in its panel, a second tap or Close closes it; Details asks for a design made from a template', async () => {
    const user = userEvent.setup();
    await renderApp();
    await user.click(screen.getByRole('button', { name: /Sample bodice/ }));
    const library = screen.getByRole('toolbar', { name: 'Library' });
    // A window under 1200 px (jsdom): the panel starts closed.
    expect(screen.queryByRole('region', { name: 'Details' })).toBeNull();
    await user.click(within(library).getByRole('radio', { name: 'Details' }));
    const details = screen.getByRole('region', { name: 'Details' });
    expect(details.textContent).toContain('Open a design made from a template.');
    await user.click(within(library).getByRole('radio', { name: 'Details' }));
    expect(screen.queryByRole('region', { name: 'Details' })).toBeNull();
    for (const [tab, text] of [
      // v2 ticket 11: the colorways, the print and logos of the selected piece, the uploads.
      ['Fabrics', 'Colorways'],
      ['Prints', 'Select a piece in the 3D view or the pattern.'],
      ['Uploads', 'No uploads.'],
    ]) {
      await user.click(within(library).getByRole('radio', { name: tab }));
      expect(screen.getByRole('region', { name: tab }).textContent).toContain(text);
    }
    // The Avatar tab has the measurements.
    await user.click(within(library).getByRole('radio', { name: 'Avatar' }));
    expect(within(screen.getByRole('region', { name: 'Avatar' })).getByRole('spinbutton', { name: 'Avatar height' })).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Close the library' }));
    expect(screen.queryByRole('region', { name: 'Avatar' })).toBeNull();
  });

  it('Home goes back; a recent project opens in the design editor; Advanced opens the MVP window with the same project', async () => {
    const user = userEvent.setup();
    const { engine, route } = await renderApp();
    await user.click(screen.getByRole('button', { name: /Sample bodice/ }));
    await user.click(screen.getByRole('button', { name: 'Home' }));
    expect(route.screen).toBe('home');
    // The new project is the most recent one.
    await waitFor(() => {
      const names = within(screen.getByRole('list', { name: 'Recent projects' }))
        .getAllByRole('button')
        .map((button) => button.querySelector('.project-name')?.textContent);
      expect(names).toEqual(['Sample bodice', 'Shirt']);
    });
    // The card "Shirt" has the same name as the project: take the project in its list.
    await user.click(within(screen.getByRole('list', { name: 'Recent projects' })).getByRole('button', { name: /Shirt/ }));
    expect(route.screen).toBe('design');
    expect(engine.snapshot?.project?.name).toBe('Shirt');
    await user.click(screen.getByRole('button', { name: 'Advanced' }));
    // Its menu: Edit pattern (ticket 15). jsdom cannot place it, so it counts as hidden.
    await user.click(within(await screen.findByRole('menu', { hidden: true })).getByText('Edit pattern'));
    expect(route.screen).toBe('advanced');
    expect(screen.getByRole('button', { name: 'File' })).toBeTruthy();
    expect(screen.getByRole('contentinfo').textContent).toContain('1 piece');
    // The advanced editor has Home too.
    await user.click(screen.getByRole('button', { name: 'Home' }));
    expect(route.screen).toBe('home');
  });

  it('Blank pattern starts an empty project in the advanced editor', async () => {
    const user = userEvent.setup();
    const { engine, route } = await renderApp();
    await user.click(screen.getByRole('button', { name: /Blank pattern/ }));
    expect(route.screen).toBe('advanced');
    expect(engine.snapshot?.project?.pieceCount).toBe(0);
    expect(screen.getByRole('contentinfo').textContent).toContain('0 pieces');
  });

  it('the design editor without a project shows the home screen (a reload of #/design with nothing stored)', async () => {
    const route = new Route(null);
    route.go('design');
    const engine = new EngineStore();
    const gpu = new GpuStore();
    render(App, { props: { engine, gpu, route } });
    await engine.load(async () => openNodeEngine());
    await gpu.load(openWasmGpu);
    expect(screen.getByRole('heading', { level: 2, name: 'Start a design' })).toBeTruthy();
  });

  it('shows the home screen and the design editor in Vietnamese', async () => {
    const user = userEvent.setup();
    setLocale('vi', null);
    await renderApp();
    expect(screen.getByRole('heading', { level: 2, name: 'Bắt đầu một thiết kế' })).toBeTruthy();
    expect(screen.getByRole('heading', { level: 2, name: 'Dự án gần đây' })).toBeTruthy();
    await user.click(screen.getByRole('button', { name: /Thân áo mẫu/ }));
    expect(screen.getByRole('heading', { level: 1, name: 'Thân áo mẫu' })).toBeTruthy();
    for (const name of ['Trang chủ', 'Nâng cao', 'Xuất']) expect(screen.getByRole('button', { name }), name).toBeTruthy();
    expect(screen.getByRole('region', { name: 'Tuỳ chọn: Thiết kế' })).toBeTruthy();
    const library = screen.getByRole('toolbar', { name: 'Thư viện' });
    expect(within(library).getAllByRole('radio').map((tab) => tab.getAttribute('aria-label'))).toEqual([
      'Mẫu thiết kế',
      'Bộ phận',
      'Vải',
      'Hoạ tiết',
      'Manơcanh',
      'Tải lên',
    ]);
  });
});
