// Browser checks of v2 ticket 11 (fabric looks, prints, logos, colorways), run by browser-test.mjs
// with its helpers.
// - Looks: four pieces on the torso in cotton poplin, silk satin, denim and cotton jersey, all in one
//   color, close up. Each piece's pixels (found with a copy of the project in four strong colors)
//   give numbers: the mean brightness, the spread, the fine detail (the mean difference of
//   neighbouring pixels) and the highlights. Each pair of fabrics differs in them; WebGL2 draws the
//   same picture as WebGPU (mean difference in the 3D canvas).
// - Prints and logos: the inspector's Upload print and Upload logo (real PNGs made here), the repeat
//   width and the angle; the print on two pieces that touch in the pattern has the same print
//   coordinates on their shared edge (glTF TEXCOORD_1); a logo keeps its place from the top middle
//   when the piece gets longer; a large image is made smaller; files over the limits are refused with
//   a message; Export project and Open file give the same uploads; Export glTF has the images and
//   passes the Khronos glTF Validator (npm `gltf-validator`).
// - Colorways: add, rename, switch in the inspector, one undo step each, and kept after a reload.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { deflateSync, crc32 } from 'node:zlib';
import { openProjectFile, projectFile } from './node-engine.mjs';
import { parseGlb, accessor } from './browser-test-export.mjs';
import { addFabric } from './browser-test-window.mjs';

const require = createRequire(import.meta.url);
const CANVAS_3D = 'canvas[aria-label="3D view canvas"]';

/** A PNG file (RGBA, 8 bit) of `width` × `height` whose pixel (x, y) is `color(x, y)` = [r, g, b, a]. */
export function makePng(width, height, color) {
  const raw = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (width * 4 + 1)] = 0;
    for (let x = 0; x < width; x++) raw.set(color(x, y), y * (width * 4 + 1) + 1 + x * 4);
  }
  const chunk = (type, data) => {
    const length = Buffer.alloc(4);
    length.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(body));
    return Buffer.concat([length, body, crc]);
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 6, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk('IHDR', header), chunk('IDAT', deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]);
}

/** A red and white checkerboard of 8 × 8 squares (the print). */
export const CHECKER = () => makePng(64, 64, (x, y) => ((Math.floor(x / 8) + Math.floor(y / 8)) % 2 ? [220, 30, 40, 255] : [250, 250, 250, 255]));
/** A blue disc on a transparent ground (the logo). */
const DISC = () => makePng(64, 64, (x, y) => (Math.hypot(x - 31.5, y - 31.5) < 28 ? [20, 60, 200, 255] : [0, 0, 0, 0]));

const rect = (x, y, w, h) => [
  { x, y },
  { x: x + w, y },
  { x: x + w, y: y + h },
  { x, y: y + h },
];

/** The four fabrics of the look check, by preset key, and the strong colors that find their pixels. */
const LOOKS = [
  ['cotton-poplin', 'Cotton poplin', '#d01818'],
  ['silk-satin', 'Silk satin', '#18b018'],
  ['denim', 'Denim', '#1830e0'],
  ['cotton-jersey', 'Cotton jersey', '#e0d018'],
];
const ONE_COLOR = '#8c96a5';

/**
 * Four 140 × 180 mm pieces on the front torso, two by two, each in its fabric (or all in cotton
 * poplin: `plain`, to find their pixels); `colors` per piece.
 */
async function looksFile(colors, plain = false) {
  return projectFile((dispatch) => {
    LOOKS.forEach(([key, name], i) => {
      const preset = plain ? 'cotton-poplin' : key;
      const snapshot = dispatch({ type: 'addPiece', name, points: rect(i * 200, 0, 140, 180) });
      const piece = snapshot.project.pieces.at(-1).id;
      dispatch({ type: 'placePieces', pieces: [piece], point: 'torso-front' });
      const added = dispatch({ type: 'addFabric', preset, name, pieces: [piece] });
      const fabric = added.project.fabrics.at(-1);
      dispatch({ type: 'editFabric', fabric: fabric.id, name, color: colors[i], properties: fabric.properties });
      const current = added.project.pieces.find((p) => p.id === piece).placement;
      dispatch({ type: 'setPlacement', piece, placement: { ...current, shift: { x: i % 2 ? 78 : -78, y: i < 2 ? -100 : 100 } } });
    });
  });
}

