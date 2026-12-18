// The real engine in node (crates/web, from `npm run build:wasm`), for the browser checks that open a
// project file the UI does not make in one step: a sample that the File menu does not show, a
// project made with commands, or an older file. The page opens the bytes with File > Open file.
import { readFileSync } from 'node:fs';

let ready = null;

/** The engine module, its wasm loaded from the disk once. */
async function engineModule() {
  ready ??= import('../src/generated/toile_web.js').then((module) => {
    module.initSync({ module: readFileSync(new URL('../src/generated/toile_web_bg.wasm', import.meta.url)) });
    return module;
  });
  return ready;
}

/** The file of a sample (`toile_engine::sample`, e.g. `folded-bodice`). */
export async function sampleFile(key) {
  const { Engine } = await engineModule();
  const engine = new Engine();
  try {
    const project = { 'folded-bodice': 'Sample folded bodice', 't-shirt': 'Sample T-shirt' }[key] ?? 'Sample bodice';
    const bytes = engine.sample(key, { project, front: 'Front', back: 'Back' });
    if (!bytes) throw new Error(`No sample ${key}`);
    return Buffer.from(bytes);
  } finally {
    engine.free();
  }
}

/** The file of a sample with the cloth collision on (ticket 46; off by default). */
export async function collidingSampleFile(key) {
  const { Engine } = await engineModule();
  const engine = new Engine();
  try {
    engine.load(await sampleFile(key));
    engine.dispatch({ type: 'setClothCollision', on: true });
    return Buffer.from(engine.save());
  } finally {
    engine.free();
  }
}

/**
 * The file of a project made with commands: `build(dispatch)` sends them (`dispatch` returns the
 * snapshot and throws if the engine refuses a command).
 */
export async function projectFile(build) {
  const { Engine } = await engineModule();
  const engine = new Engine();
  try {
    const dispatch = (command) => engine.dispatch(command);
    dispatch({ type: 'newProject', name: 'Untitled' });
    build(dispatch);
    return Buffer.from(engine.save());
  } finally {
    engine.free();
  }
}

/** File > Open file with `bytes` (a project file) as `name`. Waits for the menu item's file chooser. */
export async function openProjectFile(page, bytes, name) {
  const chooser = page.waitForEvent('filechooser');
  await page.getByRole('button', { name: 'File' }).click();
  await page.getByRole('menuitem', { name: /Open file/ }).click();
  await (await chooser).setFiles({ name, mimeType: 'application/json', buffer: bytes });
}

/**
 * The file of the layers project (ticket 46): a 300 × 400 mm front and a 200 × 200 mm piece on
 * layer 1, both on the front torso (the second over the middle of the first), not sewn: each
 * hangs from its top corners. The cloth collision is on (off by default).
 */
export async function layersFile() {
  return projectFile((dispatch) => {
    const rectangle = (x0, y0, w, h) => [
      { x: x0, y: y0 },
      { x: x0 + w, y: y0 },
      { x: x0 + w, y: y0 + h },
      { x: x0, y: y0 + h },
    ];
    dispatch({ type: 'addPiece', points: rectangle(-150, -200, 300, 400), name: 'Piece' });
    const snapshot = dispatch({ type: 'addPiece', points: rectangle(250, -100, 200, 200), name: 'Piece' });
    const pieces = snapshot.project.pieces.map((p) => p.id);
    dispatch({ type: 'placePieces', pieces, point: 'torso-front' });
    dispatch({ type: 'setPieceLayer', pieces: [pieces[1]], layer: 1 });
    // The cloth collision is off by default: these checks need it.
    dispatch({ type: 'setClothCollision', on: true });
  });
}
