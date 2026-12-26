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
import { largerAvatarWhileSimulating } from './browser-test-mannequin.mjs';
import { compareWithContacts } from './browser-test-collide.mjs';
import { layersFile, openProjectFile, sampleFile } from './node-engine.mjs';
import { addFabric, openSample } from './browser-test-window.mjs';

const require = createRequire(import.meta.url);
/** A CPU frame slower than this (ms) gets a larger mesh edge length proposed (SLOW_FRAME_MS, cpu-speed.ts). */
const SLOW_FRAME_MS = 2000 / 60;
/** The longest animation frame callback or cloth worker message allowed on the main thread, ms (a long task). */
const LONGEST_CLOTH_WORK = 50;
/**
 * The longest script of the page allowed while the cloth runs, ms, whoever started it: a frame, a
 * message, a timer, a promise (the `long-animation-frame` entries name it).
 */
const LONGEST_SCRIPT = 150;
/**
 * The longest main-thread task allowed while the cloth runs, ms: a backstop only. The app's own
 * work is held to LONGEST_CLOTH_WORK and LONGEST_SCRIPT above. The rest of a task is the browser's
 * own drawing of the WebGL2 canvas (SwiftShader, on the CPU): 50–240 ms in CI, and twice in some 25
 * runs one of about 440 ms (at a limit of 250 ms), with frame callbacks under 13 ms.
 */
const LONGEST_TASK = 1000;