export async function lookChecks(h) {
  const { check, openApp, openPlain, waitForStatus, waitForCanvasData, afterFrames, decodePng, shot, axe, waitForSaved, setField, undoLabel, canvasInfo, pageXY } = h;
  const validator = require('gltf-validator');

  /** The 3D canvas as pixels: `at(x, y)` in device px of the canvas, and its box. */
  async function canvasPicture(page) {
    await page.mouse.move(0, 0);
    await afterFrames(page);
    await afterFrames(page);
    const box = await page.locator(CANVAS_3D).boundingBox();
    const ratio = await page.evaluate(() => devicePixelRatio);
    const png = decodePng(await page.screenshot({ clip: box }));
    return { ...png, box, ratio };
  }

  /** Opens `bytes` and waits until the pieces are placed and the 3D view has the images. */
  async function openLooks(page, bytes, count) {
    await openProjectFile(page, bytes, 'looks.toile');
    await waitForStatus(page, `${count} pieces`);
    await waitForCanvasData(page, 'avatar', 'ready');
    await waitForCanvasData(page, 'placed', String(count));
    await page.waitForFunction(() => window.__toileLook?.imagesReady(), null, { timeout: 20_000 });
  }

  /** The camera close to the torso: the front view, then the wheel at the middle of the pieces. */
  async function closeUp(page, at) {
    const box = await page.locator(CANVAS_3D).boundingBox();
    await page.mouse.move(box.x + at[0], box.y + at[1]);
    // Until the camera is 1.1 m from its target (4.6 m at the start): the four pieces fill the view.
    for (let i = 0; i < 40; i++) {
      const distance = Number(await page.locator(CANVAS_3D).getAttribute('data-distance'));
      if (distance < 1.1) break;
      await page.mouse.wheel(0, -60);
      await afterFrames(page);
    }
  }

  /**
   * The pixels of each piece in a picture of the strong colors (all in cotton poplin, nearly plain):
   * four lists of [x, y]. Each piece is the middle 80 % of the box of the pixels near its color's
   * chroma (the pieces are near rectangles here), away from its edges.
   */
  function piecePixels(picture) {
    const strong = LOOKS.map(([, , hex]) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)));
    const sure = strong.map(() => ({ xs: [], ys: [] }));
    for (let y = 0; y < picture.height; y += 1) {
      for (let x = 0; x < picture.width; x += 1) {
        const [r, g, b] = picture.at(x, y);
        if (Math.max(r, g, b) < 40) continue;
        const sum = r + g + b;
        strong.forEach((c, i) => {
          const s = c[0] + c[1] + c[2];
          if (Math.hypot(r / sum - c[0] / s, g / sum - c[1] / s, b / sum - c[2] / s) < 0.12) {
            sure[i].xs.push(x);
            sure[i].ys.push(y);
          }
        });
      }
    }
    const quantile = (values, q) => values.sort((a, b) => a - b)[Math.floor(q * (values.length - 1))];
    return sure.map(({ xs, ys }) => {
      if (xs.length < 50) return [];
      const [x0, x1, y0, y1] = [quantile(xs, 0.02), quantile(xs, 0.98), quantile(ys, 0.02), quantile(ys, 0.98)];
      const [mx, my] = [(x1 - x0) * 0.1, (y1 - y0) * 0.1];
      const pixels = [];
      for (let y = Math.ceil(y0 + my); y <= y1 - my; y++) for (let x = Math.ceil(x0 + mx); x <= x1 - mx; x++) pixels.push([x, y]);
      return pixels;
    });
  }

  /** Numbers of a piece's pixels: brightness mean and spread, fine detail, highlights (share over mean + 25). */
  function lookNumbers(picture, pixels) {
    const luma = (x, y) => {
      const [r, g, b] = picture.at(x, y);
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const inside = new Set(pixels.map(([x, y]) => y * picture.width + x));
    let sum = 0;
    let squares = 0;
    let detail = 0;
    let pairs = 0;
    for (const [x, y] of pixels) {
      const v = luma(x, y);
      sum += v;
      squares += v * v;
      if (inside.has(y * picture.width + x + 1)) {
        detail += Math.abs(v - luma(x + 1, y));
        pairs++;
      }
    }
    const mean = sum / pixels.length;
    const spread = Math.sqrt(Math.max(0, squares / pixels.length - mean * mean));
    const highlights = pixels.filter(([x, y]) => luma(x, y) > mean + 25).length / pixels.length;
    return { mean, spread, detail: detail / Math.max(1, pairs), highlights, count: pixels.length };
  }

  /** The mean difference (0–255) of two pictures of the same size. */
  function difference(a, b) {
    assert.deepEqual([a.width, a.height], [b.width, b.height]);
    let sum = 0;
    let count = 0;
    for (let y = 0; y < a.height; y += 2) {
      for (let x = 0; x < a.width; x += 2) {
        const p = a.at(x, y);
        const q = b.at(x, y);
        sum += (Math.abs(p[0] - q[0]) + Math.abs(p[1] - q[1]) + Math.abs(p[2] - q[2])) / 3;
        count++;
      }
    }
    return sum / count;
  }

  await check('Look (v2 ticket 11): cotton, silk satin, denim and jersey look different close up; WebGL2 draws them as WebGPU', async () => {
    const strongFile = await looksFile(LOOKS.map(([, , hex]) => hex), true);
    const oneFile = await looksFile(LOOKS.map(() => ONE_COLOR));
    const options = { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 };
    const pictures = {};
    for (const [api, open] of [
      ['webgpu', () => openApp(options)],
      ['webgl2', () => openPlain(null, options)],
    ]) {
      const { context, page, problems } = await open();
      await page.waitForFunction((wanted) => window.__toile?.graphics === wanted, api, { timeout: 15_000 });
      await openLooks(page, strongFile, 4);
      // The middle of the four pieces at the default camera, then close up there.
      const far = await canvasPicture(page);
      const all = piecePixels(far).flat();
      assert.ok(all.length > 400, `${api}: the pieces show (${all.length} px)`);
      const middle = [all.reduce((s, p) => s + p[0], 0) / all.length, all.reduce((s, p) => s + p[1], 0) / all.length];
      await closeUp(page, middle);
      const strong = await canvasPicture(page);
      await openLooks(page, oneFile, 4);
      // The camera stays when a file opens; the same close up again for the other picture.
      const one = await canvasPicture(page);
      pictures[api] = { strong, one };
      await shot(page, `look-${api}`);
      assert.deepEqual(problems.filter((p) => !/WebGL|GPU stall|GroupMarkerNotSet/i.test(p)), []);
      await context.close();
    }
    const regions = piecePixels(pictures.webgpu.strong);
    const numbers = regions.map((pixels) => lookNumbers(pictures.webgpu.one, pixels));
    LOOKS.forEach(([, name], i) => {
      const n = numbers[i];
      console.log(`      ${name}: ${n.count} px, mean ${n.mean.toFixed(1)}, spread ${n.spread.toFixed(1)}, detail ${n.detail.toFixed(2)}, highlights ${(n.highlights * 100).toFixed(1)} %`);
      assert.ok(n.count > 2000, `${name}: ${n.count} px close up`);
    });
    // Each pair differs clearly in one of the numbers.
    for (let i = 0; i < LOOKS.length; i++) {
      for (let j = i + 1; j < LOOKS.length; j++) {
        const [a, b] = [numbers[i], numbers[j]];
        const apart = Math.max(Math.abs(a.mean - b.mean) / 8, Math.abs(a.spread - b.spread) / 3, Math.abs(a.detail - b.detail) / 1.5, Math.abs(a.highlights - b.highlights) / 0.03);
        assert.ok(apart >= 1, `${LOOKS[i][1]} and ${LOOKS[j][1]} look different (score ${apart.toFixed(2)}): ${JSON.stringify([a, b])}`);
      }
    }
    const same = difference(pictures.webgpu.one, pictures.webgl2.one);
    console.log(`      WebGL2 against WebGPU: mean difference ${same.toFixed(3)} of 255 in the 3D canvas`);
    assert.ok(same < 1, `WebGL2 draws the looks as WebGPU: mean difference ${same.toFixed(2)} of 255`);
  });

  /** File > `item`: the downloaded file's bytes. */
  async function download(page, item) {
    await page.getByRole('button', { name: 'File' }).click();
    const [file] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), page.getByRole('menuitem', { name: item, exact: true }).click()]);
    const chunks = [];
    for await (const chunk of await file.createReadStream()) chunks.push(chunk);
    return new Uint8Array(Buffer.concat(chunks));
  }

  /** The Khronos validator: no error and no warning. */
  async function validate(bytes) {
    const report = await validator.validateBytes(bytes);
    const { numErrors, numWarnings, numInfos, numHints } = report.issues;
    console.log(`      glTF Validator: ${numErrors} errors, ${numWarnings} warnings, ${numInfos} infos, ${numHints} hints; ${bytes.length} bytes`);
    assert.equal(numErrors, 0, JSON.stringify(report.issues.messages.filter((m) => m.severity === 0)));
    assert.equal(numWarnings, 0, JSON.stringify(report.issues.messages.filter((m) => m.severity === 1)));
  }

  /** A button that opens the file picker, and the file (`buffer`, `name`, `mimeType`) chosen in it. */
  async function upload(page, button, file) {
    const chooser = page.waitForEvent('filechooser');
    await page.getByRole('button', { name: button, exact: true }).click();
    await (await chooser).setFiles(file);
  }

  /** The vertices of a glTF mesh: TEXCOORD_0 and TEXCOORD_1 (if it has them). */
  function meshUvs(glb, name) {
    const mesh = glb.json.meshes.find((m) => m.name === name);
    assert.ok(mesh, `a mesh "${name}" in ${glb.json.meshes.map((m) => m.name)}`);
    const attributes = mesh.primitives[0].attributes;
    const pairs = (index) => {
      const flat = accessor(glb, index);
      return flat.filter((_, i) => i % 2 === 0).map((u, i) => [u, flat[2 * i + 1]]);
    };
    return { uv0: pairs(attributes.TEXCOORD_0), uv1: attributes.TEXCOORD_1 === undefined ? null : pairs(attributes.TEXCOORD_1), mesh };
  }

  /**
   * The middle of a logo on its piece in grain coordinates (m): each vertex of the logo's mesh (on
   * the piece, lifted 0.5 mm) gets the piece's TEXCOORD_0 at the nearest point of the piece's
   * triangles; the middle of their box is the logo's middle (an upright logo inside the piece).
   */
  function logoMiddle(glb, pieceName, logoName) {
    const piece = glb.json.meshes.find((m) => m.name === pieceName).primitives[0];
    const logo = glb.json.meshes.find((m) => m.name === logoName).primitives[0];
    const vec3 = (index) => {
      const flat = accessor(glb, index);
      return Array.from({ length: flat.length / 3 }, (_, i) => flat.slice(3 * i, 3 * i + 3));
    };
    const positions = vec3(piece.attributes.POSITION);
    const uv = meshUvs(glb, pieceName).uv0;
    const indices = accessor(glb, piece.indices);
    const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    const grain = vec3(logo.attributes.POSITION).map((p) => {
      let best = null;
      for (let t = 0; t < indices.length; t += 3) {
        const [a, b, c] = [positions[indices[t]], positions[indices[t + 1]], positions[indices[t + 2]]];
        const [e1, e2, d] = [sub(b, a), sub(c, a), sub(p, a)];
        const [d11, d12, d22, d1, d2] = [dot(e1, e1), dot(e1, e2), dot(e2, e2), dot(d, e1), dot(d, e2)];
        const det = d11 * d22 - d12 * d12;
        const v = (d22 * d1 - d12 * d2) / det;
        const w = (d11 * d2 - d12 * d1) / det;
        const outside = Math.max(0, -v, -w, v + w - 1);
        if (!best || outside < best.outside) best = { outside, t, v, w };
      }
      const [ia, ib, ic] = [indices[best.t], indices[best.t + 1], indices[best.t + 2]];
      const u = 1 - best.v - best.w;
      return [0, 1].map((k) => u * uv[ia][k] + best.v * uv[ib][k] + best.w * uv[ic][k]);
    });
    const us = grain.map((g) => g[0]);
    const vs = grain.map((g) => g[1]);
    return [(Math.min(...us) + Math.max(...us)) / 2, (Math.min(...vs) + Math.max(...vs)) / 2];
  }

  /** Clicks the empty corner of the 2D canvas: no piece is selected (the 3D view has no selection tint). */
  async function deselect(page) {
    const box = await page.locator('canvas[aria-label="2D pattern canvas"]').boundingBox();
    await page.mouse.click(box.x + 12, box.y + 12);
    await afterFrames(page);
  }

  /** Two 150 × 300 mm pieces that touch in the pattern (x = 150), with one grain, side by side on the front torso. */
  const twoPieces = () =>
    projectFile((dispatch) => {
      for (const [name, x, shift] of [
        ['Left', 0, -75],
        ['Right', 150, 75],
      ]) {
        const snapshot = dispatch({ type: 'addPiece', name, points: rect(x, 0, 150, 300) });
        const piece = snapshot.project.pieces.at(-1).id;
        const placed = dispatch({ type: 'placePieces', pieces: [piece], point: 'torso-front' });
        const placement = placed.project.pieces.find((p) => p.id === piece).placement;
        dispatch({ type: 'setPlacement', piece, placement: { ...placement, shift: { x: shift, y: 0 } } });
      }
    });

  async function openTwo(page, bytes = null) {
    await openProjectFile(page, bytes ?? (await twoPieces()), 'two.toile');
    await waitForStatus(page, '2 pieces');
    await waitForCanvasData(page, 'avatar', 'ready');
    await waitForCanvasData(page, 'placed', '2');
  }

  /** The share of the 3D canvas's pixels that `test` takes. */
  async function share(page, test) {
    const picture = await canvasPicture(page);
    let count = 0;
    let all = 0;
    for (let y = 0; y < picture.height; y += 2) {
      for (let x = 0; x < picture.width; x += 2) {
        all++;
        if (test(picture.at(x, y))) count++;
      }
    }
    return count / all;
  }
  // Far from the camera the checker's squares mix (pink, orange with the selection's tint).
  const red = ([r, g, b]) => r > g + 40 && r > b + 40;
  const blue = ([r, g, b]) => b > r + 20 && b > g + 10;

  await check('Prints and logos (v2 ticket 11): upload, repeat width and angle; the print matches across the seam; a logo keeps its place; limits; export and open again; glTF passes the validator', async () => {
    const { context, page, problems } = await openApp({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await openTwo(page);
    await page.getByRole('treeitem', { name: /Left/ }).first().click();
    await page.getByRole('treeitem', { name: /Right/ }).first().click({ modifiers: ['Shift'] });
    await deselect(page);
    const before = await share(page, red);
    await page.getByRole('treeitem', { name: /Left/ }).first().click();
    await page.getByRole('treeitem', { name: /Right/ }).first().click({ modifiers: ['Shift'] });

    // A print on both pieces: one undo step; its repeat width and angle.
    await upload(page, 'Upload print', { name: 'checker.png', mimeType: 'image/png', buffer: CHECKER() });
    await page.getByRole('spinbutton', { name: 'Repeat width', exact: true }).waitFor();
    assert.equal(await undoLabel(page), 'Undo add print');
    await setField(page, 'Repeat width', 60);
    assert.equal(await undoLabel(page), 'Undo change print');
    await setField(page, 'Print angle', 30);
    assert.equal(await page.getByRole('spinbutton', { name: 'Repeat width', exact: true }).inputValue(), '60.0');
    await page.waitForFunction(() => window.__toileLook?.imagesReady(), null, { timeout: 20_000 });
    await deselect(page);
    const printed = await share(page, red);
    await page.getByRole('treeitem', { name: /Left/ }).first().click();
    console.log(`      red pixels of the 3D view: ${(before * 100).toFixed(2)} % before, ${(printed * 100).toFixed(2)} % with the print`);
    assert.ok(printed > before + 0.003, 'the print shows in 3D');
    await axe(page, 'the print section');

    // A logo on the right piece: 60 mm wide, 80 mm below the top middle.
    await page.getByRole('treeitem', { name: /Right/ }).first().click();
    await upload(page, 'Upload logo', { name: 'disc.png', mimeType: 'image/png', buffer: DISC() });
    await page.getByRole('group', { name: 'Logo 1: disc' }).waitFor();
    await setField(page, 'Logo width', 60);
    await setField(page, 'Logo distance from the top', 80);
    assert.equal(await undoLabel(page), 'Undo change logo');
    await page.waitForFunction(() => window.__toileLook?.imagesReady(), null, { timeout: 20_000 });
    assert.ok((await share(page, blue)) > 0.0005, 'the logo shows in 3D');
    await shot(page, 'look-print-logo');

    // glTF: the images, the print on TEXCOORD_1, the logo as its own blended mesh.
    const firstBytes = await download(page, 'Export glTF');
    await validate(firstBytes);
    const first = parseGlb(firstBytes);
    assert.equal(first.json.images.length, 2);
    assert.deepEqual(first.json.images.map((image) => image.mimeType), ['image/png', 'image/png']);
    const left = meshUvs(first, 'Left 1');
    const right = meshUvs(first, 'Right 1');
    for (const piece of [left, right]) {
      const material = first.json.materials[piece.mesh.primitives[0].material];
      assert.equal(material.pbrMetallicRoughness.baseColorTexture.texCoord, 1);
    }
    const logoMaterial = first.json.materials[meshUvs(first, 'Right 1 logo 1').mesh.primitives[0].material];
    assert.equal(logoMaterial.alphaMode, 'BLEND');
    // The shared edge (x = 150 mm: grain u = ±0.15 m): the same print coordinates on both pieces.
    let matched = 0;
    left.uv0.forEach(([u, v], i) => {
      if (Math.abs(Math.abs(u) - 0.15) > 1e-5) return;
      const j = right.uv0.findIndex(([u2, v2]) => Math.abs(u2 - u) < 1e-5 && Math.abs(v2 - v) < 1e-5);
      if (j < 0) return;
      matched++;
      assert.ok(Math.hypot(left.uv1[i][0] - right.uv1[j][0], left.uv1[i][1] - right.uv1[j][1]) < 1e-4, `the print matches at v = ${v}`);
    });
    console.log(`      the shared edge: ${matched} vertices with the same print coordinates on both pieces`);
    assert.ok(matched >= 5, `the shared edge has vertices on both pieces (${matched})`);
    const logoBefore = logoMiddle(first, 'Right 1', 'Right 1 logo 1');

    // The right piece gets 40 mm wider at the top (its top right corner): the logo keeps its place
    // from the top middle, which moves 20 mm.
    await page.keyboard.press('Escape');
    await page.keyboard.press('v');
    await page.keyboard.press('Shift+1');
    await afterFrames(page);
    const view = await canvasInfo(page);
    await page.mouse.click(...pageXY(view, [300, 0]));
    const x = page.getByRole('spinbutton', { name: 'X', exact: true });
    await x.waitFor();
    assert.equal(await x.inputValue(), '300.0');
    await x.fill('340');
    await x.press('Enter');
    const secondBytes = await download(page, 'Export glTF');
    await validate(secondBytes);
    const second = parseGlb(secondBytes);
    const logoAfter = logoMiddle(second, 'Right 1', 'Right 1 logo 1');
    const moved = [(logoAfter[0] - logoBefore[0]) * 1000, (logoAfter[1] - logoBefore[1]) * 1000];
    console.log(`      the logo after the change: moved ${moved.map((m) => m.toFixed(2)).join(', ')} mm (the top middle moved 20 mm)`);
    assert.ok(Math.abs(Math.abs(moved[0]) - 20) < 0.5 && Math.abs(moved[1]) < 0.5, `the logo moved with the top middle: ${moved}`);
    await page.getByRole('treeitem', { name: /Right/ }).first().click();
    assert.equal(await page.getByRole('spinbutton', { name: 'Logo distance from the top', exact: true }).inputValue(), '80.0');

    // Export project, then open it in a new page: the uploads, the print and the logo are there.
    const projectBytes = await download(page, 'Export project');
    assert.deepEqual(problems, []);
    await context.close();
    const other = await openApp({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await openTwo(other.page, Buffer.from(projectBytes));
    await other.page.waitForFunction(() => window.__toileLook?.imagesReady(), null, { timeout: 20_000 });
    assert.ok((await share(other.page, red)) > before + 0.003, 'the print shows after Open file');
    assert.ok((await share(other.page, blue)) > 0.0005, 'the logo shows after Open file');
    await other.page.getByRole('treeitem', { name: /Left/ }).first().click();
    await other.page.getByText(/^Uploads: /).click();
    const uploads = other.page.getByTestId('uploads');
    assert.match(await uploads.innerText(), /checker[\s\S]*64 × 64 px[\s\S]*disc[\s\S]*64 × 64 px/);

    // A large picture is made smaller (3000 × 1500 px: 2048 × 1024 px).
    const large = makePng(3000, 1500, (px, py) => [(px >> 4) & 255, (py >> 4) & 255, 128, 255]);
    await upload(other.page, 'Upload print', { name: 'large.png', mimeType: 'image/png', buffer: large });
    await uploads.getByText('large').waitFor({ timeout: 20_000 });
    assert.match(await uploads.innerText(), /large[\s\S]*2048 × 1024 px/);
    // Over the limits: a message, and nothing changes.
    const fake = Buffer.alloc(33);
    fake.set(makePng(1, 1, () => [0, 0, 0, 255]).subarray(0, 33));
    fake.writeUInt32BE(5000, 16);
    fake.writeUInt32BE(100, 20);
    await upload(other.page, 'Upload print', { name: 'wide.png', mimeType: 'image/png', buffer: fake });
    await other.page.locator('.tl-toast__text', { hasText: 'The image is too large (5000 × 100 px). Use an image of 4096 px or less on each side.' }).waitFor();
    await upload(other.page, 'Upload logo', { name: 'huge.png', mimeType: 'image/png', buffer: Buffer.alloc(33 * 1024 * 1024 + 1) });
    await other.page.locator('.tl-toast__text', { hasText: /^The file is too large \(33 MB\)\. Use a file of 32 MB or less\.$/ }).waitFor();
    assert.equal((await uploads.innerText()).match(/ px/g).length, 3);
    // The engine store logs a refused command (the message is the toast).
    assert.deepEqual(other.problems.filter((problem) => !problem.startsWith('console error: Error: error.imageTooManyPixels')), []);
    await shot(other.page, 'look-uploads');
    await other.context.close();
  });

  await check('Prints and logos (v2 ticket 11): the uploads of a project are at most 16 MB; one more is refused with a message', async () => {
    const { context, page } = await openApp({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 }, undefined, 'No project', { allowWarnings: true });
    await openTwo(page);
    await page.getByRole('treeitem', { name: /Left/ }).first().click();
    // PNG headers with 3.9 MB of data (the browser cannot draw them; the engine reads the header).
    const big = (i) => {
      const bytes = Buffer.alloc(Math.round(3.9 * 1024 * 1024));
      bytes.set(makePng(8, 8, () => [i * 40, 0, 0, 255]).subarray(0, 33));
      return bytes;
    };
    for (let i = 0; i < 4; i++) {
      await upload(page, 'Upload logo', { name: `big${i}.png`, mimeType: 'image/png', buffer: big(i) });
      await page.getByRole('group', { name: `Logo ${i + 1}: big${i}` }).waitFor({ timeout: 20_000 });
    }
    await upload(page, 'Upload logo', { name: 'big4.png', mimeType: 'image/png', buffer: big(4) });
    await page.locator('.tl-toast__text', { hasText: /^The uploads of the project use 15\.6 MB of 16 MB\. Delete an upload, or use a smaller image\.$/ }).waitFor();
    assert.equal(await page.getByRole('group', { name: /^Logo 5/ }).count(), 0);
    await context.close();
  });

  await check('Colorways (v2 ticket 11): add, rename and switch in the inspector, one undo step each; a reload keeps them', async () => {
    const { context, page, problems } = await openApp({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await openTwo(page);
    const section = page.locator('.tl-section', { has: page.getByRole('button', { name: 'Colorways' }) });
    await section.getByRole('button', { name: 'Add colorway' }).click();
    assert.equal(await undoLabel(page), 'Undo add colorway');
    const name = section.getByRole('textbox');
    assert.equal(await name.inputValue(), 'Colorway 2');
    await name.fill('Navy');
    await name.press('Enter');
    assert.equal(await undoLabel(page), 'Undo rename colorway');
    // Denim on both pieces in Navy.
    await page.getByRole('treeitem', { name: /Left/ }).first().click();
    await page.getByRole('treeitem', { name: /Right/ }).first().click({ modifiers: ['Shift'] });
    await addFabric(page, 'Denim');
    await deselect(page);
    const navy = await share(page, blue);
    // Colorway 1 has the default fabric.
    await section.getByRole('combobox').click();
    await page.getByRole('option', { name: 'Colorway 1', exact: true }).click();
    assert.equal(await undoLabel(page), 'Undo switch colorway');
    const plain = await share(page, blue);
    console.log(`      blue pixels: ${(navy * 100).toFixed(2)} % in Navy (denim), ${(plain * 100).toFixed(2)} % in Colorway 1`);
    assert.ok(navy > plain + 0.005, 'Navy is denim, Colorway 1 is not');
    await page.keyboard.press('ControlOrMeta+z');
    await section.getByRole('textbox').waitFor();
    assert.equal(await section.getByRole('textbox').inputValue(), 'Navy');
    await axe(page, 'the colorways section');
    await shot(page, 'look-colorways');
    // A reload: the colorways and the active one are in the project file.
    await waitForSaved(page);
    await page.reload();
    await waitForStatus(page, '2 pieces');
    await waitForCanvasData(page, 'placed', '2');
    assert.equal(await section.getByRole('textbox').inputValue(), 'Navy');
    await section.getByRole('combobox').click();
    assert.deepEqual(await page.getByRole('option').allInnerTexts(), ['Colorway 1', 'Navy']);
    await page.keyboard.press('Escape');
    assert.ok((await share(page, blue)) > plain + 0.005, 'Navy (denim) after the reload');
    assert.deepEqual(problems, []);
    await context.close();
  });
}
