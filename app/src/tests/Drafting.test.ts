import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it, vi as vitest } from 'vitest';
import { render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { addDesign, setDetail, setOption, shownDesign } from '../design/design.js';
import { NOTES_EN, NOTES_VI } from '../drafting/notes.js';
import DraftingPanelHarness from './DraftingPanelHarness.svelte';
import { formulaContext, formulaText, FUNCTIONS, noteText, stepName, stepValue, unchecked } from '../drafting/formula.js';
import { EngineStore } from '../engine.svelte.js';
import { designDetails, designTemplates, sizeCharts } from '../generated/toile_web.js';
import { setLocale } from '../i18n/i18n.svelte.js';
import { en } from '../i18n/en.js';
import { vi } from '../i18n/vi.js';
import { patternPointerSink } from '../pattern/pattern-view.svelte.js';
import type { PatternView } from '../pattern/pattern-view.svelte.js';
import { openNodeEngine } from './wasm-node.js';

async function openDesign(templateId = 't-shirt') {
  const engine = new EngineStore();
  await engine.load(async () => openNodeEngine());
  engine.dispatch({ type: 'newProject', name: 'T-shirt' });
  const template = designTemplates().find((t) => t.id === templateId)!;
  expect(engine.dispatch(addDesign(template, sizeCharts()[0], 'Cotton jersey'))).toBe(true);
  return engine;
}

const design = (engine: EngineStore) => shownDesign(engine.snapshot!.project!.designs)!;
const drafting = (engine: EngineStore) => engine.core!.drafting!(design(engine).id)!;

async function renderPanel() {
  const engine = await openDesign();
  const patternView = { setHighlight: vitest.fn() };
  const onclose = vitest.fn();
  const view = render(DraftingPanelHarness, { props: { engine, patternView: patternView as unknown as PatternView, onclose } });
  /** The card of a step, and its button. */
  const row = (id: string) => view.container.querySelector<HTMLElement>(`[data-step="${id}"]`)!;
  const press = (id: string) => row(id).querySelector('button')!;
  return { engine, patternView, onclose, view, row, press, user: userEvent.setup() };
}

afterEach(() => setLocale('en', null));

describe('the names of "How it is drafted" (v2 ticket 14)', () => {
  it('every template and detail has a text for each name it uses, in both languages', async () => {
    await openDesign();
    const keys = [...designTemplates().flatMap((t) => t.textKeys), ...designDetails().flatMap((d) => d.textKeys)];
    expect(keys.filter((k) => k.startsWith('designValue.')).length).toBeGreaterThan(20);
    for (const key of keys) {
      expect(en, key).toHaveProperty([key]);
      expect(vi, key).toHaveProperty([key]);
    }
    for (const key of Object.values(FUNCTIONS)) {
      expect(en).toHaveProperty([key]);
      expect(vi).toHaveProperty([key]);
    }
  });

  it('every note of every template and detail has a Vietnamese text (v2 ticket 35)', () => {
    const notes = new Set<string>();
    const walk = (value: unknown) => {
      if (!value || typeof value !== 'object') return;
      for (const [key, inner] of Object.entries(value)) {
        if (key === 'note' && typeof inner === 'string') notes.add(inner);
        else walk(inner);
      }
    };
    const engine = join(dirname(fileURLToPath(import.meta.url)), '../../../crates/engine');
    for (const folder of ['templates', 'details']) {
      for (const file of readdirSync(join(engine, folder))) {
        // The size charts' notes are not on the screen.
        if (file.endsWith('.json') && !file.startsWith('size-chart')) walk(JSON.parse(readFileSync(join(engine, folder, file), 'utf8')));
      }
    }
    expect(notes.size).toBeGreaterThan(300);
    // A note with Vietnamese words has its entry in the English table and reads as it is.
    expect([...notes].filter((note) => !Object.hasOwn(NOTES_VI, note) && !Object.hasOwn(NOTES_EN, note))).toEqual([]);
  });

  it('every step of every template with every detail shows with names, not with code names', async () => {
    let checked = 0;
    for (const template of designTemplates()) {
      const engine = await openDesign(template.id);
      for (const attach of design(engine).attach) {
        for (const detail of attach.offered) {
          engine.dispatch(setDetail(design(engine), attach.kind, detail));
          const { steps } = drafting(engine);
          const context = formulaContext(steps, false);
          // A point is its letters ("BfA"): they are not a code name.
          const points = steps.filter((s) => s.kind === 'point').map((s) => s.name);
          const letters = new RegExp(`\\b(${points.join('|')})\\b`, 'g');
          for (const locale of ['en', 'vi'] as const) {
            setLocale(locale, null);
            for (const step of steps) {
              const shown = [stepName(step, context), stepValue(step), ...step.formulas.map((f) => formulaText(f.text, context))].join(' | ');
              // No catalog key, no camelCase name and no "front.armhole" of the file.
              expect(shown.replace(letters, ''), `${detail} ${step.id}`).not.toMatch(/design[A-Z]\w*\.|measurement\.|[a-z][A-Z]|[a-z]\.[a-zA-Z]/);
              checked += 1;
            }
          }
        }
      }
    }
    expect(checked).toBeGreaterThan(500);
  });

  it('a formula reads as a tailor writes it, with the numbers of the language', async () => {
    const engine = await openDesign();
    const context = formulaContext(drafting(engine).steps, false);
    setLocale('vi', null);
    expect(formulaText('bust / 4 + chestEase', context)).toBe('Vòng ngực / 4 + cử động ngực');
    expect(formulaText('neck / 5 + 0.5 + neckDrop', context)).toBe('Vòng cổ / 5 + 0,5 + phần hạ cổ thêm');
    expect(formulaText('(front.armhole + back.armhole) / 2 - capTrim', context)).toBe(
      '(Vòng nách thân trước + vòng nách thân sau) / 2 − phần giảm đầu tay',
    );
    expect(formulaText('max(-S.x, U.y) * 2', context)).toBe('Lớn nhất(−S ngang; U dọc) × 2');
    setLocale('en', null);
    expect(formulaText('bust / 4 + chestEase', context)).toBe('Bust / 4 + chest ease');
    expect(formulaText('bust / 4', formulaContext(drafting(engine).steps, true))).toBe('Chest / 4');
  });

  it('the notes of every template and detail read in the active language: no Vietnamese or code name in English, no English in Vietnamese', async () => {
    let notes = 0;
    for (const template of designTemplates()) {
      const engine = await openDesign(template.id);
      // As the template makes it (a template may have no attach point), then with each detail.
      const changes = [null, ...design(engine).attach.flatMap((attach) => attach.offered.map((detail) => ({ kind: attach.kind, detail })))];
      for (const change of changes) {
        if (change) engine.dispatch(setDetail(design(engine), change.kind, change.detail));
        for (const { source } of drafting(engine).steps) {
          if (!source?.note) continue;
          setLocale('vi', null);
          expect(noteText(source.note), source.note).not.toMatch(/(?<!\p{L})(the|a|an|at|on|of|and|with|than|is|option)(?!\p{L})|[a-z][A-Z]/u);
          setLocale('en', null);
          expect(noteText(source.note).normalize('NFD'), source.note).not.toMatch(/\p{Mn}|đ|[a-z][A-Z]|\b(Vn|Vc|Vm|Rv)\b/u);
          notes += 1;
        }
      }
    }
    expect(notes).toBeGreaterThan(100);
  });

  it('the negative ease of the leggings is a share: its step and field say %, not cm', async () => {
    const engine = await openDesign('leggings');
    const step = drafting(engine).steps.find((s) => s.id === 'option:negativeEase')!;
    expect(stepValue(step)).toBe('10 %');
    expect(design(engine).options[0]).toMatchObject({ name: 'negativeEase', unit: '%' });
  });

  it('a source that was read only in a search summary is not shown as checked', () => {
    expect(unchecked('2026-12-20: read in a web search summary; the page itself was not opened')).toBe(true);
    expect(unchecked('2026-12-20: read on the page')).toBe(false);
  });
});

describe('the panel "How it is drafted" (v2 ticket 14)', () => {
  it('shows each step with its formula, value and source, and the values follow a change', async () => {
    const { engine, row } = await renderPanel();
    const bust = drafting(engine).steps.find((s) => s.id === 'measurement:bust')!.value as number;
    const chest = row('value:chestWidth');
    expect(chest.textContent).toContain('Bust / 4 + chest ease');
    expect(chest.textContent).toContain(`${bust / 4 + 2} cm`);
    expect(chest.textContent).toContain('Áo tay ráp căn bản không pince');
    expect(chest.textContent).toContain('chest width = bust / 4 + ease');
    expect(chest.textContent).toContain('Not checked: read only in a search summary');
    expect(row('value:backNeckDepth').textContent).toContain('Assumed');
    expect(row('value:chestEase').textContent).toContain('For Fit: Regular');

    engine.dispatch(setOption(design(engine), 'fit', 'loose'));
    await vitest.waitFor(() => expect(row('value:chestWidth').textContent).toContain(`${bust / 4 + 4} cm`));
    engine.dispatch({ type: 'setDesignSize', design: design(engine).id, size: { type: 'chart', chart: 'vn-women', size: 'XL' } });
    const large = drafting(engine).steps.find((s) => s.id === 'measurement:bust')!.value as number;
    expect(large).toBeGreaterThan(bust);
    await vitest.waitFor(() => expect(row('value:chestWidth').textContent).toContain(`${large / 4 + 4} cm`));
  });

  it('a press marks the step on the pattern and says so; a second press takes the mark off', async () => {
    const { engine, patternView, press, user, view } = await renderPanel();
    const before = engine.snapshot!;
    expect(patternView.setHighlight).toHaveBeenLastCalledWith({ points: [], segments: [] });
    const point = drafting(engine).steps.find((s) => s.id === 'point:U')!;
    await user.click(press('point:U'));
    expect(press('point:U').getAttribute('aria-pressed')).toBe('true');
    expect(patternView.setHighlight).toHaveBeenLastCalledWith({ points: point.points, segments: point.segments });
    expect(screen.getByRole('status').textContent).toBe('Point U. Points marked on the pattern: 2. Lines: 4.');
    await user.click(press('point:U'));
    expect(press('point:U').getAttribute('aria-pressed')).toBe('false');
    expect(patternView.setHighlight).toHaveBeenLastCalledWith({ points: [], segments: [] });
    // Read-only: no command and no undo step.
    expect(engine.snapshot).toBe(before);
    view.unmount();
    expect(patternView.setHighlight).toHaveBeenLastCalledWith(null);
  });

  it('the arrow keys, Home and End go from step to step, and Enter selects', async () => {
    const { view, user } = await renderPanel();
    const rows = [...view.container.querySelectorAll<HTMLButtonElement>('[data-step] > button')];
    rows[0].focus();
    await user.keyboard('{ArrowDown}{ArrowDown}{ArrowUp}');
    expect(document.activeElement).toBe(rows[1]);
    await user.keyboard('{Enter}');
    expect(rows[1].getAttribute('aria-pressed')).toBe('true');
    await user.keyboard('{End}');
    expect(document.activeElement).toBe(rows.at(-1));
    await user.keyboard('{ArrowDown}{Home}');
    expect(document.activeElement).toBe(rows[0]);
  });

  it('a detached design has no steps; Close closes', async () => {
    const { engine, user, onclose, view } = await renderPanel();
    await user.click(screen.getByRole('button', { name: 'Close the steps' }));
    expect(onclose).toHaveBeenCalled();
    const piece = engine.snapshot!.project!.pieces[0];
    engine.dispatch({ type: 'movePoints', points: [piece.points[0].id], delta: { x: -5, y: 0 } });
    engine.detach.confirm();
    await vitest.waitFor(() => expect(within(view.container).queryByRole('button', { name: /Point U/ })).toBeNull());
    expect(view.container.textContent).toContain('it has no steps');
  });

  it('a read-only pattern gives no pointer to a tool: it pans only', () => {
    const navigation = { pointerDown: vitest.fn(() => false), pointerMove: vitest.fn(() => false), pointerUp: vitest.fn(), active: false };
    const select = { dragEditsAt: vitest.fn(() => true), pointerDown: vitest.fn() };
    const tools = { selectTool: select, pointerDown: vitest.fn(), pointerMove: vitest.fn(), pointerUp: vitest.fn() };
    const sink = patternPointerSink(navigation as never, tools as never, (run) => run(), () => {}, () => true);
    const at = { pointerType: 'mouse' } as never;
    expect(sink.dragEdits!(at)).toBe(false);
    sink.down(at, 'tools');
    sink.move(at, 'tools');
    sink.up(at, 'tools');
    expect(navigation.pointerDown).toHaveBeenCalled();
    for (const call of [select.dragEditsAt, tools.pointerDown, tools.pointerMove, tools.pointerUp]) expect(call).not.toHaveBeenCalled();
  });
});
