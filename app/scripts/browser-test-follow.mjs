// Browser checks of v2 ticket 04 (the cloth follows each change), run by browser-test.mjs with its
// helpers. The T-shirt (File > New from template, v2 ticket 01) opens in the design editor
// (#/design), where the cloth is always on: no Simulate button. It drapes from its placement and
// rests; then the frames stop (no animation frame, no step, no cloth worker message). A change of
// a number option or the size makes the pieces again and the cloth goes on from its drape; another
// detail starts from its placement. The same T-shirt from its placement (the test hook's
// fromStart) for comparison, measured on
// the CPU path (the cloth worker, ticket 41: the same solver, so the same frames; SwiftShader takes
// about a second a frame here). With WebGPU the change goes on from the drape and the GPU matches
// the CPU reference, and the body length's slider drags the cloth on coarse meshes; the fine
// meshes come back after the release.
// SwiftShader runs the GPU solver on the CPU here, so the times are this machine's, not a GPU's:
// the frame counts are the solver's (a desktop GPU at 60 frames a second takes frames / 60 s).
import assert from 'node:assert/strict';

const CANVAS_3D = 'canvas[aria-label="3D view canvas"]';

/** Run in the page before the app: counts animation frame requests and the cloth worker's messages. */
function countWork() {
  window.__count = { frames: 0, messages: 0 };
  const request = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (callback) => {
    window.__count.frames += 1;
    return request(callback);
  };
  const Base = window.Worker;
  window.Worker = class extends Base {
    constructor(url, options) {
      super(url, options);
      if (options?.name === 'cloth-worker') this.addEventListener('message', () => (window.__count.messages += 1));
    }
  };
}

