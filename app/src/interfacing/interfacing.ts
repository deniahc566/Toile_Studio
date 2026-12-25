// Interfacing (v2 ticket 27): a whole piece, or a strip along one edge. The engine keeps it
// (crates/engine/src/interfacing.rs); here, the choices and the commands' numbers.
import type { PieceSnapshot, PointId, Weight } from '../generated/toile_web.js';
import { t } from '../i18n/i18n.svelte.js';

/** The engine's widths of a strip, mm (toile_engine::MIN_STRIP_WIDTH and MAX_STRIP_WIDTH). */
export const MIN_STRIP = 5;
export const MAX_STRIP = 300;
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

/** The strip that starts at the outline point `segment`, or null. */
export function stripAt(piece: PieceSnapshot, segment: PointId): { width: number; weight: Weight } | null {
  return piece.interfacedEdges?.find((s) => s.from === segment) ?? null;
}
