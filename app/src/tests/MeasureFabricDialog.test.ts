import { afterEach, describe, expect, it } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { flushSync } from 'svelte';
import { toasts } from '@toile/ui';
import Dialog from './MeasureFabricDialogHarness.svelte';
import FabricPanel from './FabricPanelHarness.svelte';
import { Editor } from '../editor.svelte.js';
import { EngineStore } from '../engine.svelte.js';
import { changedSinceMeasured, formatDate, gfPerCm, isoDate, newMeasurements, percent } from '../fabric/measure.js';
import { fabricTypes, measureFabric, type FabricMeasurements } from '../generated/toile_web.js';
import { openNodeEngine } from './wasm-node.js';

/** The worked example of ticket 26 (toile_engine::measure and crates/sim/tests/lab.rs): a linen. */
const LINEN: FabricMeasurements = {
  date: '2026-12-16',
  fabricType: 'medium-woven',
  square: 1.85,
  overhangWarp: 50,
  overhangWeft: 44,
  stretchWarp: { mass: 500, length: 102.5 },
  stretchWeft: { mass: 500, length: 104 },
  bias: { mass: 25, length: 102 },
};

const square = [
  { x: 0, y: 0 },
  { x: 100, y: 0 },
  { x: 100, y: 100 },
  { x: 0, y: 100 },
];

async function engineWithPiece() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Untitled' });
  engine.dispatch({ type: 'addPiece', name: 'Piece', points: square });
  return engine;
}

const project = (engine: EngineStore) => engine.snapshot!.project!;

/** Types a value into a field of the dialog and applies it (Enter). */
async function type(user: ReturnType<typeof userEvent.setup>, field: HTMLElement, value: string) {
  await user.clear(field);
  await user.type(field, `${value}{Enter}`);
}

afterEach(() => toasts.clear());

describe('measure helpers (ticket 26)', () => {
  it('makes a new form, dates and percents', () => {
    expect(isoDate(new Date(2026, 0, 5))).toBe('2026-01-05');
    expect(formatDate('2026-12-16')).toMatch(/2026/);
    expect(formatDate('not a date')).toBe('not a date');
    expect(newMeasurements('2026-12-16')).toEqual({
      date: '2026-12-16',
      fabricType: 'medium-woven',
      square: 0,
      overhangWarp: 0,
      overhangWeft: 0,
      stretchWarp: { mass: 500, length: 0 },
      stretchWeft: { mass: 500, length: 0 },
      bias: { mass: 25, length: 0 },
    });
    expect(percent(0.025)).toBe('2.50');
    expect(percent(null)).toBe('—');
    expect(gfPerCm(98.0665)).toBeCloseTo(100, 9);
  });

  it('gets the values of the worked example from the engine', async () => {
    await engineWithPiece(); // loads the wasm module
    const values = measureFabric(LINEN);
    expect(values.problems).toEqual([]);
    expect(values.density).toBeCloseTo(185, 9);
    expect(values.bendingLengthWarp).toBe(25);
    expect(values.bendWarp).toBeCloseTo(28.347, 3);
    expect(values.bendWeft).toBeCloseTo(19.318, 3);
    expect(values.stretchWarp).toBeCloseTo(3779.7, 1);
    expect(values.stretchWeft).toBeCloseTo(2311.1, 1);
    expect(values.shear).toBeCloseTo(61.29, 2);
    // Missing values are problems too, marked as missing.
    const empty = measureFabric(newMeasurements('2026-12-16'));
    expect(empty.density).toBeNull();
    expect(empty.problems.map((p) => [p.field, p.missing])).toEqual([
      ['square', true],
      ['overhangWarp', true],
      ['overhangWeft', true],
      ['stretchWarpLength', true],
      ['stretchWeftLength', true],
      ['biasLength', true],
    ]);
    expect(fabricTypes().map((t) => t.key)).toEqual(['light-woven', 'medium-woven', 'knit', 'suiting', 'heavy-woven', 'leather']);
    // A fabric whose values the user changed after the measurement.
    const properties = { density: 185, bendWarp: values.bendWarp!, bendWeft: values.bendWeft!, stretchWarp: values.stretchWarp!, stretchWeft: values.stretchWeft!, shear: values.shear!, thickness: 0.25, friction: 0.3 };
    expect(changedSinceMeasured(properties, values)).toBe(false);
    expect(changedSinceMeasured({ ...properties, density: 190 }, values)).toBe(true);
  });
});

