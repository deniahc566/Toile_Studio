// Browser checks of the 3D view (ticket 12): the avatar on the gray ground, the camera, the split
// between the panes and the tabs in portrait. browser-test.mjs calls `viewportChecks` with its helpers.
import assert from 'node:assert/strict';

/** Counts GPUAdapter.requestDevice() calls in window.__toileDevices (one device for both canvases). */
function countDevices() {
  const adapter = globalThis.GPUAdapter?.prototype;
  if (!adapter) return;
  const requestDevice = adapter.requestDevice;
  adapter.requestDevice = function (...args) {
    window.__toileDevices = (window.__toileDevices ?? 0) + 1;
    return requestDevice.apply(this, args);
  };
}

export async function viewportChecks({ check, openApp, afterFrames, decodePng, shot }) {
  const DESKTOP = { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 };
  const PORTRAIT = { viewport: { width: 820, height: 1180 }, deviceScaleFactor: 2, hasTouch: true };

  /** Opens the app and waits until the 3D view shows the avatar. */
  async function open3d(contextOptions = DESKTOP, { visible = true } = {}) {
    const opened = await openApp(contextOptions);
    await opened.context.addInitScript(countDevices);
    await opened.page.reload();
    await opened.page.waitForFunction(
      () => document.querySelector('canvas[aria-label="3D view canvas"]')?.dataset.avatar === 'ready',
      null,
      { timeout: 15_000 },
    );
    if (visible) await settled(opened.page);
    return opened;
  }

  /** The 3D canvas (or the 2D one), its camera (data attributes) and its place on the page. */
  async function info(page, label = '3D view canvas') {
    return page.evaluate((name) => {
      const canvas = document.querySelector(`canvas[aria-label="${name}"]`);
      const rect = canvas.getBoundingClientRect();
      const d = canvas.dataset;
      return {
        left: rect.left,
        top: rect.top,
        width: rect.width,
        height: rect.height,
        pixelWidth: canvas.width,
        pixelHeight: canvas.height,
        ratio: window.devicePixelRatio,
        yaw: Number(d.yaw),
        pitch: Number(d.pitch),
        distance: Number(d.distance),
        target: [Number(d.targetX), Number(d.targetY), Number(d.targetZ)],
        devices: window.__toileDevices ?? 0,
      };
    }, label);
  }

  /** Waits until the canvas backing store is CSS size × devicePixelRatio and the frame is drawn. */
  async function settled(page, label = '3D view canvas') {
    await page.waitForFunction(
      (name) => {
        const c = document.querySelector(`canvas[aria-label="${name}"]`);
        const r = c?.getBoundingClientRect();
        return r && r.width > 0 && Math.abs(c.width - r.width * devicePixelRatio) <= 1 && Math.abs(c.height - r.height * devicePixelRatio) <= 1;
      },
      label,
      { timeout: 5_000 },
    );
    await afterFrames(page);
  }

  /** The pixels of the 3D canvas from a page screenshot, in canvas CSS px. */
  async function picture(page) {
    await afterFrames(page);
    const box = await info(page);
    const image = decodePng(await page.screenshot());
    const at = (x, y) => image.at(Math.floor((box.left + x) * box.ratio), Math.floor((box.top + y) * box.ratio));
    return { box, at };
  }

  /** Mean absolute difference (0–255) between two pictures of the same canvas, on a 40 × 40 grid. */
  function difference(a, b) {
    let sum = 0;
    let count = 0;
    for (let i = 0; i < 40; i++) {
      for (let j = 0; j < 40; j++) {
        const x = ((i + 0.5) / 40) * a.box.width;
        const y = ((j + 0.5) / 40) * a.box.height;
        const p = a.at(x, y);
        const q = b.at(x, y);
        sum += (Math.abs(p[0] - q[0]) + Math.abs(p[1] - q[1]) + Math.abs(p[2] - q[2])) / 3;
        count++;
      }
    }
    return sum / count;
  }

  /** The viewport-top and viewport-bottom tokens (sRGB hex) as [r, g, b]. */
  async function groundColors(page) {
    const hex = await page.evaluate(() => {
      const style = getComputedStyle(document.documentElement);
      return ['viewport-top', 'viewport-bottom'].map((n) => style.getPropertyValue(`--${n}`).trim());
    });
    return hex.map((value) => {
      assert.match(value, /^#[0-9a-f]{6}$/i, `not a hex color: ${value}`);
      return [1, 3, 5].map((i) => parseInt(value.slice(i, i + 2), 16));
    });
  }

  const close = (a, b, tolerance) => a.every((v, i) => Math.abs(v - b[i]) <= tolerance);

  /** Asserts that the avatar shows at the middle of the canvas and the corners are the ground. */
  async function assertAvatar(page, label) {
    const [top, bottom] = await groundColors(page);
    const { box, at } = await picture(page);
    // The top corners: the gradient's top color (no floor there).
    for (const x of [2, box.width - 3]) {
      assert.ok(close(at(x, 2), top, 3), `${label}: top corner ${at(x, 2)} is viewport-top ${top}`);
    }
    // The body center (the camera target is the middle of the avatar): lit gray, clearly not the
    // ground, which is between the two gradient colors there.
    const center = at(box.width / 2, box.height / 2);
    const ground = top.map((v, i) => (v + bottom[i]) / 2);
    assert.ok(center.every((v, i) => Math.abs(v - ground[i]) > 25), `${label}: the body center ${center} is not the ground ${ground}`);
    assert.ok(center[0] === center[1] && center[1] === center[2], `${label}: the avatar is neutral gray: ${center}`);
    // Left and right of the avatar at hip height: the ground.
    for (const x of [8, box.width - 8]) {
      const side = at(x, box.height / 2);
      assert.ok(Math.abs(side[0] - ground[0]) < 25, `${label}: beside the avatar ${side} is the ground ${ground}`);
    }
  }

  await check('3D view: the avatar on the gray ground, drawn with the same GPU device as the 2D pane', async () => {
    const { context, page, problems } = await open3d();
    const box = await info(page);
    assert.equal(box.devices, 1, 'one requestDevice() for both canvases');
    assert.ok(await page.evaluate(() => document.querySelector('canvas[aria-label="2D pattern canvas"]')?.dataset.zoom), 'the 2D canvas draws too');
    assert.deepEqual([box.yaw, box.pitch], [0, 6], 'the front, a little from above');
    assert.ok(box.target[1] > 0.8 && box.target[1] < 0.95, `the camera looks at the middle of the avatar: ${box.target}`);
    await assertAvatar(page, 'front');
    await shot(page, '3d-front');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('3D view: drag orbits, Shift-drag and the right button pan, the wheel zooms; Reset camera restores the picture', async () => {
    const { context, page, problems } = await open3d();
    const home = await picture(page);
    const box = home.box;
    const [cx, cy] = [Math.round(box.left + box.width / 2), Math.round(box.top + box.height / 2)];

    await page.mouse.move(cx, cy);
    await page.mouse.down();
    await page.mouse.move(cx + 100, cy, { steps: 4 });
    assert.equal(await page.evaluate(() => document.querySelector('canvas[aria-label="3D view canvas"]').dataset.dragging), 'orbit');
    await page.mouse.up();
    const orbited = await info(page);
    assert.ok(orbited.yaw < -30 && orbited.yaw > -60, `a drag to the right turns the avatar to the right: yaw ${orbited.yaw}`);
    assert.equal(await page.evaluate(() => document.activeElement?.getAttribute('aria-label')), '3D view canvas');
    const turned = await picture(page);
    assert.ok(difference(home, turned) > 2, `the picture changes after an orbit (${difference(home, turned).toFixed(2)})`);
    await shot(page, '3d-orbited');

    await page.keyboard.down('Shift');
    await page.mouse.down();
    await page.mouse.move(cx + 40, cy + 20, { steps: 2 });
    await page.mouse.up();
    await page.keyboard.up('Shift');
    const panned = await info(page);
    assert.notDeepEqual(panned.target, orbited.target, 'Shift-drag pans');
    assert.equal(panned.yaw, orbited.yaw);
    await page.mouse.down({ button: 'right' });
    await page.mouse.move(cx, cy, { steps: 2 });
    await page.mouse.up({ button: 'right' });
    const rightPanned = await info(page);
    assert.notDeepEqual(rightPanned.target, panned.target, 'the right button pans');
    await page.mouse.wheel(0, -200);
    await page.waitForFunction((d) => Number(document.querySelector('canvas[aria-label="3D view canvas"]').dataset.distance) < d * 0.9, rightPanned.distance);
    // Ctrl + wheel (a trackpad pinch) zooms the camera, not the page.
    await page.keyboard.down('Control');
    await page.mouse.wheel(0, 40);
    await page.keyboard.up('Control');
    assert.equal(await page.evaluate(() => window.visualViewport?.scale ?? 1), 1);

    await page.getByRole('button', { name: 'Reset camera' }).click();
    const reset = await picture(page);
    assert.deepEqual([reset.box.yaw, reset.box.pitch, reset.box.distance, reset.box.target], [box.yaw, box.pitch, box.distance, box.target]);
    assert.ok(difference(home, reset) < 0.5, `Reset camera gives the first picture again (${difference(home, reset).toFixed(2)})`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('3D view: front, back, left and right views from the View menu and the keys 0 to 4; arrow keys orbit', async () => {
    const { context, page, problems } = await open3d();
    const front = await picture(page);
    const yaw = async () => (await info(page)).yaw;
    for (const [item, key, expected] of [
      ['Back view', '2', 180],
      ['Left view', '3', 90],
      ['Right view', '4', -90],
      ['Front view', '1', 0],
    ]) {
      await page.getByRole('button', { name: 'View' }).click();
      const menuItem = page.getByRole('menuitem', { name: new RegExp(item) });
      assert.notEqual(await menuItem.getAttribute('aria-disabled'), 'true', `${item} is on`);
      await menuItem.click();
      assert.equal(Math.abs(await yaw()), Math.abs(expected), `${item} (menu)`);
      assert.equal((await info(page)).pitch, 0, `${item}: level`);
      await page.keyboard.press('0');
      assert.equal(await yaw(), 0, 'key 0: Reset camera');
      await page.keyboard.press(key);
      assert.equal(Math.abs(await yaw()), Math.abs(expected), `${item} (key ${key})`);
      if (item === 'Back view') {
        await assertAvatar(page, 'back');
        assert.ok(difference(front, await picture(page)) > 1, 'the back differs from the front');
        await shot(page, '3d-back');
      }
      if (item === 'Left view') {
        // The avatar's left side, seen from +x: the avatar is narrower.
        await assertAvatar(page, 'left');
        await shot(page, '3d-left');
      }
    }
    // Arrow keys on the focused canvas orbit; + zooms (and not the 2D canvas).
    await page.getByRole('button', { name: 'Reset camera' }).click();
    const zoom2d = await page.evaluate(() => document.querySelector('canvas[aria-label="2D pattern canvas"]').dataset.zoom);
    await page.locator('canvas[aria-label="3D view canvas"]').focus();
    await page.keyboard.press('ArrowRight');
    assert.ok((await yaw()) < 0, 'ArrowRight turns the avatar to the right');
    const before = (await info(page)).distance;
    await page.keyboard.press('+');
    assert.ok((await info(page)).distance < before, '+ zooms the 3D view');
    assert.equal(await page.evaluate(() => document.querySelector('canvas[aria-label="2D pattern canvas"]').dataset.zoom), zoom2d, 'not the 2D canvas');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('3D view: one finger orbits, two fingers pinch zoom (touch)', async () => {
    const { context, page, problems } = await open3d({ viewport: { width: 1180, height: 820 }, deviceScaleFactor: 2, hasTouch: true });
    const cdp = await context.newCDPSession(page);
    const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points.map(([x, y], id) => ({ x, y, id })) });
    const start = await info(page);
    const [cx, cy] = [start.left + start.width / 2, start.top + start.height / 2];
    await touch('touchStart', [[cx, cy]]);
    for (const d of [10, 20, 30, 40]) await touch('touchMove', [[cx + d, cy]]);
    await touch('touchEnd', []);
    const orbited = await info(page);
    assert.ok(orbited.yaw < -10, `one finger orbits: yaw ${orbited.yaw}`);
    await touch('touchStart', [[cx - 50, cy], [cx + 50, cy]]);
    for (const d of [60, 70, 80, 90, 100]) await touch('touchMove', [[cx - d, cy], [cx + d, cy]]);
    await touch('touchEnd', []);
    const pinched = await info(page);
    assert.ok(Math.abs(orbited.distance / pinched.distance - 2) < 0.05, `pinch: distance ${orbited.distance} -> ${pinched.distance}`);
    assert.equal(pinched.yaw, orbited.yaw, 'two fingers do not orbit');
    assert.equal(await page.evaluate(() => window.visualViewport?.scale ?? 1), 1, 'the page did not zoom');
    assert.deepEqual(problems, []);
    await context.close();
  });

  for (const ratio of [1.5, 2]) {
    await check(`split: a drag and the arrow keys resize both panes; both canvases follow (devicePixelRatio ${ratio})`, async () => {
      const { context, page, problems } = await open3d({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: ratio });
      const separator = page.getByRole('separator', { name: 'Pane split' });
      assert.equal(await separator.getAttribute('aria-valuenow'), '50');
      const before2d = await info(page, '2D pattern canvas');
      const before3d = await info(page);
      assert.ok(Math.abs(before2d.width - before3d.width) <= 1, `half and half: ${before2d.width} ${before3d.width}`);
      const handle = await separator.boundingBox();
      const [x, y] = [handle.x + handle.width / 2, handle.y + handle.height / 2];
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(x - 200, y, { steps: 5 });
      await page.mouse.up();
      await settled(page);
      await settled(page, '2D pattern canvas');
      const after2d = await info(page, '2D pattern canvas');
      const after3d = await info(page);
      assert.ok(Math.abs(after2d.width - (before2d.width - 200)) <= 2, `2D pane: ${before2d.width} -> ${after2d.width}`);
      assert.ok(Math.abs(after3d.width - (before3d.width + 200)) <= 2, `3D pane: ${before3d.width} -> ${after3d.width}`);
      for (const c of [after2d, after3d]) {
        assert.ok(Math.abs(c.pixelWidth - c.width * ratio) <= 1 && Math.abs(c.pixelHeight - c.height * ratio) <= 1, `one canvas pixel per device pixel: ${JSON.stringify(c)}`);
      }
      const valueNow = Number(await separator.getAttribute('aria-valuenow'));
      assert.ok(valueNow < 40, `aria-valuenow ${valueNow}`);
      await assertAvatar(page, 'after the split moved');
      await shot(page, `3d-split-${ratio}`);

      // Keyboard: the separator has the focus after the drag.
      await separator.focus();
      await page.keyboard.press('ArrowRight');
      assert.equal(Number(await separator.getAttribute('aria-valuenow')), valueNow + 2);
      await page.keyboard.press('End');
      const max = Number(await separator.getAttribute('aria-valuemax'));
      assert.equal(Number(await separator.getAttribute('aria-valuenow')), max);
      await settled(page);
      await settled(page, '2D pattern canvas');
      assert.ok((await info(page)).width >= 239, 'the 3D pane keeps its minimum width');
      await separator.dblclick();
      assert.equal(await separator.getAttribute('aria-valuenow'), '50');
      assert.deepEqual(problems, []);
      await context.close();
    });
  }

  await check('portrait: tabs switch between the 2D and the 3D pane; a camera key shows the 3D pane', async () => {
    const { context, page, problems } = await open3d(PORTRAIT, { visible: false });
    assert.equal(await page.getByRole('separator').count(), 0);
    const tabs = page.getByRole('tablist', { name: 'Panes' });
    const tab2d = tabs.getByRole('tab', { name: '2D pattern' });
    const tab3d = tabs.getByRole('tab', { name: '3D view' });
    assert.equal(await tab2d.getAttribute('aria-selected'), 'true');
    assert.ok(await page.getByRole('region', { name: '2D pattern' }).isVisible());
    assert.equal(await page.getByRole('region', { name: '3D view' }).isVisible(), false);
    await settled(page, '2D pattern canvas');
    const width2d = (await info(page, '2D pattern canvas')).width;

    await tab3d.tap();
    assert.equal(await tab3d.getAttribute('aria-selected'), 'true');
    assert.ok(await page.getByRole('region', { name: '3D view' }).isVisible());
    assert.equal(await page.getByRole('region', { name: '2D pattern' }).isVisible(), false);
    await settled(page);
    const box = await info(page);
    assert.ok(Math.abs(box.width - width2d) <= 1, `the 3D pane has the width of the 2D pane: ${box.width} ${width2d}`);
    assert.equal(box.devices, 1);
    await assertAvatar(page, 'portrait');
    await shot(page, '3d-portrait');

    await tab2d.tap();
    await settled(page, '2D pattern canvas');
    assert.equal((await info(page, '2D pattern canvas')).width, width2d);
    // A camera command shows the 3D pane.
    await page.keyboard.press('2');
    assert.equal(await tab3d.getAttribute('aria-selected'), 'true');
    await settled(page);
    assert.equal(Math.abs((await info(page)).yaw), 180);
    assert.deepEqual(problems, []);
    await context.close();
  });
}
