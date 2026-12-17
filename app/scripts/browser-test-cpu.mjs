// Browser checks of ticket 41 (the cloth on the CPU without WebGPU), run by browser-test.mjs with
// its helpers. They use the Chromium without the WebGPU switches of browser-test-webgl2.mjs: the app
// draws with WebGL2 and the CPU solver runs in the cloth worker. window.__toileSimulation is the
// simulation's test hook: compare() runs the worker's cloth and the CPU reference of the page from
// the first position (difference 0: the same code on the same data), benchmark() times the worker.
// The sample bodice comes to rest; a drag, a fabric change and an edit while it simulates; the fit
// map; the glTF export; the T-shirt (the sample `t-shirt`, made by the engine in node and opened
// with File > Open file) for the frame time and the proposal of a larger mesh edge length.
// The main thread must stay responsive: while the cloth runs, an init script times each animation
// frame's callbacks (the 3D view takes the worker's frame and draws it) and each message of the
// cloth worker, and a PerformanceObserver gives the long tasks (SwiftShader's drawing makes some of
// 50–70 ms in headless Chromium, as much with the camera orbiting a paused cloth).
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { accessor, parseGlb } from './browser-test-export.mjs';
import { openProjectFile, sampleFile } from './node-engine.mjs';

const require = createRequire(import.meta.url);
const CANVAS = 'canvas[aria-label="3D view canvas"]';
/** A CPU frame slower than this (ms) gets a larger mesh edge length proposed (SLOW_FRAME_MS, cpu-speed.ts). */
const SLOW_FRAME_MS = 2000 / 60;
/** The longest animation frame callback or cloth worker message allowed on the main thread, ms (a long task). */
const LONGEST_CLOTH_WORK = 50;
/**
 * The longest main-thread task allowed while the cloth runs, ms: a backstop only. The app's own
 * work is held to LONGEST_CLOTH_WORK above (each frame callback and each worker message; a solver
 * on the main thread would fail there). The rest of a task is the browser's own drawing of the
 * WebGL2 canvas (SwiftShader, on the CPU): 50–160 ms at 2× in headless Chromium, in CI too (155 ms
 * on 7231108), so the limit is 250 ms.
 */
const LONGEST_TASK = 250;

/** Run in the page before the app: times animation frame callbacks and the cloth worker's messages. */
function timeClothWork() {
  window.__work = { frame: 0, message: 0, messages: 0 };
  const request = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (callback) =>
    request((time) => {
      const start = performance.now();
      try {
        return callback(time);
      } finally {
        const took = performance.now() - start;
        if (took > window.__work.frame) window.__work.at = window.__toileSimulation?.info().frames;
        window.__work.frame = Math.max(window.__work.frame, took);
      }
    });
  const Base = window.Worker;
  window.Worker = class extends Base {
    constructor(url, options) {
      super(url, options);
      this.__cloth = /cloth-worker/.test(String(url));
    }
  };
  const onmessage = Object.getOwnPropertyDescriptor(Base.prototype, 'onmessage');
  Object.defineProperty(Base.prototype, 'onmessage', {
    configurable: true,
    get() {
      return onmessage.get.call(this);
    },
    set(handler) {
      if (!handler || !this.__cloth) return onmessage.set.call(this, handler);
      onmessage.set.call(this, (event) => {
        const start = performance.now();
        try {
          return handler(event);
        } finally {
          window.__work.message = Math.max(window.__work.message, performance.now() - start);
          window.__work.messages += 1;
        }
      });
    },
  });
}

