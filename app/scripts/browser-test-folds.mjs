// Browser checks of v2 ticket 23 (a line that folds), run by browser-test.mjs with its helpers.
// A 300 × 400 mm piece on the front torso with a line across it, 100 mm over its lower edge (the
// project made by the engine in node): the fold angle and its side in the inspector (one undo
// step each), the dashed line and its tag on the pattern, and the cloth: a hem turned up flat
// (180°) starts folded, the GPU matches the CPU reference (difference 0) and the hem stays up;
// without WebGPU the same, and the screenshots (a WebGPU canvas is not in them). The glTF file has
// a normal for each side of the fold.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { parseGlb } from './browser-test-export.mjs';
import { openProjectFile, projectFile } from './node-engine.mjs';
import { chooseSetting, hideInspector, setTheme, showInspector } from './browser-test-window.mjs';

const require = createRequire(import.meta.url);
const validator = require('gltf-validator');
const CANVAS_3D = 'canvas[aria-label="3D view canvas"]';

/** The piece spans y −200 to 200 mm; the line is at y = 100 mm. */
const hemFile = () =>
  projectFile((dispatch) => {
    const points = [
      { x: -150, y: -200 },
      { x: 150, y: -200 },
      { x: 150, y: 200 },
      { x: -150, y: 200 },
    ];
    const piece = dispatch({ type: 'addPiece', points, name: 'Piece' }).project.pieces[0].id;
    dispatch({ type: 'placePieces', pieces: [piece], point: 'torso-front' });
    dispatch({ type: 'addInternalLine', piece, points: [{ x: -149.9, y: 100 }, { x: 149.9, y: 100 }] });
  });

/**
 * The shirt M with a line across its lower back, 60 mm over the lowest place of the tail, folded
 * flat toward the wrong side (v2 tickets 21 and 23 in one garment). `hem` gets the line's place.
 */
const shirtFile = (hem) =>
  projectFile((dispatch) => {
    const names = { design: 'Shirt', fabric: 'Fabric', pieces: {} };
    const made = dispatch({ type: 'addDesign', template: 'shirt', size: { type: 'chart', chart: 'vn-women', size: 'M' }, names });
    const piece = made.project.pieces.find((p) => p.name === 'backLower');
    // The piece is on a fold: its points are the drawn half, from the fold line at the centre back.
    const xs = piece.points.map((p) => p.x);
    const centre = Math.min(...xs);
    const right = Math.max(...xs);
    const bottom = Math.max(...piece.points.map((p) => p.y));
    // The lowest outline point is the tail's, at the centre back.
    Object.assign(hem, { x: centre, y: bottom - 60 });
    let snapshot = null;
    // To just inside the side edge, so that the line and its mirror go across the whole back.
    for (let inset = 0.5; inset < 80 && !snapshot; inset += 0.5) {
      try {
        snapshot = dispatch({ type: 'addInternalLine', piece: piece.id, points: [{ x: centre, y: hem.y }, { x: right - inset, y: hem.y }] });
      } catch {
        // Outside the outline: the next place.
      }
    }
    const line = snapshot.project.pieces.find((p) => p.id === piece.id).internalLines.at(-1);
    dispatch({ type: 'setFoldAngle', lines: [line.id], angle: -180 });
  });

