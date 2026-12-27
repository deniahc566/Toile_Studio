// Garment templates and designs (v2 ticket 01): the commands of File › New from template and of
// the Design panel. The engine drafts the pieces (toile_engine::template); a design keeps its
// recipe, and a change of the size or an option makes its pieces again (one undo step).
import { designDetails, designTemplates, maxLiningShorter, sizeCharts, type Command, type DesignDetail, type DesignNames, type DesignOption, type DesignSize, type DesignSnapshot, type DesignTemplate, type OptionValue, type ProjectSnapshot, type SizeChart } from '../generated/toile_web.js';
import type { GarmentKind } from '../home/templates.js';
import { engineText, t } from '../i18n/i18n.svelte.js';

/** The size chart of the templates (the Vietnamese women's sizes S–XL). */
export const SIZE_CHART = 'vn-women';

/** The text of a catalog key that the engine gives (a template's name, option, choice or piece). */
export function templateText(key: string): string {
  return engineText({ key });
}

/** The flat drawing of a design in the strip: its template's; a design without one (an older file) is a bodice. */
export function designPicture(template: string | null): GarmentKind {
  if (template === 't-shirt') return 'tshirt';
  if (template === 'a-line-skirt') return 'skirt';
  if (template === 'leggings') return 'leggings';
  if (template === 'shirt') return 'shirt';
  if (template === 'waistcoat') return 'waistcoat';
  if (template === 'jacket') return 'jacket';
  return template === 'shift-dress' ? 'dress' : 'bodice';
}

/** The name of a template in the language of the user ("T-shirt"). */
export function templateName(id: string): string {
  return templateText(`template.${id}`);
}

/** The names of the pieces that the details add, by template key, in the language of the user (a detail can come on a design at any time: the engine names the new pieces from these). */
export function detailPieceNames(): Record<string, string> {
  return Object.fromEntries(designDetails().flatMap((d) => d.pieces.map((key) => [key, templateText(`designPiece.${key}`)])));
}

/** The names of a new design's parts in the language of the user. */
export function designNames(template: DesignTemplate, fabricName: string): DesignNames {
  return {
    design: templateName(template.id),
    fabric: fabricName,
    pieces: { liningFabric: t('design.liningFabric'), ...detailPieceNames(), ...Object.fromEntries(template.pieces.map((key) => [key, templateText(`designPiece.${key}`)])) },
  };
}

/** The name of a detail in the language of the user ("V neck"). */
export function detailName(id: string): string {
  return templateText(`detail.${id}`);
}

/** The name of a kind of attach point in the language of the user ("Necklines", "Sleeves"). */
export function attachName(kind: string): string {
  return engineText({ key: `details.${kind}` });
}

/** The built-in details of one kind of attach point, in the order of the Details list. */
export function detailsOf(kind: string): DesignDetail[] {
  return designDetails().filter((d) => d.attach === kind);
}

/** The command that puts a detail on an attach point of a design (`null`: takes it off). One undo step. */
export function setDetail(design: DesignSnapshot, attach: string, detail: string | null): Command {
  return { type: 'setDesignDetail', design: design.id, attach, detail, names: detailPieceNames() };
}

/** The command that sets an option of the detail on an attach point (`null`: its default). One undo step. */
export function setDetailOption(design: DesignSnapshot, attach: string, option: string, value: OptionValue | null): Command {
  return { type: 'setDetailOption', design: design.id, attach, option, value };
}

