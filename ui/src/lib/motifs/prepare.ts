import { motifSvg, type MotifName } from './motifs.js';

export interface PrepareOptions {
  /** Unique per instance: replaces the "m-" prefix of the ids inside the SVG (clip paths). */
  uid: string;
  /** What the picture shows. Without it the SVG is hidden from screen readers. */
  label?: string;
  /** Give each line pathLength="1", so CSS can draw it (the engraving animation). */
  engrave?: boolean;
}

const escapeAttr = (s: string) => s.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');

/** The motif's SVG, ready for {@html}: unique ids, an accessible name or none, optional pathLength. */
export function prepareMotif(name: MotifName, { uid, label, engrave = false }: PrepareOptions): string {
  let svg = motifSvg[name].replace(/"m-/g, `"${uid}-`).replace(/#m-/g, `#${uid}-`);
  svg = svg.replace(/ role="img" aria-label="[^"]*"><title>[^<]*<\/title>/, () =>
    label
      ? ` role="img" aria-label="${escapeAttr(label)}"><title>${escapeAttr(label)}</title>`
      : ` aria-hidden="true" focusable="false">`,
  );
  if (engrave) {
    svg = svg.replace(/<(path|ellipse|circle)\b(?![^>]*stroke-dasharray)/g, '<$1 pathLength="1"');
  }
  return svg;
}

/** The viewBox and the inner markup of a motif, for use inside an SVG <pattern>. */
export function motifParts(name: MotifName, uid: string): { viewBox: string; body: string } {
  const svg = prepareMotif(name, { uid });
  const viewBox = /viewBox="([^"]+)"/.exec(svg)?.[1] ?? '0 0 100 100';
  const body = svg.slice(svg.indexOf('>') + 1, svg.lastIndexOf('</svg>'));
  return { viewBox, body };
}
