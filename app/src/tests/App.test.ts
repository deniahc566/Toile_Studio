import { afterEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { toasts } from '@toile/ui';
import { tick } from 'svelte';
import App from '../App.svelte';
import { isStarting, SLOW_START_MS } from '../AppSplash.svelte';
import { EngineStore, type EngineCore } from '../engine.svelte.js';
import { GpuStore } from '../gpu.svelte.js';
import { openWasmGpu } from '../wasm-gpu.js';
import { openNodeEngine } from './wasm-node.js';
import { LOCALE_KEY, setLocale } from '../i18n/i18n.svelte.js';
import { Route } from '../route.svelte.js';

/** The advanced editor (the MVP's window, v2 ticket 03): these tests are about it. */
function advanced(): Route {
  const route = new Route(null);
  route.go('advanced');
  return route;
}

/** The app as main.ts starts it. jsdom has no WebGPU, so the 2D pane shows its message. */
async function renderApp(open: () => Promise<EngineCore> = async () => openNodeEngine()) {
  const engine = new EngineStore();
  const gpu = new GpuStore();
  render(App, { props: { engine, gpu, route: advanced() } });
  await engine.load(open);
  await gpu.load(openWasmGpu);
  return engine;
}

const statusBar = () => screen.getByRole('contentinfo');

/** The open menu. jsdom cannot place floating content, so Testing Library sees it as hidden. */
async function openMenu() {
  return within(await screen.findByRole('menu', { hidden: true }));
}

afterEach(() => {
  toasts.clear();
  setLocale('en', null);
});

describe('App', () => {
  /**
   * Opens the Settings panel (ticket 62: theme, language, density and storage). jsdom cannot place
   * it, so Testing Library sees it as hidden, without the names of its parts: find a group by its
   * aria-label, and a radio of it by its text.
   */
  async function openSettings(user: ReturnType<typeof userEvent.setup>, name = 'Settings') {
    await user.click(screen.getByRole('button', { name }));
    const panel = await screen.findByRole('dialog', { hidden: true });
    expect(panel.getAttribute('aria-label')).toBe(name);
    const group = (label: string) => {
      const element = panel.querySelector<HTMLElement>(`[role="group"][aria-label="${label}"]`);
      expect(element, label).toBeTruthy();
      const radios = () => within(element!).getAllByRole('radio', { hidden: true });
      return {
        texts: () => radios().map((radio) => radio.textContent?.trim()),
        radio: (text: string) => radios().find((radio) => radio.textContent?.trim() === text)!,
      };
    };
    return { panel, group };
  }

  it('starts in Ecru (the light theme); Settings > Theme gives Nocturne (dark); Settings > Density (ticket 62)', async () => {
    const user = userEvent.setup();
    await renderApp();
    const root = document.documentElement;
    expect(root.dataset.theme).toBe('light');
    expect(root.style.colorScheme).toBe('light');
    // The header has no theme switch: it is in the Settings panel.
    expect(screen.queryByRole('group', { name: 'Theme' })).toBeNull();
    const settings = await openSettings(user);
    const theme = settings.group('Theme');
    expect(theme.texts()).toEqual(['Light', 'Dark']);
    expect(theme.radio('Light').getAttribute('aria-checked')).toBe('true');
    await user.click(theme.radio('Dark'));
    expect(root.dataset.theme).toBe('dark');
    const density = settings.group('Density');
    expect(density.texts()).toEqual(['Auto', 'Compact', 'Touch']);
    await user.click(density.radio('Touch'));
    expect(root.dataset.density).toBe('touch');
    await user.click(density.radio('Auto'));
  });

  it('Settings > Language gives Vietnamese at once; <html lang> follows; the choice is kept (ticket 39)', async () => {
    const user = userEvent.setup();
    localStorage.removeItem(LOCALE_KEY);
    const engine = await renderApp();
    engine.dispatch({ type: 'newProject', name: 'Untitled' });
    engine.dispatch({ type: 'addPiece', name: 'Piece', points: [{ x: 0, y: 0 }, { x: 100, y: 0 }, { x: 0, y: 100 }] });
    await tick();
    const root = document.documentElement;
    expect(root.lang).toBe('en');
    let settings = await openSettings(user);
    const language = settings.group('Language');
    expect(language.texts()).toEqual(['English', 'Tiếng Việt']);
    await user.click(language.radio('Tiếng Việt'));
    expect(root.lang).toBe('vi');
    expect(localStorage.getItem(LOCALE_KEY)).toBe('vi');
    // The panel, the menus, the status bar, the inspector and the undo label show in Vietnamese.
    expect(settings.panel.getAttribute('aria-label')).toBe('Cài đặt');
    settings.group('Ngôn ngữ');
    await user.keyboard('{Escape}');
    expect(screen.getByRole('button', { name: 'Tệp' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Hoàn tác' })).toBeTruthy();
    expect(statusBar().textContent).toContain('1 chi tiết');
    expect(statusBar().textContent).toContain('Công cụ Chọn');
    await user.click(screen.getByRole('button', { name: 'Sửa' }));
    const menu = await openMenu();
    expect(menu.getByText('Hoàn tác: thêm chi tiết')).toBeTruthy();
    await user.keyboard('{Escape}');
    // The open menu takes the pointer from the page until it is gone.
    await waitFor(() => expect(screen.queryByRole('menu', { hidden: true })).toBeNull());
    // A new piece gets its default name in the language in use; the first piece keeps its name.
    engine.dispatch({ type: 'addPiece', name: 'Chi tiết', points: [{ x: 200, y: 0 }, { x: 300, y: 0 }, { x: 200, y: 100 }] });
    expect(engine.snapshot?.project?.pieces.map((piece) => piece.name)).toEqual(['Piece 1', 'Chi tiết 1']);
    settings = await openSettings(user, 'Cài đặt');
    await user.click(settings.group('Ngôn ngữ').radio('English'));
    expect(root.lang).toBe('en');
    expect(localStorage.getItem(LOCALE_KEY)).toBe('en');
  });

  it('the inspector button and Ctrl+Alt+I hide and show the inspector column (ticket 62)', async () => {
    const user = userEvent.setup();
    await renderApp();
    const toggle = screen.getByRole('button', { name: 'Show properties' });
    const inspector = document.getElementById('app-inspector')!;
    expect([toggle.getAttribute('aria-pressed'), toggle.getAttribute('aria-controls'), inspector.hidden]).toEqual(['true', 'app-inspector', false]);
    await user.click(toggle);
    expect([toggle.getAttribute('aria-pressed'), inspector.hidden]).toEqual(['false', true]);
    await user.keyboard('{Control>}{Alt>}i{/Alt}{/Control}');
    expect([toggle.getAttribute('aria-pressed'), inspector.hidden]).toEqual(['true', false]);
  });

  it('shows the splash while the engine and the GPU start; then the window and the No project empty state', async () => {
    const engine = new EngineStore();
    const gpu = new GpuStore();
    render(App, { props: { engine, gpu, route: advanced() } });
    const app = document.querySelector<HTMLElement>('.app')!;
    // The splash is one status region; the window behind it is inert.
    expect(screen.getByRole('status', { name: 'Toile starts' })).toBeTruthy();
    expect(app.inert).toBe(true);
    await engine.load(async () => openNodeEngine());
    await tick();
    expect(screen.getByTestId('splash')).toBeTruthy();
    await gpu.load(openWasmGpu);
    await tick();
    expect(screen.queryByTestId('splash')).toBeNull();
    expect(app.inert).toBe(false);
    // The 2D pane: a plate with a motif, a title in the display serif, one sentence and the actions.
    const empty = screen.getByRole('region', { name: 'No project' });
    expect(within(empty).getByRole('heading', { level: 2, name: 'No project' })).toBeTruthy();
    expect(empty.querySelector('.tl-empty__toile')).toBeTruthy();
    expect(empty.querySelector('.tl-motif svg')?.getAttribute('aria-hidden')).toBe('true');
    expect(empty.textContent).toContain('Start a new project.');
    expect(within(empty).getByRole('button', { name: 'New project' })).toBeTruthy();
    // No storage in this test: no Open project button.
    expect(within(empty).queryByRole('button', { name: 'Open project' })).toBeNull();
    expect(statusBar().textContent).toContain('No project');
  });

  it('the splash says why after 4 s, and goes when the engine stops', async () => {
    vi.useFakeTimers();
    try {
      const spy = vi.spyOn(console, 'error').mockImplementation(() => {});
      const engine = new EngineStore();
      render(App, { props: { engine, gpu: new GpuStore(), route: advanced() } });
      const splash = screen.getByTestId('splash');
      expect(splash.textContent).not.toContain('The 3D engine is not ready yet.');
      await vi.advanceTimersByTimeAsync(SLOW_START_MS);
      expect(splash.textContent).toContain('The 3D engine is not ready yet.');
      await engine.load(() => Promise.reject(new Error('no wasm')));
      await tick();
      expect(screen.queryByTestId('splash')).toBeNull();
      expect(screen.getByText('The engine stopped. Reload the page.')).toBeTruthy();
      spy.mockRestore();
    } finally {
      vi.useRealTimers();
    }
  });

  it('isStarting: the engine loads, or the GPU or the last project after it', () => {
    expect(isStarting('loading', 'loading', false)).toBe(true);
    expect(isStarting('ready', 'loading', false)).toBe(true);
    expect(isStarting('ready', 'ready', true)).toBe(true);
    expect(isStarting('ready', 'ready', false)).toBe(false);
    expect(isStarting('ready', 'unsupported', false)).toBe(false);
    expect(isStarting('failed', 'loading', true)).toBe(false);
  });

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
    // The No pieces empty state. Without WebGPU there is no canvas, so no Draw piece button.
    const empty = screen.getByRole('region', { name: 'No pieces' });
    expect(within(empty).queryByRole('button', { name: 'Draw piece' })).toBeNull();
    expect(screen.queryByRole('region', { name: 'No project' })).toBeNull();
    expect(engine.snapshot).toEqual({
      revision: 1,
      project: { name: 'Untitled', pieceCount: 0, pieces: [], seams: [], fabrics: [], mannequin: { kind: 'female', height: 175, bust: 88, waist: 70, hip: 96, neck: 39.4, shoulder: 35.6, backLength: 44.5, armLength: 59.1, underBust: 75.9, upperArm: 26.1, thigh: 50.8, crotchHeight: 70.6 }, clothCollision: false, designs: [], outfit: [], bodies: [], images: [], imageBytes: 0, prints: [], logos: [], colorways: [], trims: [] },
      undo: null,
      redo: null,
    });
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

/** A new project with pieces made by commands (jsdom has no canvas to draw on). */
async function renderWithPieces(count: number) {
  const engine = await renderApp();
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  for (let i = 0; i < count; i++) {
    const x = i * 200;
    const points = [
      { x, y: 0 },
      { x: x + 120, y: 0 },
      { x: x + 120, y: 80 },
      { x, y: 80 },
    ];
    expect(engine.dispatch({ type: 'addPiece', name: 'Piece', points })).toBe(true);
  }
  return engine;
}

const tree = () => screen.getByRole('tree', { name: 'Pieces' });
/** The names of the rows (each row also has the name of its fabric after its chip, ticket 62). */
const rows = () => within(tree()).getAllByRole('treeitem').map((row) => row.querySelector('.tl-tree__name')?.textContent?.trim());
const nameField = () => screen.getByRole('textbox', { name: 'Name' }) as HTMLInputElement;

describe('pieces', () => {
  it('lists the pieces; a click selects one and the inspector shows it', async () => {
    const user = userEvent.setup();
    await renderWithPieces(2);
    expect(rows()).toEqual(['Piece 1', 'Piece 2']);
    expect(statusBar().textContent).toContain('2 pieces');
    expect(screen.queryByRole('textbox', { name: 'Name' })).toBeNull();

    await user.click(within(tree()).getByText('Piece 2'));
    expect(within(tree()).getByRole('treeitem', { selected: true }).textContent).toContain('Piece 2');
    expect(nameField().value).toBe('Piece 2');
    expect(screen.getByTestId('piece-width').textContent).toBe('120.0 mm');
    expect(screen.getByTestId('piece-height').textContent).toBe('80.0 mm');
    expect(screen.getByTestId('piece-area').textContent).toBe('96.0 cm²');
    expect(screen.getByTestId('piece-perimeter').textContent).toBe('400.0 mm');

    // Two pieces selected: no name field, one delete button for both.
    await user.keyboard('{Control>}');
    await user.click(within(tree()).getByText('Piece 1'));
    await user.keyboard('{/Control}');
    expect(screen.queryByRole('textbox', { name: 'Name' })).toBeNull();
    expect(screen.getByText('2 pieces are selected.')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Delete pieces' })).toBeTruthy();
  });

  it('renames a piece with the Name field; Escape puts the name back; an empty name is refused', async () => {
    const user = userEvent.setup();
    const engine = await renderWithPieces(1);
    await user.click(within(tree()).getByText('Piece 1'));
    await user.clear(nameField());
    await user.type(nameField(), '  Front bodice {Enter}');
    expect(rows()).toEqual(['Front bodice']);
    expect(nameField().value).toBe('Front bodice');
    expect(engine.snapshot?.undo).toBe('undo.renamePiece');

    await user.clear(nameField());
    await user.type(nameField(), 'Back{Escape}');
    expect(nameField().value).toBe('Front bodice');
    expect(rows()).toEqual(['Front bodice']);

    const spy = vi.spyOn(console, 'error').mockImplementation(() => {});
    await user.clear(nameField());
    await user.keyboard('{Enter}');
    expect(toasts.items.map((t) => t.text)).toEqual(['The name is empty. Type a name.']);
    expect(nameField().value).toBe('Front bodice');
    spy.mockRestore();
  });

  it('undo and redo with the keys, the buttons and the Edit menu', async () => {
    const user = userEvent.setup();
    const engine = await renderWithPieces(2);
    const undo = screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement;
    const redo = screen.getByRole('button', { name: 'Redo' }) as HTMLButtonElement;
    expect(redo.disabled).toBe(true);

    await user.keyboard('{Control>}z{/Control}');
    expect(rows()).toEqual(['Piece 1']);
    expect(redo.disabled).toBe(false);
    await user.keyboard('{Control>}{Shift>}z{/Shift}{/Control}');
    expect(rows()).toEqual(['Piece 1', 'Piece 2']);
    await user.click(undo);
    await user.click(undo);
    expect(screen.queryByRole('tree')).toBeNull();
    expect(screen.getByText('No pieces. Use Draw piece (P) to add a piece.')).toBeTruthy();
    expect(undo.disabled).toBe(true);
    await user.click(redo);
    expect(rows()).toEqual(['Piece 1']);
    await user.keyboard('{Control>}y{/Control}');
    expect(rows()).toEqual(['Piece 1', 'Piece 2']);

    await user.click(screen.getByRole('button', { name: 'Edit' }));
    const menu = await openMenu();
    const item = menu.getByText('Undo add piece').closest('[role="menuitem"]') as HTMLElement;
    expect(within(item).getByText('Ctrl+Z')).toBeTruthy();
    expect(menu.getByText('Redo').closest('[role="menuitem"]')?.getAttribute('aria-disabled')).toBe('true');
    await user.click(item);
    expect(rows()).toEqual(['Piece 1']);
    expect(engine.snapshot?.redo).toBe('undo.addPiece');
  });

  it('deletes the selected pieces with the Delete key, the inspector and the Edit menu', async () => {
    const user = userEvent.setup();
    await renderWithPieces(3);
    await user.click(within(tree()).getByText('Piece 1'));
    await user.keyboard('{Delete}');
    expect(rows()).toEqual(['Piece 2', 'Piece 3']);

    await user.click(within(tree()).getByText('Piece 2'));
    await user.click(screen.getByRole('button', { name: 'Delete piece' }));
    expect(rows()).toEqual(['Piece 3']);

    await user.click(screen.getByRole('button', { name: 'Edit' }));
    let menu = await openMenu();
    expect(menu.getByText('Delete piece').closest('[role="menuitem"]')?.getAttribute('aria-disabled')).toBe('true');
    await user.keyboard('{Escape}');
    // The menu gives the page its pointer events back a moment after it closes.
    await waitFor(() => expect(document.body.style.pointerEvents).not.toBe('none'));
    await user.click(within(tree()).getByText('Piece 3'));
    await user.click(screen.getByRole('button', { name: 'Edit' }));
    menu = await openMenu();
    await user.click(menu.getByText('Delete piece'));
    expect(statusBar().textContent).toContain('0 pieces');

    // Undo brings the piece back, selected as before. (A key in the menu does nothing: wait until it closes.)
    await waitFor(() => expect(document.activeElement?.closest('[role="menu"]')).toBeNull());
    await user.keyboard('{Control>}z{/Control}');
    expect(rows()).toEqual(['Piece 3']);
    expect(nameField().value).toBe('Piece 3');
  });

  it('a delete says what went, with Undo; the delete button is quiet (ticket 62)', async () => {
    const user = userEvent.setup();
    await renderWithPieces(2);
    await user.click(within(tree()).getByText('Piece 1'));
    const button = screen.getByRole('button', { name: 'Delete piece' });
    expect(button.classList.contains('tl-btn--quiet-danger')).toBe(true);
    await user.click(button);
    expect(rows()).toEqual(['Piece 2']);
    expect(toasts.items.map((item) => [item.text, item.action?.label])).toEqual([['Toile deleted the piece "Piece 1".', 'Undo']]);
    toasts.items[0].action!.run();
    await tick();
    expect(rows()).toEqual(['Piece 1', 'Piece 2']);
    // After another change the message's Undo does nothing (Edit > Undo is for that change).
    toasts.clear();
    await user.click(within(tree()).getByText('Piece 2'));
    await user.keyboard('{Delete}');
    const undo = toasts.items.at(-1)!.action!;
    await user.click(within(tree()).getByText('Piece 1'));
    await user.keyboard('{Delete}');
    undo.run();
    await tick();
    expect(statusBar().textContent).toContain('0 pieces');
  });

  it('Esc clears the selection; New project clears it too', async () => {
    const user = userEvent.setup();
    await renderWithPieces(1);
    await user.click(within(tree()).getByText('Piece 1'));
    expect(nameField()).toBeTruthy();
    // Esc on the tree row (not a text field) clears the selection.
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('textbox', { name: 'Name' })).toBeNull();
    await user.click(within(tree()).getByText('Piece 1'));
    await user.keyboard('{Control>}n{/Control}');
    expect(statusBar().textContent).toContain('0 pieces');
    expect(screen.queryByRole('textbox', { name: 'Name' })).toBeNull();
  });

  it('P selects the Draw piece tool and V the Select tool', async () => {
    const user = userEvent.setup();
    await renderWithPieces(0);
    await user.keyboard('p');
    expect(statusBar().textContent).toContain('Tool Draw piece');
    expect(screen.getByRole('radio', { name: 'Draw piece' }).getAttribute('aria-checked')).toBe('true');
    await user.keyboard('v');
    expect(statusBar().textContent).toContain('Tool Select');
  });
});
