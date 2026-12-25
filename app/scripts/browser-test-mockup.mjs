// Browser checks of v2 ticket 10 (Export > mockup images and 360° video), run by browser-test.mjs
// with its helpers. The T-shirt (File > New from template) drapes once in the design editor; then:
// the front, back and side at 2048 px in two colorways (a zip), each compared with a small
// reference picture (scripts/references/) by its 64 × 64 averages, so another machine's rounding
// passes; the ghost mannequin on a transparent background (the alpha, and no dark or light rim);
// and the turn as a video that the browser plays. Then the same front, back and side with WebGL2
// (the cloth on the CPU), against the same references, at touch density with a share sheet.
// UPDATE_REFERENCES=1 writes the references from the WebGPU pictures.
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { targetProblems } from './browser-test-window.mjs';

const CANVAS_3D = 'canvas[aria-label="3D view canvas"]';
const REFERENCES = new URL('./references/', import.meta.url);
const VIEWS = ['front', 'back', 'side'];
/** The side of a reference picture, px. */
const SMALL = 64;
/** How far a front-lit color of a final picture may be from the chosen one, of 255. */
const COLOR_WITHIN = 15;

/** The color of the chest in 64 × 64 averages: the middle of the picture, a third from the top. */
function chest(average) {
  const sum = [0, 0, 0];
  for (let y = 19; y < 24; y++) for (let x = 30; x < 34; x++) for (let c = 0; c < 3; c++) sum[c] += average[(y * SMALL + x) * 4 + c];
  return sum.map((v) => Math.round(v / 20));
}

/** The files of a zip with stored entries (app/src/mockup/zip.ts). */
export function unzip(bytes) {
  const files = [];
  for (let at = 0; bytes.readUInt32LE(at) === 0x04034b50; ) {
    assert.equal(bytes.readUInt16LE(at + 8), 0, 'stored');
    const size = bytes.readUInt32LE(at + 18);
    const name = bytes.readUInt16LE(at + 26);
    const data = at + 30 + name + bytes.readUInt16LE(at + 28);
    files.push({ name: bytes.toString('utf8', at + 30, at + 30 + name), bytes: bytes.subarray(data, data + size) });
    at = data + size;
  }
  return files;
}