/** The options of the details on a design, each with its attach point (the detail's options come after the template's). */
export function detailOptions(design: DesignSnapshot): { attach: string; option: DesignOption }[] {
  return design.attach.flatMap((a) => a.options.map((option) => ({ attach: a.kind, option })));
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

/** The design on screen (v2 ticket 12: the engine says which) if it was made from a template, for the panels and the toolbar of a template; else null. */
export function shownDesign(designs: readonly DesignSnapshot[]): DesignSnapshot | null {
  return designs.find((d) => d.shown && d.template !== null) ?? null;
}

/** The chart size of a design, or null (a design for a person's measurements). */
export function chartSize(size: DesignSize | null): string | null {
  return size?.type === 'chart' ? size.size : null;
}

/** The names of the pieces that a design's template can bring, in the language of the user. */
function templateNames(template: string | null): Record<string, string> {
  const pieces = designTemplates().find((entry) => entry.id === template)?.pieces ?? [];
  return { liningFabric: t('design.liningFabric'), ...liningNames(template ?? ''), ...Object.fromEntries(pieces.map((key) => [key, templateText(`designPiece.${key}`)])) };
}

/** The command that sets an option of a design. It gives the names of the template's pieces too: a choice can bring other pieces (ticket 06: an elastic waist). */
export function setOption(design: DesignSnapshot, option: string, value: OptionValue | null): Command {
  return { type: 'setDesignOption', design: design.id, option, value, names: templateNames(design.template) };
}

/** The command that drafts a design for another size. A man's size can bring other pieces, so it gives their names too (v2 ticket 35). */
export function setSize(design: DesignSnapshot, size: DesignSize): Command {
  return { type: 'setDesignSize', design: design.id, size, names: templateNames(design.template) };
}

/** The names of the linings (v2 ticket 27) of a template's pieces, by key, in the language of the user. */
export function liningNames(template: string): Record<string, string> {
  const pieces = designTemplates().find((t) => t.id === template)?.pieces ?? [];
  return Object.fromEntries(pieces.map((key) => [`${key}Lining`, t('design.liningName', { piece: templateText(`designPiece.${key}`) })]));
}

/** The hem of a new lining is this much above the garment's, mm (toile_engine::DEFAULT_SHORTER). */
export const NEW_LINING = 30;
/** The most that a lining is shorter, cm. */
export const maxLining = () => maxLiningShorter() / 10;

/** The command that adds a lining `shorter` mm above the hem, changes it, or (null) takes it away. One undo step. */
export function setLining(design: DesignSnapshot, shorter: number | null): Command {
  return { type: 'setDesignLining', design: design.id, shorter, names: liningNames(design.template ?? ''), fabricName: t('design.liningFabric') };
}

/** What starts a project with a design (ProjectSession.newFromTemplate). */
export interface DesignProjects {
  newFromTemplate(name: string, design: Command): boolean;
}

/**
 * Starts a new project with a design of the built-in template `id` ("t-shirt") in the default size,
 * named in the language of the user (File › New from template, the home screen's card). Needs the
 * engine module. False if there is no such template.
 */
export function newTemplateProject(projects: DesignProjects, id: string): boolean {
  const template = designTemplates().find((t) => t.id === id);
  const chart = sizeCharts().find((c) => c.id === SIZE_CHART);
  if (!template || !chart) return false;
  const name = templateName(id);
  const fabric = template.fabric ? templateText(`preset.${template.fabric}.name`) : name;
  return projects.newFromTemplate(name, addDesign(template, chart, fabric));
}

/**
 * True if a piece of `pieces` is one of leggings in swim knit: they slide down in small sizes and a
 * seam stays open in large ones (v2 ticket 37, tried), so the choice of fabric says so.
 */
export function softForLeggings(pieces: { id: number; fabric: number | null }[], project: ProjectSnapshot): boolean {
  const leggings = project.designs.filter((d) => d.template === 'leggings').flatMap((d) => d.pieces);
  return pieces.some((piece) => leggings.includes(piece.id) && project.fabrics.find((f) => f.id === piece.fabric)?.preset === 'swim-knit');
}

/** The fabrics in which box pleats do not hold: the waistband folds down (v2 ticket 24, tried). */
const SOFT_FOR_PLEATS = ['silk-satin', 'cotton-jersey'];

/**
 * True if the list of `group` has the box pleats and a piece of `design` is in a fabric too soft
 * for them: the list then says so.
 */
export function softForPleats(group: { offered: string[] }, design: DesignSnapshot, project: ProjectSnapshot): boolean {
  if (!group.offered.includes('pleats-box-skirt')) return false;
  return project.pieces.some((piece) => design.pieces.includes(piece.id) && SOFT_FOR_PLEATS.includes(project.fabrics.find((fabric) => fabric.id === piece.fabric)?.preset ?? ''));
}
