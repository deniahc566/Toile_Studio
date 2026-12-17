// Browser checks of ticket 33 (the fit map), run by browser-test.mjs with its helpers.
// The fit map colors the cloth by its strain (the larger stretch along the warp or the weft, %):
// the GPU computes it in each frame from the solver's positions; window.__toileFitMap is its test
// hook (not in the UI): the GPU's and the CPU reference's strain of the cloth now, with where each
// slot is on the canvas, and the same for a known stretched strip. The tight garment is the sample
// bodice made narrower (all widths × 0.75, File > Open file): at rest it is tight at the bust and
// the hips and fits at the waist.
import assert from 'node:assert/strict';

const CANVAS = 'canvas[aria-label="3D view canvas"]';
/** The width of the narrow bodice, as a part of the sample's. */
const NARROW = 0.75;

/** The sample project with each piece narrower: x × `factor` about the piece's middle. */
export function narrowed(file, factor) {
  const project = JSON.parse(file);
  project.project.name = 'Narrow bodice';
  for (const piece of project.project.pieces) {
    const xs = Object.values(piece.points).map((p) => p.x);
    const middle = (Math.min(...xs) + Math.max(...xs)) / 2;
    for (const p of Object.values(piece.points)) p.x = middle + (p.x - middle) * factor;
    // The curve handles are offsets from their points.
    for (const segment of piece.outline) {
      for (const key of ['ctrl1', 'ctrl2']) if (segment.curve[key]) segment.curve[key].x *= factor;
    }
  }
  return project;
}

