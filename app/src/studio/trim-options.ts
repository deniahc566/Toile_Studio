// The trims of the toolbar (v2 ticket 17): buttons, zippers and topstitch. With nothing selected,
// the design's "Trims" button lists the trims that its template and details offer, each with an
// on/off switch, and the settings of those that are on. A selected part's lists the trims on it.
// Each change is one command (one undo step); none takes a design off its template.
import { templateText } from '../design/design.js';
import { FABRIC_COLORS, swatchName } from '../fabric/fabric.js';
import type { DesignSnapshot, PieceSnapshot, TrimSnapshot, TrimSpec } from '../generated/toile_web.js';
import { t } from '../i18n/i18n.svelte.js';
import type { OptionsHost } from './options.js';
import type { GroupOption, ToolbarOption, ToolbarSection } from './toolbar.js';

/** The value ranges of the engine's trims (toile_engine: BUTTON_SIZE_RANGE and the others), mm. */
export const TRIM_RANGES = {
  buttonSize: [6, 40],
  buttonCount: [1, 40],
  buttonSpacing: [10, 500],
  zipLength: [30, 1500],
  stitchOffset: [1, 50],
} as const;

/** The spacing that a row of buttons starts with when it changes from a number of buttons. */
const SPACING = 80;

const KIND_NAMES = { buttons: 'trim.kind.buttons', zip: 'trim.kind.zip', topstitch: 'trim.kind.topstitch' } as const;
const kindName = (kind: TrimSpec['kind']) => t(KIND_NAMES[kind]);

/** A number setting of a trim, in `unit` (mm, or cm with `scale` 10). */
function number(
  id: string,
  label: string,
  value: number,
  [min, max]: readonly [number, number],
  unit: string,
  onchange: (value: number) => void,
  { scale = 1, step = 1, precision = 0 } = {},
): ToolbarOption {
  return {
    kind: 'number',
    id,
    label,
    value: value / scale,
    unit,
    min: min / scale,
    max: max / scale,
    step,
    precision,
    onchange: (next) => {
      if (next * scale !== value) onchange(next * scale);
    },
  };
}

/** The settings of one trim of the project. */
function settings(host: OptionsHost, trim: TrimSnapshot): ToolbarOption[] {
  const { dispatch } = host;
  const spec = trim.spec;
  const id = (name: string) => `trim:${trim.id}:${name}`;
  const set = (next: TrimSpec, color = trim.color) => dispatch({ type: 'setTrim', trim: trim.id, spec: next, color });
  const options: ToolbarOption[] = [];
  if (spec.kind === 'buttons') {
    options.push(number(id('size'), t('trim.size'), spec.size, TRIM_RANGES.buttonSize, 'mm', (size) => set({ ...spec, size })));
    const byCount = 'count' in spec.row;
    options.push({
      kind: 'choice',
      id: id('place'),
      label: t('trim.placeBy'),
      value: byCount ? 'count' : 'spacing',
      items: [
        { value: 'count', label: t('trim.byCount') },
        { value: 'spacing', label: t('trim.bySpacing') },
      ],
      onchange: (next) => {
        if ((next === 'count') === byCount) return;
        const row = next === 'count' ? { count: Math.max(1, Math.min(trim.count, TRIM_RANGES.buttonCount[1])) } : { spacing: SPACING };
        set({ ...spec, row });
      },
    });
    options.push(
      'count' in spec.row
        ? number(id('count'), t('trim.count'), spec.row.count, TRIM_RANGES.buttonCount, '', (count) => set({ ...spec, row: { count } }))
        : number(id('spacing'), t('trim.spacing'), spec.row.spacing, TRIM_RANGES.buttonSpacing, 'mm', (spacing) => set({ ...spec, row: { spacing } }), { step: 5 }),
    );
  } else if (spec.kind === 'zip') {
    options.push(number(id('length'), t('trim.length'), spec.length, TRIM_RANGES.zipLength, 'cm', (length) => set({ ...spec, length }), { scale: 10, precision: 1 }));
    options.push({
      kind: 'choice',
      id: id('invisible'),
      label: t('trim.zipType'),
      value: spec.invisible ? 'invisible' : 'visible',
      items: [
        { value: 'visible', label: t('trim.visible') },
        { value: 'invisible', label: t('trim.invisible') },
      ],
      onchange: (next) => {
        if ((next === 'invisible') !== spec.invisible) set({ ...spec, invisible: next === 'invisible' });
      },
    });
  } else {
    options.push(number(id('offset'), t('trim.offset'), spec.offset, TRIM_RANGES.stitchOffset, 'mm', (offset) => set({ ...spec, offset }), { step: 1, precision: 1 }));
    options.push({
      kind: 'choice',
      id: id('rows'),
      label: t('trim.rows'),
      value: String(spec.rows),
      items: [
        { value: '1', label: '1' },
        { value: '2', label: '2' },
      ],
      onchange: (next) => {
        if (Number(next) !== spec.rows) set({ ...spec, rows: Number(next) });
      },
    });
  }
  options.push({
    kind: 'color',
    id: id('color'),
    label: t('trim.color'),
    value: trim.color,
    auto: t('trim.defaultColor'),
    swatches: FABRIC_COLORS.map((swatch) => ({ color: swatch.color, name: swatchName(swatch) })),
    onchange: (color) => {
      if (color !== trim.color) set(spec, color);
    },
  });
  return options;
}

/** The title of a trim's part of the panel: its template's name, or its kind. */
const title = (key: string | null, kind: TrimSpec['kind']) => (key ? templateText(`designTrim.${key}`) : kindName(kind));

const remove = (host: OptionsHost, trim: TrimSnapshot): ToolbarOption => ({
  kind: 'button',
  id: `trim:${trim.id}:remove`,
  label: t('trim.remove'),
  onclick: () => host.dispatch({ type: 'deleteTrims', trims: [trim.id] }),
});

const onPieces = (trims: readonly TrimSnapshot[], pieces: readonly number[]) => trims.filter((trim) => trim.pieces.some((piece) => pieces.includes(piece)));

function group(sections: ToolbarSection[]): GroupOption[] {
  return sections.length === 0 ? [] : [{ kind: 'group', id: 'trims', label: t('trim.menu'), sections }];
}

/** The "Trims" button of the design: what its template offers, and the other trims on it. */
export function designTrims(host: OptionsHost, design: DesignSnapshot): GroupOption[] {
  const mine = onPieces(host.project.trims, design.pieces);
  const offered = (design.live ? design.trims : []).map(({ key, kind, on }): ToolbarSection => {
    const trim = mine.find((t) => t.key === key);
    return {
      id: key,
      title: title(key, kind),
      toggle: { checked: on, onchange: (next) => host.dispatch({ type: 'setDesignTrim', design: design.id, key, on: next }) },
      options: trim ? settings(host, trim) : [],
    };
  });
  const others = mine
    .filter((trim) => !offered.some((section) => section.id === trim.key))
    .map((trim): ToolbarSection => ({ id: `trim:${trim.id}`, title: title(trim.key, trim.spec.kind), options: [...settings(host, trim), remove(host, trim)] }));
  return group([...offered, ...others]);
}

/** The "Trims" button of the selected pieces, if there are trims on them. */
export function partTrims(host: OptionsHost, selected: readonly PieceSnapshot[]): GroupOption[] {
  const trims = onPieces(
    host.project.trims,
    selected.map((piece) => piece.id),
  );
  return group(trims.map((trim) => ({ id: `trim:${trim.id}`, title: title(trim.key, trim.spec.kind), options: [...settings(host, trim), remove(host, trim)] })));
}
