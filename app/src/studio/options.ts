// The subject of the design editor's toolbar (toolbar.ts): the options of what is selected.
//
// Until ticket 01 merges, a design is the open project (its pieces), so the design's options are
// the project's: the fabric of all its pieces. A piece tapped in the 3D view is the selected part:
// its fabric. Ticket 01 adds the template's options (size, fit, lengths) from its design store; the
// toolbar stays as it is.
import { commonFabric, fabricTypeHeading, presetName } from '../fabric/fabric.js';
import type { Command, FabricPreset, PieceSnapshot, ProjectSnapshot } from '../generated/toile_web.js';
import { t } from '../i18n/i18n.svelte.js';
import type { SelectOption, ToolbarSubject } from './toolbar.js';

export interface OptionsHost {
  project: ProjectSnapshot;
  /** The selected pieces (the selection of the 3D and 2D views). */
  selected: readonly PieceSnapshot[];
  /** The library's fabrics (fabricPresets()) and the default fabric's key (defaultFabricPreset()). */
  presets: readonly FabricPreset[];
  defaultPreset: string;
  dispatch: (command: Command) => unknown;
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
  const ids = pieces.map((piece) => piece.id);
  const common = commonFabric([...pieces]);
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

/** The toolbar's subject: the selected pieces, else the design (the whole project). */
export function studioSubject(host: OptionsHost): ToolbarSubject {
  const { selected, project } = host;
  if (selected.length > 0) {
    return {
      kind: 'part',
      title: selected.length === 1 ? selected[0].name : t('toolbar.selectedPieces', { count: selected.length }),
      options: [fabricOption(host, selected)],
    };
  }
  return { kind: 'design', title: t('toolbar.design'), options: [fabricOption(host, project.pieces)] };
}
