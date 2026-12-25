// Browser checks of ticket 18 (fabric library), run by browser-test.mjs with its helpers.
// window.__toileSimulation is the simulation's test hook (not in the UI): `cantilever` runs the
// cantilever lab test of ticket 25 for a library fabric on the GPU and on the CPU reference,
// `positions` reads the cloth's GPU positions.
import assert from 'node:assert/strict';
import { addFabric, openSample } from './browser-test-window.mjs';

/** 300 × 400 mm, the top edge at y = −200 (pattern y is down). */
const RECT = [[-150, -200], [150, -200], [150, 200], [-150, 200]];
const CANVAS = 'canvas[aria-label="3D view canvas"]';

export async function fabricChecks(h) {
  const { check, openPlain, openDrawing, drawPiece, waitForStatus, afterFrames, decodePng, shot, axe, waitForSaved, warm, blue } = h;

  /** A new project with the 3D view ready (device pixel ratio 1: SwiftShader is faster). */
  async function open3d() {
    const opened = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await opened.page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 15_000 });
    return opened;
  }

  const state = (page) => page.evaluate((sel) => document.querySelector(sel)?.dataset.simulation, CANVAS);
  const waitForState = (page, value, timeout = 20_000) =>
    page.waitForFunction(([sel, v]) => document.querySelector(sel)?.dataset.simulation === v, [CANVAS, value], { timeout });
  const waitForPlaced = (page, count) =>
    page.waitForFunction(([sel, n]) => document.querySelector(sel)?.dataset.placed === String(n), [CANVAS, count], { timeout: 20_000 });

  /** A new page with the sample bodice (File > Open sample): two pieces placed on the avatar. */
  async function openSampleIn3d() {
    const opened = await open3d();
    await openSample(opened.page);
    await waitForPlaced(opened.page, 2);
    return opened;
  }

  /** The 3D canvas pixels: `at(x, y)` in canvas CSS px, and its size. */
  async function picture(page) {
    await afterFrames(page);
    const box = await page.evaluate((sel) => {
      const r = document.querySelector(sel).getBoundingClientRect();
      return { left: r.left, top: r.top, width: r.width, height: r.height };
    }, CANVAS);
    const image = decodePng(await page.screenshot());
    return { box, at: (x, y) => image.at(Math.floor(box.left + x), Math.floor(box.top + y)) };
  }

  /** The pixels (every 2 CSS px) that `test` takes for the cloth's color, inside the canvas border, in its top 3/4 (a toast can cover the bottom). */
  function count(pic, test) {
    let n = 0;
    for (let y = 2; y < pic.box.height * 0.75; y += 2) {
      for (let x = 2; x < pic.box.width - 2; x += 2) if (test(pic.at(x, y))) n++;
    }
    return n;
  }
  /** Where `test` takes pixels for the cloth: their count and box, and the canvas box (for a failure message). */
  function where(pic, test) {
    const box = [Infinity, Infinity, -Infinity, -Infinity];
    let n = 0;
    let sample = null;
    for (let y = 2; y < pic.box.height * 0.75; y += 2) {
      for (let x = 2; x < pic.box.width - 2; x += 2) {
        const p = pic.at(x, y);
        if (!test(p)) continue;
        n++;
        sample ??= p;
        box[0] = Math.min(box[0], x);
        box[1] = Math.min(box[1], y);
        box[2] = Math.max(box[2], x);
        box[3] = Math.max(box[3], y);
      }
    }
    return `${n} px in x ${box[0]}–${box[2]}, y ${box[1]}–${box[3]} (first ${sample}); canvas ${JSON.stringify(pic.box)}`;
  }

  /** The first item of the Edit menu: "Undo …" and the change it reverts. */
  async function undoLabel(page) {
    await page.getByRole('button', { name: 'Edit' }).click();
    const item = await page.getByRole('menuitem', { name: /^Undo/ }).innerText();
    await page.keyboard.press('Escape');
    await page.getByRole('menu').waitFor({ state: 'detached' });
    await page.waitForFunction(() => getComputedStyle(document.body).pointerEvents !== 'none');
    return item.split('\n')[0].trim();
  }

  await check('Fabric (ticket 18): the cantilever lab test of a library fabric on the GPU agrees with the CPU reference', async () => {
    const { context, page, problems } = await open3d();
    // Cotton poplin (the default fabric), a warp strip, 5 s: two starts, bent less and more.
    const result = await page.evaluate(() => window.__toileSimulation.cantilever('cotton-poplin', true, 300));
    const text = (a) => a.map((v) => `${v.toFixed(2)}°`).join(' / ');
    console.log(
      `      cantilever ${result.preset}: c ${result.bendingLength.toFixed(1)} mm, h ${result.edge.toFixed(2)} mm, ${result.vertices} vertices, ` +
        `${result.frames} frames: GPU ${text(result.gpu)}, CPU ${text(result.cpu)}; expected ${result.expected.toFixed(2)}° (ASTM 41.5°)`,
    );
    for (let i = 0; i < 2; i++) {
      assert.ok(Math.abs(result.gpu[i] - result.cpu[i]) < 0.3, `GPU ${result.gpu[i]} against CPU ${result.cpu[i]}`);
    }
    assert.ok(Math.abs(result.gpu[0] - result.gpu[1]) < 0.5, `the two starts meet: ${text(result.gpu)}`);
    const angle = (result.gpu[0] + result.gpu[1]) / 2;
    assert.ok(Math.abs(angle - result.expected) < 3, `${angle}° against ${result.expected}°`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Fabric (ticket 18): a library fabric on a piece; its color in 3D; a heavy and a light fabric drape differently; undo; saved', async () => {
    const { context, page, problems } = await open3d();
    for (let i = 0; i < 2; i++) await page.keyboard.press('-');
    await drawPiece(page, RECT);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    const box = await page.locator('[data-point="torso-front"]').boundingBox({ timeout: 10_000 });
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    await waitForPlaced(page, 1);

    // The default fabric, then Denim from the library on the selected piece.
    const fabricSelect = page.getByRole('combobox', { name: 'Fabric', exact: true });
    assert.match(await fabricSelect.innerText(), /Default fabric \(Cotton poplin\)/);
    await addFabric(page, 'Denim');
    assert.match(await fabricSelect.innerText(), /Denim/);
    assert.equal(await undoLabel(page), 'Undo add fabric');
    assert.equal(await page.getByRole('spinbutton', { name: 'Weight', exact: true }).inputValue(), '340.0');
    assert.match(await page.getByTestId('bending-length').innerText(), /Bending length: 36\.3 mm \(warp\), 32\.0 mm \(weft\)\./);
    await axe(page, 'fabric inspector');
    await shot(page, 'fabric-inspector');

    // Not selected (no selection tint): the placed piece shows in indigo, not in ecru.
    await page.evaluate(() => document.activeElement?.blur());
    await page.keyboard.press('Escape');
    await page.getByTestId('bending-length').waitFor({ state: 'detached' });
    const placed = await picture(page);
    console.log(`      placed piece: ${count(placed, blue)} blue px, ${count(placed, warm)} warm px`);
    assert.ok(count(placed, blue) > 400, `the denim piece shows in its color (${count(placed, blue)} px)`);

    // Drape in denim to rest, then in silk satin (a new fabric from the library): the cloth is
    // built again with the new fabric and rests in another shape.
    const simulate = page.getByRole('button', { name: 'Simulate', exact: true });
    await simulate.click();
    await waitForState(page, 'rest', 120_000);
    const denim = await page.evaluate(() => window.__toileSimulation.positions());
    const denimPicture = await picture(page);
    assert.ok(count(denimPicture, blue) > 400, `the denim cloth shows in its color (${count(denimPicture, blue)} px)`);
    await shot(page, 'fabric-denim');

    // Another fabric while the cloth rests (ticket 30): it goes on from where it is, with the new
    // fabric, and rests in another shape.
    await page.getByRole('treeitem', { name: 'Piece 1' }).click();
    const builds = (await page.evaluate(() => window.__toileSimulation.info())).builds;
    await addFabric(page, 'Silk satin');
    assert.match(await fabricSelect.innerText(), /Silk satin/);
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 10_000 });
    assert.ok((await page.evaluate(() => window.__toileSimulation.info())).carried, 'the cloth went on from its state');
    const going = await page.evaluate(() => window.__toileSimulation.positions());
    let jump = 0;
    for (let i = 0; i < going.length; i += 4) {
      jump = Math.max(jump, Math.hypot(going[i] - denim[i], going[i + 1] - denim[i + 1], going[i + 2] - denim[i + 2]));
    }
    assert.ok(jump < 0.002, `the cloth jumped ${jump} m at the change`);
    await page.waitForFunction(() => window.__toileSimulation.info().frames > 20, null, { timeout: 30_000 });
    await waitForState(page, 'rest', 120_000);
    const silk = await page.evaluate(() => window.__toileSimulation.positions());
    assert.equal(silk.length, denim.length, 'the same mesh');
    let max = 0;
    let sum = 0;
    for (let i = 0; i < silk.length; i += 4) {
      const d = Math.hypot(silk[i] - denim[i], silk[i + 1] - denim[i + 1], silk[i + 2] - denim[i + 2]);
      max = Math.max(max, d);
      sum += d;
    }
    console.log(`      denim against silk satin at rest: ${silk.length / 4} vertices, max distance ${(max * 1000).toFixed(1)} mm, mean ${((sum / (silk.length / 4)) * 1000).toFixed(1)} mm`);
    assert.ok(max > 0.002, `the drapes differ by ${max} m at most`);
    await shot(page, 'fabric-silk');

    // A color from the swatches: the cloth takes it at once, without a new build.
    const frames = (await page.evaluate(() => window.__toileSimulation.info())).frames;
    const champagne = await picture(page);
    assert.ok(count(champagne, blue) < 100, `the silk is not blue: ${where(champagne, blue)}`);
    await page.getByRole('button', { name: 'Navy #1f2a44' }).click();
    assert.equal(await page.getByRole('button', { name: 'Navy #1f2a44' }).getAttribute('aria-pressed'), 'true');
    await page.waitForFunction(() => {
      const c = document.querySelector('canvas[aria-label="3D view canvas"]');
      return c?.dataset.simulation === 'rest';
    });
    const navy = await picture(page);
    assert.ok(count(navy, blue) > 400, `the cloth is navy now: ${where(navy, blue)}`);
    assert.equal(await state(page), 'rest', 'a color change does not build the cloth again');
    assert.equal((await page.evaluate(() => window.__toileSimulation.info())).frames, frames);

    // Undo: the silk's own color again.
    assert.equal(await undoLabel(page), 'Undo change fabric color');
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    assert.equal(await page.getByRole('button', { name: 'Champagne #e8dcc8' }).getAttribute('aria-pressed'), 'true');

    // Saved with the project: after a reload the piece has the silk satin.
    await waitForSaved(page);
    await page.reload();
    await waitForStatus(page, '1 piece');
    await page.getByRole('treeitem', { name: 'Piece 1' }).click();
    assert.match(await page.getByRole('combobox', { name: 'Fabric', exact: true }).innerText(), /Silk satin/);
    assert.equal(await page.getByRole('spinbutton', { name: 'Weight', exact: true }).inputValue(), '81.8');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Fabric from the pieces list (ticket 37): two pieces, Denim from the list menu; the inspector and the 3D view show it on both; keyboard; axe', async () => {
    const { context, page, problems } = await open3d();
    for (let i = 0; i < 2; i++) await page.keyboard.press('-');
    await drawPiece(page, RECT);
    await waitForStatus(page, '1 piece');
    await drawPiece(page, [[170, -100], [240, -100], [240, 100], [170, 100]]);
    await waitForStatus(page, '2 pieces');
    await page.keyboard.press('v');
    for (const [name, point] of [['Piece 1', 'torso-front'], ['Piece 2', 'hips-front']]) {
      await page.getByRole('treeitem', { name }).click();
      const box = await page.locator(`[data-point="${point}"]`).boundingBox({ timeout: 10_000 });
      await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    }
    await waitForPlaced(page, 2);

    // Each row has the fabric in its name and a swatch.
    const rows = page.getByRole('tree', { name: 'Pieces' }).getByRole('treeitem');
    assert.deepEqual(await rows.evaluateAll((els) => els.map((el) => el.getAttribute('aria-label'))), [
      'Piece 1, Cotton poplin',
      'Piece 2, Cotton poplin',
    ]);
    assert.equal(await page.locator('.tl-tree__swatch').count(), 2);

    // Select both: the menu opens from the keyboard (Shift + F10); the arrows open the submenu.
    await page.getByRole('treeitem', { name: 'Piece 1' }).click();
    await page.getByRole('treeitem', { name: 'Piece 2' }).click({ modifiers: ['Control'] });
    await page.getByRole('treeitem', { name: 'Piece 2' }).focus();
    await page.keyboard.press('Shift+F10');
    const trigger = page.getByRole('menuitem', { name: 'Fabric', exact: true });
    await trigger.waitFor();
    // Opened from the keyboard, the menu gives its first item (Fabric) the focus; the arrows move
    // to the next item (Layer, ticket 46) and back.
    const focused = (item) => item.evaluate((el) => el === document.activeElement);
    await page.waitForFunction(() => document.activeElement?.closest('[role="menu"]') != null && document.activeElement.getAttribute('role') === 'menuitem');
    assert.equal(await focused(trigger), true, 'the Fabric item has the focus');
    await page.keyboard.press('ArrowDown');
    assert.equal(await focused(page.getByRole('menuitem', { name: 'Layer', exact: true })), true, 'the Layer item has the focus');
    await page.keyboard.press('ArrowUp');
    assert.equal(await focused(trigger), true, 'the Fabric item has the focus again');
    await page.keyboard.press('ArrowRight');
    // Ticket 45: the library is one submenu per family ("Heavy wovens" has Denim).
    await page.getByRole('menuitem', { name: 'Heavy wovens', exact: true }).waitFor();
    assert.ok(await page.getByRole('menuitemcheckbox', { name: 'Default fabric (Cotton poplin)' }).isVisible());
    await page.keyboard.press('ArrowDown');
    assert.equal(await page.evaluate(() => document.activeElement?.closest('[data-context-menu-sub-content]') != null), true, 'the arrows move in the submenu');
    await axe(page, 'fabric submenu of the pieces list');
    await shot(page, 'fabric-submenu');
    await page.keyboard.press('ArrowLeft');
    await page.getByRole('menuitem', { name: 'Heavy wovens', exact: true }).waitFor({ state: 'detached' });
    assert.equal(await trigger.evaluate((el) => el === document.activeElement), true, 'Left closes the submenu and returns to Fabric');
    await page.keyboard.press('Escape');
    // The menu and its submenu close together (ticket 62: they fade out): wait for both.
    await page.waitForFunction(() => !document.querySelector('[role="menu"]'));
    await page.waitForFunction(() => getComputedStyle(document.body).pointerEvents !== 'none');

    // Right click on a selected row: Denim from the library on both pieces.
    const before = await picture(page);
    assert.ok(count(before, blue) < 100, `no blue before: ${where(before, blue)}`);
    await page.getByRole('treeitem', { name: 'Piece 2' }).click({ button: 'right' });
    await page.getByRole('menuitem', { name: 'Fabric', exact: true }).click();
    await page.getByRole('menuitem', { name: 'Heavy wovens', exact: true }).click();
    await page.getByRole('menuitem', { name: 'Denim', exact: true }).click();
    await page.getByRole('menu').first().waitFor({ state: 'detached' });
    await page.waitForFunction(() => getComputedStyle(document.body).pointerEvents !== 'none');
    assert.equal(await undoLabel(page), 'Undo add fabric');

    // The list: both rows say Denim. The inspector: both pieces selected show Denim.
    assert.deepEqual(await rows.evaluateAll((els) => els.map((el) => el.getAttribute('aria-label'))), ['Piece 1, Denim', 'Piece 2, Denim']);
    const fabricSelect = page.getByRole('combobox', { name: 'Fabric', exact: true });
    assert.match(await fabricSelect.innerText(), /Denim/);
    for (const name of ['Piece 1', 'Piece 2']) {
      await page.getByRole('treeitem', { name }).click();
      assert.match(await fabricSelect.innerText(), /Denim/, `${name} has Denim in the inspector`);
    }
    // The 3D view: both pieces are blue (one fabric, so one color).
    await page.evaluate(() => document.activeElement?.blur());
    await page.keyboard.press('Escape');
    await page.getByTestId('bending-length').waitFor({ state: 'detached' });
    const after = await picture(page);
    console.log(`      two denim pieces: ${count(after, blue)} blue px`);
    assert.ok(count(after, blue) > 800, `both pieces show in denim: ${where(after, blue)}`);

    // One undo step puts the default fabric back on both.
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    assert.deepEqual(await rows.evaluateAll((els) => els.map((el) => el.getAttribute('aria-label'))), [
      'Piece 1, Cotton poplin',
      'Piece 2, Cotton poplin',
    ]);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Fabric (ticket 30): the sample bodice at rest goes on from its shape in Denim, then Silk satin; GPU and CPU agree', async () => {
    const { context, page, problems } = await openSampleIn3d();
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForState(page, 'rest', 240_000);
    const hook = (fn) => page.evaluate(fn);

    /** One step of the check: the fabric on both pieces, the largest move at the change, the time to the new rest. */
    async function change(name) {
      const before = await hook(() => window.__toileSimulation.slots());
      const builds = (await hook(() => window.__toileSimulation.info())).builds;
      // The page is hidden until the new cloth is read: the cloth does not step, so what is read
      // is the cloth as the change built it.
      const visibility = (value) =>
        page.evaluate((v) => {
          Object.defineProperty(document, 'visibilityState', { value: v, configurable: true });
          document.dispatchEvent(new Event('visibilitychange'));
        }, value);
      await visibility('hidden');
      const started = Date.now();
      // Both pieces, in one change.
      await page.getByRole('treeitem', { name: /Front/ }).first().click();
      await page.getByRole('treeitem', { name: /Back/ }).first().click({ modifiers: ['Shift'] });
      await addFabric(page, name);
      await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 20_000 });
      const after = await hook(() => window.__toileSimulation.slots());
      const info = await hook(() => window.__toileSimulation.info());
      assert.ok(info.carried, `the cloth went on from its state (${name})`);
      assert.equal(after.positions.length, before.positions.length, 'the same mesh');
      let move = 0;
      for (let i = 0; i < after.positions.length; i++) move = Math.max(move, Math.abs(after.positions[i] - before.positions[i]));
      const rested = await hook(() => window.__toileSimulation.positions());
      await visibility('visible');
      await page.waitForFunction(() => window.__toileSimulation.info().frames > 10, null, { timeout: 30_000 });
      await waitForState(page, 'rest', 300_000);
      const took = Date.now() - started;
      const settled = await hook(() => window.__toileSimulation.positions());
      let shape = 0;
      for (let i = 0; i < settled.length; i += 4) {
        shape = Math.max(shape, Math.hypot(settled[i] - rested[i], settled[i + 1] - rested[i + 1], settled[i + 2] - rested[i + 2]));
      }
      const gaps = await hook(() => window.__toileSimulation.seams());
      const contact = await hook(() => window.__toileSimulation.contact());
      return { name, move, frames: info.frames, took, shape, carried: info.carried, maxGap: gaps.maxGap, body: contact.body };
    }

    const steps = [];
    for (const name of ['Denim', 'Silk satin']) {
      const step = await change(name);
      steps.push(step);
      // GPU against CPU after the last change (compare puts the cloth back at its first position).
      const last = name === 'Silk satin';
      const compared = last ? await hook(() => window.__toileSimulation.compare(40)) : null;
      console.log(
        `      ${name}: largest move at the change ${(step.move * 1000).toFixed(3)} mm (read before the first step), ${(step.took / 1000).toFixed(1)} s to the new rest, ` +
          `settled ${(step.shape * 1000).toFixed(1)} mm from where it was, seam gap ${(step.maxGap * 1000).toFixed(2)} mm; ` +
          `${compared ? `GPU against CPU ${compared.maxDifference.toExponential(2)} m after ${compared.frames} frames` : ''}`,
      );
      assert.equal(step.frames, 0, 'the cloth did not step');
      assert.ok(step.move < 1e-6, `the cloth moved ${step.move} m at the change to ${name}`);
      assert.ok(step.shape > 0.003, `the cloth did not settle to a new shape in ${name} (${step.shape} m)`);
      assert.ok(step.maxGap < 1.5e-3, `a seam is ${step.maxGap} m open in ${name}`);
      assert.ok(step.body > 0, `a vertex is inside the body in ${name}`);
      if (compared) assert.ok(compared.maxDifference < 1e-3, `GPU against CPU: ${compared.maxDifference} m`);
    }
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Fabric (ticket 45): the library has a heading per fabric type and a search field; Linen, Polyester chiffon and Cotton fleece from it simulate on the sample bodice, the last to rest', async () => {
    const { context, page, problems } = await openSampleIn3d();
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await page.waitForFunction(() => window.__toileSimulation.info().frames > 10, null, { timeout: 60_000 });
    await page.getByRole('treeitem', { name: /Front/ }).first().click();
    await page.getByRole('treeitem', { name: /Back/ }).first().click({ modifiers: ['Shift'] });

    // The open list: the five headings in order, every preset, the search field with the focus (a mouse opened it).
    const library = page.getByRole('button', { name: 'Add fabric', exact: true });
    await library.click();
    const list = page.getByRole('listbox', { name: 'Add fabric' });
    const search = page.getByRole('combobox', { name: 'Search' });
    await search.waitFor();
    await page.waitForFunction(() => document.activeElement?.matches('input[type="search"]'), null, { timeout: 5_000 });
    const text = (await list.innerText()).replace(/\s+/g, ' ');
    const headings = ['Light wovens', 'Medium wovens', 'Knits', 'Suiting and wool', 'Heavy wovens', 'Leather and quilted cloth'];
    const at = headings.map((f) => text.indexOf(f));
    assert.ok(at.every((i, n) => i >= 0 && (n === 0 || i > at[n - 1])), `the headings in order: ${text}`);
    const presets = await list.getByRole('option').count();
    assert.ok(presets >= 33, `${presets} presets`);
    await axe(page, 'the Add fabric picker with its search field');
    await shot(page, 'library-search');

    /** Puts the library preset `name` on both pieces from the search field; the cloth goes on in it. */
    async function put(name, query, keyboard) {
      const hook = (fn) => page.evaluate(fn);
      const builds = (await hook(() => window.__toileSimulation.info())).builds;
      if (!(await search.isVisible().catch(() => false))) await library.click();
      await search.fill(query);
      await list.getByRole('option', { name, exact: true }).waitFor();
      assert.equal(await list.getByRole('option').count(), 1, `"${query}" finds only ${name}`);
      if (keyboard) await page.keyboard.press('Enter');
      else await list.getByRole('option', { name, exact: true }).click();
      await list.waitFor({ state: 'detached' });
      await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 20_000 });
      await page.waitForFunction(() => window.__toileSimulation.info().frames > 10, null, { timeout: 30_000 });
      assert.match(await page.getByRole('combobox', { name: 'Fabric', exact: true }).innerText(), new RegExp(name));
    }
    // Letter case does not count; Enter takes the first option that is left.
    await put('Linen', 'LINEN', true);
    await put('Polyester chiffon', 'chiffon', false);
    await put('Cotton fleece', 'fleece', false);
    const started = Date.now();
    await waitForState(page, 'rest', 300_000);
    const gaps = await page.evaluate(() => window.__toileSimulation.seams());
    console.log(`      Cotton fleece: at rest after ${((Date.now() - started) / 1000).toFixed(1)} s, seam gap ${(gaps.maxGap * 1000).toFixed(2)} mm`);
    assert.ok(gaps.maxGap < 1.5e-3, `a seam is ${gaps.maxGap} m open`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Fabric (v2 ticket 36): a quilted fabric has a pattern and a cell size that the 3D view shows; undo; leather; axe', async () => {
    // In WebGL2: a screenshot does not hold the WebGPU canvas on every machine without a GPU.
    const { context, page, problems } = await openPlain(undefined, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1, hasTouch: true });
    await page.getByRole('button', { name: 'New project' }).first().click();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 60_000 });
    await openSample(page);
    await waitForPlaced(page, 2);
    await page.getByRole('treeitem', { name: /Front/ }).first().click();
    await page.getByRole('treeitem', { name: /Back/ }).first().click({ modifiers: ['Shift'] });
    const pattern = page.getByRole('combobox', { name: 'Quilt pattern' });
    await addFabric(page, 'Leather');
    assert.equal(await pattern.count(), 0, 'no quilting for a leather');
    await addFabric(page, 'Quilted');
    assert.match(await pattern.innerText(), /Diamonds/);
    const size = page.getByRole('spinbutton', { name: 'Cell size' });
    assert.equal(await size.inputValue(), '60');
    /** The canvas's pixels, as one number for each. */
    const look = async () => {
      const pic = await picture(page);
      const pixels = [];
      for (let y = 2; y < pic.box.height * 0.75; y += 2) {
        for (let x = 2; x < pic.box.width - 2; x += 2) pixels.push(pic.at(x, y).slice(0, 3).join());
      }
      return pixels;
    };
    const changed = (a, b) => a.filter((pixel, i) => pixel !== b[i]).length;
    const diamonds = await look();
    await pattern.click();
    await page.getByRole('option', { name: 'Channels' }).click();
    const channels = await look();
    assert.ok(changed(diamonds, channels) > 500, `the view shows the channels: ${changed(diamonds, channels)} px`);
    assert.equal(await undoLabel(page), 'Undo change quilt');
    await size.fill('120');
    await size.press('Enter');
    assert.ok(changed(channels, await look()) > 500, 'the view shows the larger cells');
    await page.keyboard.press('Control+z');
    await page.waitForFunction(() => document.querySelector('[aria-label="Cell size"]')?.value === '60');
    // By keyboard: the controls keep the focus after each change.
    const focused = (locator) => locator.evaluate((element) => element === document.activeElement);
    await pattern.focus();
    await page.keyboard.press('Enter');
    await page.getByRole('option', { name: 'Channels' }).waitFor();
    await page.keyboard.press('ArrowUp');
    await page.keyboard.press('Enter');
    await page.getByRole('option', { name: 'Diamonds' }).waitFor({ state: 'detached' });
    assert.doesNotMatch(await pattern.innerText(), /Channels/);
    assert.ok(await focused(pattern), 'the pattern keeps the focus');
    await size.focus();
    await page.keyboard.press('Control+a');
    await page.keyboard.type('100');
    await page.keyboard.press('Enter');
    assert.equal(await size.inputValue(), '100');
    assert.ok(await focused(size), 'the cell size keeps the focus');
    // By touch.
    await pattern.tap();
    await page.getByRole('option', { name: 'Diamonds' }).tap();
    await page.getByRole('option', { name: 'Diamonds' }).waitFor({ state: 'detached' });
    assert.match(await pattern.innerText(), /Diamonds/);
    await size.tap();
    await size.fill('70');
    await size.press('Enter');
    assert.equal(await size.inputValue(), '70');
    await axe(page, 'the Fabric panel of a quilted fabric');
    await shot(page, 'quilted');
    assert.deepEqual(problems, []);
    await context.close();
  });
}
