// Browser checks of ticket 47 (the Dart and Pleat tools, sewn in 3D), run by browser-test.mjs with
// its helpers. The piece is a 120 × 120 mm square at 50 %: A(-60, -60) B(60, -60) C(60, 60)
// D(-60, 60); its hem C -> D runs from right to left, so a dart's position is 60 - x. Touch and the
// Pencil are synthetic PointerEvents on the 2D canvas (as the ticket 06, 23 and 43 checks); the
// darted bodice (the sample `darted-bodice`, made by the engine in node) is opened with File > Open
// file and simulated on the avatar.
import assert from 'node:assert/strict';
import { openProjectFile, sampleFile } from './node-engine.mjs';

const SQUARE = [[-60, -60], [60, -60], [60, 60], [-60, 60]];
const TOUCH_CONTEXT = { viewport: { width: 1180, height: 820 }, deviceScaleFactor: 2, hasTouch: true };
const PEN = 61;

export async function dartChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, canvasInfo, pageXY, grab, near, shot, axe, waitForSaved, setField, undoLabel, afterFrames } = h;

  /** A new project with the square, the Select tool and nothing selected. */
  async function openSquare(contextOptions) {
    const opened = await openDrawing(contextOptions);
    const { page } = opened;
    await drawPiece(page, SQUARE);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await page.keyboard.press('Escape');
    return { ...opened, info: await canvasInfo(page) };
  }

  /** The colors of the canvas (sRGB, from the CSS variables), as [r, g, b]. */
  async function colors(page) {
    const names = ['canvas-bg', 'canvas-internal', 'canvas-outline', 'selection-line'];
    const hex = await page.evaluate(
      (list) => Object.fromEntries(list.map((n) => [n, getComputedStyle(document.documentElement).getPropertyValue(`--${n}`).trim()])),
      names,
    );
    return Object.fromEntries(Object.entries(hex).map(([name, value]) => [name, [1, 3, 5].map((i) => parseInt(value.slice(i, i + 2), 16))]));
  }

  /**
   * Asserts that a device pixel within `reach` of the point (mm) has `color`: about it, or at least
   * half of it on `background` (a thin line that covers part of a pixel).
   */
  function assertMark(image, info, point, color, label, background, reach = 3) {
    const [x, y] = pageXY(info, point);
    const seen = [];
    const share = (pixel) => {
      const along = [0, 1, 2].reduce((sum, i) => sum + (pixel[i] - background[i]) * (color[i] - background[i]), 0);
      const full = [0, 1, 2].reduce((sum, i) => sum + (color[i] - background[i]) ** 2, 0);
      const off = Math.hypot(...[0, 1, 2].map((i) => pixel[i] - background[i] - (along / full) * (color[i] - background[i])));
      return off < 24 ? along / full : 0;
    };
    for (let dy = -reach; dy <= reach; dy++) {
      for (let dx = -reach; dx <= reach; dx++) {
        const pixel = image.at(Math.floor(x * info.ratio) + dx, Math.floor(y * info.ratio) + dy);
        if (near(pixel, color, 24) || share(pixel) >= 0.5) return;
        seen.push(pixel.join(','));
      }
    }
    assert.fail(`${label}: no pixel near ${point.join(', ')} mm is about ${color.join(',')}; seen ${[...new Set(seen)].join(' ')}`);
  }

  const field = (page, name) => page.getByRole('spinbutton', { name, exact: true });
  const value = async (page, name) => Number(await field(page, name).inputValue());
  /** The Dart section of the inspector shows: its width field is there. */
  const dartSection = (page) => field(page, 'Dart width');

  /** Presses the mouse at `from` (mm), moves it to `to` in steps and releases it. */
  async function drag(page, info, from, to) {
    await page.mouse.move(...pageXY(info, from));
    await page.mouse.down();
    await page.mouse.move(...pageXY(info, to), { steps: 8 });
    await page.mouse.up();
  }

  /** Sends a synthetic PointerEvent to the 2D canvas at a page CSS position. */
  async function sendPointer(page, type, pointerType, pointerId, [x, y]) {
    const pressed = type !== 'pointerup';
    await page.evaluate(
      ({ type, init }) => document.querySelector('canvas').dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, composed: true, ...init })),
      {
        type,
        init: {
          pointerType,
          pointerId,
          isPrimary: true,
          clientX: x,
          clientY: y,
          button: type === 'pointermove' ? -1 : 0,
          buttons: pressed ? 1 : 0,
          pressure: pressed ? 0.5 : 0,
        },
      },
    );
  }

  async function tapWith(page, pointerType, pointerId, at) {
    await sendPointer(page, 'pointerdown', pointerType, pointerId, at);
    await sendPointer(page, 'pointerup', pointerType, pointerId, at);
    await afterFrames(page);
  }

  /** Down at `from`, then 6 moves to `to` (page CSS px); it stays down. */
  async function pressAndMove(page, pointerType, pointerId, from, to) {
    await sendPointer(page, 'pointerdown', pointerType, pointerId, from);
    for (let i = 1; i <= 6; i++) {
      await sendPointer(page, 'pointermove', pointerType, pointerId, [from[0] + ((to[0] - from[0]) * i) / 6, from[1] + ((to[1] - from[1]) * i) / 6]);
    }
  }

  await check('Dart (D) and Pleat (K): add each on a straight edge, see it on the canvas, change its numbers, drag it along its edge, undo, redo, delete and reload', async () => {
    const { context, page, problems, info } = await openSquare();
    const ink = await colors(page);
    const bg = ink['canvas-bg'];
    // The tools and their shortcuts in the tooltips.
    for (const [name, key] of [['Dart', 'D'], ['Pleat', 'K']]) {
      await page.getByRole('radio', { name, exact: true }).hover();
      await page.locator('.tl-tooltip', { hasText: name }).waitFor();
      assert.equal((await page.locator('.tl-tooltip kbd').innerText()).trim(), key);
      await page.mouse.move(0, 0);
    }
    await page.keyboard.press('d');
    assert.equal(await page.evaluate(() => document.querySelector('canvas').dataset.tool), 'dart');
    await page.getByTestId('draw-hint').getByText('Click or tap a straight edge to add a dart. To put its apex, drag from the edge.').waitFor();
    // A click away from the outline says why.
    await page.mouse.click(...pageXY(info, [0, 0]));
    await page.locator('.tl-toast__text', { hasText: 'Click or tap a straight edge of a piece to add a dart or a pleat.' }).waitFor();

    // A click on the hem at x = 30: the default dart, 20 mm wide and 80 mm long, square to the hem.
    await page.mouse.click(...pageXY(info, [30, 60]));
    await dartSection(page).waitFor();
    assert.deepEqual(
      [await value(page, 'Distance from the start of the edge to the middle of the dart'), await value(page, 'Dart width'), await value(page, 'Dart length'), await value(page, 'Dart angle')],
      [30, 20, 80, 0],
    );
    assert.equal(await undoLabel(page), 'Undo add dart');
    let image = await grab(page, info.ratio);
    await shot(page, 'dart-added');
    // Selected: its centre line and its legs in the selection color.
    assertMark(image, info, [30, 30], ink['selection-line'], 'the selected centre line', bg);
    assertMark(image, info, [35, 20], ink['selection-line'], 'a selected leg', bg);
    // Wider: one undo step.
    await setField(page, 'Dart width', 30);
    assert.equal(await value(page, 'Dart width'), 30);
    assert.equal(await undoLabel(page), 'Undo change dart');
    await axe(page, 'a dart in the inspector');

    // Not selected: the centre line in canvas-internal, the legs in canvas-outline.
    await page.keyboard.press('v');
    await page.keyboard.press('Escape');
    image = await grab(page, info.ratio);
    assertMark(image, info, [30, 30], ink['canvas-internal'], 'the centre line', bg);
    assertMark(image, info, [30 + 7.5, 20], ink['canvas-outline'], 'a leg', bg);

    // Select: a click on the centre line selects the dart; a drag moves it 10 mm along the hem (to x = 40).
    await page.mouse.click(...pageXY(info, [30, 30]));
    await dartSection(page).waitFor();
    await drag(page, info, [30, 30], [40, 30]);
    assert.equal(await value(page, 'Distance from the start of the edge to the middle of the dart'), 20);
    assert.equal(await undoLabel(page), 'Undo move dart');
    image = await grab(page, info.ratio);
    assertMark(image, info, [40, 30], ink['selection-line'], 'the moved dart', bg);

    // The Pleat tool: a knife pleat on the top at x = -20 (Q F M P at -50, -30, -10 and 10).
    await page.keyboard.press('k');
    await page.mouse.click(...pageXY(info, [-20, -60]));
    const pleat = field(page, 'Pleat depth');
    await pleat.waitFor();
    assert.equal(await value(page, 'Pleat depth'), 20);
    assert.equal(await undoLabel(page), 'Undo add pleat');
    await page.keyboard.press('v');
    await page.keyboard.press('Escape');
    image = await grab(page, info.ratio);
    await shot(page, 'pleat-added');
    // The placement line (solid) at x = 10, down to 2 mm above the hem.
    assertMark(image, info, [10, 0], ink['canvas-internal'], 'the placement line', bg);
    assertMark(image, info, [10, 50], ink['canvas-internal'], 'the placement line near the hem', bg);
    // A box pleat 10 mm deep, then the other way.
    await page.mouse.click(...pageXY(info, [10, 0]));
    await pleat.waitFor();
    await setField(page, 'Pleat depth', 10);
    await page.getByRole('radio', { name: 'Box' }).click();
    assert.equal(await page.getByRole('radio', { name: 'Box' }).getAttribute('aria-checked'), 'true');
    assert.equal(await undoLabel(page), 'Undo change pleat');
    await page.getByRole('button', { name: 'Flip direction' }).click();
    assert.equal(await undoLabel(page), 'Undo change pleat');
    await axe(page, 'a pleat in the inspector');

    // Delete closes the dart; undo puts it back; redo closes it again.
    await page.mouse.click(...pageXY(info, [40, 30]));
    await dartSection(page).waitFor();
    await page.keyboard.press('Delete');
    await dartSection(page).waitFor({ state: 'detached' });
    assert.equal(await undoLabel(page), 'Undo delete dart');
    await page.keyboard.press('ControlOrMeta+z');
    image = await grab(page, info.ratio);
    assertMark(image, info, [40, 30], ink['canvas-internal'], 'the dart after undo', bg);
    await page.keyboard.press('ControlOrMeta+Shift+z');
    await page.keyboard.press('ControlOrMeta+z');

    // A reload keeps the dart and the pleat.
    await waitForSaved(page);
    await page.reload();
    await waitForStatus(page, '1 piece');
    await page.waitForFunction(() => document.querySelector('canvas')?.dataset.zoom, null, { timeout: 10_000 });
    const after = await canvasInfo(page);
    image = await grab(page, after.ratio);
    assertMark(image, after, [40, 30], ink['canvas-internal'], 'the dart after the reload', bg);
    await page.mouse.click(...pageXY(after, [40, 30]));
    await dartSection(page).waitFor();
    assert.equal(await value(page, 'Dart width'), 30);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Dart and Pleat with a finger and the Pencil (tickets 06, 23, 43): a tap adds the default dart, a finger drags it along its edge, the Pencil drags its apex, Cancel stops it', async () => {
    const { context, page, problems, info } = await openSquare(TOUCH_CONTEXT);
    const position = () => value(page, 'Distance from the start of the edge to the middle of the dart');
    // Fingers first (no pen mode yet). A tap on the hem with the Dart tool: the default dart.
    await page.getByRole('radio', { name: 'Dart', exact: true }).tap();
    await tapWith(page, 'touch', 31, pageXY(info, [30, 60]));
    await dartSection(page).waitFor();
    assert.equal(await value(page, 'Dart length'), 80);
    assert.equal(await undoLabel(page), 'Undo add dart');
    // A finger drag with the Dart tool pans the view and adds nothing.
    const before = await canvasInfo(page);
    await pressAndMove(page, 'touch', 32, pageXY(info, [-40, 60]), pageXY(info, [-40, 40]));
    await sendPointer(page, 'pointerup', 'touch', 32, pageXY(info, [-40, 40]));
    const at = await canvasInfo(page);
    assert.notEqual(at.originY, before.originY, 'the view panned');
    assert.equal(await undoLabel(page), 'Undo add dart');
    // The Pleat tool: a tap on the top at x = -20 adds a knife pleat (at -30 it would not fit: it takes 60 mm).
    await page.getByRole('radio', { name: 'Pleat', exact: true }).tap();
    await tapWith(page, 'touch', 33, pageXY(at, [-20, -60]));
    await field(page, 'Pleat depth').waitFor();
    assert.equal(await undoLabel(page), 'Undo add pleat');
    // Select: a tap on the dart's centre line selects it; a finger drag from there moves it 20 mm
    // along the hem (route 'edit', ticket 23).
    await page.getByRole('radio', { name: 'Select', exact: true }).tap();
    await tapWith(page, 'touch', 34, pageXY(at, [30, 30]));
    await dartSection(page).waitFor();
    assert.equal(await position(), 30);
    await pressAndMove(page, 'touch', 35, pageXY(at, [30, 30]), pageXY(at, [10, 30]));
    await sendPointer(page, 'pointerup', 'touch', 35, pageXY(at, [10, 30]));
    await afterFrames(page);
    assert.equal(await position(), 50);
    assert.equal(await undoLabel(page), 'Undo move dart');

    // The Pencil: down on the hem at x = -30, drag to the apex at (-30, 0); the overlay has Cancel meanwhile.
    await page.getByRole('radio', { name: 'Dart', exact: true }).tap();
    await pressAndMove(page, 'pen', PEN, pageXY(at, [-30, 60]), pageXY(at, [-30, 0]));
    const overlay = page.getByTestId('draft-actions');
    await overlay.getByRole('button', { name: 'Cancel', exact: true }).waitFor();
    await sendPointer(page, 'pointerup', 'pen', PEN, pageXY(at, [-30, 0]));
    await overlay.waitFor({ state: 'detached' });
    await dartSection(page).waitFor();
    assert.ok(Math.abs((await value(page, 'Dart length')) - 60) < 1.5, `length ${await value(page, 'Dart length')}`);
    assert.ok(Math.abs(await value(page, 'Dart angle')) < 2, `angle ${await value(page, 'Dart angle')}`);
    assert.equal(await undoLabel(page), 'Undo add dart');
    await shot(page, 'dart-pencil');
    // A second Pencil drag, stopped with Cancel (a finger on the overlay): no dart.
    await pressAndMove(page, 'pen', PEN, pageXY(at, [45, 60]), pageXY(at, [45, 20]));
    await overlay.getByRole('button', { name: 'Cancel', exact: true }).tap();
    await overlay.waitFor({ state: 'detached' });
    await sendPointer(page, 'pointerup', 'pen', PEN, pageXY(at, [45, 20]));
    await afterFrames(page);
    await page.getByRole('button', { name: 'Undo', exact: true }).tap();
    assert.equal(await undoLabel(page), 'Undo move dart', 'the Cancel added no dart: Undo took the Pencil dart');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('The darted bodice (ticket 47): Simulate sews its four darts closed and the garment rests on the avatar; the GPU matches the CPU', async () => {
    const CANVAS = 'canvas[aria-label="3D view canvas"]';
    const { context, page, problems } = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 15_000 });
    await openProjectFile(page, await sampleFile('darted-bodice'), 'darted-bodice.toile');
    await waitForStatus(page, '2 pieces');
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '2', CANVAS, { timeout: 30_000 });
    await shot(page, 'darted-bodice-2d');
    const seams = () => page.evaluate(() => window.__toileSimulation.seams());
    const state = (value) => page.waitForFunction(([sel, v]) => document.querySelector(sel)?.dataset.simulation === v, [CANVAS, value], { timeout: 400_000 });
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await state('running');
    const open = await seams();
    await state('rest');
    const info = await page.evaluate(() => window.__toileSimulation.info());
    const rest = await seams();
    const against = await page.evaluate(() => window.__toileSimulation.contact());
    const mm = (m) => `${(m * 1000).toFixed(2)} mm`;
    console.log(
      `      ${open.springs} sewn pairs (seams and darts); at rest after ${info.frames} frames (${(info.frames / 60).toFixed(1)} s simulated), ${info.vertices} vertices; gap max ${mm(rest.maxGap)}, mean ${mm(rest.meanGap)}; nearest to the body ${mm(against.body)}, ${against.touching} vertices touch`,
    );
    // The bodice has 40 pairs or more in its seams; each dart 8 more (its legs, not the apex).
    assert.ok(open.springs >= 60, `${open.springs} sewn pairs: the darts are sewn`);
    assert.ok(open.maxGap > 0.05, `the pieces start apart (${mm(open.maxGap)})`);
    assert.ok(info.frames < 900, `${info.frames} frames`);
    // At rest every seam and every dart is closed (a pair at most 1 mm apart), on the body.
    assert.ok(rest.maxGap < 1e-3, `a seam or a dart is ${mm(rest.maxGap)} open`);
    assert.ok(against.touching >= 10, `${against.touching} vertices touch the body`);
    assert.ok(against.body > 0, `a vertex is ${mm(-against.body)} inside the body`);
    await page.locator(CANVAS).focus();
    await page.keyboard.press('1');
    await afterFrames(page);
    await shot(page, 'darted-bodice-rest-front');
    // The GPU solver and the CPU reference after 40 frames from the first position, with the darts.
    const result = await page.evaluate(() => window.__toileSimulation.compare(40));
    console.log(`      GPU vs CPU: ${result.vertices} vertices, ${result.frames} frames: max difference ${result.maxDifference.toExponential(2)} m, max move ${(result.maxMove * 1000).toFixed(1)} mm`);
    assert.ok(result.maxMove > 0.02, `the cloth moved ${result.maxMove} m`);
    assert.equal(result.maxDifference, 0, `max difference ${result.maxDifference} m`);
    assert.deepEqual(problems, []);
    await context.close();
  });
}
