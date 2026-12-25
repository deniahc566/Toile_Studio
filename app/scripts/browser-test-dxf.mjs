// Browser checks of v2 ticket 31 (the pattern DXF), run by browser-test.mjs with its helpers. In
// the design editor (at iPad size, by touch) and in Advanced: Export pattern (DXF) asks for the
// standard and the sizes and downloads a DXF; its code loads only then. The file's contents are
// checked by the unit test src/tests/pattern-dxf.test.ts and by scripts/check-dxf.py.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { setTheme } from './browser-test-window.mjs';

const TOUCH = { viewport: { width: 1180, height: 820 }, deviceScaleFactor: 1, hasTouch: true };

export async function dxfChecks(h) {
  const { check, openApp, waitForStatus, browser, url, axe, shot } = h;

  /** "Make DXF" in the open dialog: the name and the text of the download. */
  async function make(page, dialog, name = 'Make DXF') {
    await page.evaluate(() => {
      window.__downloadNames = [];
      document.addEventListener('click', (event) => event.target instanceof HTMLAnchorElement && event.target.download && window.__downloadNames.push(event.target.download), true);
    });
    const [download] = await Promise.all([page.waitForEvent('download', { timeout: 60_000 }), dialog.getByRole('button', { name }).click()]);
    const text = await readFile(await download.path(), 'latin1');
    await dialog.waitFor({ state: 'detached' });
    return { name: (await page.evaluate(() => window.__downloadNames.at(-1))) ?? download.suggestedFilename(), text };
  }

  const loaded = (page) => page.evaluate(() => performance.getEntriesByType('resource').some((entry) => entry.name.split('/').at(-1).startsWith('DxfExportDialog')));
  const blocks = (text) => [...text.matchAll(/\r\nBLOCK\r\n8\r\n0\r\n2\r\n([^\r]+)\r\n/g)].map((match) => match[1]);
  const sizesOfA0 = 'All sizes (S · M · L · XL)';

  await check('Export pattern DXF (v2 ticket 31): in the design editor, by touch: the dialog loads only then, axe; the skirt as ASTM with S–XL is a DXF with a block for each piece and size', async () => {
    const context = await browser.newContext(TOUCH);
    const page = await context.newPage();
    const problems = [];
    page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
    page.on('console', (message) => {
      if (message.type() === 'error' || message.type() === 'warning') problems.push(`console ${message.type()}: ${message.text()}`);
    });
    try {
      await page.goto(url);
      await page.waitForFunction(() => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="a-line-skirt"]')?.disabled === false, null, { timeout: 30_000 });
      await page.locator('[data-template="a-line-skirt"]').tap();
      await page.getByTestId('studio').waitFor();
      assert.equal(await loaded(page), false, 'the dialog is not in the first load');
      await page.getByRole('button', { name: 'Export', exact: true }).tap();
      await page.getByRole('menuitem', { name: 'Export pattern (DXF)' }).tap();
      const dialog = page.getByRole('dialog', { name: 'Export pattern (DXF)' });
      await dialog.waitFor();
      assert.equal(await loaded(page), true);
      await dialog.getByRole('radio', { name: 'ASTM D6673' }).tap();
      await dialog.getByRole('radio', { name: sizesOfA0 }).tap();
      await axe(page, 'the DXF dialog');
      await shot(page, 'dxf-dialog-touch');
      const { name, text } = await make(page, dialog);
      assert.match(name, /\.dxf$/);
      assert.ok(text.startsWith('0\r\nSECTION') && text.endsWith('0\r\nEOF\r\n'), 'a DXF from start to end');
      assert.ok(text.includes('ASTM/D13Proposal 1 Version: D 6673-04'));
      const names = blocks(text);
      assert.ok(names.length >= 8 && names.length % 4 === 0, `a block for each piece and size: ${names}`);
      for (const size of ['S', 'M', 'L', 'XL']) assert.ok(names.some((n) => n.endsWith(`_${size}`)), `size ${size}`);
      assert.deepEqual(problems, []);
    } finally {
      await context.close();
    }
  });

  await check('Export pattern DXF (v2 ticket 31): in Advanced, File > Export pattern (DXF): AAMA, this size; then the Vietnamese dialog, axe in the dark theme', async () => {
    const opened = await openApp({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    const { page, problems } = opened;
    try {
      await page.getByRole('button', { name: 'File' }).click();
      await page.getByRole('menuitem', { name: 'New from template' }).click();
      await page.getByRole('menuitem', { name: 'T-shirt' }).click();
      await waitForStatus(page, '6 pieces');
      await page.getByRole('button', { name: 'File' }).click();
      await page.getByRole('menuitem', { name: 'Export pattern (DXF)' }).click();
      const dialog = page.getByRole('dialog', { name: 'Export pattern (DXF)' });
      await dialog.waitFor();
      await shot(page, 'dxf-dialog');
      const { name, text } = await make(page, dialog);
      assert.equal(name, 'T-shirt.dxf');
      assert.ok(!text.includes('ASTM') && text.includes('Units: METRIC'));
      assert.deepEqual(blocks(text).filter((n) => !n.endsWith('_M')), [], 'this size only');
      assert.ok(blocks(text).length >= 3);
      assert.deepEqual(problems, []);
    } finally {
      await opened.context.close();
    }
    const vi = await openApp({ viewport: { width: 1180, height: 820 }, deviceScaleFactor: 1, locale: 'vi-VN' }, url, 'Không có dự án');
    try {
      await setTheme(vi.page, 'Tối');
      await vi.page.getByRole('button', { name: 'Tệp' }).click();
      await vi.page.getByRole('menuitem', { name: 'Tạo từ mẫu' }).click();
      await vi.page.getByRole('menuitem').filter({ hasText: 'Áo thun' }).click();
      await vi.page.getByRole('button', { name: 'Tệp' }).click();
      await vi.page.getByRole('menuitem', { name: 'Xuất rập (DXF)' }).click();
      const dialog = vi.page.getByRole('dialog', { name: 'Xuất rập (DXF)' });
      await dialog.waitFor();
      await axe(vi.page, 'the DXF dialog in Vietnamese, dark');
      await shot(vi.page, 'dxf-dialog-vi-dark');
      assert.deepEqual(vi.problems, []);
    } finally {
      await vi.context.close();
    }
  });
}
