// "Export pattern (PDF)" (v2 ticket 09): the engine drafts the pieces (`engine.patternData`), the PDF
// code makes the file, and the file goes to the share sheet on a touch device, else to a download.
// The PDF code and its font load only here (`import()`), so the first load of the app does not grow.
import { exportPdfFile, type ExportResult } from './export.js';
import type { Pattern } from './generated/toile_web.js';
import type { PaperId } from './pattern-pdf/layout.js';

export type { PaperId };

/** What the user chose in the dialog. */
export interface PatternChoice {
  paper: PaperId;
  /** All the sizes of the size chart (S, M, L, XL) in one file, each with its own line style. */
  allSizes: boolean;
}

/** The part of the engine that the export reads. */
export interface PatternSource {
  patternData(sizes?: string[] | null): Pattern;
}

/** The sizes that the pattern PDF grades a design to (the chart `vn-women`, see `sizeCharts()`). */
export function gradingSizes(charts: readonly { id: string; sizes: string[] }[], chart = 'vn-women'): string[] {
  return charts.find((c) => c.id === chart)?.sizes ?? charts[0]?.sizes ?? [];
}

/** True if the design on screen is one that the engine can make at the other sizes (a live design; v2 ticket 12: the pattern is of it). */
export function canGrade(designs: readonly { live: boolean; shown: boolean }[] | undefined): boolean {
  return (designs ?? []).some((design) => design.live && design.shown);
}

/**
 * The sizes that "All sizes" makes (PDF and DXF): the pattern's own size table (v2 ticket 33), else
 * the chart for a design that follows its template; empty: only the size on screen.
 */
export function exportSizes(
  project: { grading?: { sizes: string[] }; designs: readonly { live: boolean; shown: boolean }[] } | null,
  charts: readonly { id: string; sizes: string[] }[],
): string[] {
  const own = project?.grading?.sizes ?? [];
  if (own.length > 1) return own;
  return canGrade(project?.designs) ? gradingSizes(charts) : [];
}

/** The "All sizes" choice of the export dialogs: whether it can be made, and the sizes it names. */
export function sizeChoice(
  project: Parameters<typeof exportSizes>[0],
  charts: Parameters<typeof exportSizes>[1],
): { grading: boolean; names: string[] } {
  const own = exportSizes(project, charts);
  return own.length > 1 ? { grading: true, names: own } : { grading: false, names: gradingSizes(charts) };
}

/** The pattern of the open project as a PDF: the bytes. Throws the engine's `Error` (with a `key`) or `EmptyPattern`. */
export async function makePatternPdfBytes(source: PatternSource, choice: PatternChoice, sizes: string[], name: string): Promise<Uint8Array> {
  const pattern = source.patternData(choice.allSizes ? sizes : null);
  if (pattern.pieces.length === 0) throw new EmptyPattern();
  const { makePdf } = await import('./pattern-pdf/load.js');
  return makePdf(pattern, choice.paper, name);
}

export class EmptyPattern extends Error {
  constructor() {
    super('The project has no piece to print.');
  }
}

/** Makes the PDF and gives it to the user. */
export async function exportPattern(source: PatternSource, choice: PatternChoice, sizes: string[], name: string): Promise<ExportResult> {
  const bytes = await makePatternPdfBytes(source, choice, sizes, name);
  return exportPdfFile(bytes, name);
}
