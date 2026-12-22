// The garment templates of the engine (v2 tickets 01 and 06): their texts are in both catalogs, and
// each can start a design that the toolbar's commands change.
import { describe, expect, it } from 'vitest';

import { addDesign, setOption, shownDesign } from '../design/design.js';
import { EngineStore } from '../engine.svelte.js';
import { designTemplates, sizeCharts } from '../generated/toile_web.js';
import { en } from '../i18n/en.js';
import { vi } from '../i18n/vi.js';
import { TEMPLATE_CARDS } from '../home/templates.js';
import { openNodeEngine } from './wasm-node.js';

describe('the garment templates', () => {
  it('have their texts in both languages, and a card each', async () => {
    await new EngineStore().load(async () => openNodeEngine());
    for (const template of designTemplates()) {
      for (const key of template.textKeys) {
        expect(en, key).toHaveProperty([key]);
        expect(vi, key).toHaveProperty([key]);
      }
      expect(TEMPLATE_CARDS.map((card) => card.id)).toContain(template.id === 't-shirt' ? 'tshirt' : template.id);
    }
  });

  it('the skirt with an elastic waist has its pieces in the language of the user', async () => {
    const engine = new EngineStore();
    await engine.load(async () => openNodeEngine());
    const template = designTemplates().find((t) => t.id === 'a-line-skirt')!;
    engine.dispatch({ type: 'newProject', name: 'Skirt' });
    expect(engine.dispatch(addDesign(template, sizeCharts()[0], 'Cotton khaki'))).toBe(true);
    const project = () => engine.snapshot!.project!;
    expect(project().pieces.map((p) => p.name)).toContain('Front waistband');
    expect(engine.dispatch(setOption(shownDesign(project().designs)!, 'waistFinish', 'elastic'))).toBe(true);
    expect(project().pieces.map((p) => p.name)).toEqual(['Skirt front', 'Skirt back', 'Front elastic waistband', 'Back elastic waistband']);
  });
});
