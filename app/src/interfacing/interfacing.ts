// Interfacing (v2 ticket 27): a whole piece, or a strip along one edge. The engine keeps it
// (crates/engine/src/interfacing.rs); here, the choices and the commands' numbers.
import type { InterfacedEdge, PieceSnapshot, PointId, Weight } from '../generated/toile_web.js';
import { t } from '../i18n/i18n.svelte.js';

/** The width of a new strip, mm: a placket. */
export const NEW_STRIP = 30;

/** The Select value of no interfacing. */
export const NONE = 'none';

export function weightItems(): { value: string; label: string }[] {
  return [
    { value: NONE, label: t('interfacing.none') },
    { value: 'light', label: t('interfacing.light') },
    { value: 'medium', label: t('interfacing.medium') },
    { value: 'firm', label: t('interfacing.firm') },
  ];
}

export const weightOf = (value: string): Weight | null => (value === NONE ? null : (value as Weight));

/** The word of each weight in the exports (the pattern PDF and the tech pack). */
export const WEIGHT_WORD = { light: 'pdf.weight.light', medium: 'pdf.weight.medium', firm: 'pdf.weight.firm' } as const;

/** The strip over the edge that starts at the outline point `segment`, or null. A point put into a
 * strip's edge gives the strip two segments. */
export function stripAt(piece: PieceSnapshot, segment: PointId): InterfacedEdge | null {
  const starts = piece.points.map((p) => p.id);
  const at = starts.indexOf(segment);
  if (at < 0) return null;
  const covers = (strip: InterfacedEdge) => {
    const from = starts.indexOf(strip.from);
    const to = starts.indexOf(strip.to);
    const length = (to - from + starts.length) % starts.length;
    return from >= 0 && to >= 0 && (at - from + starts.length) % starts.length < length;
  };
  return piece.interfacedEdges?.find(covers) ?? null;
}