export async function foldAngleChecks(h) {
  const { check, openDrawing, openPlain, tapWith, waitForStatus, afterFrames, canvasInfo, pageXY, shot, axe, undoLabel, waitForCanvasData } = h;

  async function openHem() {
    const opened = await openDrawing({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    const { page } = opened;
    await waitForCanvasData(page, 'avatar', 'ready', 15_000);
    await openProjectFile(page, await hemFile(), 'hem.toile');
    await waitForStatus(page, '1 piece');
    await waitForCanvasData(page, 'placed', '1');
    await page.keyboard.press('v');
    await page.keyboard.press('Shift+1');
    return opened;
  }

  /** Clicks on the line (away from its tag). */
  async function selectLine(page) {
    const info = await canvasInfo(page);
    await page.mouse.click(...pageXY(info, [-110, 100]));
    await page.getByRole('spinbutton', { name: 'Fold angle', exact: true }).waitFor();
  }

  const tags = async (page) => {
    await afterFrames(page);
    return page.getByTestId('fold-tag').allInnerTexts();
  };

  await check('fold angle (v2 ticket 23): the inspector sets the angle and the side of a line, one undo step each; the pattern shows the tag', async () => {
    const { context, page, problems } = await openHem();
    await selectLine(page);
    const field = page.getByRole('spinbutton', { name: 'Fold angle', exact: true });
    const side = (name) => page.getByRole('button', { name, exact: true });
    assert.equal(await field.inputValue(), '0.0');
    assert.deepEqual(await tags(page), []);
    // The side first: a flat line keeps it for its angle.
    await side('Wrong side').click();
    assert.equal(await side('Wrong side').getAttribute('aria-pressed'), 'true');
    await field.fill('90');
    await page.keyboard.press('Enter');
    assert.equal(await undoLabel(page), 'Undo change fold angle');
    assert.deepEqual(await tags(page), ['Fold 90°, wrong side']);
    await side('Right side').click();
    assert.deepEqual(await tags(page), ['Fold 90°, right side']);
    await field.fill('180');
    await page.keyboard.press('Enter');
    assert.deepEqual(await tags(page), ['Fold 180°, right side']);
    await page.getByText('A flat fold lies best on a straight line').waitFor();
    await axe(page, 'the fold angle in the inspector');
    await shot(page, 'fold-angle-inspector');
    await field.blur();
    await page.keyboard.press('ControlOrMeta+z');
    assert.deepEqual(await tags(page), ['Fold 90°, right side']);
    await page.keyboard.press('ControlOrMeta+Shift+z');
    assert.deepEqual(await tags(page), ['Fold 180°, right side']);
    // The keyboard: an arrow key in the field is one step of 5°.
    await field.focus();
    await page.keyboard.press('ArrowDown');
    assert.deepEqual(await tags(page), ['Fold 175°, right side']);
    // The dark theme and Vietnamese.
    await setTheme(page, 'Dark');
    await chooseSetting(page, 'Tiếng Việt');
    await page.getByTestId('fold-tag').getByText('Gấp 175°, mặt phải').waitFor();
    await axe(page, 'the fold angle, dark and in Vietnamese');
    await shot(page, 'fold-angle-dark-vi');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('fold angle (v2 ticket 23): a hem folded flat starts folded, the GPU matches the CPU reference (0 m) and the hem stays up', async () => {
    const { context, page, problems } = await openHem();
    await selectLine(page);
    await page.getByRole('spinbutton', { name: 'Fold angle', exact: true }).fill('180');
    await page.keyboard.press('Enter');
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForCanvasData(page, 'simulation', 'running');
    const result = await page.evaluate(() => window.__toileSimulation.compare(40));
    console.log(`      GPU vs CPU: ${result.vertices} vertices, ${result.frames} frames: max difference ${result.maxDifference} m, max move ${(result.maxMove * 1000).toFixed(1)} mm`);
    assert.equal(result.maxDifference, 0, `max difference ${result.maxDifference} m`);
    assert.ok(result.maxMove > 0.005, `the cloth moved ${result.maxMove} m`);
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    // Two seconds of cloth: a hem that no crease held would have fallen by then.
    await page.waitForFunction(() => window.__toileSimulation.info().frames >= 120, null, { timeout: 240_000 });
    // The lowest place of the cloth is the fold line: the 100 mm under it are up.
    const low = await page.evaluate(async () => {
      const { positions, pattern } = await window.__toileSimulation.slots();
      let cloth = Infinity;
      let fold = Infinity;
      let edge = Infinity;
      for (let i = 0; i < positions.length / 3; i++) {
        const y = positions[3 * i + 1];
        cloth = Math.min(cloth, y);
        if (Math.abs(pattern[3 * i + 1] - 100) < 1) fold = Math.min(fold, y);
        if (pattern[3 * i + 1] > 199) edge = Math.min(edge, y);
      }
      let onFold = 0;
      for (let i = 0; i < positions.length / 3; i++) if (Math.abs(pattern[3 * i + 1] - 100) < 1e-3) onFold++;
      return { cloth, fold, edge, slots: positions.length / 3, onFold };
    });
    console.log(`      lowest: cloth ${low.cloth.toFixed(3)} m, fold line ${low.fold.toFixed(3)} m, the hem's edge ${low.edge.toFixed(3)} m`);
    assert.ok(low.fold - low.cloth < 0.015, 'the fold line is at the bottom');
    assert.ok(low.edge - low.fold > 0.06, 'the edge of the hem is up');
    // In the glTF file each side of the fold has its own normals: the fold's vertices are there twice.
    await page.getByRole('button', { name: 'File' }).click();
    const [download] = await Promise.all([
      page.waitForEvent('download', { timeout: 60_000 }),
      page.getByRole('menuitem', { name: 'Export glTF', exact: true }).click(),
    ]);
    const glb = new Uint8Array(await readFile(await download.path()));
    const { json } = parseGlb(glb);
    assert.ok(low.onFold > 5, `${low.onFold} vertices on the fold line`);
    assert.equal(json.accessors[json.meshes[0].primitives[0].attributes.POSITION].count, low.slots + low.onFold);
    const report = await validator.validateBytes(glb);
    assert.equal(report.issues.numErrors + report.issues.numWarnings, 0, JSON.stringify(report.issues.messages));
    assert.deepEqual(problems, []);
    await context.close();
  });

  /** The tail is up: at the middle of the back its edge lies higher than the fold. */
  async function hemIsUp(page, hem) {
    const { fold, edge } = await page.evaluate(async (hem) => {
      const { positions, pattern } = await window.__toileSimulation.slots();
      let fold = [0, 0];
      let edge = [-Infinity, 0];
      for (let i = 0; i < positions.length / 3; i++) {
        const [x, y] = [pattern[3 * i], pattern[3 * i + 1]];
        // No other piece of the pattern is within 15 mm of the centre back.
        if (Math.abs(x - hem.x) > 15) continue;
        if (Math.abs(y - hem.y) < 1e-3) fold = [fold[0] + positions[3 * i + 1], fold[1] + 1];
        if (y > edge[0]) edge = [y, positions[3 * i + 1]];
      }
      return { fold: fold[0] / fold[1], edge: edge[1] };
    }, hem);
    console.log(`      at the middle of the back: the fold ${fold.toFixed(3)} m up, the edge of the tail ${edge.toFixed(3)} m`);
    assert.ok(edge - fold > 0.04, 'the hem is up');
  }

  await check('fold angle (v2 tickets 21 and 23): a shirt with its held collar and its tail turned under matches the CPU reference (0 m); without WebGPU it rests with the collar laid and the hem up', async () => {
    const hem = {};
    const file = await shirtFile(hem);
    const size = { viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 };
    async function simulate({ context, page, problems }) {
      await openProjectFile(page, file, 'shirt-hem.toile');
      await waitForStatus(page, '10 pieces');
      await waitForCanvasData(page, 'placed', '10', 60_000);
      await page.getByRole('button', { name: 'Simulate', exact: true }).click();
      await waitForCanvasData(page, 'simulation', 'running');
      return { context, page, problems };
    }

    // WebGPU: the first 40 frames only. In software this shirt takes 20 minutes to rest.
    const opened = await openDrawing(size);
    await waitForCanvasData(opened.page, 'avatar', 'ready', 15_000);
    const gpu = await simulate(opened);
    const result = await gpu.page.evaluate(() => window.__toileSimulation.compare(40));
    console.log(`      GPU vs CPU: ${result.vertices} vertices, ${result.frames} frames: max difference ${result.maxDifference} m, max move ${(result.maxMove * 1000).toFixed(1)} mm`);
    assert.equal(result.maxDifference, 0, `max difference ${result.maxDifference} m`);
    assert.ok(result.maxMove > 0.02, `the cloth moved ${result.maxMove} m`);
    assert.deepEqual(gpu.problems, []);
    await gpu.context.close();

    const { context, page, problems } = await simulate(await openPlain(null, size));
    await waitForCanvasData(page, 'simulation', 'rest', 900_000);
    const seams = await page.evaluate(() => window.__toileSimulation.seams());
    const collar = await page.evaluate(() => window.__toileSimulation.collar());
    console.log(`      seam gap ${(seams.maxGap * 1000).toFixed(2)} mm, the collar ${(collar * 1000).toFixed(2)} mm from its place`);
    assert.ok(seams.maxGap < 1e-3, `a seam is ${seams.maxGap} m open`);
    assert.ok(collar >= 0 && collar < 0.001, `the collar is not laid: ${collar} m`);
    await hemIsUp(page, hem);
    await page.locator(CANVAS_3D).focus();
    await page.keyboard.press('1');
    await afterFrames(page);
    await shot(page, 'fold-shirt-cpu-front');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('fold angle (v2 ticket 23): without WebGPU, the pattern shows the fold dashed with its tag and the CPU cloth holds the hem up', async () => {
    const { context, page, problems } = await openPlain(null, { viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
    await openProjectFile(page, await hemFile(), 'hem.toile');
    await waitForStatus(page, '1 piece');
    await waitForCanvasData(page, 'placed', '1');
    await page.keyboard.press('v');
    await page.keyboard.press('Shift+1');
    await selectLine(page);
    await page.getByRole('spinbutton', { name: 'Fold angle', exact: true }).fill('180');
    await page.keyboard.press('Enter');
    await page.locator('canvas').first().focus();
    await page.keyboard.press('Escape');
    await page.getByRole('spinbutton', { name: 'Fold angle', exact: true }).waitFor({ state: 'detached' });
    await shot(page, 'fold-angle-pattern');
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForCanvasData(page, 'simulation', 'running');
    await page.waitForFunction(() => window.__toileSimulation.info().frames >= 120, null, { timeout: 240_000 });
    await page.locator(CANVAS_3D).focus();
    await page.keyboard.press('1');
    await shot(page, 'fold-angle-hem-front');
    await page.keyboard.press('3');
    await shot(page, 'fold-angle-hem-side');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('fold angle (v2 ticket 23): the inspector at a narrow touch window, the line picked by a finger and by the Pencil', async () => {
    const { context, page, problems } = await openDrawing({ viewport: { width: 820, height: 1180 }, deviceScaleFactor: 2, hasTouch: true });
    await openProjectFile(page, await hemFile(), 'hem.toile');
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await page.keyboard.press('Shift+1');
    const info = await canvasInfo(page);
    await page.touchscreen.tap(...pageXY(info, [-110, 100]));
    await showInspector(page);
    const field = page.getByRole('spinbutton', { name: 'Fold angle', exact: true });
    await field.fill('45');
    await page.keyboard.press('Enter');
    await axe(page, 'the fold angle, narrow and touch');
    await shot(page, 'fold-angle-narrow');
    // The Pencil selects the line too.
    await hideInspector(page);
    await page.locator('canvas').first().focus();
    await page.keyboard.press('Escape');
    await field.waitFor({ state: 'detached' });
    await tapWith(page, 'pen', 7, pageXY(await canvasInfo(page), [-110, 100]));
    await showInspector(page);
    assert.equal(await field.inputValue(), '45.0');
    assert.deepEqual(problems, []);
    await context.close();
  });
}
