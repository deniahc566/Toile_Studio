// Browser checks of ticket 20 (Export glTF), run by browser-test.mjs with its helpers.
// File > Export glTF downloads a .glb; the file goes through the Khronos glTF Validator (the npm
// package `gltf-validator`, in node here) with no error and no warning, and its meshes, materials
// and UVs are read back. window.__toileSimulation.positions() gives the cloth to compare with.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { openProjectFile, projectFile } from './node-engine.mjs';

const require = createRequire(import.meta.url);

/** 300 × 400 mm, the top edge at y = −200 (pattern y is down), and a narrower one. */
const RECT = [[-150, -200], [150, -200], [150, 200], [-150, 200]];
const NARROW = [[-100, -150], [100, -150], [100, 150], [-100, 150]];
const CANVAS = 'canvas[aria-label="3D view canvas"]';

/** The glb: its JSON chunk and BIN chunk. */
export function parseGlb(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  assert.equal(view.getUint32(0, true), 0x46546c67, 'magic glTF');
  assert.equal(view.getUint32(8, true), bytes.byteLength, 'length in the header');
  const jsonLength = view.getUint32(12, true);
  const json = JSON.parse(new TextDecoder().decode(bytes.subarray(20, 20 + jsonLength)));
  const binStart = 20 + jsonLength + 8;
  const bin = bytes.subarray(binStart, binStart + view.getUint32(20 + jsonLength, true));
  return { json, bin };
}

/** The values of an accessor as flat numbers (float or uint32 only: what the export writes). */
export function accessor({ json, bin }, index) {
  const a = json.accessors[index];
  const v = json.bufferViews[a.bufferView];
  const size = { SCALAR: 1, VEC2: 2, VEC3: 3 }[a.type];
  const data = new DataView(bin.buffer, bin.byteOffset + v.byteOffset, v.byteLength);
  const out = [];
  for (let i = 0; i < a.count * size; i++) {
    out.push(a.componentType === 5126 ? data.getFloat32(i * 4, true) : data.getUint32(i * 4, true));
  }
  return out;
}

