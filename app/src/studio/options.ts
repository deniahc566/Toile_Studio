// The subject of the design editor's toolbar (toolbar.ts): the options of what is selected.
//
// Nothing selected: the design's options. A design made from a template (ticket 01) has its size
// and its template's options (fit, lengths, sleeve), then the fabric of all its pieces; each
// change is one command that makes its pieces again (one undo step). A project without such a
// design (the sample bodice, an older file) has the fabric only.
//
// A part of the design selected (v2 ticket 08: tapped on the 3D garment, design/parts.ts): the
// body has the template's options, a part of a detail its style (the other details of its attach
// point) and its detail's options; then the fabric and the trims of the selected pieces. Other
// selected pieces have their fabric and trims only.
import { withoutLinings } from '../pieces.js';
import { detailName, detailOptions, setDetail, setDetailOption, setOption, shownDesign, templateText, maxLining, NEW_LINING, setLining } from '../design/design.js';
import { partName, partOfSelection, partsOf, type Part, type PartKind } from '../design/parts.js';
import { commonFabric, fabricTypeHeading, presetName } from '../fabric/fabric.js';
import type { Command, DesignSnapshot, FabricPreset, OptionValue, PieceSnapshot, ProjectSnapshot, SizeChart } from '../generated/toile_web.js';
import { t } from '../i18n/i18n.svelte.js';
import type { LiveSlider } from './live-slider.js';
import { designTrims, partTrims } from './trim-options.js';
import type { SelectOption, ToolbarOption, ToolbarSubject } from './toolbar.js';

export interface OptionsHost {
  project: ProjectSnapshot;
  /** The selected pieces (the selection of the 3D and 2D views). */
  selected: readonly PieceSnapshot[];
  /** The library's fabrics (fabricPresets()) and the default fabric's key (defaultFabricPreset()). */
  presets: readonly FabricPreset[];
  defaultPreset: string;
  /** The size charts (sizeCharts(), ticket 01): the sizes of a design. */
  sizeCharts?: readonly SizeChart[];
  dispatch: (command: Command) => unknown;
  /** The sliders of number options (v2 ticket 04): live edits with coarse meshes while they move. */
  slider?: LiveSlider;
  /** Selects the pieces of a part of the shown design again (after its style made new ones). */
  selectPart?: (kind: PartKind) => void;
}

/**
 * Options of a template that go in the More menu, with the details' options: the shirt's yoke is a
 * choice of construction, and in the row it made a third line at 1180 px (v2 ticket 07).
 */
const IN_MORE = new Set(['yoke']);

/** The size of a pattern with its own size table (v2 ticket 33). */
function ownSizes({ project, dispatch }: OptionsHost): ToolbarOption[] {
  const grading = project.grading;
  if (!grading || grading.sizes.length < 2) return [];
  return [
    {
      kind: 'select',
      id: 'size',
      label: t('design.size'),
      value: String(grading.shown),
      items: grading.sizes.map((label, i) => ({ value: String(i), label })),
      onchange: (size) => dispatch({ type: 'showSize', size: Number(size) }),
    },
  ];
}

/** The size and the template's options of a design whose pieces follow its recipe (ticket 01). */
export function designOptions(host: OptionsHost, design: DesignSnapshot): ToolbarOption[] {
  const { dispatch } = host;
  const options: ToolbarOption[] = [];
  const size = design.size;
  const chart = size?.type === 'chart' ? host.sizeCharts?.find((c) => c.id === size.chart) : undefined;
  if (size?.type === 'chart' && chart) {
    options.push({
      kind: 'choice',
      id: 'size',
      label: t('design.size'),
      value: size.size,
      items: chart.sizes.map((s) => ({ value: s, label: s })),
      onchange: (next) => {
        if (next !== size.size) dispatch({ type: 'setDesignSize', design: design.id, size: { ...size, size: next } });
      },
    });
  }
  const own = design.options.map((option) => ({ option, id: `option:${option.name}`, set: (value: OptionValue | null) => setOption(design, option.name, value) }));
  // The options of the details come after the template's (v2 ticket 05).
  const detail = detailOptions(design).map(({ attach, option }) => ({
    option,
    more: true,
    id: `detail:${attach}:${option.name}`,
    set: (value: OptionValue | null) => setDetailOption(design, attach, option.name, value),
  }));
  for (const { option, id, set, more } of [...own.map((o) => ({ ...o, more: IN_MORE.has(o.option.name) })), ...detail]) {
    const label = templateText(`designOption.${option.name}`);
    if (option.kind === 'choice') {
      options.push({
        kind: 'choice',
        id,
        more,
        label,
        value: option.value,
        items: option.choices.map((c) => ({ value: c, label: templateText(`designChoice.${option.name}.${c}`) })),
        onchange: (next) => {
          if (next !== option.value) dispatch(set(next));
        },
      });
    } else {
      options.push({
        kind: 'number',
        id,
        more,
        label,
        value: option.value,
        unit: option.unit,
        min: option.min,
        max: option.max,
        step: option.step,
        precision: 1,
        onchange: (next) => {
          if (next !== option.value) dispatch(set(next));
        },
        slide: host.slider && {
          input: (next) => host.slider?.input(next !== option.value ? set(next) : null),
          commit: (next) => host.slider?.commit(next !== option.value ? set(next) : null),
        },
      });
    }
  }
  return [...options, ...liningOptions(host, design)];
}

