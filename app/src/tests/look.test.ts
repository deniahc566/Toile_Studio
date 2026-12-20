// v2 ticket 11: uploads (look/uploads.ts), the decoded images of the 3D view (look/textures.ts),
// and the print, logo and colorway panels (look/PrintPanel.svelte, look/ColorwaysPanel.svelte).
import { afterEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import LookPanels from './LookPanelsHarness.svelte';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import { deletedMessage } from '../deleted.js';
import { ImageTextures } from '../look/textures.js';
import { MAX_UPLOAD_BYTES, fitSide, megabytes, needsRedraw, prepareUpload, sniffFormat, uploadName } from '../look/uploads.js';
import { openNodeEngine } from './wasm-node.js';

/** A PNG header of `width` × `height` px (enough for the engine, which reads only the header). */
function png(width: number, height: number): Uint8Array {
  const bytes = new Uint8Array(33);
  bytes.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52]);
  new DataView(bytes.buffer).setUint32(16, width);
  new DataView(bytes.buffer).setUint32(20, height);
  bytes.set([8, 6, 0, 0, 0], 24);
  return bytes;
}

const square = (x: number) => [
  { x, y: 0 },
  { x: x + 100, y: 0 },
  { x: x + 100, y: 100 },
  { x, y: 100 },
];

async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({ type: 'addPiece', name: 'Front', points: square(0) });
  engine.dispatch({ type: 'addPiece', name: 'Back', points: square(200) });
  const editor = new Editor(() => engine);
  render(LookPanels, { props: { editor, engine } });
  return { engine, editor, user: userEvent.setup() };
}

const project = (engine: EngineStore) => engine.snapshot!.project!;

afterEach(() => toasts.clear());

describe('uploads (v2 ticket 11)', () => {
  it('names, sizes and formats', () => {
    expect(uploadName('Logo final.png', 'Image')).toBe('Logo final');
    expect(uploadName('.png', 'Image')).toBe('Image');
    expect(fitSide(4032, 3024, 2048)).toEqual({ width: 2048, height: 1536 });
    expect(fitSide(300, 200, 2048)).toEqual({ width: 300, height: 200 });
    expect(sniffFormat(png(1, 1))).toBe('png');
    expect(sniffFormat(new Uint8Array([0xff, 0xd8, 0xff, 0xe0]))).toBe('jpeg');
    expect(sniffFormat(new TextEncoder().encode('GIF89a'))).toBeNull();
    expect(megabytes(4 * 1024 * 1024)).toBe(4);
    const max = 4 * 1024 * 1024;
    expect(needsRedraw('png', 1024, 1024, 1000, max)).toBe(false);
    expect(needsRedraw('jpeg', 4032, 3024, 1000, max)).toBe(true);
    expect(needsRedraw('png', 1024, 1024, max + 1, max)).toBe(true);
    expect(needsRedraw(null, 64, 64, 10, max)).toBe(true);
  });

  it('refuses a file over the limit at once, and gives a file that is not an image to the engine as it is', async () => {
    const huge = Object.assign(new Blob([new Uint8Array(8)]), { name: 'huge.jpg' });
    Object.defineProperty(huge, 'size', { value: MAX_UPLOAD_BYTES + 1 });
    await expect(prepareUpload(huge, 1000, 'Image')).rejects.toMatchObject({ key: 'uploads.fileTooLarge', values: { max: 32 } });
    // jsdom cannot decode images: the bytes go to the engine as they are.
    vi.stubGlobal('createImageBitmap', () => Promise.reject(new Error('no decoder')));
    const text = Object.assign(new Blob(['hello']), { name: 'notes.txt' });
    const upload = await prepareUpload(text, 1000, 'Image');
    expect(upload.name).toBe('notes');
    expect(new TextDecoder().decode(upload.bytes)).toBe('hello');
    vi.unstubAllGlobals();
  });

  it('decodes each image once and forgets the images that the project does not have', async () => {
    const decode = vi.fn(async () => ({ width: 1, height: 1, rgba: new Uint8Array(4) }));
    const textures = new ImageTextures(decode);
    const image = { id: 7, format: 'png' as const, bytes: () => png(1, 1) };
    await textures.pixels(image);
    await textures.pixels(image);
    expect(decode).toHaveBeenCalledTimes(1);
    textures.keep([8]);
    await textures.pixels(image);
    expect(decode).toHaveBeenCalledTimes(2);
    // An image that cannot be decoded shows nothing (no error).
    const broken = new ImageTextures(async () => Promise.reject(new Error('bad')));
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    expect(await broken.pixels(image)).toBeNull();
    warn.mockRestore();
  });
});