export async function exportChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, shot } = h;
  const validator = require('gltf-validator');

  async function open3d() {
    const opened = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await opened.page.waitForFunction((sel) => document.querySelector(sel)?.dataset.avatar === 'ready', CANVAS, { timeout: 15_000 });
    return opened;
  }
  const waitForPlaced = (page, count) =>
    page.waitForFunction(([sel, n]) => document.querySelector(sel)?.dataset.placed === String(n), [CANVAS, count], { timeout: 20_000 });
  async function placeOnTorso(page) {
    const box = await page.locator('[data-point="torso-front"]').boundingBox({ timeout: 10_000 });
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  }

  /** File > `item`: the downloaded file's name and bytes. */
  async function exportFrom(page, item) {
    await page.getByRole('button', { name: 'File' }).click();
    const [download] = await Promise.all([
      page.waitForEvent('download', { timeout: 60_000 }),
      page.getByRole('menuitem', { name: item, exact: true }).click(),
    ]);
    const chunks = [];
    for await (const chunk of await download.createReadStream()) chunks.push(chunk);
    return { name: download.suggestedFilename(), bytes: new Uint8Array(Buffer.concat(chunks)) };
  }

  /** The Khronos validator's report: no error, no warning. */
  async function validate(bytes) {
    const report = await validator.validateBytes(bytes);
    const { numErrors, numWarnings, numInfos, numHints } = report.issues;
    console.log(`      glTF Validator: ${numErrors} errors, ${numWarnings} warnings, ${numInfos} infos, ${numHints} hints; ${bytes.length} bytes`);
    for (const m of report.issues.messages.filter((m) => m.severity >= 2)) console.log(`        info: ${m.code} ${m.pointer}`);
    assert.equal(numErrors, 0, JSON.stringify(report.issues.messages.filter((m) => m.severity === 0)));
    assert.equal(numWarnings, 0, JSON.stringify(report.issues.messages.filter((m) => m.severity === 1)));
    return report;
  }

  const linear = (c) => ((c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);

  await check('Export glTF (ticket 20): placed pieces, with and without the avatar; the validator finds no error; materials and UVs', async () => {
    const { context, page, problems } = await open3d();
    for (let i = 0; i < 2; i++) await page.keyboard.press('-');
    // Nothing placed: the items are off.
    await page.getByRole('button', { name: 'File' }).click();
    assert.equal(await page.getByRole('menuitem', { name: 'Export glTF', exact: true }).getAttribute('aria-disabled'), 'true');
    await page.keyboard.press('Escape');
    // The menu is gone before the first click of the drawing (else the click can close it).
    await page.getByRole('menu').waitFor({ state: 'detached' });
    await drawPiece(page, RECT);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await placeOnTorso(page);
    await waitForPlaced(page, 1);
    // Piece 1 in Denim, piece 2 in the default fabric.
    await page.getByRole('button', { name: 'Add fabric', exact: true }).click();
    await page.getByRole('option', { name: 'Denim', exact: true }).click();
    await page.getByRole('listbox').waitFor({ state: 'detached' });
    await drawPiece(page, NARROW);
    await waitForStatus(page, '2 pieces');
    await page.getByRole('treeitem', { name: 'Piece 2' }).click();
    await page.keyboard.press('v');
    await placeOnTorso(page).catch(() => {});
    await waitForPlaced(page, 2);

    const garment = await exportFrom(page, 'Export glTF');
    assert.match(garment.name, /\.glb$/);
    await validate(garment.bytes);
    const glb = parseGlb(garment.bytes);
    assert.deepEqual(glb.json.meshes.map((m) => m.name), ['Piece 1', 'Piece 2']);
    const [denim, poplin] = glb.json.materials;
    assert.equal(denim.doubleSided, true);
    assert.equal(poplin.doubleSided, true);
    const color = denim.pbrMetallicRoughness.baseColorFactor;
    assert.ok(color[2] > color[0], `denim is blue: ${color}`);
    // sRGB to linear: the factor is the linear value of a #rrggbb byte.
    const bytes = color.slice(0, 3).map((c) => {
      for (let b = 0; b < 256; b++) if (Math.abs(linear(b) - c) < 1e-6) return b;
      return -1;
    });
    assert.ok(bytes.every((b) => b >= 0), `the color ${color} is an sRGB byte in linear light`);
    for (const mesh of glb.json.meshes) {
      const p = mesh.primitives[0];
      assert.ok('TEXCOORD_0' in p.attributes && 'NORMAL' in p.attributes && 'POSITION' in p.attributes);
    }
    // UVs: the grainline is vertical, so u = x and v = y of the pattern, in metres: the first
    // piece is 0.3 m wide and 0.4 m tall in UV space.
    const uv = accessor(glb, glb.json.meshes[0].primitives[0].attributes.TEXCOORD_0);
    const us = uv.filter((_, i) => i % 2 === 0);
    const vs = uv.filter((_, i) => i % 2 === 1);
    assert.ok(Math.abs(Math.max(...us) - Math.min(...us) - 0.3) < 1e-4, 'UV width 0.3');
    assert.ok(Math.abs(Math.max(...vs) - Math.min(...vs) - 0.4) < 1e-4, 'UV height 0.4');

    const withAvatar = await exportFrom(page, 'Export glTF with avatar');
    await validate(withAvatar.bytes);
    const glb2 = parseGlb(withAvatar.bytes);
    assert.deepEqual(glb2.json.meshes.map((m) => m.name), ['Piece 1', 'Piece 2', 'Avatar']);
    assert.equal(glb2.json.materials[2].doubleSided ?? false, false);
    assert.ok(withAvatar.bytes.length > garment.bytes.length + 50_000);
    await shot(page, 'export-gltf');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Export glTF (ticket 36): a folded piece on the bias has, on its mirrored half, the UVs of the mirror images (the mirrored warp)', async () => {
    const { context, page, problems } = await open3d();
    // The right half of a 300 × 300 mm square, folded on its left side (x = 0), the grainline at
    // 45°, on the front torso: made by the engine in node, opened with File > Open file.
    const bytes = await projectFile((dispatch) => {
      const corners = [[0, -150], [150, -150], [150, 150], [0, 150]];
      const piece = dispatch({ type: 'addPiece', name: 'Piece', points: corners.map(([x, y]) => ({ x, y })) }).project.pieces[0];
      dispatch({ type: 'setFold', segment: piece.points[3].id });
      dispatch({ type: 'setGrainAngle', piece: piece.id, angle: 45 });
      dispatch({ type: 'placePieces', pieces: [piece.id], point: 'torso-front' });
    });
    await openProjectFile(page, bytes, 'folded-bias.toile');
    await waitForStatus(page, '1 piece');
    await waitForPlaced(page, 1);
    const garment = await exportFrom(page, 'Export glTF');
    await validate(garment.bytes);
    const glb = parseGlb(garment.bytes);
    const uv = accessor(glb, glb.json.meshes[0].primitives[0].attributes.TEXCOORD_0);
    // The grain at 45°: warp (−sin, cos), weft (cos, sin); u = p · weft, v = p · warp (m). The
    // pattern point of a UV is u weft + v warp: on the drawn half (x ≥ 0) for every vertex, as the
    // mirrored half has the UVs of its mirror images.
    const c = Math.SQRT1_2;
    const [warp, weft] = [[-c, c], [c, c]];
    let leastX = Infinity;
    for (let i = 0; i < uv.length; i += 2) leastX = Math.min(leastX, uv[i] * weft[0] + uv[i + 1] * warp[0]);
    assert.ok(leastX > -1e-4, `a UV is at x = ${(leastX * 1000).toFixed(1)} mm of the pattern`);
    // So the UVs cover the drawn half only: 0.318 m each way (the full piece without the mirror:
    // 0.424 m).
    const us = uv.filter((_, i) => i % 2 === 0);
    const vs = uv.filter((_, i) => i % 2 === 1);
    const range = (list) => Math.max(...list) - Math.min(...list);
    console.log(`      folded piece on the bias: ${us.length} vertices, UV ${range(us).toFixed(4)} × ${range(vs).toFixed(4)} m`);
    assert.ok(Math.abs(range(us) - 0.3 * c * 1.5) < 1e-3, `UV width ${range(us)}`);
    assert.ok(Math.abs(range(vs) - 0.3 * c * 1.5) < 1e-3, `UV height ${range(vs)}`);
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Export glTF (ticket 20): the draped garment has the cloth\'s positions; valid; the avatar stays out unless asked', async () => {
    const { context, page, problems } = await open3d();
    for (let i = 0; i < 2; i++) await page.keyboard.press('-');
    await drawPiece(page, RECT);
    await waitForStatus(page, '1 piece');
    await page.keyboard.press('v');
    await placeOnTorso(page);
    await waitForPlaced(page, 1);
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();
    await page.waitForFunction((sel) => document.querySelector(sel)?.dataset.simulation === 'rest', CANVAS, { timeout: 120_000 });
    const cloth = await page.evaluate(() => window.__toileSimulation.positions());
    const { name, bytes } = await exportFrom(page, 'Export glTF');
    assert.match(name, /\.glb$/);
    await validate(bytes);
    const glb = parseGlb(bytes);
    assert.equal(glb.json.meshes.length, 1);
    const positions = accessor(glb, glb.json.meshes[0].primitives[0].attributes.POSITION);
    assert.equal(positions.length / 3, cloth.length / 4, 'one vertex per cloth vertex');
    // The same points, in the mesh's order: compare the boxes and the sums.
    const stats = (values, stride, size) => {
      const s = [];
      for (let k = 0; k < 3; k++) {
        let min = Infinity, max = -Infinity, sum = 0;
        for (let i = k; i < values.length; i += stride) { min = Math.min(min, values[i]); max = Math.max(max, values[i]); sum += values[i]; }
        s.push([min, max, sum / size]);
      }
      return s;
    };
    const a = stats(positions, 3, positions.length / 3);
    const b = stats(Array.from(cloth), 4, cloth.length / 4);
    for (let k = 0; k < 3; k++) for (let j = 0; j < 3; j++) assert.ok(Math.abs(a[k][j] - b[k][j]) < 1e-5, `axis ${k} stat ${j}: ${a[k][j]} against ${b[k][j]}`);
    assert.deepEqual(problems, []);
    await context.close();
  });
}
