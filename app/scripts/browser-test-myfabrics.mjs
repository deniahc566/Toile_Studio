// Browser checks of ticket 35 (My fabrics across projects), run by browser-test.mjs with its helpers:
// save a project fabric to My fabrics, rename it in the manage dialog (axe), reload, make a new
// project, add the fabric from the Library select (My fabrics above the library's families) and see it on
// the piece with one undo step; the pieces list's Fabric menu; a measured fabric goes there too.
import assert from 'node:assert/strict';

/** 300 × 400 mm, the top edge at y = −200 (pattern y is down). */
const RECT = [[-150, -200], [150, -200], [150, 200], [-150, 200]];

export async function myFabricsChecks(h) {
  const { check, openDrawing, drawPiece, waitForStatus, shot, axe } = h;

  async function choose(page, select, option) {
    // Ticket 62: the library is the Add fabric button's picker, not a second select.
    const trigger = select === 'Add fabric' ? page.getByRole('button', { name: select, exact: true }) : page.getByRole('combobox', { name: select, exact: true });
    await trigger.click();
    await page.getByRole('option', { name: option, exact: true }).click();
    await page.getByRole('listbox').waitFor({ state: 'detached' });
  }

  const settled = (page) => page.waitForFunction(() => document.getAnimations().every((animation) => animation.playState !== 'running'));

  /** The first item of the Edit menu: "Undo …". */
  async function undoLabel(page) {
    await page.getByRole('button', { name: 'Edit' }).click();
    const item = await page.getByRole('menuitem', { name: /^Undo/ }).innerText();
    await page.keyboard.press('Escape');
    await page.getByRole('menu').waitFor({ state: 'detached' });
    await page.waitForFunction(() => getComputedStyle(document.body).pointerEvents !== 'none');
    return item.split('\n')[0].trim();
  }

  async function pieceAndSelect(page) {
    for (let i = 0; i < 2; i++) await page.keyboard.press('-');
    await drawPiece(page, RECT);
    await waitForStatus(page, '1 piece');
    await page.getByRole('treeitem', { name: /^Piece 1/ }).click();
  }

  await check('My fabrics (ticket 35): save a fabric, rename it, reload, add it to a piece of a new project (one undo step), also from the pieces list; a measured fabric goes there too', async () => {
    const { context, page, problems } = await openDrawing({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
    await pieceAndSelect(page);

    // Denim from the library; the project select calls its group "In this project".
    await choose(page, 'Add fabric', 'Denim');
    const fabricSelect = page.getByRole('combobox', { name: 'Fabric', exact: true });
    await fabricSelect.click();
    const listbox = page.getByRole('listbox');
    await listbox.getByText('In this project').waitFor();
    assert.equal(await listbox.getByText('My fabrics').count(), 0, 'the project fabrics are not "My fabrics"');
    await page.keyboard.press('Escape');
    await listbox.waitFor({ state: 'detached' });

    // The Add fabric picker has no My fabrics yet. Save the fabric.
    await page.getByRole('button', { name: 'Add fabric', exact: true }).click();
    assert.equal(await page.getByRole('listbox').getByText('My fabrics').count(), 0);
    await page.keyboard.press('Escape');
    await page.getByRole('listbox').waitFor({ state: 'detached' });
    await page.getByRole('button', { name: 'Save to My fabrics' }).click();
    await page.locator('.tl-toast__text', { hasText: 'Saved "Denim" to My fabrics.' }).waitFor();

    // Manage: rename it. A dialog with axe.
    await page.getByRole('button', { name: 'Manage My fabrics' }).click();
    const manage = page.getByRole('dialog', { name: 'My fabrics' });
    await manage.waitFor();
    await settled(page);
    await axe(page, 'the My fabrics dialog');
    await shot(page, 'my-fabrics-dialog');
    const name = manage.getByRole('textbox', { name: 'Name of Denim' });
    await name.fill('Old jeans');
    await name.press('Enter');
    await manage.getByRole('textbox', { name: 'Name of Old jeans' }).waitFor();
    // The project fabric keeps its name.
    await manage.getByRole('button', { name: 'Close' }).click();
    await manage.waitFor({ state: 'detached' });
    assert.match(await fabricSelect.innerText(), /Denim/);

    // A reload, then a new project: My fabrics are still there.
    await h.waitForSaved(page);
    await page.reload();
    await waitForStatus(page, '1 piece');
    await page.getByRole('button', { name: 'File' }).click();
    await page.getByRole('menuitem', { name: /New project/ }).click();
    await waitForStatus(page, '0 pieces');
    await pieceAndSelect(page);
    assert.match(await page.getByRole('combobox', { name: 'Fabric', exact: true }).innerText(), /Default fabric/);
    await page.getByRole('button', { name: 'Add fabric', exact: true }).click();
    const library = page.getByRole('listbox');
    const text = (await library.innerText()).replace(/\s+/g, ' ');
    // My fabrics above the library's first family (ticket 45).
    assert.ok(text.indexOf('My fabrics') >= 0 && text.indexOf('My fabrics') < text.indexOf('Light wovens'), `My fabrics above the library: ${text}`);
    assert.ok(text.indexOf('Old jeans') > text.indexOf('My fabrics') && text.indexOf('Old jeans') < text.indexOf('Light wovens'), text);
    await shot(page, 'my-fabrics-library');
    await axe(page, 'the Add fabric picker with My fabrics');
    await library.getByRole('option', { name: 'Old jeans', exact: true }).click();
    await library.waitFor({ state: 'detached' });
    assert.match(await page.getByRole('combobox', { name: 'Fabric', exact: true }).innerText(), /Old jeans/);
    assert.equal(await page.getByRole('spinbutton', { name: 'Weight', exact: true }).inputValue(), '340.0');
    assert.deepEqual(await page.getByRole('treeitem').evaluateAll((els) => els.map((el) => el.getAttribute('aria-label'))), ['Piece 1, Old jeans']);
    assert.equal(await undoLabel(page), 'Undo add fabric');
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    assert.deepEqual(await page.getByRole('treeitem').evaluateAll((els) => els.map((el) => el.getAttribute('aria-label'))), ['Piece 1, Cotton poplin']);

    // The pieces list: Fabric > Add from My fabrics.
    await page.getByRole('treeitem', { name: /^Piece 1/ }).click({ button: 'right' });
    await page.getByRole('menuitem', { name: 'Fabric' }).click();
    await page.getByText('Add from My fabrics').waitFor();
    await page.getByRole('menuitem', { name: 'Old jeans' }).click();
    // The menu and its submenu close together (ticket 62: they fade out): wait for both.
    await page.waitForFunction(() => !document.querySelector('[role="menu"]'));
    assert.deepEqual(await page.getByRole('treeitem').evaluateAll((els) => els.map((el) => el.getAttribute('aria-label'))), ['Piece 1, Old jeans']);

    // Measure a fabric: the dialog says that it goes to My fabrics too, and it does.
    await page.getByRole('button', { name: 'Measure a fabric' }).click();
    const dialog = page.getByRole('dialog', { name: 'Measure a fabric' });
    await dialog.waitFor();
    assert.match(await dialog.innerText(), /Toile also saves the fabric to My fabrics\./);
    await dialog.getByRole('textbox', { name: 'Name' }).fill('Linen test');
    await dialog.getByRole('spinbutton', { name: 'Weight of the square' }).fill('1.85');
    await dialog.getByRole('spinbutton', { name: 'Overhang, warp' }).fill('50');
    await dialog.getByRole('spinbutton', { name: 'Overhang, weft' }).fill('44');
    await dialog.getByRole('spinbutton', { name: 'Weight, warp' }).fill('500');
    await dialog.getByRole('spinbutton', { name: 'Weight, weft' }).fill('500');
    await dialog.getByRole('spinbutton', { name: 'Distance, warp' }).fill('102.5');
    await dialog.getByRole('spinbutton', { name: 'Distance, weft' }).fill('104');
    await dialog.getByRole('spinbutton', { name: 'Weight', exact: true }).last().fill('25');
    await dialog.getByRole('spinbutton', { name: 'Distance', exact: true }).fill('102');
    await dialog.getByRole('button', { name: 'Add fabric' }).click();
    await dialog.waitFor({ state: 'detached' });
    await page.getByRole('button', { name: 'Manage My fabrics' }).click();
    const again = page.getByRole('dialog', { name: 'My fabrics' });
    await again.waitFor();
    await again.getByRole('textbox', { name: 'Name of Linen test' }).waitFor();
    assert.match(await again.innerText(), /Measured/);

    // Delete asks first; the project keeps its copy.
    await again.getByRole('button', { name: 'Delete Linen test' }).click();
    await again.getByRole('button', { name: 'Keep' }).click();
    await again.getByRole('textbox', { name: 'Name of Linen test' }).waitFor();
    await again.getByRole('button', { name: 'Delete Linen test' }).click();
    await again.getByRole('button', { name: 'Delete', exact: true }).click();
    await again.getByRole('textbox', { name: 'Name of Linen test' }).waitFor({ state: 'detached' });
    await again.getByRole('button', { name: 'Close' }).click();
    await again.waitFor({ state: 'detached' });
    await page.getByRole('combobox', { name: 'Fabric', exact: true }).click();
    assert.equal(await page.getByRole('listbox').getByRole('option', { name: 'Linen test', exact: true }).count(), 1, 'the project keeps the copy');
    await page.keyboard.press('Escape');
    assert.deepEqual(problems, []);
    await context.close();
  });
}
