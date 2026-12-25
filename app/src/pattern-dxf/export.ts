// "Export pattern (DXF)" (v2 ticket 31): the engine drafts the pieces (`engine.patternData`), the
// DXF code makes the file, and the file goes to the share sheet on a touch device, else to a
// download. The dialog that imports this loads only when the user asks for it.
import { giveFile, projectFileName, type ExportResult } from '../export.js';
import type { ProjectSnapshot } from '../generated/toile_web.js';
import { EmptyPattern, type PatternSource } from '../pattern-export.js';
import { makePatternDxf, type DxfFlavor } from './make.js';

export const DXF_TYPE = 'application/dxf';

export interface DxfChoice {
  flavor: DxfFlavor;
  /** All the sizes of the size chart, each piece a block for each size. */
  allSizes: boolean;
}

/** The DXF of the open project: its text. Throws the engine's `Error` (with a `key`) or `EmptyPattern`. */
export function patternDxf(source: PatternSource, project: ProjectSnapshot, choice: DxfChoice, sizes: string[], date?: Date): string {
  const now = source.patternData(null);
  const pattern = choice.allSizes ? source.patternData(sizes) : now;
  if (pattern.pieces.length === 0) throw new EmptyPattern();
  return makePatternDxf({
    pattern,
    flavor: choice.flavor,
    name: project.name,
    sampleSize: now.pieces.flatMap((p) => p.variants).find((v) => v.size)?.size ?? null,
    material: (piece) => {
      const fabric = project.pieces.find((p) => p.name === piece.name)?.fabric;
      return project.fabrics.find((f) => f.id === fabric)?.name ?? null;
    },
    date,
  });
}

/** Makes the DXF and gives it to the user. */
export async function exportPatternDxf(
  source: PatternSource,
  project: ProjectSnapshot,
  choice: DxfChoice,
  sizes: string[],
): Promise<ExportResult> {
  const text = patternDxf(source, project, choice, sizes);
  const file = new File([text], projectFileName(project.name, 'dxf'), { type: DXF_TYPE });
  return giveFile(file);
}