export async function mockupChecks(h) {
  const { check, openApp, openPlain, waitForStatus, waitForCanvasData, shot, axe } = h;
  const screenshots = process.env.SCREENSHOTS;

  /** The T-shirt in the design editor; the cloth drapes by itself. */
  async function openTShirt({ page }) {
    await waitForCanvasData(page, 'avatar', 'ready', 30_000);
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: 'New from template' }).click();
    await page.getByRole('menuitem', { name: 'T-shirt' }).click();
    await waitForStatus(page, '6 pieces');
    await page.evaluate(() => (location.hash = '#/design'));
    await page.getByTestId('studio').waitFor();
    await page.getByRole('button', { name: 'Close message' }).first().click({ timeout: 2000 }).catch(() => {});
    await waitForCanvasData(page, 'simulation', 'rest', 900_000);
  }

  /** Opens Export > `item` and returns the dialog. */
  async function openExport(page, item, title) {
    await page.getByRole('button', { name: 'Export', exact: true }).click();
    await page.getByRole('menu').waitFor();
    await page.getByRole('menuitem', { name: item }).click();
    await page.getByRole('menu').waitFor({ state: 'detached' });
    const dialog = page.getByRole('dialog', { name: title });
    await dialog.waitFor();
    return dialog;
  }

  /** Clicks `button` of the dialog's result and returns the downloaded bytes. */
  async function downloaded(page, dialog, button) {
    const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), dialog.getByRole('button', { name: button, exact: true }).click()]);
    return readFile(await download.path());
  }

  /**
   * What a PNG shows, decoded by the browser: its size, its corner, its 64 × 64 averages, how much
   * of it is there (not the background), and the rim of a transparent one.
   */
  const facts = (page, png) =>
    page.evaluate(
      async ([base64, small]) => {
        const blob = new Blob([Uint8Array.from(atob(base64), (c) => c.charCodeAt(0))], { type: 'image/png' });
        const bitmap = await createImageBitmap(blob, { premultiplyAlpha: 'none' });
        const { width, height } = bitmap;
        const canvas = new OffscreenCanvas(width, height);
        const context = canvas.getContext('2d', { willReadFrequently: true });
        context.drawImage(bitmap, 0, 0);
        const data = context.getImageData(0, 0, width, height).data;
        const corner = [...data.subarray(0, 4)];
        const sums = new Float64Array(small * small * 4);
        const counts = new Float64Array(small * small);
        let there = 0;
        let partial = 0;
        const rim = { sum: 0, inner: 0, count: 0 };
        const light = (i) => 0.21 * data[i] + 0.72 * data[i + 1] + 0.07 * data[i + 2];
        for (let y = 0; y < height; y++) {
          for (let x = 0; x < width; x++) {
            const i = (y * width + x) * 4;
            const cell = Math.floor((y * small) / height) * small + Math.floor((x * small) / width);
            // Over white, so a transparent picture and a white one compare the same way.
            const a = data[i + 3] / 255;
            for (let c = 0; c < 3; c++) sums[cell * 4 + c] += data[i + c] * a + 255 * (1 - a);
            sums[cell * 4 + 3] += data[i + 3];
            counts[cell]++;
            const background = data[i + 3] === 0 || (data[i] >= 253 && data[i + 1] >= 253 && data[i + 2] >= 253);
            if (!background) there++;
            // A pixel of the rim (partly there) and the opaque pixel 3 px inside of it.
            if (data[i + 3] > 64 && data[i + 3] < 192) {
              partial++;
              for (const step of [-12, 12, -12 * width, 12 * width]) {
                const j = i + step;
                if (j >= 0 && j < data.length && data[j + 3] === 255) {
                  rim.sum += light(i);
                  rim.inner += light(j);
                  rim.count++;
                  break;
                }
              }
            }
          }
        }
        const average = Array.from(sums, (sum, i) => Math.round(sum / counts[i >> 2]));
        return {
          width,
          height,
          corner,
          average,
          there: there / (width * height),
          partial,
          rim: rim.count ? (rim.sum - rim.inner) / rim.count : 0,
        };
      },
      [png.toString('base64'), SMALL],
    );

  /** A 64 × 64 PNG of the averages, encoded by the browser. */
  const smallPng = async (page, average) =>
    Buffer.from(
      await page.evaluate(
        async ([average, small]) => {
          const canvas = new OffscreenCanvas(small, small);
          canvas.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(average), small, small), 0, 0);
          const bytes = new Uint8Array(await (await canvas.convertToBlob({ type: 'image/png' })).arrayBuffer());
          return btoa(String.fromCharCode(...bytes));
        },
        [average, SMALL],
      ),
      'base64',
    );

  /** Compares the views with the references. */
  async function compare(page, views, label) {
    for (const view of VIEWS) {
      const file = new URL(`mockup-${view}.png`, REFERENCES);
      if (process.env.UPDATE_REFERENCES && label === 'WebGPU') {
        await mkdir(REFERENCES, { recursive: true });
        await writeFile(file, await smallPng(page, views[view].average));
      }
      assert.ok(existsSync(file), `${file.pathname}: run with UPDATE_REFERENCES=1 to make it`);
      const reference = (await facts(page, await readFile(file))).average;
      const differences = reference.map((value, i) => Math.abs(value - views[view].average[i]));
      const mean = differences.reduce((a, b) => a + b, 0) / differences.length;
      const far = differences.filter((d) => d > 48).length / differences.length;
      console.log(`      ${label}, ${view}: ${mean.toFixed(2)} of 255 from the reference on average, ${(far * 100).toFixed(2)} % of the values more than 48 away`);
      assert.ok(mean < 6 && far < 0.03, `${label}: the ${view} view is not the reference`);
    }
  }

  async function save(name, bytes) {
    if (!screenshots) return;
    await mkdir(screenshots, { recursive: true });
    await writeFile(`${screenshots}/${name}`, bytes);
  }

  await check('Export mockup images and 360° video (v2 ticket 10), WebGPU: front, back and side at 2048 px in two colorways in a zip, as the references; a ghost mannequin on a transparent background with a clean rim; a video of the turn that plays; the view does not change; axe', async () => {
    const opened = await openApp({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    const { context, page, problems } = opened;
    await openTShirt(opened);
    // A second colorway, in denim; then back to the first.
    await page.getByRole('toolbar', { name: 'Library' }).getByRole('radio', { name: 'Fabrics' }).click();
    const panel = page.locator('.library .panel');
    await panel.getByRole('button', { name: 'Add colorway' }).click();
    await page.getByRole('combobox', { name: 'Fabric' }).first().click();
    await page.getByRole('option', { name: 'Denim', exact: true }).click();
    await page.getByRole('option').first().waitFor({ state: 'detached' });
    await panel.getByRole('combobox').click();
    await page.getByRole('option', { name: 'Colorway 1', exact: true }).click();
    await page.getByRole('option').first().waitFor({ state: 'detached' });
    await page.getByRole('button', { name: 'Close the library' }).click();
    await panel.waitFor({ state: 'detached' });
    await waitForCanvasData(page, 'simulation', 'rest', 900_000);
    const view = () => page.locator(CANVAS_3D).screenshot();
    const before = await view();
    const builds = (await page.evaluate(() => window.__toileSimulation.info())).builds;

    const dialog = await openExport(page, 'Export mockup images', 'Export mockup images');
    for (const [group, name] of [['Avatar', 'On the avatar'], ['Background', 'White'], ['Size', '2048 px'], ['Colorways', 'All colorways (2)']]) {
      const radio = dialog.getByRole('group', { name: group }).getByRole('radio', { name, exact: true });
      assert.equal(await radio.getAttribute('aria-checked'), 'true', `${group}: ${name} is the default`);
    }
    await axe(page, 'the mockup dialog');
    await shot(page, 'mockup-dialog');
    // The references are quick pictures; the final ones have their own check (v2 ticket 32).
    await dialog.getByRole('radio', { name: 'Quick' }).click();
    let start = Date.now();
    await dialog.getByRole('button', { name: 'Make images' }).click();
    await dialog.getByText('6 images are ready.').waitFor({ timeout: 300_000 });
    console.log(`      6 images of 2048 px in ${((Date.now() - start) / 1000).toFixed(1)} s (SwiftShader)`);
    await axe(page, 'the mockup images');
    await shot(page, 'mockup-images');
    const files = unzip(await downloaded(page, dialog, 'Download zip'));
    assert.deepEqual(
      files.map((f) => f.name.replace(/^.* - (Colorway \d) - /, '$1 ')),
      ['Colorway 1 Front.png', 'Colorway 1 Back.png', 'Colorway 1 Side.png', 'Colorway 2 Front.png', 'Colorway 2 Back.png', 'Colorway 2 Side.png'],
    );
    const views = {};
    for (const [i, file] of files.entries()) {
      await save(`webgpu-${file.name}`, file.bytes);
      const found = await facts(page, file.bytes);
      assert.deepEqual([found.width, found.height], [2048, 2048]);
      assert.deepEqual(found.corner, [255, 255, 255, 255], 'a white background');
      assert.ok(found.there > 0.05 && found.there < 0.7, `the avatar and the garment are there: ${found.there}`);
      if (i < 3) views[VIEWS[i]] = found;
      // (From the side the arm is in front of the chest.)
      else if (VIEWS[i - 3] !== 'side') {
        // Denim: bluer than the jersey of the first colorway, in the same place.
        const [denim, jersey] = [chest(found.average), chest(views[VIEWS[i - 3]].average)];
        console.log(`      ${file.name.replace(/^.* - (Colorway \d) - (.*)\.png$/, '$2')}: the chest is ${denim} in denim, ${jersey} in jersey`);
        assert.ok(denim[2] - denim[0] > jersey[2] - jersey[0] + 15, `${file.name} is denim`);
      }
    }
    await compare(page, views, 'WebGPU');

    // The ghost mannequin on nothing, one colorway.
    await dialog.getByRole('button', { name: 'Change options' }).click();
    await dialog.getByRole('radio', { name: 'Ghost mannequin' }).click();
    await dialog.getByRole('radio', { name: 'Transparent' }).click();
    await dialog.getByRole('radio', { name: '1024 px' }).click();
    await dialog.getByRole('radio', { name: 'Only Colorway 1' }).click();
    await dialog.getByRole('button', { name: 'Make images' }).click();
    await dialog.getByText('3 images are ready.').waitFor({ timeout: 300_000 });
    await shot(page, 'mockup-ghost');
    for (const file of unzip(await downloaded(page, dialog, 'Download zip'))) {
      await save(`ghost-${file.name}`, file.bytes);
      const found = await facts(page, file.bytes);
      assert.deepEqual([found.width, found.corner[3]], [1024, 0], 'a transparent background');
      // Without the avatar the camera frames the garment alone, so it fills more of the picture.
      assert.ok(found.there > 0.15 && found.there < 0.75, `the garment is there: ${found.there}`);
      console.log(`      ghost ${file.name.replace(/^.* - /, '')}: ${(found.there * 100).toFixed(1)} % garment, ${found.partial} rim pixels, ${found.rim.toFixed(1)} of 255 lighter than inside`);
      assert.ok(found.partial > 200 && Math.abs(found.rim) < 24, `a clean rim: ${found.partial} pixels, ${found.rim}`);
    }
    await dialog.getByRole('button', { name: 'Close' }).first().click();
    await dialog.waitFor({ state: 'detached' });
    // The view shows what it showed, and the cloth was not made again.
    assert.ok(before.equals(await view()), 'the view did not change');
    assert.equal((await page.evaluate(() => window.__toileSimulation.info())).builds, builds);

    // The video of the turn.
    const video = await openExport(page, 'Export 360° video', 'Export 360° video');
    await video.getByRole('radio', { name: '720 px' }).click();
    start = Date.now();
    await video.getByRole('button', { name: 'Make video' }).click();
    await video.getByText(/^Frame \d+ of 180$/).waitFor({ timeout: 120_000 });
    await video.getByText(/^The video is ready \((MP4|WebM)\)\.$/).waitFor({ timeout: 600_000 });
    console.log(`      the video: ${((Date.now() - start) / 1000).toFixed(1)} s to make (SwiftShader)`);
    await axe(page, 'the video');
    await shot(page, 'mockup-video');
    const played = await video.locator('video').evaluate(async (element) => {
      const done = (event) => new Promise((resolve) => element.addEventListener(event, resolve, { once: true }));
      if (element.readyState < 2) await done('loadeddata');
      element.pause();
      const at = async (time) => {
        element.currentTime = time;
        await done('seeked');
        const canvas = new OffscreenCanvas(90, 90);
        const context = canvas.getContext('2d');
        context.drawImage(element, 0, 0, 90, 90);
        return context.getImageData(0, 0, 90, 90).data;
      };
      const [front, back] = [await at(0), await at(3)];
      let changed = 0;
      for (let i = 0; i < front.length; i += 4) if (Math.abs(front[i] - back[i]) > 16) changed++;
      return { duration: element.duration, width: element.videoWidth, height: element.videoHeight, corner: [...front.subarray(0, 3)], changed: changed / (90 * 90) };
    });
    const bytes = await downloaded(page, video, 'Download');
    const mp4 = bytes.toString('latin1', 4, 8) === 'ftyp';
    await save(`turn.${mp4 ? 'mp4' : 'webm'}`, bytes);
    console.log(`      ${mp4 ? 'MP4' : 'WebM'}, ${(bytes.length / 1e6).toFixed(2)} MB, ${played.duration.toFixed(2)} s, ${played.width} × ${played.height}; front and back differ in ${(played.changed * 100).toFixed(1)} % of the pixels`);
    assert.ok(mp4 || bytes.readUInt32BE(0) === 0x1a45dfa3, 'an MP4 or a WebM file');
    assert.ok(Math.abs(played.duration - 6) < 0.1, `6 s: ${played.duration}`);
    assert.deepEqual([played.width, played.height], [720, 720]);
    assert.ok(played.corner.every((c) => c > 240), `the white background: ${played.corner}`);
    assert.ok(played.changed > 0.01, 'the turn shows another side');
    await video.getByRole('button', { name: 'Close' }).first().click();
    await video.waitFor({ state: 'detached' });
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Export mockup images (v2 ticket 10), WebGL2, touch: front, back and side are as the WebGPU references; the targets are 44 px and 8 px apart; Share gives every file to the share sheet at once', async () => {
    // A share sheet that records the files (the test browser has none).
    const sheet = () => {
      Object.defineProperty(navigator, 'canShare', { value: () => true });
      Object.defineProperty(navigator, 'share', { value: async ({ files }) => void (window.__shared = files.map((file) => file.name)) });
    };
    const opened = await openPlain(sheet, { viewport: { width: 1366, height: 1024 }, deviceScaleFactor: 1, hasTouch: true });
    const { context, page } = opened;
    await page.waitForFunction(() => window.__toile?.graphics === 'webgl2', null, { timeout: 15_000 });
    await openTShirt(opened);
    const dialog = await openExport(page, 'Export mockup images', 'Export mockup images');
    assert.deepEqual(await targetProblems(page, '[role="dialog"]'), [], 'the options');
    await dialog.getByRole('radio', { name: '1024 px' }).click();
    await dialog.getByRole('radio', { name: 'Quick' }).click();
    await dialog.getByRole('button', { name: 'Make images' }).click();
    await dialog.getByText('3 images are ready.').waitFor({ timeout: 300_000 });
    assert.deepEqual(await targetProblems(page, '[role="dialog"]'), [], 'the result');
    await axe(page, 'the mockup images, touch');
    await shot(page, 'mockup-images-touch');
    await dialog.getByRole('button', { name: 'Share', exact: true }).click();
    const shared = await page.waitForFunction(() => window.__shared);
    assert.deepEqual((await shared.jsonValue()).map((name) => name.replace(/^.* - /, '')), ['Front.png', 'Back.png', 'Side.png']);
    const files = unzip(await downloaded(page, dialog, 'Download zip'));
    const views = {};
    for (const [i, file] of files.entries()) {
      await save(`webgl2-${file.name}`, file.bytes);
      views[VIEWS[i]] = await facts(page, file.bytes);
      assert.deepEqual(views[VIEWS[i]].corner, [255, 255, 255, 255]);
    }
    await compare(page, views, 'WebGL2');
    await context.close();
  });

  await check('Final pictures (v2 ticket 32): the default for images, with a light to choose; a finer cloth that Cancel stops; front, back and side in a studio with a shaded backdrop; the view and the cloth do not change; axe', async () => {
    const opened = await openApp({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    const { context, page, problems } = opened;
    await openTShirt(opened);
    const view = () => page.locator(CANVAS_3D).screenshot();
    const before = await view();
    const builds = (await page.evaluate(() => window.__toileSimulation.info())).builds;
    // A quarter of the samples (64): the color, the white and the shade are the same, a little
    // grainier.
    await page.evaluate(() => (window.__toileFinalSamples = 16));

    const dialog = await openExport(page, 'Export mockup images', 'Export mockup images');
    for (const [group, name] of [['Quality', 'Final'], ['Light', 'Soft box']]) {
      const radio = dialog.getByRole('group', { name: group }).getByRole('radio', { name, exact: true });
      assert.equal(await radio.getAttribute('aria-checked'), 'true', `${group}: ${name} is the default`);
    }
    const finer = dialog.getByRole('switch', { name: 'Finer cloth (takes longer)' });
    assert.equal(await finer.getAttribute('aria-checked'), 'true');
    await axe(page, 'the dialog of final pictures');
    await shot(page, 'final-dialog');
    await dialog.getByRole('radio', { name: '1024 px' }).click();

    // The finer cloth, stopped while it settles.
    await dialog.getByRole('button', { name: 'Make images' }).click();
    await dialog.getByText('Toile makes the cloth finer and lets it settle.').waitFor({ timeout: 120_000 });
    // No time is given while the cloth settles: how long it takes is not known.
    await dialog.getByText('Keep this page open until it is done.').waitFor();
    assert.equal(await dialog.getByText(/^About \d+ (s|min) left$/).count(), 0);
    await shot(page, 'final-finer');
    await dialog.getByRole('button', { name: 'Cancel' }).click();
    await dialog.getByRole('button', { name: 'Make images' }).waitFor({ timeout: 60_000 });

    // Without it: the studio, on white (the default) and on the shaded white.
    await finer.click();
    for (const background of ['White', 'Shaded white']) {
      if (background !== 'White') {
        await dialog.getByRole('button', { name: 'Change options' }).click();
        await dialog.getByRole('radio', { name: background }).click();
      }
      const start = Date.now();
      await dialog.getByRole('button', { name: 'Make images' }).click();
      await dialog.getByText('3 images are ready.').waitFor({ timeout: 900_000 });
      console.log(`      3 final images of 1024 px in ${((Date.now() - start) / 1000).toFixed(1)} s (SwiftShader)`);
      await axe(page, 'the final pictures');
      for (const file of unzip(await downloaded(page, dialog, 'Download zip'))) {
        if (screenshots) await writeFile(`${screenshots}/final-${background === 'White' ? '' : 'shaded-'}${file.name}`, file.bytes);
        const found = await facts(page, file.bytes);
        assert.deepEqual([found.width, found.height, found.corner[3]], [1024, 1024, 255]);
        const beside = found.average[(8 * SMALL + 20) * 4];
        if (background === 'White') {
          // Shops ask for a background of 255.
          assert.deepEqual([...found.corner, beside], [255, 255, 255, 255, 255], 'a white background');
        } else {
          assert.ok(found.corner[0] < beside - 6 && found.corner[0] > 180, `a shaded backdrop: ${found.corner[0]} in the corner, ${beside} beside the head`);
        }
        if (background === 'White' && /Front/.test(file.name)) {
          // The T-shirt's jersey is #a7adb5: the soft box shows the color that was chosen.
          const seen = chest(found.average);
          console.log(`      the chest is ${seen} for the chosen 167,173,181`);
          assert.ok([167, 173, 181].every((c, i) => Math.abs(seen[i] - c) <= COLOR_WITHIN), `the color holds: ${seen}`);
        }
      }
    }
    await dialog.getByRole('button', { name: 'Close' }).first().click();
    await dialog.waitFor({ state: 'detached' });
    assert.ok(before.equals(await view()), 'the view did not change');
    assert.equal((await page.evaluate(() => window.__toileSimulation.info())).builds, builds);
    assert.deepEqual(problems, []);
    await context.close();
  });
}
