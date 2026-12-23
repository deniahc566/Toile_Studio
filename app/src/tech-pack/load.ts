// The part of the tech pack that the page loads when the user exports (v2 ticket 13): the texts'
// layout, the PDF writer, and (as a file of its own, fetched here) the font that the pattern PDF
// has too. `TechPackDialog.svelte` is the only importer, and `ExportMenu.svelte` loads it.
import fontUrl from '../pattern-pdf/fonts/plex-sans-vi.ttf?url';
import { defaultFabricPreset, fabricPresets, type TechPack } from '../generated/toile_web.js';
import { presetName } from '../fabric/fabric.js';
import { engineText, locale, num, t } from '../i18n/i18n.svelte.js';
import { techPackDoc } from './doc.js';
import { techPackPdf, type PaperSize } from './pdf.js';

async function loadFont(): Promise<Uint8Array> {
  const response = await fetch(fontUrl);
  if (!response.ok) throw new Error(`The font of the PDF did not load: ${response.status} ${response.statusText}`);
  return new Uint8Array(await response.arrayBuffer());
}

/** The PDF of a tech pack, with its text in the language in use. */
export async function makeTechPackPdf(pack: TechPack, paper: PaperSize, date = new Date()): Promise<Uint8Array> {
  const key = defaultFabricPreset();
  const doc = techPackDoc({
    pack,
    texts: { t, key: (name) => engineText({ key: name }), number: num },
    date: new Intl.DateTimeFormat(locale(), { dateStyle: 'long' }).format(date),
    defaultFabric: { name: presetName(key), color: fabricPresets().find((p) => p.key === key)?.color ?? '#808080' },
  });
  return techPackPdf(doc, paper, await loadFont(), date);
}
