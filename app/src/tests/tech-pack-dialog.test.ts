// The dialog of Export tech pack (v2 ticket 13) on the real engine: the flats of a design on its
// template; for a design that left it, the engine's message and no PDF.
import { render, screen } from '@testing-library/svelte';
import { flushSync } from 'svelte';
import { describe, expect, it } from 'vitest';
import { addDesign } from '../design/design.js';
import { EngineStore } from '../engine.svelte.js';
import { designTemplates, sizeCharts } from '../generated/toile_web.js';
import TechPackDialog from '../studio/TechPackDialog.svelte';
import { openNodeEngine } from './wasm-node.js';

async function setup() {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'Test' });
  engine.dispatch(addDesign(designTemplates().find((x) => x.id === 't-shirt')!, sizeCharts()[0], 'Cotton'));
  return engine;
}

const make = () => screen.getByRole('button', { name: 'Make PDF' }) as HTMLButtonElement;

describe('Export tech pack', () => {
  it('shows the front and the back of the design on screen', async () => {
    const engine = await setup();
    render(TechPackDialog, { props: { open: true, engine } });
    flushSync();
    expect(screen.getByRole('img', { name: 'Flats of T-shirt, front and back' }).querySelectorAll('figure')).toHaveLength(2);
    expect(make().disabled).toBe(false);
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('says why a design that left its template has none', async () => {
    const engine = await setup();
    const point = engine.snapshot!.project!.pieces[0].points[0].id;
    engine.core!.dispatchOffTemplate!({ type: 'movePoints', points: [point], delta: { x: 5, y: 0 } });
    render(TechPackDialog, { props: { open: true, engine } });
    flushSync();
    expect(screen.getByRole('alert').textContent).toContain('is not on its template, because its pattern was changed by hand');
    expect(screen.queryByRole('img')).toBeNull();
    expect(make().disabled).toBe(true);
  });
});
