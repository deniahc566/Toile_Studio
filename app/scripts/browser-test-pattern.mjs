// Browser checks of v2 ticket 09 (the pattern PDF), run by browser-test.mjs with its helpers.
// File > Export pattern (PDF) asks for the paper and the sizes and downloads a PDF. The file is read
// back by pdf.js (npm `pdfjs-dist`, the engine of Firefox's viewer) in a page of Chromium, which also
// renders pages to pixels at 5 px per mm: the test square measures 50.0 mm, the crosses where two
// pages meet are where they should be and are at the same place of the sheet on both pages, the
// page map has the pages' numbers, and S–XL have their own tags in order and their own dashes. The
// same export works without WebGPU (WebGL2 page); browser-test-pwa.mjs exports offline.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
/** Rendered at 127 dpi: 5 pixels per mm. */
const PX_PER_MM = 5;

/** The PDF reader in a page: a function `read(bytes)` that gives what the checks need. */
export async function pdfReader(browser) {
  const lib = await readFile(require.resolve('pdfjs-dist/legacy/build/pdf.mjs'), 'utf8');
  const worker = await readFile(require.resolve('pdfjs-dist/legacy/build/pdf.worker.mjs'), 'utf8');
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.setContent('<canvas id="c"></canvas>');
  await page.evaluate(
    async ({ lib, worker }) => {
      const url = (text) => URL.createObjectURL(new Blob([text], { type: 'text/javascript' }));
      window.pdfjs = await import(url(lib));
      window.pdfjs.GlobalWorkerOptions.workerSrc = url(worker);
    },
    { lib, worker },
  );
  const open = (bytes) =>
    page.evaluate(async (base64) => {
      const data = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
      const warnings = [];
      const original = console.warn;
      console.warn = (...args) => warnings.push(args.join(' '));
      try {
        window.doc = await window.pdfjs.getDocument({ data, verbosity: 1 }).promise;
        // Parse every page's drawing: an error in a content stream throws here.
        for (let n = 1; n <= window.doc.numPages; n++) await (await window.doc.getPage(n)).getOperatorList();
      } finally {
        console.warn = original;
      }
      const sizes = [];
      for (let n = 1; n <= window.doc.numPages; n++) sizes.push((await window.doc.getPage(n)).view);
      // pdf.js says it runs without a worker thread when it cannot start one; that is not a problem of the file.
      return { pages: window.doc.numPages, sizes, warnings: warnings.filter((w) => !w.includes('fake worker')) };
    }, Buffer.from(bytes).toString('base64'));
  /** The words of a page with their place (pt from the bottom left). */
  const words = (n) =>
    page.evaluate(async (n) => {
      const content = await (await window.doc.getPage(n)).getTextContent();
      return content.items.filter((i) => 'str' in i && i.str.trim()).map((i) => ({ text: i.str, x: i.transform[4], y: i.transform[5] }));
    }, n);
  /** The dash arrays that the page sets. */
  const dashes = (n) =>
    page.evaluate(async (n) => {
      const ops = window.pdfjs.OPS;
      const list = await (await window.doc.getPage(n)).getOperatorList();
      const found = new Set();
      // Operators inside a form (the sheet) are in the list too, once the page paints it.
      list.fnArray.forEach((fn, i) => fn === ops.setDash && found.add(JSON.stringify(list.argsArray[i][0])));
      return [...found];
    }, n);
  /** Page `n` as pixels (5 per mm): a function `dark(xMm, yMm)` and the raw size. */
  const render = async (n) => {
    const raw = await page.evaluate(async ({ n, scale }) => {
      const p = await window.doc.getPage(n);
      const viewport = p.getViewport({ scale });
      const canvas = document.getElementById('c');
      canvas.width = Math.round(viewport.width);
      canvas.height = Math.round(viewport.height);
      const ctx = canvas.getContext('2d');
      ctx.fillStyle = '#fff';
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      await p.render({ canvasContext: ctx, canvas, viewport }).promise;
      const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
      let binary = '';
      // Gray only (the red channel): 1 byte per pixel.
      const gray = new Uint8Array(canvas.width * canvas.height);
      for (let i = 0; i < gray.length; i++) gray[i] = data[4 * i];
      for (let i = 0; i < gray.length; i += 8192) binary += String.fromCharCode(...gray.subarray(i, i + 8192));
      return { width: canvas.width, height: canvas.height, base64: btoa(binary) };
    }, { n, scale: (PX_PER_MM * 25.4) / 72 });
    const gray = Buffer.from(raw.base64, 'base64');
    return {
      width: raw.width,
      height: raw.height,
      at: (x, y) => gray[y * raw.width + x],
      /** True if any pixel within `r` px of (xMm, yMm) is dark. */
      dark: (xMm, yMm, r = 1) => {
        const [cx, cy] = [Math.round(xMm * PX_PER_MM), Math.round(yMm * PX_PER_MM)];
        for (let y = cy - r; y <= cy + r; y++) for (let x = cx - r; x <= cx + r; x++) if (gray[y * raw.width + x] < 200) return true;
        return false;
      },
      /** The darkness (0 to 1) of a row or column summed over a span, for the edges of the test square. */
      gray,
    };
  };
  return { open, words, dashes, render, close: () => context.close() };
}

