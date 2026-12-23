// The part of the pattern PDF that the page loads when the user exports (v2 ticket 09): the writer,
// the layout and drawing code, and (as a file of its own, fetched here) the font. `pattern-export.ts`
// imports this module with `import()`, so the first load does not have it.
import fontUrl from './fonts/plex-sans-vi.ttf?url';
import { t } from '../i18n/i18n.svelte.js';
import type { Pattern } from '../generated/toile_web.js';
import type { Translate } from './draw.js';
import type { PaperId } from './layout.js';
import { makePatternPdf } from './make.js';

/** The font file (IBM Plex Sans, cut to Latin and Vietnamese). The service worker keeps it, so this works offline. */
async function loadFont(): Promise<Uint8Array> {
  const response = await fetch(fontUrl);
  if (!response.ok) throw new Error(`The font of the PDF did not load: ${response.status} ${response.statusText}`);
  return new Uint8Array(await response.arrayBuffer());
}

/** The PDF of a pattern, with its text in the language in use. */
export async function makePdf(pattern: Pattern, paper: PaperId, name: string): Promise<Uint8Array> {
  const tr: Translate = (key, values) => t(key, values);
  return makePatternPdf({ pattern, paper, name, font: await loadFont(), tr });
}