export async function cpuClothChecks(h) {
  const { check, launchPlain, url, waitForStatus, afterFrames, decodePng, shot, axe, canvasInfo, pageXY } = h;
  const plain = await launchPlain();
  const mm = (m) => `${(m * 1000).toFixed(2)} mm`;
  const hook = (page) => page.evaluate(() => window.__toileSimulation.info());
  const seams = (page) => page.evaluate(() => window.__toileSimulation.seams());
  const waitForState = (page, value, timeout = 30_000) =>
    page.waitForFunction(([sel, v]) => document.querySelector(sel)?.dataset.simulation === v, [CANVAS, value], { timeout });
  const framesFrom = async (page, count) => {
    const from = (await hook(page)).frames;
    await page.waitForFunction((n) => window.__toileSimulation.info().frames >= n, from + count, { timeout: 120_000 });
  };

  /** A page without WebGPU (WebGL2), with the sample `key` placed on the avatar. Console warnings are allowed (Chromium warns about WebGL). */
  async function open(key = 'bodice') {
    // Device pixel ratio 1: SwiftShader draws the 3D view on the CPU, 4 × fewer pixels is faster.
    const context = await plain.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    const page = await context.newPage();
    await page.addInitScript(timeClothWork);
    const problems = [];
    page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
    page.on('console', (message) => {
      if (message.type() === 'error') problems.push(`console error: ${message.text()}`);
    });
    await page.goto(url);
    await waitForStatus(page, 'No project');
    await page.waitForFunction(() => window.__toile?.graphics === 'webgl2', null, { timeout: 15_000 });
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 30_000 });
    if (key === 'bodice') {
      await page.getByRole('button', { name: 'File' }).click();
      await page.getByRole('menuitem', { name: 'Open sample' }).click();
    } else {
      await openProjectFile(page, await sampleFile(key), `${key}.toile`);
    }
    await waitForStatus(page, '2 pieces');
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.placed === '2', CANVAS, { timeout: 30_000 });
    // The storage message covers the bottom of the canvases.
    await page.getByRole('button', { name: 'Close message' }).first().click({ timeout: 2000 }).catch(() => {});
    return { context, page, problems };
  }

  /**
   * Measures the main thread from now on; `stop()` gives the longest task (ms) and how many there
   * were, the longest animation frame callback and cloth worker message (ms), and the messages.
   */
  async function watchTasks(page) {
    await page.evaluate(() => {
      window.__work = { frame: 0, message: 0, messages: 0 };
      window.__tasks = { longest: 0, count: 0 };
      window.__taskObserver = new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) {
          window.__tasks.longest = Math.max(window.__tasks.longest, entry.duration);
          window.__tasks.count += 1;
        }
      });
      window.__taskObserver.observe({ type: 'longtask' });
    });
    return {
      stop: () =>
        page.evaluate(() => {
          window.__taskObserver.disconnect();
          return { ...window.__tasks, ...window.__work };
        }),
    };
  }

  const responsive = (work) =>
    `main thread: longest frame callback ${work.frame.toFixed(1)} ms (at frame ${work.at}), longest of ${work.messages} cloth worker messages ${work.message.toFixed(1)} ms, ` +
    `longest task ${work.longest.toFixed(0)} ms (${work.count} over 50 ms)`;
  function assertResponsive(work) {
    assert.ok(work.messages > 30, `${work.messages} messages of the cloth worker`);
    assert.ok(work.frame < LONGEST_CLOTH_WORK, `a frame callback took ${work.frame.toFixed(0)} ms`);
    assert.ok(work.message < LONGEST_CLOTH_WORK, `a cloth worker message took ${work.message.toFixed(0)} ms`);
    assert.ok(work.longest < LONGEST_TASK, `a task blocked the main thread for ${work.longest.toFixed(0)} ms`);
  }

  /** The 3D canvas as pixels, `at(x, y)` in canvas CSS px. */
  async function picture(page) {
    await afterFrames(page);
    const box = await page.locator(CANVAS).boundingBox();
    const image = decodePng(await page.screenshot());
    return { box, at: (x, y) => image.at(Math.floor(box.x + x), Math.floor(box.y + y)) };
  }

  /** A page point on the cloth: the cloth pixel (`test`) nearest the middle of all cloth pixels, in the canvas's top 3/4. */
  async function onCloth(page, test) {
    const pic = await picture(page);
    const cloth = [];
    for (let y = 2; y < pic.box.height * 0.75; y += 2) {
      for (let x = 2; x < pic.box.width - 2; x += 2) if (test(pic.at(x, y))) cloth.push([x, y]);
    }
    assert.ok(cloth.length > 200, `the cloth shows (${cloth.length} px)`);
    const mx = cloth.reduce((sum, p) => sum + p[0], 0) / cloth.length;
    const my = cloth.reduce((sum, p) => sum + p[1], 0) / cloth.length;
    let best = cloth[0];
    for (const p of cloth) if (Math.hypot(p[0] - mx, p[1] - my) < Math.hypot(best[0] - mx, best[1] - my)) best = p;
    return [pic.box.x + best[0], pic.box.y + best[1]];
  }
  /** Ecru cloth (the default fabric): warm. Denim: blue. */
  const warm = ([r, , b]) => r - b >= 10 && r > 90;
  const blue = ([r, , b]) => b - r >= 15;

  try {
    await check('without WebGPU (ticket 41): Simulate runs the CPU solver in the cloth worker: the sample bodice sews and rests on the avatar, the same as the CPU reference; no long task on the main thread', async () => {
      const { context, page, problems } = await open();
      const simulate = page.getByRole('button', { name: 'Simulate', exact: true });
      assert.equal(await simulate.isDisabled(), false, 'Simulate is on with WebGL2');
      const started = Date.now();
      await simulate.click();
      await waitForState(page, 'running', 60_000);
      // From the first frames on (building the cloth is the main thread's work, as with WebGPU).
      await framesFrom(page, 2);
      const tasks = await watchTasks(page);
      const workers = await page.evaluate(() => performance.getEntriesByType('resource').filter((e) => /cloth-worker/.test(e.name)).length);
      assert.equal(workers, 1, 'the cloth worker script loaded once');
      const opening = await seams(page);
      await framesFrom(page, 60);
      const running = await hook(page);
      await shot(page, 'cpu-cloth-running');
      await waitForState(page, 'rest', 300_000);
      const took = Date.now() - started;
      const work = await tasks.stop();
      const info = await hook(page);
      const rest = await seams(page);
      const against = await page.evaluate(() => window.__toileSimulation.contact());
      assert.match((await page.getByTestId('simulation-status').innerText()).replace(/\s+/g, ' '), /Cloth At rest/);
      await page.locator(CANVAS).focus();
      await page.keyboard.press('1');
      await afterFrames(page);
      await shot(page, 'cpu-cloth-rest');
      const result = await page.evaluate(() => window.__toileSimulation.compare(40));
      console.log(
        `      at rest after ${info.frames} frames in ${(took / 1000).toFixed(1)} s, ${info.vertices} vertices; the worker's frame ${running.cpuFrameMs?.toFixed(1)} ms (frames 11–40), ` +
          `${running.frameMs} ms between shown frames; seam gap ${mm(opening.maxGap)} → ${mm(rest.maxGap)}; nearest to the body ${mm(against.body)}; ${responsive(work)}; ` +
          `worker against the CPU reference after 40 frames: ${result.maxDifference} m (moved ${mm(result.maxMove)})`,
      );
      assert.ok(running.cpuFrameMs > 0, 'the worker timed its frames');
      assert.ok(info.frames < 600, `${info.frames} frames`);
      assert.ok(rest.maxGap < 1e-3, `a seam is ${mm(rest.maxGap)} open`);
      assert.ok(against.touching >= 10, `${against.touching} vertices touch the body`);
      assert.ok(against.body > 0, `a vertex is ${mm(-against.body)} inside the body`);
      assertResponsive(work);
      // The worker runs the CPU reference's code on the same data: equal.
      assert.ok(result.maxMove > 0.02, `the cloth moved ${result.maxMove} m`);
      assert.equal(result.maxDifference, 0, `max difference ${result.maxDifference} m`);
      await axe(page, 'the cloth on the CPU');
      assert.deepEqual(problems, []);
      await context.close();
    });

    await check('without WebGPU (ticket 41): while the bodice simulates on the CPU, a fabric change and a point edit go on from the cloth; a drag takes it (the same as the CPU reference); the fit map; the glTF export has its positions', async () => {
      const { context, page, problems } = await open();
      await page.getByRole('button', { name: 'Simulate', exact: true }).click();
      await waitForState(page, 'running', 60_000);
      await framesFrom(page, 60);

      // Denim on both pieces, while it runs: the cloth goes on from its state, blue.
      let builds = (await hook(page)).builds;
      await page.getByRole('treeitem', { name: /Front/ }).first().click();
      await page.getByRole('treeitem', { name: /Back/ }).first().click({ modifiers: ['Shift'] });
      await page.getByRole('combobox', { name: 'Library', exact: true }).click();
      await page.getByRole('option', { name: 'Denim', exact: true }).click();
      await page.getByRole('option', { name: 'Denim', exact: true }).waitFor({ state: 'detached' });
      await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 30_000 });
      const denim = await hook(page);
      assert.ok(denim.carried, 'the cloth went on from its state (fabric)');
      assert.equal(denim.state, 'running');
      await framesFrom(page, 10);

      // Move the front's hem corner 10 mm out, while it runs: only the front is meshed again.
      builds = denim.builds;
      await page.keyboard.press('Escape');
      await page.keyboard.press('v');
      const view = await canvasInfo(page);
      await page.mouse.click(...pageXY(view, [260, 540]));
      const x = page.getByRole('spinbutton', { name: 'X', exact: true });
      await x.waitFor();
      assert.equal(await x.inputValue(), '260.0');
      await x.fill('270');
      await page.keyboard.press('Enter');
      await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 30_000 });
      const edited = await hook(page);
      assert.ok(edited.carried, 'the cloth went on from its state (edit)');
      assert.equal(edited.carried.kept, 1, JSON.stringify(edited.carried));
      assert.equal(edited.carried.mapped, 1, JSON.stringify(edited.carried));
      await framesFrom(page, 20);
      const sewn = await seams(page);
      assert.ok(sewn.maxGap < 0.0105, `a seam is ${mm(sewn.maxGap)} open after the edit`);

      // Take the cloth with the mouse and pull it up 40 px.
      await page.locator(CANVAS).focus();
      await page.keyboard.press('Escape');
      await page.keyboard.press('1');
      const [px, py] = await onCloth(page, blue);
      await page.mouse.move(px, py);
      await page.mouse.down();
      await page.waitForFunction(() => window.__toileSimulation.drag() !== null, null, { timeout: 15_000 });
      const first = await page.evaluate(() => window.__toileSimulation.drag());
      const start = await page.evaluate((slot) => window.__toileSimulation.position(slot), first.slot);
      await page.mouse.move(px, py - 40, { steps: 6 });
      await framesFrom(page, 30);
      const held = await page.evaluate(() => window.__toileSimulation.drag());
      const at = await page.evaluate((slot) => window.__toileSimulation.position(slot), held.slot);
      const lift = held.targetY - first.targetY;
      const raised = at[1] - start[1];
      const compared = await page.evaluate(() => window.__toileSimulation.compare(30));
      await page.mouse.up();
      assert.equal(await page.evaluate(() => window.__toileSimulation.drag()), null, 'the release lets it go');
      console.log(
        `      fabric: carried ${JSON.stringify(denim.carried)}; edit: carried ${JSON.stringify(edited.carried)}, seam gap ${mm(sewn.maxGap)}; ` +
          `drag of ${held.held} vertices: target up ${mm(lift)}, the vertex up ${mm(raised)}; with the drag the worker against the CPU reference: ${compared.maxDifference} m, ` +
          `the held vertex ${mm(compared.drag.before)} → ${mm(compared.drag.after)} from its target`,
      );
      assert.equal(held.slot, first.slot);
      assert.ok(lift > 0.03, `the target went up ${lift} m`);
      assert.ok(raised > lift / 2, `the vertex follows: up ${raised} m of ${lift} m`);
      assert.ok(compared.drag.after < compared.drag.before / 2, 'the reference has the drag');
      assert.equal(compared.maxDifference, 0, `with a drag: max difference ${compared.maxDifference} m`);

      // The fit map, at rest: the worker's cloth, its strains made on the page (the CPU reference's).
      const plainCloth = await picture(page);
      await page.getByRole('button', { name: 'Fit map', exact: true }).click();
      await page.getByTestId('fit-legend').waitFor();
      await page.getByRole('button', { name: 'Simulate', exact: true }).click();
      await waitForState(page, 'running');
      await waitForState(page, 'rest', 300_000);
      const strains = await page.evaluate(() => window.__toileFitMap.cloth());
      const difference = Math.max(...strains.gpu.map((s, i) => Math.abs(s - strains.cpu[i])));
      const mapped = await picture(page);
      let changed = 0;
      let samples = 0;
      for (let y = 0; y < mapped.box.height * 0.75; y += 4) {
        for (let x = 0; x < mapped.box.width; x += 4) {
          const [a, b] = [plainCloth.at(x, y), mapped.at(x, y)];
          samples++;
          if (blue(a) && Math.abs(a[0] - b[0]) + Math.abs(a[1] - b[1]) + Math.abs(a[2] - b[2]) > 60) changed++;
        }
      }
      await shot(page, 'cpu-cloth-fit-map');
      console.log(`      fit map at rest: ${strains.gpu.length} slots, max ${Math.max(...strains.gpu).toFixed(1)} %, page − reference ${difference} %; ${changed} of ${samples} samples of the denim recolored`);
      assert.ok(strains.on, 'the canvas draws the map');
      assert.equal(strains.gpu.length, strains.cpu.length);
      assert.equal(difference, 0, `the strains differ from the CPU reference by ${difference} %`);
      assert.ok(changed > 100, `the map colors the cloth (${changed} samples)`);

      // Export glTF: the cloth's positions at rest.
      const cloth = await page.evaluate(() => window.__toileSimulation.positions());
      await page.getByRole('button', { name: 'File' }).click();
      const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), page.getByRole('menuitem', { name: 'Export glTF', exact: true }).click()]);
      const chunks = [];
      for await (const chunk of await download.createReadStream()) chunks.push(chunk);
      const bytes = new Uint8Array(Buffer.concat(chunks));
      const report = await require('gltf-validator').validateBytes(bytes);
      assert.equal(report.issues.numErrors, 0, JSON.stringify(report.issues.messages.slice(0, 5)));
      const glb = parseGlb(bytes);
      const positions = glb.json.meshes.flatMap((mesh) => accessor(glb, mesh.primitives[0].attributes.POSITION));
      assert.equal(positions.length / 3, cloth.length / 4, 'one vertex per cloth vertex');
      const sums = (values, stride) => [0, 1, 2].map((k) => {
        let sum = 0;
        for (let i = k; i < values.length; i += stride) sum += values[i];
        return sum / (values.length / stride);
      });
      const [a, b] = [sums(positions, 3), sums(cloth, 4)];
      for (let k = 0; k < 3; k++) assert.ok(Math.abs(a[k] - b[k]) < 1e-5, `axis ${k}: ${a[k]} against ${b[k]}`);
      assert.deepEqual(problems, []);
      await context.close();
    });

    await check('without WebGPU (ticket 44): a larger avatar while the bodice simulates on the CPU: the cloth worker gets its field, the cloth is built on it (the same as the CPU reference) and rests with no vertex inside', async () => {
      const { context, page, problems } = await open();
      await page.keyboard.press('Escape');
      await page.getByRole('button', { name: 'Simulate', exact: true }).click();
      await waitForState(page, 'running', 60_000);
      await framesFrom(page, 20);
      const before = await hook(page);
      const setField = async (name, value) => {
        const field = page.getByRole('spinbutton', { name, exact: true });
        await field.fill(String(value));
        await field.press('Enter');
      };
      await setField('Avatar bust', 104);
      await setField('Avatar waist', 88);
      await setField('Avatar hip', 112);
      await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.mannequin === '175,104,88,112', CANVAS, { timeout: 120_000 });
      await page.waitForFunction((builds) => window.__toileSimulation.info().builds > builds, before.builds, { timeout: 30_000 });
      const compared = await page.evaluate(() => window.__toileSimulation.compare(40));
      await page.getByRole('button', { name: 'Simulate', exact: true }).click();
      await waitForState(page, 'rest', 300_000);
      const info = await hook(page);
      const rest = await seams(page);
      const against = await page.evaluate(() => window.__toileSimulation.contact());
      console.log(
        `      on the larger avatar: the worker against the CPU reference after 40 frames ${compared.maxDifference} m; at rest after ${info.frames} frames; ` +
          `seam gap ${mm(rest.maxGap)}; nearest to the body ${mm(against.body)}, ${against.touching} vertices touch`,
      );
      assert.equal(compared.maxDifference, 0, 'the worker has the new field');
      // The bodice is cut for the default bust (88 cm): on 104 cm it is tight, and its seams hold
      // under the pull (about 1 mm open; on the default avatar under 0.3 mm).
      assert.ok(rest.maxGap < 1.5e-3, `a seam is ${mm(rest.maxGap)} open`);
      assert.ok(against.touching >= 10, `${against.touching} vertices touch the body`);
      assert.ok(against.body > 0, `a vertex is ${mm(-against.body)} inside the body`);
      assert.deepEqual(problems, []);
      await context.close();
    });

    await check('without WebGPU (ticket 41): the T-shirt at 20 mm on the CPU: the frame time; a slow CPU gets a larger mesh edge length proposed, and the cloth goes on with it', async () => {
      const { context, page, problems } = await open('t-shirt');
      await page.getByRole('button', { name: 'Simulate', exact: true }).click();
      await waitForState(page, 'running', 60_000);
      await framesFrom(page, 2);
      const tasks = await watchTasks(page);
      await page.waitForFunction(() => window.__toileSimulation.info().cpuFrameMs !== null, null, { timeout: 120_000 });
      await framesFrom(page, 20);
      const work = await tasks.stop();
      const info = await hook(page);
      const slow = info.cpuFrameMs > SLOW_FRAME_MS;
      const message = page.locator('.tl-toast__text', { hasText: /^The simulation is slow on this device: \d+ ms for each frame\. A larger mesh edge length makes it faster\.$/ });
      const benchmark = await page.evaluate(() => window.__toileSimulation.benchmark(60));
      console.log(
        `      ${info.vertices} vertices: the worker's frame ${info.cpuFrameMs.toFixed(1)} ms while it draws (frames 11–40), ${benchmark.toFixed(1)} ms alone (benchmark, 60 frames); ` +
          `${info.frameMs} ms between shown frames; ${responsive(work)}; ${slow ? 'slow: a larger edge is proposed' : 'not slow: no proposal'}`,
      );
      assertResponsive(work);
      if (!slow) {
        assert.equal(await message.count(), 0, 'no proposal');
      } else {
        await message.waitFor({ timeout: 10_000 });
        const use = page.getByRole('button', { name: /^Use \d+ mm$/ });
        const length = Number((await use.innerText()).match(/\d+/)[0]);
        assert.ok(length > 20 && length <= 40, `${length} mm`);
        await shot(page, 'cpu-cloth-slow');
        await axe(page, 'the proposal of a larger mesh edge length');
        const { builds } = await hook(page);
        await use.click();
        await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 60_000 });
        const coarser = await hook(page);
        console.log(`      Use ${length} mm: ${coarser.vertices} vertices (carried ${JSON.stringify(coarser.carried)})`);
        assert.equal(await message.count(), 0, 'the message goes');
        assert.ok(coarser.vertices < info.vertices * 0.8, `${coarser.vertices} vertices`);
        assert.ok(coarser.carried, 'the cloth went on from its state');
        // Undo puts the edges back: one step.
        await page.getByRole('button', { name: 'Edit' }).click();
        assert.match(await page.getByRole('menuitem', { name: /^Undo/ }).innerText(), /mesh edge/i);
        await page.keyboard.press('Escape');
      }
      assert.deepEqual(problems, []);
      await context.close();
    });
  } finally {
    await plain.close();
  }
}
