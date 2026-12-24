// Browser checks of v2 ticket 22 (the person in place of the mannequin), run by browser-test.mjs
// with its helpers. Each opens the app as for a person who did not choose a model (`person: true`).
// The 3D canvas is read in the frame that draws it: a screenshot of a WebGPU canvas is empty on
// some machines.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { accessor, parseGlb } from './browser-test-export.mjs';
import { unzip } from './browser-test-mockup.mjs';
import { targetProblems } from './browser-test-window.mjs';

const require = createRequire(import.meta.url);
const CANVAS = 'canvas[aria-label="3D view canvas"]';
const FILES = '**/assets/person/**';

/** Places on the body in the advanced editor at 1280 × 800, as fractions of the 3D canvas. */
const CHEST = [0.52, 0.28];
const HIP = [0.45, 0.5];
const THIGH = [0.44, 0.62];
const OPTIONS = { person: true, viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 };

/** Skin is warm; the base layer and the mannequin are not. */
const isSkin = ([r, , b]) => r - b > 35;
const isGray = ([r, g, b]) => Math.max(r, g, b) - Math.min(r, g, b) < 30;

export async function personChecks(h) {
  const { check, openApp, openPlain, waitForStatus, waitForCanvasData, shot, axe } = h;
  const validator = require('gltf-validator');

  /** The colors of the 3D canvas at `places`, in the frame after a step of the camera and back. */
  /** The canvas as it is drawn now (a data URL): a key redraws the view, and the frame is read at once. */
  const canvasData = (page) =>
    page.evaluate((selector) => {
      const canvas = document.querySelector(selector);
      const press = (key) => canvas.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
      return new Promise((resolve) => {
        press('ArrowLeft');
        requestAnimationFrame(() => {
          press('ArrowRight');
          requestAnimationFrame(() => resolve(canvas.toDataURL('image/png')));
        });
      });
    }, CANVAS);
  const colors = async (page, places) =>
    page.evaluate(
      async ([data, places]) => {
        const image = new Image();
        image.src = data;
        await image.decode();
        const copy = document.createElement('canvas');
        copy.width = image.width;
        copy.height = image.height;
        const context = copy.getContext('2d', { willReadFrequently: true });
        context.drawImage(image, 0, 0);
        return places.map(([x, y]) => [...context.getImageData(Math.floor(x * copy.width), Math.floor(y * copy.height), 1, 1).data].slice(0, 3));
      },
      [await canvasData(page), places],
    );

  /** A new, empty project: the body alone. */
  async function newProject(page) {
    await page.keyboard.press('ControlOrMeta+n');
    await waitForStatus(page, '0 pieces');
    await waitForCanvasData(page, 'avatar', 'ready', 30_000);
  }
  const waitForPerson = (page, state = 'shown') => waitForCanvasData(page, 'person', state, 120_000);

  /**
   * How many pixels of an image (a data URL, or the bytes of a file) are not fully opaque. The hair
   * is cut out by the samples of a pixel: it must not leave holes in what is behind it.
   */
  const seeThrough = (page, data) =>
    page.evaluate(
      async (data) => {
        const image = new Image();
        image.src = data;
        await image.decode();
        const copy = document.createElement('canvas');
        copy.width = image.width;
        copy.height = image.height;
        const context = copy.getContext('2d', { willReadFrequently: true });
        context.drawImage(image, 0, 0);
        const { data: rgba } = context.getImageData(0, 0, copy.width, copy.height);
        let count = 0;
        for (let i = 3; i < rgba.length; i += 4) if (rgba[i] < 255) count++;
        return count;
      },
      typeof data === 'string' ? data : `data:;base64,${Buffer.from(data).toString('base64')}`,
    );

  /** The person is on the canvas, clothed: skin on the thigh, the base layer on chest and hips. */
  async function assertClothed(page, label) {
    const [chest, hip, thigh] = await colors(page, [CHEST, HIP, THIGH]);
    assert.ok(isSkin(thigh), `${label}: skin on the thigh: ${thigh}`);
    assert.ok(isGray(chest) && !isSkin(chest), `${label}: the base layer on the chest: ${chest}`);
    assert.ok(isGray(hip) && !isSkin(hip), `${label}: the base layer on the hips: ${hip}`);
  }
  async function assertMannequin(page, label) {
    for (const color of await colors(page, [CHEST, HIP, THIGH])) assert.ok(isGray(color) && !isSkin(color), `${label}: the mannequin: ${color}`);
  }

  /** The design editor's Model tab of the library. */
  async function openModelTab(page) {
    await page.evaluate(() => (location.hash = '#/design'));
    await page.getByTestId('studio').waitFor();
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Avatar' }).click();
    const panel = page.locator('.library .panel');
    await panel.getByRole('group', { name: 'Show as' }).waitFor();
    return panel;
  }

  await check('The person (v2 ticket 22), WebGPU: the mannequin until its files are there, then the person in her base layer; a man; offline once loaded', async () => {
    const { context, page, problems } = await openApp(OPTIONS);
    // Hold the person's files: the first picture does not wait for them.
    const held = [];
    let hold = true;
    await context.route(FILES, (route) => (hold ? held.push(route) : route.continue()));
    await page.reload();
    await waitForStatus(page, 'No project');
    await newProject(page);
    await waitForPerson(page, 'loading');
    await assertMannequin(page, 'before the files');
    hold = false;
    await Promise.all(held.map((route) => route.continue()));
    await waitForPerson(page);
    await assertClothed(page, 'a woman');
    await shot(page, 'person-woman');

    // A man, from the Model tab.
    const panel = await openModelTab(page);
    const woman = await page.locator(CANVAS).getAttribute('data-mannequin');
    await panel.getByRole('radio', { name: 'Male', exact: true }).click();
    await page.waitForFunction(
      ([selector, woman]) => {
        const { mannequin, person } = document.querySelector(selector)?.dataset ?? {};
        return mannequin !== woman && person === 'shown';
      },
      [CANVAS, woman],
      { timeout: 120_000 },
    );
    await shot(page, 'person-man-design');

    // Offline once loaded: no file comes from the network, the person is still there.
    await context.route(FILES, (route) => route.abort());
    await page.evaluate(() => (location.hash = '#/advanced'));
    await page.reload();
    await waitForCanvasData(page, 'avatar', 'ready', 30_000);
    await waitForPerson(page);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('The person (v2 ticket 22): the Model tab chooses the model, skin tone and hair with the keyboard and by touch, kept on the device; axe', async () => {
    const { context, page, problems } = await openApp({ ...OPTIONS, hasTouch: true });
    await newProject(page);
    await waitForPerson(page);
    const panel = await openModelTab(page);
    const radio = (group, name) => panel.getByRole('group', { name: group }).getByRole('radio', { name, exact: true });
    assert.equal(await radio('Show as', 'Person').getAttribute('aria-checked'), 'true', 'a person is the default');
    assert.equal(await radio('Hair', 'Low bun').getAttribute('aria-checked'), 'true', 'a low bun is the default');
    // Keys: the arrows move in a group, Space chooses; Enter presses a swatch.
    await radio('Hair', 'Low bun').focus();
    await page.keyboard.press('ArrowRight');
    await page.keyboard.press('Space');
    assert.equal(await radio('Hair', 'Ponytail').getAttribute('aria-checked'), 'true');
    await waitForPerson(page);
    const deep = panel.getByRole('button', { name: 'Deep' });
    await deep.focus();
    await page.keyboard.press('Enter');
    assert.equal(await deep.getAttribute('aria-pressed'), 'true');
    assert.deepEqual(await targetProblems(page, '.library .panel'), []);
    await axe(page, 'the Model tab');
    await shot(page, 'person-model-tab');

    await page.reload();
    await waitForCanvasData(page, 'avatar', 'ready', 30_000);
    const again = await openModelTab(page);
    assert.equal(await again.getByRole('button', { name: 'Deep' }).getAttribute('aria-pressed'), 'true', 'the tone stays');
    assert.equal(await again.getByRole('radio', { name: 'Ponytail' }).getAttribute('aria-checked'), 'true', 'the hair stays');
    await again.getByRole('group', { name: 'Show as' }).getByRole('radio', { name: 'Mannequin' }).click();
    await waitForPerson(page, 'off');
    assert.equal(await again.getByRole('button', { name: 'Deep' }).count(), 0);
    await page.reload();
    await waitForCanvasData(page, 'avatar', 'ready', 30_000);
    await waitForPerson(page, 'off');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('The person (v2 ticket 22): a body that does not load leaves the mannequin and nothing breaks', async () => {
    const { context, page, problems } = await openApp(OPTIONS);
    await context.route('**/assets/person/male*', (route) => route.abort());
    await newProject(page);
    await waitForPerson(page);
    const panel = await openModelTab(page);
    await panel.getByRole('radio', { name: 'Male', exact: true }).click();
    await waitForPerson(page, 'failed');
    assert.match(await panel.getByRole('status').innerText(), /did not load/);
    await page.evaluate(() => (location.hash = '#/advanced'));
    await waitForCanvasData(page, 'avatar', 'ready', 30_000);
    await waitForPerson(page, 'failed');
    await assertMannequin(page, 'a man whose files do not load');
    // The woman loads again.
    await page.keyboard.press('ControlOrMeta+z');
    await waitForPerson(page);
    await assertClothed(page, 'back to the woman');
    assert.deepEqual(
      problems.filter((p) => !/The person could not be loaded|net::ERR_FAILED/.test(p)),
      [],
    );
    await context.close();
  });

  /** The colors of an image file (bytes) at `places`, as fractions of its size. */
  const picked = (page, bytes, places) =>
    page.evaluate(
      async ([data, places]) => {
        const image = new Image();
        image.src = `data:;base64,${data}`;
        await image.decode();
        const copy = document.createElement('canvas');
        copy.width = image.width;
        copy.height = image.height;
        const context = copy.getContext('2d', { willReadFrequently: true });
        context.drawImage(image, 0, 0);
        return places.map(([x, y]) => [...context.getImageData(Math.floor(x * copy.width), Math.floor(y * copy.height), 1, 1).data].slice(0, 3));
      },
      [Buffer.from(bytes).toString('base64'), places],
    );

  await check('The person (v2 ticket 22): a glTF file with the avatar has the person with her base layer in the skin texture; with the mannequin, the mannequin', async () => {
    const { context, page, problems } = await openApp({ ...OPTIONS, acceptDownloads: true });
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: 'Open sample' }).click();
    await waitForStatus(page, '2 pieces');
    await waitForCanvasData(page, 'placed', '2', 30_000);
    await waitForPerson(page);
    const exported = async () => {
      await page.getByRole('button', { name: 'File' }).click();
      const [download] = await Promise.all([page.waitForEvent('download', { timeout: 120_000 }), page.getByRole('menuitem', { name: 'Export glTF with avatar' }).click()]);
      const chunks = [];
      for await (const chunk of await download.createReadStream()) chunks.push(chunk);
      return new Uint8Array(Buffer.concat(chunks));
    };
    const bytes = await exported();
    const report = await validator.validateBytes(bytes);
    assert.equal(report.issues.numErrors, 0, JSON.stringify(report.issues.messages));
    assert.equal(report.issues.numWarnings, 0, JSON.stringify(report.issues.messages));
    const glb = parseGlb(bytes);
    const { json } = glb;
    const names = json.meshes.map((m) => m.name);
    for (const name of ['Avatar skin', 'Avatar eyes', 'Avatar brows', 'Avatar lashes', 'Avatar hair', 'Avatar shoes']) assert.ok(names.includes(name), `${name} in ${names}`);
    assert.ok(!names.includes('Avatar'), 'the mannequin is not there too');
    const material = json.materials.find((m) => m.name === 'Avatar skin');
    const image = json.images[json.textures[material.pbrMetallicRoughness.baseColorTexture.index].source];
    assert.equal(image.mimeType, 'image/jpeg');
    assert.equal(json.materials.find((m) => m.name === 'Avatar hair').alphaMode, 'MASK');

    // No shader here: the base layer must be in the texture itself. Every vertex of the trunk at the
    // height of the chest and of the hips has the base layer's gray (the arms are away from the middle).
    const { attributes } = json.meshes.find((m) => m.name === 'Avatar skin').primitives[0];
    const [at, uv] = [accessor(glb, attributes.POSITION), accessor(glb, attributes.TEXCOORD_0)];
    const heights = at.filter((_, i) => i % 3 === 1);
    const [low, high] = [Math.min(...heights), Math.max(...heights)];
    const places = [[], []];
    for (let i = 0; i < heights.length; i++) {
      const up = (heights[i] - low) / (high - low);
      if (Math.abs(at[3 * i]) > 0.08) continue;
      if (up > 0.68 && up < 0.71) places[0].push([uv[2 * i], uv[2 * i + 1]]);
      if (up > 0.49 && up < 0.52) places[1].push([uv[2 * i], uv[2 * i + 1]]);
    }
    const view = json.bufferViews[image.bufferView];
    const jpeg = glb.bin.subarray(view.byteOffset, view.byteOffset + view.byteLength);
    for (const [name, list] of [['chest', places[0]], ['hips', places[1]]]) {
      assert.ok(list.length > 20, `${name}: ${list.length} vertices`);
      const bare = (await picked(page, jpeg, list)).filter((color) => !isGray(color) || isSkin(color));
      assert.deepEqual(bare, [], `${name}: without the base layer`);
    }

    await page.evaluate(() => (location.hash = '#/design'));
    await page.getByTestId('studio').waitFor();
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Avatar' }).click();
    await page.locator('.library .panel').getByRole('radio', { name: 'Mannequin' }).click();
    await page.evaluate(() => (location.hash = '#/advanced'));
    await waitForPerson(page, 'off');
    const plain = parseGlb(await exported()).json.meshes.map((m) => m.name);
    assert.deepEqual(plain, ['Front', 'Back', 'Avatar']);
    assert.deepEqual(problems, []);
    await context.close();
  });

  // The video and the pictures of the collection are drawn by the same code as the mockup images.
  await check('The person (v2 ticket 22): mockup images show the person in her base layer under the garment; the ghost mannequin shows no body', async () => {
    // WebGL2: the cloth comes to rest sooner on the CPU than in WebGPU in software.
    const { context, page, problems } = await openPlain(null, { ...OPTIONS, acceptDownloads: true });
    await newProject(page);
    await waitForPerson(page);
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: 'New from template' }).click();
    await page.getByRole('menuitem', { name: 'T-shirt' }).click();
    await waitForStatus(page, '6 pieces');
    await page.evaluate(() => (location.hash = '#/design'));
    await page.getByTestId('studio').waitFor();
    await waitForCanvasData(page, 'simulation', 'rest', 900_000);
    await waitForPerson(page);
    const front = async (kind) => {
      await page.getByRole('button', { name: 'Export', exact: true }).click();
      await page.getByRole('menuitem', { name: 'Export mockup images' }).click();
      const dialog = page.getByRole('dialog', { name: 'Export mockup images' });
      await dialog.getByRole('radio', { name: kind }).click();
      await dialog.getByRole('button', { name: 'Make images' }).click();
      await dialog.getByText(/images are ready/).waitFor({ timeout: 900_000 });
      const [download] = await Promise.all([page.waitForEvent('download'), dialog.getByRole('button', { name: 'Download zip' }).click()]);
      const chunks = [];
      for await (const chunk of await download.createReadStream()) chunks.push(chunk);
      await page.keyboard.press('Escape');
      await dialog.waitFor({ state: 'detached' });
      return unzip(Buffer.concat(chunks)).find((file) => file.name.endsWith('Front.png')).bytes;
    };
    // The hips below the shirt, and a thigh.
    const places = [[0.46, 0.54], [0.46, 0.65]];
    const onAvatar = await front('On the avatar');
    assert.equal(await seeThrough(page, onAvatar), 0, 'pixels of the mockup image that are not opaque');
    const [hip, thigh] = await picked(page, onAvatar, places);
    assert.ok(isSkin(thigh), `skin on the thigh: ${thigh}`);
    assert.ok(isGray(hip) && !isSkin(hip) && hip[0] < 235, `the base layer on the hips: ${hip}`);
    for (const color of await picked(page, await front('Ghost mannequin'), places)) assert.ok(isGray(color), `no body: ${color}`);
    assert.deepEqual(problems.filter((p) => !/GPU stall|ReadPixels/.test(p)), []);
    await context.close();
  });

  await check('The person (v2 ticket 22), WebGL2: the person in her base layer', async () => {
    const { context, page, problems } = await openPlain(null, OPTIONS);
    await page.waitForFunction(() => window.__toile?.graphics === 'webgl2', null, { timeout: 15_000 });
    await newProject(page);
    await waitForPerson(page);
    await assertClothed(page, 'WebGL2');
    assert.equal(await seeThrough(page, await canvasData(page)), 0, 'pixels of the canvas that are not opaque');
    await shot(page, 'person-woman-webgl2');
    assert.deepEqual(problems.filter((p) => !/GPU stall|ReadPixels/.test(p)), []);
    await context.close();
  });
}
