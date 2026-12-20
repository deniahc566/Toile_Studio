// Garment templates and designs (v2 ticket 01): the commands of File › New from template and of
// the Design panel. The engine drafts the pieces (toile_engine::template); a design keeps its
// recipe, and a change of the size or an option makes its pieces again (one undo step).
import type { Command, DesignNames, DesignSize, DesignSnapshot, DesignTemplate, OptionValue, SizeChart } from '../generated/toile_web.js';
import { engineText } from '../i18n/i18n.svelte.js';

/** The size chart of the templates (the Vietnamese women's sizes S–XL). */
export const SIZE_CHART = 'vn-women';

/** The text of a catalog key that the engine gives (a template's name, option, choice or piece). */
export function templateText(key: string): string {
  return engineText({ key });
}

/** The name of a template in the language of the user ("T-shirt"). */
export function templateName(id: string): string {
  return templateText(`template.${id}`);
}

/** The names of a new design's parts in the language of the user. */
export function designNames(template: DesignTemplate, fabricName: string): DesignNames {
  return {
    design: templateName(template.id),
    fabric: fabricName,
    pieces: Object.fromEntries(template.pieces.map((key) => [key, templateText(`designPiece.${key}`)])),
  };
}

/** The command that adds a design of `template` in the chart's default size. */
export function addDesign(template: DesignTemplate, chart: SizeChart, fabricName: string): Command {
  return {
    type: 'addDesign',
    template: template.id,
    size: { type: 'chart', chart: chart.id, size: chart.default },
    names: designNames(template, fabricName),
  };
}

/** The design that the Design panel shows: the last one whose pieces follow its recipe, else the last one made from a template (detached). */
export function shownDesign(designs: readonly DesignSnapshot[]): DesignSnapshot | null {
  const fromTemplate = designs.filter((d) => d.template !== null);
  const live = fromTemplate.filter((d) => d.live);
  return live.at(-1) ?? fromTemplate.at(-1) ?? null;
}

/** The chart size of a design, or null (a design for a person's measurements). */
export function chartSize(size: DesignSize | null): string | null {
  return size?.type === 'chart' ? size.size : null;
}

/** The command that sets an option of a design. */
export function setOption(design: DesignSnapshot, option: string, value: OptionValue | null): Command {
  return { type: 'setDesignOption', design: design.id, option, value };
}