describe('print, logo and colorway panels (v2 ticket 11)', () => {
  it('sets the print of the pieces, edits it in one undo step per change, places a logo and deletes the upload', async () => {
    const { engine, editor, user } = await setup();
    engine.dispatch({ type: 'addImage', name: 'Dots', bytes: png(64, 32), usage: 'print', pieces: [1] });
    const print = project(engine).prints[0];
    expect(print).toMatchObject({ name: 'Dots', pieces: [1] });
    editor.select([1]);
    flushSync();
    const repeat = screen.getByRole('spinbutton', { name: 'Repeat width' }) as HTMLInputElement;
    expect(Number(repeat.value)).toBeCloseTo(print.repeat, 1);
    await user.clear(repeat);
    await user.type(repeat, '120{Enter}');
    expect(project(engine).prints[0].repeat).toBe(120);
    expect(engine.snapshot?.undo).toBe('undo.changePrint');
    const angle = screen.getByRole('spinbutton', { name: 'Print angle' });
    await user.clear(angle);
    await user.type(angle, '45{Enter}');
    expect(project(engine).prints[0].angle).toBe(45);
    expect(screen.getByText(/One repeat is 60\.0 mm high/)).toBeTruthy();

    // Both pieces selected: the print goes on both.
    editor.select([1, 6]);
    flushSync();
    engine.dispatch({ type: 'setPiecePrint', pieces: [1, 6], print: print.id });
    expect(project(engine).pieces.map((p) => p.print)).toEqual([print.id, print.id]);

    // A logo on one piece: its fields.
    engine.dispatch({ type: 'addLogo', image: project(engine).images[0].id, pieces: [6] });
    editor.select([6]);
    flushSync();
    const logo = screen.getByRole('group', { name: 'Logo 1: Dots' });
    expect(logo).toBeTruthy();
    const width = screen.getByRole('spinbutton', { name: 'Logo width' });
    await user.clear(width);
    await user.type(width, '50{Enter}');
    expect(project(engine).logos[0]).toMatchObject({ width: 50, height: 25 });
    expect(engine.snapshot?.undo).toBe('undo.changeLogo');

    // The uploads: the size of the project's images; Delete image takes the print and the logo.
    expect(screen.getByText(/^Uploads: 0\.0 MB of 16 MB$/)).toBeTruthy();
    const before = engine.snapshot;
    await user.click(screen.getByRole('button', { name: 'Delete image "Dots"' }));
    expect(project(engine).images).toEqual([]);
    expect(project(engine).prints).toEqual([]);
    expect(project(engine).logos).toEqual([]);
    expect(deletedMessage({ type: 'deleteImage', image: before!.project!.images[0].id }, before, engine.snapshot)).toBe(
      'Toile deleted the image "Dots" with its prints and logos.',
    );
  });

  it('refuses an image over the limit with the engine message', async () => {
    const { engine } = await setup();
    engine.dispatch({ type: 'addImage', name: 'Huge', bytes: png(5000, 100) });
    expect(project(engine).images).toEqual([]);
    expect(toasts.items.map((toast) => toast.text)).toEqual([
      'The image is too large (5000 × 100 px). Use an image of 4096 px or less on each side.',
    ]);
  });

  it('adds, renames, switches and deletes colorways, one undo step each', async () => {
    const { engine, user } = await setup();
    flushSync();
    expect(screen.getByText(/^No colorways/)).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Add colorway' }));
    expect(project(engine).colorways.map((c) => [c.name, c.active])).toEqual([
      ['Colorway 1', false],
      ['Colorway 2', true],
    ]);
    expect(engine.snapshot?.undo).toBe('undo.addColorway');
    const name = screen.getByRole('textbox', { name: 'Name' }) as HTMLInputElement;
    expect(name.value).toBe('Colorway 2');
    await user.clear(name);
    await user.type(name, 'Navy{Enter}');
    expect(project(engine).colorways[1].name).toBe('Navy');
    expect(engine.snapshot?.undo).toBe('undo.renameColorway');
    // A fabric on the active colorway only.
    engine.dispatch({ type: 'addFabric', preset: 'denim', name: 'Denim', pieces: [1] });
    const denim = project(engine).fabrics[0].id;
    engine.dispatch({ type: 'setColorway', colorway: project(engine).colorways[0].id });
    expect(engine.snapshot?.undo).toBe('undo.switchColorway');
    expect(project(engine).pieces.map((p) => p.fabric)).toEqual([null, null]);
    engine.dispatch({ type: 'undo' });
    expect(project(engine).pieces.map((p) => p.fabric)).toEqual([denim, null]);
    await user.click(screen.getByRole('button', { name: 'Delete colorway' }));
    expect(project(engine).colorways.map((c) => c.name)).toEqual(['Colorway 1']);
    expect(engine.snapshot?.undo).toBe('undo.deleteColorway');
  });
});
