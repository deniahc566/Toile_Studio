// Browser checks of v2 ticket 15, run by browser-test.mjs with its helpers: Advanced › Edit pattern
// opens a design's pieces in the MVP's editor. Before the first change of the pieces or seams the
// app asks to leave the template ("Leave the template?"), for each way to change them; Cancel changes
// nothing. After the yes the design is plain pieces and the toolbar has no template options; Undo
// gives the template design back. An MVP file opens as one detached design.
import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { assertNoEnglish, englishFragments } from './browser-test-i18n.mjs';
import { openFile, settled, targetProblems } from './browser-test-window.mjs';

const CANVAS_3D = '.view[data-view="3d"] canvas';
const CANVAS_2D = 'canvas[aria-label="2D pattern canvas"]';

export async function advancedChecks(h) {
  const { check, browser, url, axe, shot, canvasInfo, pageXY, afterFrames } = h;
  const fragments = await englishFragments();

  /** Opens the home screen, taps the T-shirt card and waits for the design editor with the pieces on the avatar. */
  async function openTShirt(options) {
    const context = await browser.newContext({ deviceScaleFactor: 1, ...options });
    const page = await context.newPage();
    const problems = [];
    page.on('pageerror', (error) => problems.push(`page error: ${error.message}`));
    page.on('console', (message) => {
      if (message.type() === 'error' || message.type() === 'warning') problems.push(`console ${message.type()}: ${message.text()}`);
    });
    await page.goto(url);
    await page.waitForFunction(
      () => !document.querySelector('[data-testid="splash"]') && document.querySelector('[data-template="tshirt"]')?.disabled === false,
      null,
      { timeout: 30_000 },
    );
    await page.locator('[data-template="tshirt"]').click();
    await page.getByTestId('studio').waitFor();
    // The live cloth (v2 ticket 04) has the pieces: they are not placed previews any more.
    await page.waitForFunction((sel) => ['running', 'rest'].includes(document.querySelector(sel)?.dataset.simulation) && window.__toileSimulation.info().pieces === 6, CANVAS_3D, { timeout: 60_000 });
    return { context, page, problems };
  }

  const statusItem = (page, text) =>
    page.waitForFunction((t) => [...document.querySelectorAll('footer .tl-statusbar > *')].some((item) => item.textContent?.trim() === t), text);

  /** Advanced › Edit pattern: the MVP's editor with the design's six pieces in the pattern pane. */
  async function editPattern(page, { advanced = 'Advanced', edit = 'Edit pattern', pieces = '6 pieces', canvas = CANVAS_2D } = {}) {
    await page.getByRole('button', { name: advanced, exact: true }).click();
    await page.getByRole('menuitem', { name: edit }).click();
    await statusItem(page, pieces);
    assert.equal(new URL(page.url()).hash, '#/advanced');
    await page.waitForFunction((sel) => Number(document.querySelector(sel)?.dataset.scale) > 0, canvas);
    await settled(page);
  }

  /** The project file, from the header's Settings panel or the File menu of the advanced editor. */
  async function projectFile(page) {
    await page.getByRole('button', { name: 'File', exact: true }).click();
    const [download] = await Promise.all([page.waitForEvent('download'), page.getByRole('menuitem', { name: /^Export project/ }).click()]);
    return JSON.parse(await readFile(await download.path(), 'utf8'));
  }
  /** What a change of the design changes: its pieces, seams and designs. */
  const content = (file) => JSON.stringify([file.project.pieces, file.project.seams, file.project.designs]);

  /** The text of Undo in the advanced editor's Edit menu ("Undo add design"). */
  async function undoText(page) {
    await page.getByRole('button', { name: 'Edit', exact: true }).click();
    const item = await page.getByRole('menuitem', { name: /^Undo/ }).innerText();
    await page.keyboard.press('Escape');
    await page.getByRole('menu').waitFor({ state: 'detached' });
    await page.waitForFunction(() => getComputedStyle(document.body).pointerEvents !== 'none');
    return item.split('\n')[0].trim();
  }

  const dialog = (page) => page.getByRole('alertdialog');
  /** The question shows; answer it. */
  async function answer(page, button) {
    await dialog(page).waitFor();
    await dialog(page).getByRole('button', { name: button, exact: true }).click();
    await dialog(page).waitFor({ state: 'detached' });
  }

  /** The middle of a segment of a piece of the file, in pattern mm (the segments of these pieces that the check uses are straight). */
  const middle = (piece, i) => {
    const [a, b] = [piece.points[i], piece.points[(i + 1) % piece.points.length]];
    return [(a.x + b.x) / 2, (a.y + b.y) / 2];
  };
  /** A piece of the file with its outline's points in order (the file keeps them by ID), and their curves. */
  const outline = (piece) => ({
    ...piece,
    points: piece.outline.map((s) => ({ id: s.start, ...piece.points[s.start] })),
    curves: piece.outline.map((s) => s.curve),
  });
  /** The index of the longest straight segment of an outline that is not the fold. */
  const longestLine = (piece) => {
    const length = (i) => Math.hypot(piece.points[(i + 1) % piece.points.length].x - piece.points[i].x, piece.points[(i + 1) % piece.points.length].y - piece.points[i].y);
    return piece.points
      .map((point, i) => i)
      .filter((i) => piece.points[i].id !== piece.fold && piece.curves[i].type !== 'cubic')
      .sort((a, b) => length(b) - length(a))[0];
  };

  await check('Advanced (v2 ticket 15), mouse and keyboard: Edit pattern opens the T-shirt pieces; a point drag, an arrow key, Delete, the inspector, the Draw and Notch tools each ask to leave the template and Cancel changes nothing; after the yes the file has a detached design, the toolbar no template options, the strip still the design; Undo gives the template design back; axe', async () => {
    const { context, page, problems } = await openTShirt({ viewport: { width: 1366, height: 1024 } });
    const strip = () => page.getByRole('region', { name: 'Designs in this project' }).getByRole('listitem');
    assert.equal((await strip().innerText()).trim(), 'T-shirt');
    await editPattern(page);
    await shot(page, 'advanced-tshirt');
    const original = await projectFile(page);
    assert.equal(original.project.designs[0].detached, undefined);
    const inspector = page.locator('#app-inspector');
    await inspector.getByTestId('design-template').waitFor();

    const front = outline(original.project.pieces[1]);
    const info = await canvasInfo(page);
    // All the pieces are in view.
    for (const piece of original.project.pieces) {
      for (const point of Object.values(piece.points)) {
        const [x, y] = pageXY(info, [point.x, point.y]);
        assert.ok(x > info.left && x < info.left + info.width && y > info.top && y < info.top + info.height, `${piece.name}: in view`);
      }
    }
    /** After a Cancel: the file is as it was, and no undo step. */
    const unchanged = async (way) => {
      assert.equal(content(await projectFile(page)), content(original), `${way}: Cancel changes nothing`);
      assert.equal(await undoText(page), 'Undo add design', `${way}: no undo step`);
    };

    // A drag of a point: the pieces follow the pointer, then the question; Cancel puts them back.
    const corner = front.points[longestLine(front)];
    const drag = async () => {
      const [x, y] = pageXY(info, [corner.x, corner.y]);
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(x + 20, y + 10, { steps: 4 });
      assert.equal(await dialog(page).count(), 0, 'no question while the pointer is down');
      await page.mouse.up();
    };
    await drag();
    await dialog(page).waitFor();
    assert.match(await dialog(page).innerText(), /Leave the template\?[\s\S]*Undo puts the template back\./);
    // The focus goes into the dialog, not to "Leave template": Enter answers nothing; Tab goes to Cancel first.
    await page.waitForFunction(() => document.activeElement?.closest('[role="alertdialog"]'));
    await page.keyboard.press('Enter');
    await dialog(page).waitFor();
    await page.keyboard.press('Tab');
    assert.equal(await dialog(page).getByRole('button', { name: 'Cancel' }).evaluate((b) => b === document.activeElement), true, 'Tab goes to Cancel first');
    await axe(page, 'the question to leave the template');
    await shot(page, 'advanced-leave-template');
    await answer(page, 'Cancel');
    await unchanged('a drag');

    // The keyboard: an arrow key on the selected point; Delete on it; Delete on a piece.
    await page.mouse.click(...pageXY(info, [corner.x, corner.y]));
    await inspector.getByRole('spinbutton', { name: 'X', exact: true }).waitFor();
    await page.locator(CANVAS_2D).focus();
    await page.keyboard.press('ArrowRight');
    await dialog(page).waitFor();
    await page.keyboard.press('Escape'); // Escape is Cancel
    await dialog(page).waitFor({ state: 'detached' });
    await page.locator(CANVAS_2D).focus();
    await page.keyboard.press('Delete');
    await answer(page, 'Cancel');
    // The inspector: a typed position.
    const fieldX = inspector.getByRole('spinbutton', { name: 'X', exact: true });
    const shown = await fieldX.inputValue();
    await fieldX.fill(`${shown}+5`);
    await fieldX.press('Enter');
    await answer(page, 'Cancel');
    assert.equal(await fieldX.inputValue(), shown, 'the field shows the value again');
    await unchanged('the keys and the inspector');

    // Draw: the outline stays a draft until the yes.
    await page.keyboard.press('Escape');
    await page.locator(CANVAS_2D).focus();
    await page.keyboard.press('p');
    const bottom = Math.max(...original.project.pieces.flatMap((p) => Object.values(p.points).map((q) => q.y)));
    const left = Math.min(...original.project.pieces.flatMap((p) => Object.values(p.points).map((q) => q.x)));
    for (const at of [[left, bottom + 40], [left + 120, bottom + 40], [left, bottom + 140]]) await page.mouse.click(...pageXY(info, at));
    await page.keyboard.press('Enter');
    await answer(page, 'Cancel');
    await page.getByRole('button', { name: /^Cancel/ }).first().waitFor(); // the draft's Cancel
    await page.keyboard.press('Escape');
    await unchanged('Draw');

    // Notch: a click on an edge.
    await page.keyboard.press('n');
    await page.mouse.click(...pageXY(info, middle(front, longestLine(front))));
    await answer(page, 'Cancel');
    await unchanged('Notch');
    // Sew: the two hems (the template does not sew them).
    const back = outline(original.project.pieces[0]);
    const hemOf = (piece) => {
      const low = (i) => piece.points[i].y + piece.points[(i + 1) % piece.points.length].y;
      return piece.points.map((point, i) => i).sort((a, b) => low(b) - low(a))[0];
    };
    await page.keyboard.press('s');
    await page.mouse.click(...pageXY(info, middle(back, hemOf(back))));
    await page.mouse.click(...pageXY(info, middle(front, hemOf(front))));
    await answer(page, 'Cancel');
    await page.keyboard.press('Escape');
    await unchanged('Sew');
    await page.keyboard.press('v');

    // Fold: the switch of the fold line in the inspector.
    const fold = front.points.findIndex((p) => p.id === front.fold);
    await page.keyboard.press('Escape');
    await page.mouse.click(...pageXY(info, middle(front, fold)));
    await inspector.getByRole('switch', { name: 'Fold line' }).click();
    await answer(page, 'Cancel');
    assert.equal(await inspector.getByRole('switch', { name: 'Fold line' }).getAttribute('aria-checked'), 'true');
    await page.keyboard.press('Escape');
    await unchanged('the fold line');

    // A menu: Edit › Delete piece. After the Cancel the page takes clicks again (menu, then dialog).
    await page.mouse.click(...pageXY(info, [front.points[0].x + 40, front.points[0].y + 250]));
    await page.getByRole('button', { name: 'Edit', exact: true }).click();
    await page.getByRole('menuitem', { name: /^Delete piece/ }).click();
    await answer(page, 'Cancel');
    await page.waitForFunction(() => getComputedStyle(document.body).pointerEvents !== 'none');
    await page.keyboard.press('Escape');
    await unchanged('the Edit menu');

    // The yes, for the drag: the change and the detach are one undo step.
    await drag();
    await answer(page, 'Leave template');
    const detached = await projectFile(page);
    assert.equal(detached.project.designs[0].detached, true);
    assert.equal(detached.project.pieces.length, 6);
    assert.notEqual(content(detached), content(original));
    await inspector.getByTestId('design-template').waitFor({ state: 'detached' }); // a point is selected: no Design section
    await page.keyboard.press('Escape');
    await inspector.getByText('Its pattern was edited: it does not follow the template now.').waitFor();
    // A second change does not ask.
    await page.mouse.click(...pageXY(info, [front.points[0].x, front.points[0].y]));
    await page.locator(CANVAS_2D).focus();
    await page.keyboard.press('ArrowRight');
    assert.equal(await dialog(page).count(), 0);
    assert.equal(await undoText(page), 'Undo move point');
    await page.keyboard.press('ControlOrMeta+z');
    await page.keyboard.press('Escape');

    // The design editor: no template options; the design is still in the strip.
    await page.goBack();
    await page.getByTestId('studio').waitFor();
    const toolbar = page.getByRole('region', { name: 'Options: Design' });
    await toolbar.getByRole('combobox', { name: 'Fabric' }).waitFor();
    assert.equal(await toolbar.getByRole('radio', { name: 'M', exact: true }).count(), 0);
    assert.equal(await toolbar.getByRole('spinbutton').count(), 0);
    assert.equal((await strip().innerText()).trim(), 'T-shirt');
    assert.equal(await strip().getAttribute('aria-current'), 'true');
    await shot(page, 'design-detached');
    // Undo: the template design again.
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    await toolbar.getByRole('radio', { name: 'M', exact: true }).waitFor();
    await toolbar.getByRole('spinbutton', { name: 'Body length' }).waitFor();
    await editPattern(page);
    assert.equal(content(await projectFile(page)), content(original), 'Undo: the template design');
    assert.deepEqual(problems, []);
    await context.close();
  });

  await check('Advanced (v2 ticket 15), Vietnamese, touch: Edit pattern and the question in Vietnamese with targets of 44 px, 8 px apart; Delete and the seam allowance ask; an MVP file opens as one detached design that asks nothing; axe', async () => {
    const { context, page, problems } = await openTShirt({ viewport: { width: 1024, height: 1366 }, hasTouch: true, locale: 'vi-VN', firstStart: true });
    await page.getByRole('button', { name: 'Nâng cao', exact: true }).tap();
    await page.getByRole('menu').waitFor();
    await settled(page); // the menu opens with a scale: measure it at rest
    assert.deepEqual(await targetProblems(page, '[role="menu"]'), []);
    await page.getByRole('menuitem', { name: 'Sửa rập' }).tap();
    await statusItem(page, '6 chi tiết');
    const canvas = 'canvas[aria-label="Vùng vẽ rập 2D"]';
    await page.waitForFunction((sel) => Number(document.querySelector(sel)?.dataset.scale) > 0, canvas);
    await settled(page);

    // Delete a piece with the inspector's button (a tap).
    await page.getByRole('button', { name: 'Hiện thuộc tính' }).tap();
    const inspector = page.locator('#app-inspector');
    await inspector.getByRole('treeitem').first().tap();
    await inspector.getByRole('button', { name: 'Xoá chi tiết' }).tap();
    await dialog(page).waitFor();
    await settled(page);
    assert.deepEqual(await targetProblems(page, '[role="alertdialog"]'), []);
    await assertNoEnglish(page, fragments, 'the question');
    await axe(page, 'the question to leave the template, Vietnamese');
    await shot(page, 'advanced-leave-template-vi');
    await dialog(page).getByRole('button', { name: 'Huỷ', exact: true }).tap();
    await dialog(page).waitFor({ state: 'detached' });
    await statusItem(page, '6 chi tiết');
    // The seam allowance of the piece.
    const allowance = inspector.getByRole('spinbutton', { name: /Đường chừa may/ }).first();
    await allowance.fill('25');
    await allowance.press('Enter');
    await answer(page, 'Huỷ');

    // An MVP file (version 13: pieces and seams, no designs): one detached design, and no question.
    await page.getByRole('button', { name: 'Hiện thuộc tính' }).tap(); // closes the sheet
    const folder = await mkdtemp(join(tmpdir(), 'toile-mvp-'));
    try {
      await page.getByRole('button', { name: 'Tệp', exact: true }).tap();
      const [download] = await Promise.all([page.waitForEvent('download'), page.getByRole('menuitem', { name: /^Xuất dự án/ }).tap()]);
      const file = JSON.parse(await readFile(await download.path(), 'utf8'));
      file.version = 13;
      file.project.name = 'Old project';
      delete file.project.designs;
      const old = join(folder, 'old.toile');
      await writeFile(old, JSON.stringify(file));
      await openFile(page, old, { file: 'Tệp', open: /Mở tệp/ });
      await page.waitForFunction(() => document.querySelector('.project-name')?.textContent === 'Old project');
    } finally {
      await rm(folder, { recursive: true, force: true });
    }
    await statusItem(page, '6 chi tiết');
    await page.goBack();
    await page.getByTestId('studio').waitFor();
    const strip = page.getByRole('region', { name: 'Các thiết kế trong dự án này' }).getByRole('listitem');
    assert.equal(await strip.count(), 1);
    assert.equal((await strip.innerText()).trim(), 'Old project');
    assert.equal(await page.locator('.toolbar [role="radio"][aria-checked="true"]', { hasText: /^M$/ }).count(), 0, 'no sizes');
    assert.equal(await page.locator('.toolbar [data-option]').count(), 1, 'the fabric only');
    await editPattern(page, { advanced: 'Nâng cao', edit: 'Sửa rập', pieces: '6 chi tiết', canvas });
    await page.getByRole('button', { name: 'Hiện thuộc tính' }).tap();
    await inspector.getByRole('treeitem').first().tap();
    await inspector.getByRole('button', { name: 'Xoá chi tiết' }).tap();
    await statusItem(page, '5 chi tiết');
    assert.equal(await dialog(page).count(), 0);
    assert.deepEqual(problems, []);
    await context.close();
  });
}