/** The lining of a design that takes one (v2 ticket 27), in the More menu. */
function liningOptions(host: OptionsHost, design: DesignSnapshot): ToolbarOption[] {
  const { lining } = design;
  if (!lining) {
    // A waistcoat takes no lining yet (v2 ticket 35): it showed through at the overlap of the
    // fronts. The entry says why.
    if (design.template !== 'waistcoat') return [];
    return [{ kind: 'button', id: 'lining', more: true, label: t('undo.addLining'), note: t('design.liningWaistcoat'), disabled: true, onclick: () => {} }];
  }
  const shorter = lining.shorter;
  const set = (next: number | null) => host.dispatch(setLining(design, next));
  if (shorter === undefined || shorter === null) {
    return [{ kind: 'button', id: 'lining', more: true, label: t('undo.addLining'), note: t('design.liningSlow'), onclick: () => set(NEW_LINING) }];
  }
  return [
    {
      kind: 'number',
      id: 'lining:shorter',
      more: true,
      label: t('design.liningShorter'),
      value: shorter / 10,
      unit: 'cm',
      min: 0,
      max: maxLining(),
      step: 0.5,
      precision: 1,
      onchange: (next) => {
        if (next * 10 !== shorter) set(next * 10);
      },
    },
    { kind: 'button', id: 'lining', more: true, label: t('undo.removeLining'), onclick: () => set(null) },
  ];
}

/** The value of a fabric of the project in the fabric list (a library key never has a colon). */
const projectValue = (id: number) => `project:${id}`;

/**
 * The fabric of `pieces`: the project's fabrics, then the library's by fabric type. A choice is one
 * command (one undo step): a fabric of the project goes on the pieces; a library fabric goes on as
 * the project's copy of it if it has one, else as a new copy; the default fabric is no fabric.
 */
export function fabricOption(host: OptionsHost, pieces: readonly PieceSnapshot[]): SelectOption {
  const { project, presets, defaultPreset, dispatch } = host;
  const outer = withoutLinings(pieces);
  const ids = outer.map((piece) => piece.id);
  const common = commonFabric([...outer]);
  const value = common === undefined ? '' : common === null ? defaultPreset : projectValue(common);
  return {
    kind: 'select',
    id: 'fabric',
    label: t('fabric.title'),
    value,
    placeholder: t('toolbar.mixedFabrics'),
    disabled: ids.length === 0,
    items: [
      ...project.fabrics.map((fabric) => ({ value: projectValue(fabric.id), label: fabric.name, group: t('fabric.inProject') })),
      ...presets.map((preset) => ({ value: preset.key, label: presetName(preset.key), group: fabricTypeHeading(preset.family) })),
    ],
    onchange: (next) => {
      if (next === value || ids.length === 0) return;
      if (next.startsWith('project:')) {
        dispatch({ type: 'setPieceFabric', pieces: ids, fabric: Number(next.slice('project:'.length)) });
      } else if (next === defaultPreset) {
        dispatch({ type: 'setPieceFabric', pieces: ids, fabric: null });
      } else {
        const copy = project.fabrics.find((fabric) => fabric.preset === next);
        if (copy) dispatch({ type: 'setPieceFabric', pieces: ids, fabric: copy.id });
        else dispatch({ type: 'addFabric', preset: next, name: presetName(next), pieces: ids });
      }
    },
  };
}

/** The options of a part of a design in the toolbar; a detail's number options after the second go to More. */
export function partOptions(host: OptionsHost, design: DesignSnapshot, part: Part): ToolbarOption[] {
  const all = designOptions(host, design);
  const attach = part.attach;
  if (!attach) return all.filter((option) => option.id.startsWith('option:'));
  const style: SelectOption = {
    kind: 'select',
    id: 'style',
    label: t('part.style'),
    value: attach.detail ?? '',
    items: attach.offered.map((id) => ({ value: id, label: detailName(id) })),
    onchange: (next) => {
      if (next === attach.detail) return;
      host.dispatch(setDetail(design, attach.kind, next));
      host.selectPart?.(attach.kind);
    },
  };
  const own = all.filter((option) => option.id.startsWith(`detail:${attach.kind}:`));
  return [style, ...own.map((option, i) => ({ ...option, more: i >= 2 }))];
}

/** The toolbar's subject: the selected part or pieces, else the design (the whole project). */
export function studioSubject(host: OptionsHost): ToolbarSubject {
  const { selected, project } = host;
  if (selected.length > 0) {
    const shown = shownDesign(project.designs);
    const part = partOfSelection(
      shown,
      selected.map((piece) => piece.id),
    );
    if (shown && part) {
      const whole = selected.length === part.pieces.length;
      return {
        kind: 'part',
        title: whole ? (partsOf(shown).length === 1 ? shown.name : partName(part.kind)) : selected.length === 1 ? selected[0].name : t('toolbar.selectedPieces', { count: selected.length }),
        // And its trims (v2 ticket 17).
        options: [...partOptions(host, shown, part), fabricOption(host, selected), ...partTrims(host, selected)],
      };
    }
    return {
      kind: 'part',
      title: selected.length === 1 ? selected[0].name : t('toolbar.selectedPieces', { count: selected.length }),
      // Its trims (v2 ticket 17).
      options: [fabricOption(host, selected), ...partTrims(host, selected)],
    };
  }
  const design = shownDesign(project.designs);
  const recipe = design?.live ? designOptions(host, design) : ownSizes(host);
  const options = [...recipe, fabricOption(host, project.pieces)];
  // The trims (v2 ticket 17) go before the first measurement, at the end of the first line of the
  // toolbar: at the end of the second they would push More to a third line at 1180 px.
  const at = options.findIndex((option) => (option.kind === 'number' && !option.more) || option.id === 'fabric');
  options.splice(at, 0, ...(design ? designTrims(host, design) : []));
  return { kind: 'design', title: t('toolbar.design'), options };
}
