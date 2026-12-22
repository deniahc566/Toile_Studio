// Browser checks of v2 ticket 13 (the tech pack), run by browser-test.mjs with its helpers. In the
// design editor: Export > Export tech pack (PDF) shows the flats of the design on screen and
// downloads a PDF on A4 or Letter, in the app's language. The file is read back by pdf.js in a page
// of Chromium, as the pattern PDF's checks do. The checks do not wait for a drape.
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { pdfReader } from './browser-test-pattern.mjs';

const LAPTOP = { width: 1280, height: 800 };
const MM_PER_PT = 25.4 / 72;

export async function techPackChecks(h) {
  const { check, browser, url, axe, shot } = h;
  const screenshots = process.env.SCREENSHOTS;

  async function studio(template, options = {}) {
    const context = await browser.newContext({ deviceScaleFactor: 1, viewport: LAPTOP, ...options });
    const page = await context.newPage();
    const problems = [];
    page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
    page.on('console', (message) => {
      if (message.type() === 'error' || message.type() === 'warning') problems.push(`console ${message.type()}: ${message.text()}`);
    });
    await page.goto(url);
    await page.waitForFunction(
      (id) => !document.querySelector('[data-testid="splash"]') && document.querySelector(`[data-template="${id}"]`)?.disabled === false,
      template,
      { timeout: 30_000 },
    );
    await page.locator(`[data-template="${template}"]`).click();
    await page.getByTestId('studio').waitFor();
    return { context, page, problems };
  }

  /** Export > the item: the dialog. */
  async function openDialog(page, words) {
    await page.getByRole('button', { name: words.export, exact: true }).click();
    await page.getByRole('menu').waitFor();
    await page.getByRole('menuitem', { name: words.item }).click();
    const dialog = page.getByRole('dialog', { name: words.title });
    await dialog.waitFor();
    return dialog;
  }

  /** "Make PDF" in the open dialog: the name and the bytes of the download. */
  async function make(page, dialog, button) {
    await page.evaluate(() => {
      window.__downloadNames = [];
      document.addEventListener('click', (event) => event.target instanceof HTMLAnchorElement && event.target.download && window.__downloadNames.push(event.target.download), true);
    });
    const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), dialog.getByRole('button', { name: button }).click()]);
    const bytes = await readFile(await download.path());
    await dialog.waitFor({ state: 'detached' });
    return { name: (await page.evaluate(() => window.__downloadNames.at(-1))) ?? download.suggestedFilename(), bytes };
  }

  /** The text of all pages, with each page's size in mm, after the reader parsed every page. */
  async function read(reader, bytes) {
    const info = await reader.open(bytes);
    assert.deepEqual(info.warnings, []);
    const words = [];
    for (let n = 1; n <= info.pages; n++) words.push(...(await reader.words(n)).map((w) => w.text));
    const sizes = info.sizes.map(([x0, y0, x1, y1]) => [Math.round((x1 - x0) * MM_PER_PT), Math.round((y1 - y0) * MM_PER_PT)]);
    return { pages: info.pages, sizes, text: words.join(' ') };
  }

  const EN = { export: 'Export', item: 'Export tech pack (PDF)', title: 'Export tech pack' };
  const VI = { export: 'Xuất', item: 'Xuất tài liệu kỹ thuật (PDF)', title: 'Xuất tài liệu kỹ thuật' };

  await check('v2 ticket 13, the tech pack: Export shows the flats of the shirt and downloads a PDF on A4 and on Letter with the chart, the trims, the pieces and the seams as text; the code loads only then; axe', async () => {
    const { context, page, problems } = await studio('shirt');
    const reader = await pdfReader(browser);
    try {
      const scripts = () => page.evaluate(() => performance.getEntriesByType('resource').map((entry) => entry.name.split('/').at(-1)));
      assert.ok(!(await scripts()).some((name) => name.startsWith('TechPackDialog')), 'the dialog is not in the first load');
      const dialog = await openDialog(page, EN);
      assert.ok((await scripts()).some((name) => name.startsWith('TechPackDialog')), 'the dialog loaded on demand');
      // The preview: front and back, drawn, with a size on the screen.
      const figures = dialog.locator('figure');
      assert.deepEqual(await figures.locator('figcaption').allInnerTexts(), ['Front', 'Back']);
      for (const figure of await figures.all()) {
        assert.ok((await figure.locator('path').count()) > 20, 'the flat has its lines');
        const box = await figure.locator('svg').boundingBox();
        assert.ok(box.width > 100 && box.height > 100, JSON.stringify(box));
      }
      await shot(page, 'tech-pack-dialog-en');
      await axe(page, 'the tech pack dialog');
      const a4 = await make(page, dialog, 'Make PDF');
      assert.match(a4.name, /tech pack\.pdf$/);
      if (screenshots) await writeFile(join(screenshots, 'tech-pack-shirt-a4.pdf'), a4.bytes);
      const first = await read(reader, a4.bytes);
      assert.ok(first.pages >= 3 && first.pages <= 5, `pages: ${first.pages}`);
      assert.ok(first.sizes.every(([w, hh]) => w === 210 && hh === 297), JSON.stringify(first.sizes));
      for (const part of ['Shirt', 'Front', 'Back', 'Points of measure', 'Chest width', 'Fabrics', 'Trims', 'Front buttons', 'Pieces', 'Left cuff', 'Construction', `Page 1 of ${first.pages}`]) {
        assert.ok(first.text.includes(part), `"${part}" is in the PDF`);
      }
      const again = await openDialog(page, EN);
      await again.getByRole('radio', { name: 'Letter' }).click();
      const second = await read(reader, (await make(page, again, 'Make PDF')).bytes);
      assert.ok(second.sizes.every(([w, hh]) => w === 216 && hh === 279), JSON.stringify(second.sizes));
      assert.deepEqual(problems, []);
    } finally {
      await reader.close();
      await context.close();
    }
  });

  await check('v2 ticket 13, the tech pack in Vietnamese: the dialog and the PDF of the A-line skirt have their texts, with the marks', async () => {
    const { context, page, problems } = await studio('a-line-skirt', { locale: 'vi-VN' });
    const reader = await pdfReader(browser);
    try {
      const dialog = await openDialog(page, VI);
      assert.deepEqual(await dialog.locator('figure figcaption').allInnerTexts(), ['Mặt trước', 'Mặt sau']);
      await shot(page, 'tech-pack-dialog-vi');
      await axe(page, 'the tech pack dialog, Vietnamese');
      const { bytes } = await make(page, dialog, 'Tạo PDF');
      if (screenshots) await writeFile(join(screenshots, 'tech-pack-skirt-vi.pdf'), bytes);
      const made = await read(reader, bytes);
      for (const part of ['Tài liệu kỹ thuật', 'Vị trí đo và thông số', 'Ngang eo', 'Phụ liệu', 'Khoá kéo', 'Quy cách may', 'Đường chừa may']) {
        assert.ok(made.text.includes(part), `"${part}" is in the PDF`);
      }
      assert.ok(!made.text.includes('Points of measure'));
      assert.deepEqual(problems, []);
    } finally {
      await reader.close();
      await context.close();
    }
  });
}