export async function fitMapChecks(h) {
  const { check, openDrawing, waitForStatus, afterFrames, decodePng, shot, axe } = h;

  /** A new project with the 3D view ready. */
  async function open3d(contextOptions = {}) {
    // Device pixel ratio 1: SwiftShader draws the 3D view on the CPU, 4 × fewer pixels is faster.
    const opened = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1, ...contextOptions });
    await opened.page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 15_000 });
    await opened.page.waitForFunction(() => window.__toileFitMap !== undefined, null, { timeout: 10_000 });
    return opened;
  }

  /** File > `item`: the downloaded file's text. */
  async function download(page, item) {
    await page.getByRole('button', { name: 'File' }).click();
    const [file] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), page.getByRole('menuitem', { name: item, exact: true }).click()]);
    const chunks = [];
    for await (const chunk of await file.createReadStream()) chunks.push(chunk);
    return Buffer.concat(chunks);
  }

  /** The narrow bodice: File > Open sample, Export project, then File > Open file with it narrower. */
  async function openNarrowBodice(page) {
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: 'Open sample' }).click();
    await waitForStatus(page, '2 pieces');
    const sample = await download(page, 'Export project');
    const chooser = page.waitForEvent('filechooser');
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: /Open file/ }).click();
    const buffer = Buffer.from(JSON.stringify(narrowed(sample.toString('utf8'), NARROW)));
    await (await chooser).setFiles({ name: 'narrow-bodice.toile', mimeType: 'application/json', buffer });
    await waitForStatus(page, '2 pieces');
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '2', CANVAS, { timeout: 30_000 });
  }

  /** Closes the messages (the storage warning can cover the legend in the pictures). */
  async function closeMessages(page) {
    await page.getByRole('button', { name: 'Close message' }).first().click({ timeout: 2000 }).catch(() => {});
  }

  const fitButton = (page) => page.getByRole('button', { name: 'Fit map', exact: true });
  const legend = (page) => page.getByTestId('fit-legend');
  const cloth = (page) => page.evaluate(() => window.__toileFitMap.cloth());

  async function simulateToRest(page) {
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'running', CANVAS, { timeout: 30_000 });
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'rest', CANVAS, { timeout: 240_000 });
  }

  /** The 3D canvas as pixels, `at(x, y)` in canvas CSS px. */
  async function picture(page) {
    await afterFrames(page);
    const box = await page.evaluate((sel) => {
      const r = document.querySelector(sel).getBoundingClientRect();
      return { left: r.left, top: r.top, width: r.width, height: r.height, ratio: window.devicePixelRatio };
    }, CANVAS);
    const image = decodePng(await page.screenshot());
    return { box, at: (x, y) => image.at(Math.floor((box.left + x) * box.ratio), Math.floor((box.top + y) * box.ratio)) };
  }

  /**
   * How the map draws the cloth around a canvas point (7 × 7 CSS px): 'ok' when no pixel has the
   * hatching or the warmer colors of the tight end (all pixels near the pale ok colors: blue at
   * least 0.68 of red), else 'marked' (tight or over: the colors past map-0's half way to map-1,
   * or the ink or paper lines). Colors only are compared as ratios, as the light changes them.
   */
  function look(p, [x, y]) {
    let marked = 0;
    let count = 0;
    for (let dy = -3; dy <= 3; dy++) {
      for (let dx = -3; dx <= 3; dx++) {
        const [r, g, b] = p.at(x + dx, y + dy);
        count++;
        // Ink lines (map-4, dark blue), the madder and plum colors (map-2, map-3), or ochre (map-1).
        if (b > r || b < 0.62 * r || g < 0.8 * r) marked++;
      }
    }
    return { marked: marked / count };
  }

  await check('Fit map (ticket 33): the GPU strain is the CPU reference\'s on known stretched strips', async () => {
    const { context, page, problems } = await open3d();
    const cases = [
      [8, 2, 0, false],
      [5, 12, 30, false],
      [-1, 0, 90, false],
      [3.5, -0.5, 45, false],
      [15, 0, 30, true],
    ];
    for (const [warp, weft, grain, ramp] of cases) {
      const strip = await page.evaluate((args) => window.__toileFitMap.strip(...args), [warp, weft, grain, ramp]);
      assert.ok(strip.slots > 50, `${strip.slots} slots`);
      assert.equal(strip.gpu.length, strip.slots);
      assert.equal(strip.cpu.length, strip.slots);
      const difference = Math.max(...strip.gpu.map((g, i) => Math.abs(g - strip.cpu[i])));
      const [low, high] = [Math.min(...strip.gpu), Math.max(...strip.gpu)];
      console.log(`      strip warp ${warp} %, weft ${weft} %, grain ${grain}°${ramp ? ', ramp' : ''}: ${strip.slots} slots, GPU ${low.toFixed(3)} to ${high.toFixed(3)} %, GPU − CPU at most ${difference.toExponential(1)} %`);
      assert.ok(difference < 1e-3, `GPU and CPU differ by ${difference} %`);
      if (ramp) {
        // The stretch grows from 0 to `warp` along the strip: the slots go from fits to too tight.
        assert.ok(low >= -0.05 && low < 1, `lowest ${low}`);
        assert.ok(high > warp * 0.9 && high <= warp + 0.05, `highest ${high}`);
      } else {
        assert.ok(Math.abs(low - strip.expected) < 0.02 && Math.abs(high - strip.expected) < 0.02, `${low} to ${high}, not ${strip.expected}`);
      }
    }
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Fit map (ticket 33): off by default; the 3D pane button and View > Fit map switch it; the legend shows the scale in % and the three levels; kept after a reload', async () => {
    const { context, page, problems } = await open3d();
    assert.equal(await fitButton(page).getAttribute('aria-pressed'), 'false');
    assert.equal(await legend(page).count(), 0, 'no legend when the map is off');
    assert.equal(await page.locator(CANVAS).getAttribute('data-fit-map'), null);
    await page.getByRole('button', { name: 'View' }).click();
    const item = page.getByRole('menuitemcheckbox', { name: 'Fit map' });
    assert.equal(await item.getAttribute('aria-checked'), 'false');
    await item.click();
    await page.getByRole('menu').waitFor({ state: 'detached' });
    assert.equal(await fitButton(page).getAttribute('aria-pressed'), 'true');
    assert.equal(await page.locator(CANVAS).getAttribute('data-fit-map'), '');
    assert.equal((await cloth(page)).on, true, 'the canvas draws the map');
    await legend(page).waitFor();
    const text = (await legend(page).innerText()).replace(/\s+/g, ' ').trim();
    assert.match(text, /^Strain %/);
    assert.match(text, /0 5 10 15 20/);
    assert.match(text, /Fits less than 3 % Tight 3 to 10 % Too tight more than 10 %/);
    assert.match(text, /Start the simulation to see the strain\./);
    // The legend is in the 3D pane, at its bottom right.
    const pane = await page.locator(CANVAS).boundingBox();
    const box = await legend(page).boundingBox();
    assert.ok(box.x + box.width <= pane.x + pane.width && box.y + box.height <= pane.y + pane.height, 'in the 3D view');
    const [right, bottom] = [pane.x + pane.width - (box.x + box.width), pane.y + pane.height - (box.y + box.height)];
    assert.ok(right >= 0 && right < 24 && bottom >= 0 && bottom < 24, `at the bottom right (${right}, ${bottom} px from the corner)`);
    await page.getByRole('button', { name: 'View' }).click();
    assert.equal(await page.getByRole('menuitemcheckbox', { name: 'Fit map' }).getAttribute('aria-checked'), 'true');
    await page.keyboard.press('Escape');
    await page.getByRole('menu').waitFor({ state: 'detached' });
    // Kept on this device: on after a reload; off again with the button, and after the next reload.
    await page.reload();
    await waitForStatus(page, '0 pieces');
    await page.waitForFunction(() => window.__toileFitMap !== undefined, null, { timeout: 10_000 });
    assert.equal(await fitButton(page).getAttribute('aria-pressed'), 'true');
    await legend(page).waitFor();
    await fitButton(page).click();
    assert.equal(await legend(page).count(), 0);
    assert.equal(await page.locator(CANVAS).getAttribute('data-fit-map'), null);
    await page.reload();
    await waitForStatus(page, '0 pieces');
    assert.equal(await fitButton(page).getAttribute('aria-pressed'), 'false');
    assert.deepEqual(problems, []);
    await context.close();
  });

  for (const [density, options] of [
    ['compact', {}],
    ['touch', { viewport: { width: 1180, height: 820 }, hasTouch: true }],
  ]) {
    await check(`Fit map (ticket 33): the legend in both themes, ${density} density; axe finds no problem`, async () => {
      const { context, page, problems } = await open3d(options);
      assert.equal(await page.evaluate(() => document.documentElement.dataset.density), density);
      await fitButton(page).click();
      await legend(page).waitFor();
      for (const theme of ['Light', 'Dark']) {
        await page.getByRole('radio', { name: theme }).click();
        await page.waitForFunction((t) => document.documentElement.dataset.theme === t, theme.toLowerCase());
        await axe(page, `fit map legend, ${theme.toLowerCase()}, ${density}`);
        await closeMessages(page);
        await shot(page, `fit-legend-${theme.toLowerCase()}-${density}`);
      }
      assert.deepEqual(problems, []);
      await context.close();
    });
  }

  /** Installs a count of GPU reads (mapAsync of buffers larger than the 16-byte motion reading) in window.__toileMaps. */
  async function countReads(page) {
    await page.evaluate(() => {
      if (!window.__toileMapAsync) {
        window.__toileMapAsync = GPUBuffer.prototype.mapAsync;
        GPUBuffer.prototype.mapAsync = function (...args) {
          if (this.size > 64) window.__toileMaps += 1;
          return window.__toileMapAsync.apply(this, args);
        };
      }
      window.__toileMaps = 0;
    });
  }
  const frames = (page) => page.evaluate(() => window.__toileSimulation.info().frames);
  /**
   * Waits for `count` simulated frames (the count starts again when a cloth at rest wakes), or
   * until the cloth comes to rest (also when a drag holds it still).
   */
  async function waitFrames(page, count) {
    await page.evaluate(() => {
      window.__toileFitFrames = { last: window.__toileSimulation.info().frames, total: 0 };
    });
    await page.waitForFunction(
      (n) => {
        const now = window.__toileSimulation.info().frames;
        const seen = window.__toileFitFrames;
        seen.total += now >= seen.last ? now - seen.last : now;
        seen.last = now;
        return seen.total >= n || (seen.total > 0 && window.__toileSimulation.info().state === 'rest');
      },
      count,
      { timeout: 60_000, polling: 100 },
    );
  }

  /** The canvas pixels (every 2 CSS px) in the warm colors of tight and over (map-1 to map-3, lit). */
  function tightPixels(p) {
    let count = 0;
    for (let y = 0; y < p.box.height; y += 2) {
      for (let x = 0; x < p.box.width; x += 2) {
        const [r, , b] = p.at(x, y);
        if (r > 100 && b < 0.62 * r) count++;
      }
    }
    return count;
  }

  await check('Fit map (ticket 33, 30): after a grainline change the cloth goes on and the map\'s strains are the CPU reference\'s', async () => {
    const { context, page, problems } = await open3d();
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: 'Open sample' }).click();
    await waitForStatus(page, '2 pieces');
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '2', CANVAS, { timeout: 30_000 });
    await closeMessages(page);
    await fitButton(page).click();
    await legend(page).waitFor();
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await page.waitForFunction(() => window.__toileSimulation?.info().frames >= 40, null, { timeout: 120_000 });
    await page.getByRole('button', { name: 'Pause simulation' }).click();
    const builds = (await page.evaluate(() => window.__toileSimulation.info())).builds;
    await page.getByRole('treeitem', { name: /Front/ }).first().click();
    const angle = page.getByRole('spinbutton', { name: 'Grain angle', exact: true });
    await angle.fill('45');
    await page.keyboard.press('Enter');
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 30_000 });
    assert.ok((await page.evaluate(() => window.__toileSimulation.info())).carried, 'the cloth went on from its state');
    await afterFrames(page);
    const now = await cloth(page);
    assert.ok(now.on, 'the canvas draws the map');
    const difference = Math.max(...now.gpu.map((g, i) => Math.abs(g - now.cpu[i])));
    console.log(`      grainline 45°: ${now.gpu.length} slots, GPU − CPU strain at most ${difference.toExponential(1)} %`);
    assert.ok(difference < 1e-3, `GPU and CPU strain differ by ${difference} %`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Fit map (ticket 33): the narrow bodice: the map runs with the cloth, at rest it is tight or too tight where it is stretched and fits elsewhere (GPU = CPU), a drag stretches it; the glTF export does not change', async () => {
    const { context, page, problems } = await open3d();
    await openNarrowBodice(page);
    await closeMessages(page);
    await fitButton(page).click();
    await legend(page).waitFor();
    await page.locator(CANVAS).focus();
    await page.keyboard.press('1');

    // Running: the map is drawn in each frame from the solver's positions, with no reads back.
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'running', CANVAS, { timeout: 30_000 });
    await waitFrames(page, 20);
    await countReads(page);
    const early = await picture(page);
    await waitFrames(page, 30);
    assert.equal(await page.evaluate(() => window.__toileMaps), 0, 'no reads of the cloth or the strain while the map runs');
    const later = await picture(page);
    await shot(page, 'fit-map-running');
    let changed = 0;
    for (let y = 0; y < early.box.height; y += 4) {
      for (let x = 0; x < early.box.width; x += 4) {
        const [a, b] = [early.at(x, y), later.at(x, y)];
        if (Math.abs(a[0] - b[0]) + Math.abs(a[1] - b[1]) + Math.abs(a[2] - b[2]) > 30) changed++;
      }
    }
    console.log(`      running: ${changed} of ${Math.floor(early.box.width / 4) * Math.floor(early.box.height / 4)} sampled pixels changed in 30 frames; ${tightPixels(early)} and ${tightPixels(later)} pixels in the tight colors`);
    assert.ok(changed > 50, 'the map moves with the cloth');
    assert.ok(tightPixels(later) > 100, 'the map shows the tight parts while the cloth runs');

    // At rest.
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'rest', CANVAS, { timeout: 240_000 });
    const now = await cloth(page);
    const slots = now.gpu.length;
    assert.ok(now.on, 'the canvas draws the map');
    assert.ok(slots > 500, `${slots} slots`);
    assert.equal(now.cpu.length, slots);
    const difference = Math.max(...now.gpu.map((g, i) => Math.abs(g - now.cpu[i])));
    const levels = { ok: 0, tight: 0, over: 0 };
    for (const s of now.gpu) levels[s >= 10 ? 'over' : s >= 3 ? 'tight' : 'ok']++;
    console.log(`      at rest after ${await frames(page)} frames: ${slots} slots, ${levels.ok} fit, ${levels.tight} tight, ${levels.over} too tight; max ${Math.max(...now.gpu).toFixed(1)} %; GPU − CPU at most ${difference.toExponential(1)} %`);
    assert.ok(difference < 1e-3, `GPU and CPU differ by ${difference} %`);
    assert.ok(levels.ok > slots * 0.3, 'much of the cloth fits');
    assert.ok(levels.tight > slots * 0.05, 'some of it is tight');
    assert.ok(levels.over > 0, 'some of it is too tight');

    // The pixels at the slots of the front piece (nearest the camera, View 1) away from its edges:
    // marked where the strain and the strain round it is tight or over, plain where it fits.
    const p = await picture(page);
    const front = frontSlots(now);
    const checked = { tight: [], ok: [] };
    for (const i of front) {
      const level = now.gpu[i] >= 4 ? 'tight' : now.gpu[i] <= 1.5 ? 'ok' : null;
      if (!level || !inside(now, front, i) || !evenAround(now, front, i, level)) continue;
      const [x, y] = [now.screen[i * 3], now.screen[i * 3 + 1]];
      if (!(x > 4 && y > 4 && x < p.box.width - 4 && y < p.box.height - 4)) continue;
      checked[level].push(look(p, [x, y]).marked);
    }
    const share = (values, test) => values.filter(test).length / Math.max(values.length, 1);
    console.log(`      front: ${checked.tight.length} tight points, ${(share(checked.tight, (m) => m > 0.1) * 100).toFixed(0)} % marked; ${checked.ok.length} points that fit, ${(share(checked.ok, (m) => m === 0) * 100).toFixed(0)} % plain`);
    assert.ok(checked.tight.length >= 10, `${checked.tight.length} tight points on the front`);
    assert.ok(checked.ok.length >= 10, `${checked.ok.length} points that fit on the front`);
    assert.ok(share(checked.tight, (m) => m > 0.1) >= 0.9, 'the tight points show the tight colors or the hatching');
    assert.ok(share(checked.ok, (m) => m === 0) >= 0.9, 'the points that fit show the plain colors');
    await closeMessages(page);
    await shot(page, 'fit-map-narrow-bodice-light');
    await page.getByRole('radio', { name: 'Dark' }).click();
    await page.waitForFunction(() => document.documentElement.dataset.theme === 'dark');
    await afterFrames(page);
    await axe(page, 'fit map on the narrow bodice, dark');
    await shot(page, 'fit-map-narrow-bodice-dark');
    await page.getByRole('radio', { name: 'Light' }).click();
    await page.waitForFunction(() => document.documentElement.dataset.theme === 'light');

    // The glTF export: the same file with the map on as with it off.
    const on = await download(page, 'Export glTF');
    await fitButton(page).click();
    await afterFrames(page);
    const off = await download(page, 'Export glTF');
    assert.ok(on.equals(off), 'the glTF export is the same with the map on and off');
    await shot(page, 'fit-map-off');
    await fitButton(page).click();

    // A drag: take the front at a point that fits (the waist, in the middle) and pull it down
    // 100 px (about 30 cm). The seams and the body hold the bodice, so the drag gives: since
    // ticket 34 it pulls with at most 2 N (cotton poplin), spread over a patch, and the cloth round
    // the held point stretches about 1 % (ticket 17's drag, one vertex with no limit: about 9 %,
    // tight). The map follows the drag: the strain there rises, GPU = CPU.
    const box = p.box;
    const grip = front
      .filter((i) => checked.ok.length && now.gpu[i] <= 1.5 && inside(now, front, i) && evenAround(now, front, i, 'ok'))
      .sort((a, b) => Math.abs(now.pattern[a * 3] - middleX(now, front)) - Math.abs(now.pattern[b * 3] - middleX(now, front)))[0];
    assert.ok(grip !== undefined, 'a point that fits to take');
    const [gx, gy] = [box.left + now.screen[grip * 3], box.top + now.screen[grip * 3 + 1]];
    await page.mouse.move(gx, gy);
    await page.mouse.down();
    await page.waitForFunction(() => window.__toileSimulation.drag() !== null, null, { timeout: 15_000 });
    const held = await page.evaluate(() => window.__toileSimulation.drag());
    await page.mouse.move(gx, gy + 100, { steps: 10 });
    await waitFrames(page, 40);
    const dragged = await cloth(page);
    const pulled = await page.evaluate(() => window.__toileSimulation.drag());
    const at = await page.evaluate((slot) => window.__toileSimulation.position(slot), pulled.slot);
    const behind = Math.hypot(at[0] - pulled.targetX, at[1] - pulled.targetY, at[2] - pulled.targetZ);
    const near = front.filter((j) => Math.hypot(now.pattern[j * 3] - now.pattern[held.slot * 3], now.pattern[j * 3 + 1] - now.pattern[held.slot * 3 + 1]) <= 40);
    const strainBefore = Math.max(...near.map((j) => now.gpu[j]));
    const strainNear = Math.max(...near.map((j) => dragged.gpu[j]));
    const draggedDifference = Math.max(...dragged.gpu.map((g, i) => Math.abs(g - dragged.cpu[i])));
    console.log(
      `      drag: slot ${held.slot} (${pulled.held} vertices held) at ${now.gpu[held.slot].toFixed(1)} % before; held 100 px down: ${(behind * 1000).toFixed(0)} mm from its target, up to ${strainNear.toFixed(1)} % within 40 mm (${strainBefore.toFixed(1)} % before); GPU − CPU at most ${draggedDifference.toExponential(1)} %`,
    );
    assert.ok(pulled.held > 1, 'the drag holds a patch');
    assert.ok(behind > 0.1, `the seams and the body hold the cloth back: the drag gives (${behind} m)`);
    assert.ok(strainNear >= strainBefore + 0.3, `the held cloth stretches (${strainBefore} -> ${strainNear} %)`);
    assert.ok(strainNear < 10, `but it is not too tight (${strainNear} %)`);
    assert.equal(draggedDifference, 0, 'the map is the CPU reference during the drag');
    await shot(page, 'fit-map-drag');
    await page.mouse.up();
    assert.deepEqual(problems, []);
    await context.close();
  });

  /** The slots of the piece nearest the camera (the front, View 1). */
  function frontSlots(now) {
    const pieces = new Map();
    for (let i = 0; i < now.gpu.length; i++) {
      const piece = now.pattern[i * 3 + 2];
      const entry = pieces.get(piece) ?? { sum: 0, slots: [] };
      entry.sum += now.screen[i * 3 + 2];
      entry.slots.push(i);
      pieces.set(piece, entry);
    }
    return [...pieces.values()].sort((a, b) => a.sum / a.slots.length - b.sum / b.slots.length)[0].slots;
  }

  /** The middle of `front` in the pattern (x, mm). */
  function middleX(now, front) {
    const xs = front.map((i) => now.pattern[i * 3]);
    return (Math.min(...xs) + Math.max(...xs)) / 2;
  }

  /** Slot `i` has slots of `front` on its four sides within 40 mm (pattern): it is away from the edges. */
  function inside(now, front, i) {
    const [x, y] = [now.pattern[i * 3], now.pattern[i * 3 + 1]];
    const sides = new Set();
    for (const j of front) {
      const [dx, dy] = [now.pattern[j * 3] - x, now.pattern[j * 3 + 1] - y];
      if (Math.hypot(dx, dy) > 40) continue;
      if (dx > 15) sides.add('right');
      if (dx < -15) sides.add('left');
      if (dy > 15) sides.add('down');
      if (dy < -15) sides.add('up');
    }
    return sides.size === 4;
  }

  /** All slots of `front` within 25 mm (pattern) of slot `i` are tight (3 % or more) or fit (2 % or less). */
  function evenAround(now, front, i, level) {
    const [x, y] = [now.pattern[i * 3], now.pattern[i * 3 + 1]];
    for (const j of front) {
      if (Math.hypot(now.pattern[j * 3] - x, now.pattern[j * 3 + 1] - y) > 25) continue;
      const s = now.gpu[j];
      if (level === 'tight' ? s < 3 : s > 2) return false;
    }
    return true;
  }
}
