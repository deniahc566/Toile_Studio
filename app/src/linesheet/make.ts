// The line sheet (v2 ticket 12): the designs without a drape at rest are draped one after the other, then
// each design in each colorway gets its picture, and the pages become a PDF or PNG images. This
// code, the font and the PDF writer load when the user asks for a line sheet.
import fontUrl from '../pattern-pdf/fonts/plex-sans-vi.ttf?url';
import { paint } from '../mockup/render.js';
import { drapeDesigns, drapedDesigns, drapeFramings, drapePicture, keepShownDrape, settledDesigns, type CollectionHost } from '../collection/drapes.js';
import { mockupFileName } from '../mockup/plan.js';
import type { Sheet } from './layout.js';
import { sheetPdf, type Jpeg } from './pdf.js';
import { sheetPng, toBlob } from './png.js';
import type { SheetEntry } from './plan.js';

/** The side of a picture, px (about 260 dpi on the page). */
const SIZE = 600;

export type SheetFormat = 'pdf' | 'png';

export interface LineSheetJob {
  host: CollectionHost;
  format: SheetFormat;
  /** The collection (the files' name and the title). */
  title: string;
  subtitle: string;
  /** "line sheet", for the file names. */
  fileLabel: string;
  noPicture: string;
  page: (page: number, pages: number) => string;
  /** The cells, asked for after the drapes (their looks are those of the project then). */
  entries: () => SheetEntry[];
}

export type LineSheetProgress = { phase: 'drape' | 'picture'; done: number; total: number; name: string };

async function loadFont(): Promise<Uint8Array> {
  const response = await fetch(fontUrl);
  if (!response.ok) throw new Error(`The font of the line sheet did not load: ${response.status} ${response.statusText}`);
  return new Uint8Array(await response.arrayBuffer());
}

export async function makeLineSheet(job: LineSheetJob, signal: AbortSignal, onprogress: (progress: LineSheetProgress) => void): Promise<File[]> {
  const { host, format } = job;
  const names = () => new Map(host.designs().map((design) => [design.id, design.name]));
  await keepShownDrape(host, signal);
  const settled = new Set(settledDesigns(host));
  const missing = host.designs().flatMap((design) => (settled.has(design.id) ? [] : [design.id]));
  if (missing.length > 0) {
    const original = host.designs().find((design) => design.shown)?.id ?? missing[0];
    await drapeDesigns(
      host,
      missing,
      signal,
      (done, design) => onprogress({ phase: 'drape', done, total: missing.length, name: names().get(design) ?? '' }),
      () => original,
    );
  }
  const font = format === 'pdf' ? await loadFont() : null;
  const entries = job.entries();
  const framings = drapeFramings(host, drapedDesigns(host));
  const canvas = document.createElement('canvas');
  const pictures: (Blob | null)[] = [];
  try {
    for (const [done, entry] of entries.entries()) {
      onprogress({ phase: 'picture', done, total: entries.length, name: entry.name });
      const framing = framings.get(entry.design);
      if (!framing) {
        pictures.push(null);
        continue;
      }
      const pixels = await drapePicture(host, entry.design, SIZE, framing, [255, 255, 255], entry.colorway, signal);
      paint(canvas, pixels, SIZE);
      pictures.push(await toBlob(canvas, format === 'pdf' ? 'image/jpeg' : 'image/png', 0.92));
    }
  } finally {
    host.canvas()?.endMockups();
  }
  signal.throwIfAborted();
  const sheet: Sheet = {
    title: job.title,
    subtitle: job.subtitle,
    noPicture: job.noPicture,
    page: job.page,
    cells: entries.map((entry) => ({ name: entry.name, colorway: entry.colorway?.name ?? '', detail: entry.detail, fabric: entry.fabric })),
  };
  if (font) {
    const jpegs: (Jpeg | null)[] = await Promise.all(
      pictures.map(async (blob) => blob && { data: new Uint8Array(await blob.arrayBuffer()), width: SIZE, height: SIZE }),
    );
    const bytes = await sheetPdf(sheet, jpegs, font, new Date());
    return [new File([bytes as Uint8Array<ArrayBuffer>], mockupFileName(job.title, [job.fileLabel], 'pdf'), { type: 'application/pdf' })];
  }
  const bitmaps = await Promise.all(pictures.map((blob) => blob && createImageBitmap(blob)));
  const pages = await sheetPng(sheet, bitmaps);
  return pages.map((blob, i) => {
    const parts = [job.fileLabel, ...(pages.length > 1 ? [String(i + 1)] : [])];
    return new File([blob], mockupFileName(job.title, parts, 'png'), { type: 'image/png' });
  });
}