export async function patternChecks(h) {
  const { check, openApp, url, waitForStatus, browser, shot } = h;
  const reader = await pdfReader(browser);
  const noWebGpu = () => {
    delete Navigator.prototype.gpu;
  };

  /** File > New from template > T-shirt in the advanced editor, then File > Export pattern. */
  async function tShirt(opened) {
    const { page } = opened;
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: 'New from template' }).click();
    await page.getByRole('menuitem', { name: 'T-shirt' }).click();
    await waitForStatus(page, '6 pieces');
  }

  /** Chooses the paper and sizes in the dialog, makes the PDF and gives its name and bytes. */
  async function exportPattern(page, { paper, sizes }) {
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: 'Export pattern (PDF)' }).click();
    const dialog = page.getByRole('dialog', { name: 'Export pattern' });
    await dialog.waitFor();
    await dialog.getByRole('radio', { name: paper }).click();
    await dialog.getByRole('radio', { name: sizes }).click();
    await page.evaluate(() => {
      window.__downloadNames = [];
      document.addEventListener('click', (event) => event.target instanceof HTMLAnchorElement && event.target.download && window.__downloadNames.push(event.target.download), true);
    });
    const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), dialog.getByRole('button', { name: 'Make PDF' }).click()]);
    const bytes = await readFile(await download.path());
    await dialog.waitFor({ state: 'detached' });
    return { name: (await page.evaluate(() => window.__downloadNames.at(-1))) ?? download.suggestedFilename(), bytes };
  }

  /** The rows (or columns) of a rendered page where a dark run of at least `length` px starts: for the edges of a box. */
  function edges(picture, { axis, length, across = [0, 1e9], along = [0, 1e9] }) {
    const found = [];
    const [outer, inner] = axis === 'y' ? [picture.height, picture.width] : [picture.width, picture.height];
    for (let o = Math.max(0, across[0]); o < Math.min(outer, across[1]); o++) {
      let run = 0;
      let best = 0;
      for (let i = Math.max(0, along[0]); i < Math.min(inner, along[1]); i++) {
        const value = axis === 'y' ? picture.at(i, o) : picture.at(o, i);
        run = value < 128 ? run + 1 : 0;
        best = Math.max(best, run);
      }
      if (best >= length) found.push(o);
    }
    // Rows that touch make one edge: its middle, weighted by the darkness.
    const groups = [];
    for (const o of found) {
      const last = groups.at(-1);
      if (last && o - last.at(-1) <= 1) last.push(o);
      else groups.push([o]);
    }
    return groups.map((g) => g.reduce((s, o) => s + o, 0) / g.length);
  }

  await check('Export pattern (v2 ticket 09): the T-shirt as A4 pages: a PDF with no error in pdf.js; the test square measures 50.0 mm; the crosses of two pages are at the same place of the sheet; the page map has every page number', async () => {
    const opened = await openApp({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    const { page, problems } = opened;
    await tShirt(opened);
    const { name, bytes } = await exportPattern(page, { paper: 'A4 pages', sizes: 'This size' });
    assert.equal(name, 'T-shirt.pdf');
    assert.equal(new TextDecoder().decode(bytes.subarray(0, 5)), '%PDF-');
    const info = await reader.open(bytes);
    assert.deepEqual(info.warnings, []);
    assert.ok(info.pages >= 6, `the pages: ${info.pages}`);
    for (const [x0, y0, x1, y1] of info.sizes) {
      assert.ok(Math.abs(((x1 - x0) * 25.4) / 72 - 210) < 0.1 && Math.abs(((y1 - y0) * 25.4) / 72 - 297) < 0.1, 'A4');
    }
    // Page 1: the test square, measured on the pixels (5 per mm).
    const first = await reader.render(1);
    // The square is at the top left of the page, in the first 70 mm from the left and 120 mm from the top.
    const [from, to] = [10 * PX_PER_MM, 70 * PX_PER_MM];
    const horizontal = edges(first, { axis: 'y', length: 240, across: [0, 120 * PX_PER_MM], along: [from, to] });
    assert.equal(horizontal.length, 2, `the square's top and bottom edges: ${horizontal}`);
    const vertical = edges(first, { axis: 'x', length: 240, across: [from, to], along: [Math.floor(horizontal[0]) - 2, Math.ceil(horizontal[1]) + 2] });
    assert.equal(horizontal.length, 2, `the square's top and bottom edges: ${horizontal}`);
    assert.equal(vertical.length, 2, `the square's left and right edges: ${vertical}`);
    const [width, height] = [(vertical[1] - vertical[0]) / PX_PER_MM, (horizontal[1] - horizontal[0]) / PX_PER_MM];
    console.log(`      the test square: ${width.toFixed(2)} × ${height.toFixed(2)} mm (rendered at ${PX_PER_MM} px per mm)`);
    assert.ok(Math.abs(width - 50) <= 0.15 && Math.abs(height - 50) <= 0.15, `the test square is ${width} × ${height} mm`);
    // The page map: a number for each page, in the text of page 1.
    const numbers = new Set((await reader.words(1)).map((w) => w.text));
    for (let n = 1; n < info.pages; n++) assert.ok(numbers.has(String(n)), `the page map has page ${n}`);
    // The marks: page 2 is row 1, column 1, with neighbours on the right and below. Its crosses are at
    // the window's corners (10 mm in) and 10 mm and 190 mm from them; page 3 is row 1, column 2 or
    // row 2, column 1.
    const second = await reader.render(2);
    const xs = [10, 190, 200];
    const ys = [10, 277, 287];
    for (const x of xs) for (const y of ys) assert.ok(second.dark(x, y, 1) && second.dark(x - 2.5, y, 1) && second.dark(x + 2.5, y, 1) && second.dark(x, y - 2.5, 1) && second.dark(x, y + 2.5, 1), `a cross at (${x}, ${y}) on page 2`);
    // The page on the right of page 2 has the same crosses 180 mm to the left: its x = 10 and 20 are page 2's 190 and 200.
    const texts = (await reader.words(2)).map((w) => w.text);
    assert.ok(texts.some((t) => t.startsWith('Page 1 of')), 'page 2 is "Page 1 of …"');
    const right = (await reader.words(2)).find((w) => /^\d+$/.test(w.text) && w.x > 400 && w.y > 300 && w.y < 540);
    assert.ok(right, 'the number of the page on the right is on the right edge');
    const next = Number(right.text);
    const third = await reader.render(next + 1);
    for (const x of [10, 20]) for (const y of ys.slice(0, 1).concat(ys.slice(2))) void y;
    for (const x of [10, 20]) assert.ok(third.dark(x, 10, 1) && third.dark(x - 2.5, 10, 1) && third.dark(x, 12.5, 1), `a cross at (${x}, 10) on page ${next}`);
    await shot(page, 'pattern-exported');
    assert.deepEqual(problems, []);
    await opened.context.close();
  });

  await check('Export pattern (v2 ticket 09): S–XL on one A0 sheet: each size has its own dashes and its tag, and the tags are in order from the fold; Letter pages are Letter', async () => {
    const opened = await openApp({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    const { page, problems } = opened;
    await tShirt(opened);
    const a0 = await exportPattern(page, { paper: 'One A0 sheet', sizes: 'All sizes (S · M · L · XL)' });
    const info = await reader.open(a0.bytes);
    assert.deepEqual(info.warnings, []);
    assert.equal(info.pages, 1);
    const [x0, y0, x1, y1] = info.sizes[0];
    assert.deepEqual([Math.round(((x1 - x0) * 25.4) / 72), Math.round(((y1 - y0) * 25.4) / 72)], [841, 1189]);
    const dashes = await reader.dashes(1);
    assert.ok(dashes.length >= 5, `dash patterns for S, M, L, XL, the stitching and the marks: ${dashes}`);
    // Each tag S M L XL comes four times at one height (back and front: one row each) with x growing.
    const words = await reader.words(1);
    const tags = ['S', 'M', 'L', 'XL'];
    const rows = new Map();
    for (const w of words) if (tags.includes(w.text)) rows.set(Math.round(w.y), [...(rows.get(Math.round(w.y)) ?? []), w]);
    const complete = [...rows.values()].filter((row) => tags.every((t) => row.some((w) => w.text === t)));
    assert.ok(complete.length >= 2, `a row of tags S M L XL on the back and on the front: ${[...rows.values()].map((r) => r.map((w) => w.text).join(''))}`);
    for (const row of complete) {
      const order = tags.map((t) => row.find((w) => w.text === t).x);
      assert.deepEqual(order, [...order].sort((a, b) => a - b), 'the sizes grade outwards in order');
    }
    assert.ok(words.some((w) => w.text.includes('Cutting line, size XL')), 'the legend lists the sizes');
    // Letter pages.
    const letter = await exportPattern(page, { paper: 'Letter pages', sizes: 'This size' });
    const letterInfo = await reader.open(letter.bytes);
    const [a, b, c, d] = letterInfo.sizes[1];
    assert.deepEqual([Math.round((((c - a) * 25.4) / 72) * 10) / 10, Math.round((((d - b) * 25.4) / 72) * 10) / 10], [215.9, 279.4]);
    assert.deepEqual(problems, []);
    await opened.context.close();
  });

  await check('Export pattern (v2 ticket 09): the Vietnamese page text, and the same export without WebGPU (WebGL2)', async () => {
    // No navigator.gpu: the app draws with WebGL2 (the PDF code does not use the GPU).
    const opened = await openApp({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1, locale: 'vi-VN' }, url, 'Không có dự án', { init: noWebGpu, allowWarnings: true });
    const { page } = opened;
    await page.getByRole('button', { name: 'Tệp' }).click();
    await page.getByRole('menuitem', { name: 'Tạo từ mẫu' }).click();
    await page.getByRole('menuitem', { name: 'Áo thun' }).click();
    await waitForStatus(page, '4 chi tiết');
    await page.getByRole('button', { name: 'Tệp' }).click();
    await page.getByRole('menuitem', { name: 'Xuất rập (PDF)' }).click();
    const dialog = page.getByRole('dialog', { name: 'Xuất rập' });
    await dialog.waitFor();
    const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), dialog.getByRole('button', { name: 'Tạo PDF' }).click()]);
    const info = await reader.open(await readFile(await download.path()));
    assert.deepEqual(info.warnings, []);
    const words = (await reader.words(1)).map((w) => w.text).join(' ');
    for (const text of ['Rập', 'In ở tỷ lệ 100 %', 'Cắt 1, xếp đôi', 'Đường xếp đôi', 'Canh sợi', 'Dấu bấm']) assert.ok(words.includes(text), `"${text}" is on page 1: ${words.slice(0, 300)}`);
    await opened.context.close();
  });

  return reader;
}
