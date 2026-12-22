// The avatar's body (v2 ticket 02): which body the Model tab changes, and the commands that change
// it. The design shown in the editor keeps its body (a size of the chart or a person's
// measurements): a change goes to it (setDesignSize: its pieces are drafted again and the avatar
// follows, one undo step). A project without such a design changes its mannequin (setMannequin).
//
// The engine links the details to the main measurements (changeBody: a main measurement moves the
// details that the user did not set; a detail is set and stays; resetBodyDetail links it again).
import { shownDesign } from './design/design.js';
import {
  changeBody,
  chartBody,
  resetBodyDetail,
  type BodyKind,
  type Command,
  type DesignSnapshot,
  type Mannequin,
  type MeasurementName,
  type ProjectSnapshot,
  type SizeChart,
} from './generated/toile_web.js';

/** The main measurements (the first level of the Model tab), then the details ("More measurements"). */
export const MAIN: readonly MeasurementName[] = ['height', 'bust', 'waist', 'hip'];
export const DETAILS: readonly MeasurementName[] = ['neck', 'shoulder', 'backLength', 'armLength', 'upperArm', 'underBust', 'thigh', 'crotchHeight'];

/** The details of a kind of body: the male body has no under-bust (v2 ticket 16). */
export function detailsOf(kind: BodyKind | undefined): readonly MeasurementName[] {
  return kind === 'male' ? DETAILS.filter((name) => name !== 'underBust') : DETAILS;
}

/** The live design whose body the Model tab changes, or null (the project's mannequin). */
export function bodyDesign(project: ProjectSnapshot): DesignSnapshot | null {
  const design = shownDesign(project.designs);
  return design?.live ? design : null;
}

/** The command that gives the body these measurements: the shown design's, or the project's mannequin. */
export function bodyCommand(project: ProjectSnapshot, measurements: Mannequin): Command {
  const design = bodyDesign(project);
  return design
    ? { type: 'setDesignSize', design: design.id, size: { type: 'body', measurements } }
    : { type: 'setMannequin', mannequin: measurements };
}

/** The command that gives the body a size of a chart. */
export function sizeCommand(project: ProjectSnapshot, chart: string, size: string): Command | null {
  const design = bodyDesign(project);
  if (design) return { type: 'setDesignSize', design: design.id, size: { type: 'chart', chart, size } };
  const body = chartBody(chart, size);
  return body ? { type: 'setMannequin', mannequin: body } : null;
}

/** The command for one changed measurement (linked), or null if nothing changes. */
export function measurementCommand(project: ProjectSnapshot, name: MeasurementName, value: number): Command | null {
  const body = project.mannequin;
  if (body[name] === value && (MAIN.includes(name) || body.set?.includes(name))) return null;
  return bodyCommand(project, changeBody(body, name, value));
}

/** The command that links a detail again, or null if it is not set. */
export function resetCommand(project: ProjectSnapshot, name: MeasurementName): Command | null {
  const body = project.mannequin;
  if (!body.set?.includes(name)) return null;
  return bodyCommand(project, resetBodyDetail(body, name));
}

/** The values of two bodies are the same (the kind and every measurement of the kind). */
export function sameBody(a: Mannequin, b: Mannequin): boolean {
  return (a.kind ?? 'female') === (b.kind ?? 'female') && [...MAIN, ...detailsOf(a.kind)].every((name) => a[name] === b[name]);
}

/**
 * The command that gives the body another kind (v2 ticket 16): the same size of the new kind's
 * chart if the body is a chart size and the chart has it, else the chart's default size. One
 * command: one undo step.
 */
export function kindCommand(project: ProjectSnapshot, kind: BodyKind, charts: readonly SizeChart[]): Command | null {
  const body = project.mannequin;
  if ((body.kind ?? 'female') === kind) return null;
  const current = charts.find((c) => c.kind === (body.kind ?? 'female'));
  const target = charts.find((c) => c.kind === kind);
  if (!target) return null;
  const design = bodyDesign(project);
  const size = design?.size?.type === 'chart' && current && design.size.chart === current.id ? design.size.size : current ? sizeOfBody(body, current.id, current.sizes) : null;
  return sizeCommand(project, target.id, size && target.sizes.includes(size) ? size : target.default);
}

/** The size of `chart` whose body this is, or null. */
export function sizeOfBody(body: Mannequin, chart: string, sizes: readonly string[]): string | null {
  return sizes.find((size) => {
    const sized = chartBody(chart, size);
    return sized !== null && sameBody(sized, body);
  }) ?? null;
}