describe('MeasureFabricDialog (ticket 26)', () => {
  it('shows the guide, computes the values as the user types, and adds a fabric with the measurements', async () => {
    const engine = await engineWithPiece();
    const user = userEvent.setup();
    const { component } = render(Dialog, { props: { engine, pieces: [1] } });
    const dialog = await screen.findByRole('dialog', { name: 'Measure a fabric' });
    // A guide with a picture for each test, and the printable 41.5° guide.
    for (const heading of ['1. Weight', '2. Bending', '3. Stretch', '4. Bias']) {
      expect(within(dialog).getByRole('heading', { name: heading })).toBeTruthy();
    }
    expect(within(dialog).getAllByRole('img')).toHaveLength(4);
    expect(within(dialog).getByText(/Print the 41.5° guide at 100 %/)).toBeTruthy();
    expect(within(dialog).getByRole('button', { name: 'Print the guide' })).toBeTruthy();
    expect(document.querySelector('body > [data-testid="bending-guide"]')).toBeTruthy();
    // Typical values of the default type (medium woven: the cotton poplin preset).
    expect((within(dialog).getByRole('spinbutton', { name: 'Thickness' }) as HTMLInputElement).value).toBe('0.25');
    expect((within(dialog).getByRole('spinbutton', { name: 'Friction' }) as HTMLInputElement).value).toBe('0.30');
    expect(within(dialog).getByText(/with the date: .*2026/)).toBeTruthy();

    await type(user, within(dialog).getByRole('spinbutton', { name: 'Weight of the square' }), '1.85');
    expect(within(dialog).getByText('185.0 g/m²')).toBeTruthy();
    await type(user, within(dialog).getByRole('spinbutton', { name: 'Overhang, warp' }), '50');
    await type(user, within(dialog).getByRole('spinbutton', { name: 'Overhang, weft' }), '4.4cm');
    expect(within(dialog).getByText('25.0 mm')).toBeTruthy();
    expect(within(dialog).getByText('22.0 mm')).toBeTruthy();
    expect(within(dialog).getByText('28.35 µN·m')).toBeTruthy();
    expect(within(dialog).getByText('19.32 µN·m')).toBeTruthy();
    expect((within(dialog).getByRole('spinbutton', { name: 'Weight, warp' }) as HTMLInputElement).value).toBe('500.0');
    await type(user, within(dialog).getByRole('spinbutton', { name: 'Distance, warp' }), '102.5');
    await type(user, within(dialog).getByRole('spinbutton', { name: 'Distance, weft' }), '104');
    expect(within(dialog).getByText('2.50 %')).toBeTruthy();
    expect(within(dialog).getByText('4.00 %')).toBeTruthy();
    expect(within(dialog).getByText('100 gf/cm')).toBeTruthy();
    expect(within(dialog).getByText('3780 N/m')).toBeTruthy();
    expect(within(dialog).getByText('2311 N/m')).toBeTruthy();
    expect((within(dialog).getByRole('spinbutton', { name: 'Weight' }) as HTMLInputElement).value).toBe('25.0');
    await type(user, within(dialog).getByRole('spinbutton', { name: 'Distance' }), '102');
    expect(within(dialog).getByText('2.00 %')).toBeTruthy();
    expect(within(dialog).getByText('5 gf/cm')).toBeTruthy();
    expect(within(dialog).getByText('61.3 N/m')).toBeTruthy();

    const name = within(dialog).getByRole('textbox', { name: 'Name' });
    await user.clear(name);
    await user.type(name, 'Linen');
    await type(user, within(dialog).getByRole('spinbutton', { name: 'Thickness' }), '0.3');
    await user.click(within(dialog).getByRole('button', { name: 'Add fabric' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(component).toBeTruthy();

    const fabric = project(engine).fabrics[0];
    expect(fabric).toMatchObject({ name: 'Linen', preset: null, pieces: [1], measurements: LINEN });
    expect(fabric.properties.density).toBeCloseTo(185, 9);
    expect(fabric.properties.thickness).toBe(0.3);
    expect(fabric.properties.friction).toBe(0.3);
    expect(project(engine).pieces[0].fabric).toBe(fabric.id);
    expect(engine.snapshot?.undo).toBe('undo.addMeasuredFabric');
    expect(document.querySelector('[data-testid="bending-guide"]')).toBeNull();
  });

  it('shows the engine messages at the fields, and the missing ones after Add fabric', async () => {
    const engine = await engineWithPiece();
    const user = userEvent.setup();
    render(Dialog, { props: { engine, pieces: [1] } });
    const dialog = await screen.findByRole('dialog', { name: 'Measure a fabric' });
    // Nothing typed yet: no message.
    expect(dialog.querySelectorAll('.tl-help--danger')).toHaveLength(0);

    // The marks did not move apart: the strip did not stretch.
    const distance = within(dialog).getByRole('spinbutton', { name: 'Distance, weft' });
    await type(user, distance, '99');
    const message = 'The distance on the weft strip must be more than 100 mm. Make sure the marks are 100 mm apart without the weight.';
    expect(within(dialog).getByText(message)).toBeTruthy();
    expect(distance.getAttribute('aria-invalid')).toBe('true');
    expect(document.getElementById(distance.getAttribute('aria-describedby')!)?.textContent).toContain(message);

    // A square of 25 g is 2500 g/m²: out of the engine's range of the weight.
    await type(user, within(dialog).getByRole('spinbutton', { name: 'Weight of the square' }), '25');
    expect(
      within(dialog).getByText('The weight is 2500 g/m². Toile accepts values from 10 to 2000 g/m². Measure the weight of the square again.'),
    ).toBeTruthy();

    // Add fabric: the missing measurements show too; the first problem gets the focus; no fabric.
    await user.click(within(dialog).getByRole('button', { name: 'Add fabric' }));
    expect(within(dialog).getByText('Type the warp overhang.')).toBeTruthy();
    expect(within(dialog).getByText('Type the distance on the bias strip.')).toBeTruthy();
    expect(document.activeElement).toBe(within(dialog).getByRole('spinbutton', { name: 'Weight of the square' }));
    expect(project(engine).fabrics).toEqual([]);
    expect(screen.getByRole('dialog', { name: 'Measure a fabric' })).toBeTruthy();

    // An empty name.
    const name = within(dialog).getByRole('textbox', { name: 'Name' });
    await user.clear(name);
    await user.click(within(dialog).getByRole('button', { name: 'Add fabric' }));
    expect(within(dialog).getByText('The name is empty. Type a name.')).toBeTruthy();
    expect(project(engine).fabrics).toEqual([]);
  });

  it('opens from the Fabric section, which then shows the measurements and the date', async () => {
    const engine = await engineWithPiece();
    const editor = new Editor(() => engine);
    const user = userEvent.setup();
    render(FabricPanel, { props: { editor, engine } });
    editor.select([1]);
    flushSync();
    await user.click(screen.getByRole('button', { name: 'Measure a fabric' }));
    const dialog = await screen.findByRole('dialog', { name: 'Measure a fabric' });
    await user.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

    // (The values come from the engine; the dialog's fields are checked above.)
    engine.dispatch({ type: 'addMeasuredFabric', name: 'Linen', measurements: LINEN, thickness: 0.25, friction: 0.3, pieces: [1] });
    flushSync();
    const details = screen.getByTestId('measurements');
    expect(details.textContent).toContain(`Measured on ${formatDate('2026-12-16')}. Fabric type: Medium woven: shirting, poplin.`);
    expect(details.textContent).toContain('1.85 g');
    expect(details.textContent).toContain('50 mm (warp), 44 mm (weft)');
    expect(details.textContent).toContain('102.5 mm with 500 g');
    expect(details.textContent).toContain('102 mm with 25 g');
    expect(details.textContent).not.toContain('You changed the values');
    expect((screen.getByRole('spinbutton', { name: 'Weight' }) as HTMLInputElement).value).toBe('185.0');
    expect(screen.getByTestId('bending-length').textContent).toMatch(/25\.0 mm \(warp\), 22\.0 mm \(weft\)/);

    // An edit of the values keeps the measurements, and says so.
    await type(user, screen.getByRole('spinbutton', { name: 'Weight' }), '190');
    expect(project(engine).fabrics[0].measurements).toEqual(LINEN);
    expect(screen.getByTestId('measurements').textContent).toContain('You changed the values after the measurement.');
  });
});
