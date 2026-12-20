import { afterEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { toasts } from '@toile/ui';
import App from '../App.svelte';
import { EngineStore } from '../engine.svelte.js';
import { projectFileName } from '../export.js';
import { GpuStore } from '../gpu.svelte.js';
import { ProjectSession } from '../projects.svelte.js';
import { openWasmGpu } from '../wasm-gpu.js';
import { MemoryStorage } from './memory-storage.js';
import { openNodeEngine } from './wasm-node.js';
import { Route } from '../route.svelte.js';

/** The advanced editor (the MVP's window, v2 ticket 03): these tests are about it. */
function advanced(): Route {
  const route = new Route(null);
  route.go('advanced');
  return route;
}

const square = (x: number) => [
  { x, y: 0 },
  { x: x + 100, y: 0 },
  { x: x + 100, y: 100 },
  { x, y: 100 },
];

function projectBytes(name: string, pieces: number): Uint8Array {
  const core = openNodeEngine();
  core.dispatch({ type: 'newProject', name: 'Untitled' });
  core.dispatch({ type: 'renameProject', name });
  for (let i = 0; i < pieces; i++) core.dispatch({ type: 'addPiece', name: 'Piece', points: square(i * 200) });
  return core.save()!;
}

const sessions: ProjectSession[] = [];

/** The app as main.ts starts it, with two stored projects: Shirt (2 pieces, open last) and Skirt (1 piece). */
async function renderApp() {
  const storage = new MemoryStorage();
  await storage.write('pa', 'Shirt', projectBytes('Shirt', 2));
  await storage.write('pb', 'Skirt', projectBytes('Skirt', 1));
  storage.last = 'pa';
  const engine = new EngineStore();
  const gpu = new GpuStore();
  const projects = new ProjectSession(engine, storage, { scratch: openNodeEngine });
  sessions.push(projects);
  render(App, { props: { engine, gpu, projects, route: advanced() } });
  const ready = engine.load(async () => openNodeEngine());
  await projects.restore(ready);
  // As main.ts: the GPU after the engine (jsdom has none). Then the splash goes.
  await gpu.load(openWasmGpu);
  return { engine, projects, storage };
}

const statusBar = () => screen.getByRole('contentinfo');

/** The open menu. jsdom cannot place floating content, so Testing Library sees it as hidden. */
async function menuItem(name: string) {
  const menu = within(await screen.findByRole('menu', { hidden: true }));
  return menu.getByText(name).closest('[role="menuitem"]') as HTMLElement;
}

async function openDialog(user: ReturnType<typeof userEvent.setup>) {
  await user.click(screen.getByRole('button', { name: 'File' }));
  await user.click(await menuItem('Open project'));
  return screen.findByRole('dialog', { name: 'Open project' });
}

const rowNames = (dialog: HTMLElement) =>
  within(dialog)
    .getAllByRole('listitem')
    .map((row) => row.querySelector('.name')?.textContent);

afterEach(() => {
  for (const session of sessions.splice(0)) session.dispose();
  toasts.clear();
  vi.restoreAllMocks();
});

describe('File menu and the Open project dialog', () => {
  it('opens the last project at the start; the status bar shows that it is saved', async () => {
    await renderApp();
    expect(screen.getByText('Shirt', { selector: '.project-name' })).toBeTruthy();
    expect(statusBar().textContent).toContain('2 pieces');
    expect(screen.getByTestId('save-state').textContent).toBe('Saved');
  });

  it('lists the projects; a click opens one', async () => {
    const user = userEvent.setup();
    await renderApp();
    const dialog = await openDialog(user);
    await waitFor(() => expect(rowNames(dialog)).toEqual(['Skirt', 'Shirt']));
    const current = within(dialog).getAllByRole('listitem')[1];
    expect(current.getAttribute('aria-current')).toBe('true');
    expect(current.textContent).toContain('Open now');
    await user.click(within(dialog).getByText('Skirt'));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(statusBar().textContent).toContain('1 piece');
  });

  it('Ctrl+O opens the dialog; Rename changes the name of a project', async () => {
    const user = userEvent.setup();
    const { storage } = await renderApp();
    await user.keyboard('{Control>}o{/Control}');
    const dialog = await screen.findByRole('dialog', { name: 'Open project' });
    await waitFor(() => expect(rowNames(dialog)).toEqual(['Skirt', 'Shirt']));
    const skirt = within(dialog).getAllByRole('listitem')[0];
    await user.click(within(skirt).getByRole('button', { name: 'Rename project' }));
    const rename = await screen.findByRole('dialog', { name: 'Rename project' });
    const field = within(rename).getByRole('textbox', { name: 'Name' }) as HTMLInputElement;
    expect(field.value).toBe('Skirt');
    await user.clear(field);
    await user.click(within(rename).getByRole('button', { name: 'Rename project' }));
    expect(within(rename).getByText('The name is empty. Type a name.')).toBeTruthy();
    await user.type(field, 'Pencil skirt{Enter}');
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Rename project' })).toBeNull());
    await waitFor(() => expect(rowNames(dialog)).toEqual(['Pencil skirt', 'Shirt']));
    expect(storage.names()).toEqual(['Pencil skirt', 'Shirt']);
  });

  it('Delete asks first, then deletes the project', async () => {
    const user = userEvent.setup();
    const { storage } = await renderApp();
    const dialog = await openDialog(user);
    await waitFor(() => expect(rowNames(dialog)).toEqual(['Skirt', 'Shirt']));
    const skirt = within(dialog).getAllByRole('listitem')[0];
    await user.click(within(skirt).getByRole('button', { name: 'Delete project' }));
    const confirm = await screen.findByRole('alertdialog', { name: 'Delete the project' });
    expect(confirm.textContent).toContain('Toile deletes "Skirt" from this device. You cannot undo this.');
    await user.click(within(confirm).getByRole('button', { name: 'Delete project' }));
    await waitFor(() => expect(rowNames(dialog)).toEqual(['Shirt']));
    expect(storage.names()).toEqual(['Shirt']);
    expect(statusBar().textContent).toContain('2 pieces');
  });

  it('Export project downloads a .toile file of the open project', async () => {
    const user = userEvent.setup();
    const { engine } = await renderApp();
    let downloaded: { name: string; blob: Blob } | null = null;
    URL.createObjectURL = vi.fn((blob: Blob) => {
      downloaded = { name: '', blob };
      return 'blob:toile';
    });
    URL.revokeObjectURL = vi.fn();
    vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) {
      downloaded!.name = this.download;
    });
    await user.click(screen.getByRole('button', { name: 'File' }));
    await user.click(await menuItem('Export project'));
    expect(downloaded!.name).toBe('Shirt.toile');
    const copy = openNodeEngine();
    copy.load(new Uint8Array(await downloaded!.blob.arrayBuffer()));
    expect(copy.snapshot().project).toEqual(engine.snapshot?.project);
  });

  it('Export glTF is off while no piece is on the avatar', async () => {
    const user = userEvent.setup();
    await renderApp();
    await user.click(screen.getByRole('button', { name: 'File' }));
    for (const name of ['Export glTF', 'Export glTF with avatar']) {
      expect((await menuItem(name)).getAttribute('aria-disabled')).toBe('true');
    }
  });

  it('Open sample opens a copy of the sample bodice as a new stored project', async () => {
    const user = userEvent.setup();
    const { engine, projects, storage } = await renderApp();
    await user.click(screen.getByRole('button', { name: 'File' }));
    await user.click(await menuItem('Open sample'));
    await waitFor(() => expect(screen.getByText('Sample bodice', { selector: '.project-name' })).toBeTruthy());
    const project = engine.snapshot!.project!;
    expect(project.pieces.map((piece) => piece.name)).toEqual(['Front', 'Back']);
    expect(project.seams).toHaveLength(4);
    expect(statusBar().textContent).toContain('2 pieces');
    // A new project: the stored projects stay, and the copy is stored at once.
    expect(projects.current?.id).not.toBe('pa');
    await waitFor(() => expect(storage.names()).toEqual(['Sample bodice', 'Skirt', 'Shirt']));
  });

  it('Open file with a bad file shows an error that stays; the project stays', async () => {
    const { engine } = await renderApp();
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    const before = engine.snapshot;
    const input = screen.getByTestId('open-file-input') as HTMLInputElement;
    expect(input.accept).toBe('.toile');
    const file = new File(['hello'], 'notes.toile');
    Object.defineProperty(input, 'files', { value: [file], configurable: true });
    await fireEvent.change(input);
    await waitFor(() => expect(toasts.items.map((t) => [t.tone, t.text, t.duration])).toEqual([['danger', 'notes.toile: The file is not a Toile project.', 0]]));
    expect(engine.snapshot).toBe(before);
    expect(statusBar().textContent).toContain('2 pieces');
  });
});

describe('projectFileName', () => {
  it('keeps the name and removes characters that file systems refuse', () => {
    expect(projectFileName('Front bodice')).toBe('Front bodice.toile');
    expect(projectFileName('A/B: "C"?')).toBe('A-B- -C-.toile');
    expect(projectFileName('  ..hidden ')).toBe('hidden.toile');
    expect(projectFileName('')).toBe('Untitled.toile');
    expect(projectFileName('Front bodice', 'glb')).toBe('Front bodice.glb');
    expect(projectFileName('x'.repeat(300))).toBe(`${'x'.repeat(100)}.toile`);
  });
});