/** Run in the page before the app: times animation frame callbacks and the cloth worker's messages. */
function timeClothWork() {
  window.__work = { frame: 0, message: 0, messages: 0, clothWorkers: 0 };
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
      this.__cloth = options?.name === 'cloth-worker';
      if (this.__cloth) window.__work.clothWorkers += 1;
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
  const { check, openPlain, waitForStatus, waitForCanvasData, afterFrames, shot, axe, canvasInfo, pageXY, CANVAS_3D, mm, simulationInfo, seamGaps, picture3d, onCloth, blue } = h;
  const framesFrom = async (page, count) => {
    const from = (await simulationInfo(page)).frames;
    await page.waitForFunction((n) => window.__toileSimulation.info().frames >= n, from + count, { timeout: 120_000 });
  };

  /** A page without WebGPU (WebGL2), with the sample `key` placed on the avatar. Console warnings are allowed (Chromium warns about WebGL). */
  async function open(key = 'bodice') {
    // Device pixel ratio 1: SwiftShader draws the 3D view on the CPU, 4 × fewer pixels is faster.
    const { context, page, problems } = await openPlain(timeClothWork, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await page.waitForFunction(() => window.__toile?.graphics === 'webgl2', null, { timeout: 15_000 });
    await waitForCanvasData(page, 'avatar', 'ready', 30_000);
    if (key === 'bodice') await openSample(page);
    else if (key === 'layers') await openProjectFile(page, await layersFile(), 'layers.toile');
    else await openProjectFile(page, await sampleFile(key), `${key}.toile`);
    await waitForStatus(page, '2 pieces');
    await waitForCanvasData(page, 'placed', '2', 30_000);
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
      Object.assign(window.__work, { frame: 0, message: 0, messages: 0 });
      window.__tasks = { longest: 0, count: 0, script: 0, scriptOf: '' };
      window.__taskObserver = new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) {
          if (entry.duration > window.__tasks.longest) {
            window.__tasks.longest = entry.duration;
            window.__tasks.longestAt = window.__toileSimulation?.info().frames;
          }
          window.__tasks.count += 1;
        }
      });
      window.__taskObserver.observe({ type: 'longtask' });
      // Every script of the page in a slow frame, whoever started it (a timer, a promise, an event).
      window.__scriptObserver = new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) {
          for (const script of entry.scripts) {
            if (script.duration <= window.__tasks.script) continue;
            window.__tasks.script = script.duration;
            window.__tasks.scriptOf = `${script.invoker} ${script.sourceFunctionName}`;
          }
        }
      });
      window.__scriptObserver.observe({ type: 'long-animation-frame' });
    });
    return {
      stop: () =>
        page.evaluate(() => {
          window.__taskObserver.disconnect();
          window.__scriptObserver.disconnect();
          return { ...window.__tasks, ...window.__work };
        }),
    };
  }

  const responsive = (work) =>
    `main thread: longest frame callback ${work.frame.toFixed(1)} ms (at frame ${work.at}), longest of ${work.messages} cloth worker messages ${work.message.toFixed(1)} ms, ` +
    `longest script ${work.script.toFixed(1)} ms (${work.scriptOf || 'none in a slow frame'}), longest task ${work.longest.toFixed(0)} ms at frame ${work.longestAt} (${work.count} over 50 ms)`;
  function assertResponsive(work) {
    assert.ok(work.messages > 30, `${work.messages} messages of the cloth worker`);
    assert.ok(work.frame < LONGEST_CLOTH_WORK, `a frame callback took ${work.frame.toFixed(0)} ms`);
    assert.ok(work.message < LONGEST_CLOTH_WORK, `a cloth worker message took ${work.message.toFixed(0)} ms`);
    assert.ok(work.script < LONGEST_SCRIPT, `a script blocked the main thread for ${work.script.toFixed(0)} ms: ${work.scriptOf}`);
    assert.ok(work.longest < LONGEST_TASK, `a task blocked the main thread for ${work.longest.toFixed(0)} ms`);
  }


  await check('without WebGPU (ticket 41): Simulate runs the CPU solver in the cloth worker: the sample bodice sews and rests on the avatar, the same as the CPU reference; no long task on the main thread', async () => {
    const { context, page, problems } = await open();
    const simulate = page.getByRole('button', { name: 'Simulate', exact: true });
    assert.equal(await simulate.isDisabled(), false, 'Simulate is on with WebGL2');
    const started = Date.now();
    await simulate.click();
    await waitForCanvasData(page, 'simulation', 'running', 60_000);
    // From the first frames on (building the cloth is the main thread's work, as with WebGPU).
    await framesFrom(page, 2);
    const tasks = await watchTasks(page);
    assert.equal(await page.evaluate(() => window.__work.clothWorkers), 1, 'one cloth worker');
    const opening = await seamGaps(page);
    await framesFrom(page, 60);
    const running = await simulationInfo(page);
    await shot(page, 'cpu-cloth-running');
    await waitForCanvasData(page, 'simulation', 'rest', 300_000);
    const took = Date.now() - started;
    const work = await tasks.stop();
    const info = await simulationInfo(page);
    const rest = await seamGaps(page);
    const against = await page.evaluate(() => window.__toileSimulation.contact());
    assert.match((await page.getByTestId('simulation-status').innerText()).replace(/\s+/g, ' '), /Cloth at rest/);
    await page.locator(CANVAS_3D).focus();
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
    await waitForCanvasData(page, 'simulation', 'running', 60_000);
    await framesFrom(page, 60);

    // Denim on both pieces, while it runs: the cloth goes on from its state, blue.
    let builds = (await simulationInfo(page)).builds;
    await page.getByRole('treeitem', { name: /Front/ }).first().click();
    await page.getByRole('treeitem', { name: /Back/ }).first().click({ modifiers: ['Shift'] });
    await addFabric(page, 'Denim');
    await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 30_000 });
    const denim = await simulationInfo(page);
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
    const edited = await simulationInfo(page);
    assert.ok(edited.carried, 'the cloth went on from its state (edit)');
    assert.equal(edited.carried.kept, 1, JSON.stringify(edited.carried));
    assert.equal(edited.carried.mapped, 1, JSON.stringify(edited.carried));
    await framesFrom(page, 20);
    const sewn = await seamGaps(page);
    assert.ok(sewn.maxGap < 0.0105, `a seam is ${mm(sewn.maxGap)} open after the edit`);

    // Take the cloth with the mouse and pull it up 40 px.
    await page.locator(CANVAS_3D).focus();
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
    const plainCloth = await picture3d(page);
    await page.getByRole('button', { name: 'Fit map', exact: true }).click();
    await page.getByTestId('fit-legend').waitFor();
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForCanvasData(page, 'simulation', 'running');
    await waitForCanvasData(page, 'simulation', 'rest', 300_000);
    const strains = await page.evaluate(() => window.__toileFitMap.cloth());
    const difference = Math.max(...strains.gpu.map((s, i) => Math.abs(s - strains.cpu[i])));
    const mapped = await picture3d(page);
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
    await largerAvatarWhileSimulating(page, h);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('without WebGPU (ticket 46): a piece on layer 1 over another: the cloth worker collides the cloth with itself as the CPU reference does (0 m), the contacts pushing', async () => {
    const { context, page, problems } = await open('layers');
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForCanvasData(page, 'simulation', 'running', 60_000);
    await framesFrom(page, 2);
    await compareWithContacts(page, 'worker against the CPU reference');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('without WebGPU (ticket 41): the T-shirt at 20 mm on the CPU: the frame time; a slow CPU gets a larger mesh edge length proposed, and the cloth goes on with it', async () => {
    const { context, page, problems } = await open('t-shirt');
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await waitForCanvasData(page, 'simulation', 'running', 60_000);
    await framesFrom(page, 2);
    const tasks = await watchTasks(page);
    await page.waitForFunction(() => window.__toileSimulation.info().cpuFrameMs !== null, null, { timeout: 120_000 });
    await framesFrom(page, 20);
    const work = await tasks.stop();
    const info = await simulationInfo(page);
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
      const { builds } = await simulationInfo(page);
      await use.click();
      await page.waitForFunction((n) => window.__toileSimulation.info().builds > n, builds, { timeout: 60_000 });
      const coarser = await simulationInfo(page);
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
}