export async function followChecks(h) {
  const { check, openApp, openPlain, waitForStatus, waitForCanvasData, shot } = h;
  const info = (page) => page.evaluate(() => window.__toileSimulation.info());
  const mm = (m) => `${(m * 1000).toFixed(2)} mm`;

  /** The T-shirt in the design editor; the cloth starts by itself. */
  async function openTShirt(opened) {
    const { page } = opened;
    await waitForCanvasData(page, 'avatar', 'ready', 30_000);
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: 'New from template' }).click();
    await page.getByRole('menuitem', { name: 'T-shirt' }).click();
    await waitForStatus(page, '6 pieces');
    await page.evaluate(() => (location.hash = '#/design'));
    await page.getByTestId('studio').waitFor();
    await page.getByRole('button', { name: 'Close message' }).first().click({ timeout: 2000 }).catch(() => {});
    await page.waitForFunction((sel) => ['running', 'rest'].includes(document.querySelector(sel)?.dataset.simulation), CANVAS_3D, { timeout: 120_000 });
    // No Simulate button in the design editor.
    assert.equal(await page.getByRole('button', { name: 'Simulate', exact: true }).count(), 0);
    assert.equal(await page.getByRole('button', { name: 'Pause', exact: true }).count(), 0);
  }

  /** Puts a detail on the T-shirt (the Details tab of the library, v2 ticket 05). */
  async function setDetail(page, name) {
    const tab = page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Details' });
    if ((await tab.getAttribute('aria-checked')) !== 'true') await tab.click();
    await page.locator('.library .panel').getByRole('button', { name, exact: true }).click();
  }

  /** Waits until the cloth is at rest; its frames since it was built and the wall time from `start` (ms). */
  async function toRest(page, start, timeout = 900_000) {
    await waitForCanvasData(page, 'simulation', 'rest', timeout);
    const at = await info(page);
    return { frames: at.frames, ms: Date.now() - start, vertices: at.vertices, carried: at.carried };
  }

  /**
   * At rest nothing runs: no animation frame, no step, no cloth worker message for `ms`. The cloth
   * worker may still have the last steps in hand when the app stops (two at most are out): they
   * come back first, each within a few of the worker's frames.
   */
  async function idle(page, ms = 3000) {
    const count = () => page.evaluate(() => window.__count.messages);
    const atRest = await count();
    await page.waitForTimeout(Math.max(500, 4 * ((await info(page)).cpuFrameMs ?? 0)));
    const late = (await count()) - atRest;
    assert.ok(late <= 2, `${late} cloth worker messages after the rest`);
    const before = await page.evaluate(() => ({ ...window.__count, frames: window.__count.frames, steps: window.__toileSimulation.info().frames }));
    await page.waitForTimeout(ms);
    const after = await page.evaluate(() => ({ ...window.__count, steps: window.__toileSimulation.info().frames }));
    return { frames: after.frames - before.frames, messages: after.messages - before.messages, steps: after.steps - before.steps };
  }

  /**
   * A change (`change` makes it): the cloth goes on from its drape and rests; then the same garment
   * from its placement. `limit`: the longest wait for each rest, ms (null: not at rest by then).
   */
  async function follow(page, label, change, { limit = 900_000, carried = true } = {}) {
    const builds = (await info(page)).builds;
    const start = Date.now();
    await change();
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 120_000 });
    const built = await info(page);
    assert.equal(built.carried !== null, carried, carried ? 'the cloth went on from its drape' : 'the cloth started from its placement');
    const rest = async (from) => {
      const at = await toRest(page, from, limit).catch(() => null);
      return at ?? { frames: null, ms: Date.now() - from, notAtRest: (await info(page)).frames };
    };
    const drape = await rest(start);
    const seams = await page.evaluate(() => window.__toileSimulation.seams());
    await page.evaluate(() => window.__toileSimulation.fromStart());
    await waitForCanvasData(page, 'simulation', 'running', 30_000);
    const placed = await rest(Date.now());
    const said = (r) => (r.frames === null ? `not at rest after ${r.notAtRest} frames` : `at rest after ${r.frames} frames`) + ` (${(r.ms / 1000).toFixed(1)} s here)`;
    console.log(
      `      ${label} (${built.vertices} vertices, carried ${JSON.stringify(built.carried)}): ${carried ? 'from the drape' : 'after the change (from the placement)'} ${said(drape)}, seam gap ${mm(seams.maxGap)}; from the placement ${said(placed)}`,
    );
    assert.ok(drape.frames !== null && placed.frames !== null, `${label}: both rest`);
    assert.ok(seams.maxGap < 0.001, `${label}: the seams are closed`);
    return { drape, placed };
  }

  await check('The cloth follows each change (v2 ticket 04), WebGPU: no Simulate in the design editor; the T-shirt drapes by itself and rests, then nothing runs; a longer body and a shorter long sleeve go on from the drape, long sleeves start from the placement; the GPU matches the CPU; the slider drags on coarse meshes and the fine meshes follow', async () => {
    const opened = await openApp({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 }, undefined, 'No project', { init: countWork });
    const { context, page, problems } = opened;
    const start = Date.now();
    await openTShirt(opened);
    const first = await toRest(page, start);
    console.log(`      short sleeves from the placement: at rest after ${first.frames} frames (${(first.ms / 1000).toFixed(1)} s here, with the meshes and the avatar's field), ${first.vertices} vertices`);
    const still = await idle(page);
    console.log(`      at rest for 3 s: ${still.frames} animation frames asked, ${still.steps} steps`);
    assert.deepEqual([still.frames, still.steps], [0, 0], 'nothing runs at rest');
    await shot(page, 'follow-short');

    // A longer body: the pieces are made again, the neckband at a new placement, and the cloth goes
    // on from its drape (the frames to rest are the CPU check's: the solvers are the same, and
    // SwiftShader takes about a second a frame here).
    const change = async (what, make) => {
      const builds = (await info(page)).builds;
      await make();
      await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 120_000 });
      const at = await info(page);
      assert.equal(at.state, 'running', what);
      return at;
    };
    const length = page.getByRole('spinbutton', { name: 'Body length' });
    const longer = await change('a longer body', async () => {
      await length.fill('64');
      await length.press('Enter');
    });
    assert.ok(longer.carried, 'the longer body goes on from the drape');
    // Long sleeves are another detail: the cloth starts from its placement.
    const long = await change('long sleeves', () => setDetail(page, 'Long sleeve'));
    assert.equal(long.carried, null, 'another detail starts from the placement');
    await page.waitForFunction(() => window.__toileSimulation.info().frames >= 20, null, { timeout: 300_000 });
    await shot(page, 'follow-long');
    // An option of a detail (the More menu) follows the drape.
    await page.getByRole('button', { name: 'More', exact: true }).click();
    const more = page.getByRole('dialog', { name: 'More' });
    await more.waitFor();
    assert.equal(await more.getByRole('slider').count(), await more.getByRole('spinbutton').count(), 'a slider next to each number option');
    await shot(page, 'follow-more');
    const sleeve = await change('shorter long sleeves', async () => {
      await more.getByRole('spinbutton', { name: 'Sleeve length' }).fill('50');
      await more.getByRole('spinbutton', { name: 'Sleeve length' }).press('Enter');
    });
    assert.ok(sleeve.carried, 'the sleeve length goes on from the drape');
    for (let k = 0; k < 3 && (await more.count()) > 0; k++) {
      await page.keyboard.press('Escape');
      await page.waitForTimeout(150);
    }
    await more.waitFor({ state: 'detached' });
    const ms = await page.evaluate(() => window.__toileSimulation.benchmark(10));
    console.log(`      length 64 cm carried ${JSON.stringify(longer.carried)}; long sleeves ${long.vertices} vertices, from the placement; 50 cm carried ${JSON.stringify(sleeve.carried)}; SwiftShader ${ms.toFixed(0)} ms a frame`);
    const compared = await page.evaluate(() => window.__toileSimulation.compare(40));
    assert.equal(compared.maxDifference, 0, 'the GPU solver against the CPU reference');

    // The body length's slider: coarse meshes while it moves, the fine ones after the release.
    // (compare() left the cloth paused at its first position: the slider's first change runs it.)
    const fine = (await info(page)).vertices;
    const slider = page.getByRole('slider', { name: 'Body length', exact: true }); // not the handle on the garment
    await slider.scrollIntoViewIfNeeded();
    const box = await slider.boundingBox();
    const y = box.y + box.height / 2;
    const value = Number(await slider.inputValue());
    const min = Number(await slider.getAttribute('min'));
    const max = Number(await slider.getAttribute('max'));
    let x = box.x + ((value - min) / (max - min)) * box.width;
    await page.mouse.move(x, y);
    await page.evaluate(() => {
      window.__drag = { longest: 0, tasks: 0, frameMs: [] };
      window.__dragObserver = new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) {
          window.__drag.longest = Math.max(window.__drag.longest, entry.duration);
          window.__drag.tasks += 1;
        }
      });
      window.__dragObserver.observe({ type: 'longtask' });
    });
    await page.mouse.down();
    const dragStart = Date.now();
    let coarse = Infinity;
    // The frames simulated in the drag, over its builds (each build counts from 0 again): what the
    // samples see, so at least this many.
    let steps = 0;
    let last = await info(page);
    const samples = [];
    // On a slow machine the first coarse mesh takes longer than twelve moves: the drag goes on,
    // to and fro, until it is there (a release before it would leave nothing to wait for).
    for (let i = 0; i < 12 || (coarse * 2 >= fine && i < 120); i++) {
      x -= i < 12 || i % 2 ? box.width / 40 : -box.width / 40;
      await page.mouse.move(x, y);
      await page.waitForTimeout(250);
      const now = await info(page);
      coarse = Math.min(coarse, now.vertices);
      samples.push(now.vertices);
      steps += now.builds === last.builds ? now.frames - last.frames : now.frames;
      last = now;
    }
    const dragMs = Date.now() - dragStart;
    const tasks = await page.evaluate(() => {
      window.__dragObserver.disconnect();
      return window.__drag;
    });
    const release = Date.now();
    await page.mouse.up();
    await page.waitForFunction((n) => window.__toileSimulation.info().vertices > n, coarse * 2, { timeout: 30_000 });
    const followed = Date.now() - release;
    const after = await info(page);
    console.log(
      `      slider: ${fine} vertices before, ${coarse} at the coarsest while it moved (${samples.join(', ')}); ` +
        `at least ${steps} frames simulated in ${dragMs} ms of drag (SwiftShader); ${tasks.tasks} long tasks, the longest ${tasks.longest.toFixed(0)} ms; ` +
        `fine again (${after.vertices} vertices, carried ${JSON.stringify(after.carried)}) ${followed} ms after the release`,
    );
    assert.ok(coarse * 2 < fine, `coarse meshes while the slider moves (${coarse} of ${fine} vertices)`);
    assert.ok(after.carried, 'the fine cloth goes on from the coarse drape');
    // The design stays on its template: nothing asks to leave it (v2 ticket 15).
    assert.equal(await page.getByRole('alertdialog').count(), 0, 'the slider asks nothing');
    // One undo step for the drag.
    await page.getByRole('button', { name: /^Undo/ }).first().click();
    assert.equal(Number(await slider.inputValue()), value, 'one undo step puts the body length back');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('The cloth follows each change (v2 ticket 04), without WebGPU (CPU worker): the T-shirt drapes by itself and rests, then no frame and no worker message; a longer body goes on from the drape and rests in fewer frames than from the placement', async () => {
    const opened = await openPlain(countWork, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    const { context, page } = opened;
    await page.waitForFunction(() => window.__toile?.graphics === 'webgl2', null, { timeout: 15_000 });
    const start = Date.now();
    await openTShirt(opened);
    const first = await toRest(page, start);
    const cpu = await info(page);
    console.log(`      short sleeves from the placement: at rest after ${first.frames} frames (${(first.ms / 1000).toFixed(1)} s here, with the meshes, the field and the worker), ${first.vertices} vertices, the worker ${cpu.cpuFrameMs?.toFixed(1)} ms a frame`);
    const still = await idle(page);
    console.log(`      at rest for 3 s: ${still.frames} animation frames asked, ${still.steps} steps, ${still.messages} cloth worker messages`);
    assert.deepEqual([still.frames, still.steps, still.messages], [0, 0, 0], 'nothing runs at rest');
    // FOLLOW_CASE measures another change of the default T-shirt instead of the longer body. Another
    // detail (short to long sleeves, the ticket's own case) is another garment: it starts from its
    // placement (README, "The cloth follows each change").
    if (process.env.FOLLOW_CASE === 'sleeves') {
      await follow(page, 'short to long sleeves', () => setDetail(page, 'Long sleeve'), { carried: false });
    } else if (process.env.FOLLOW_CASE === 'size') {
      await follow(page, 'size M to L', () => page.getByRole('radio', { name: 'L', exact: true }).click());
    } else {
      // 4 cm longer (60 to 64 cm): the frames to rest from the drape and from the placement.
      const field = page.getByRole('spinbutton', { name: 'Body length' });
      const longer = await follow(page, 'body length 60 to 64 cm', async () => {
        await field.fill('64');
        await field.press('Enter');
      });
      assert.ok(longer.drape.frames < longer.placed.frames, `from the drape ${longer.drape.frames} frames, from the placement ${longer.placed.frames}`);
    }
    const worker = await info(page);
    console.log(`      the worker: ${worker.cpuFrameMs?.toFixed(1)} ms a frame here (frames 11–40 of the last cloth)`);
    await context.close();
  });
}
