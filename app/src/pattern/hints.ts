// The hints at the bottom of the 2D canvas: Draw piece (ticket 03), the mark tools (ticket 08), the
// Dart and Pleat tools (ticket 47) and the Sew tool (ticket 10). A hint names the buttons of the draft overlay with their keys ("Select
// Cancel (Esc) to stop.", ticket 43): it never tells a person without a keyboard to press a key, and
// a person with one sees the key.
import type { DraftSnapshot, LineDraftSnapshot, SewSnapshot } from '../generated/toile_web.js';
import { formatLength } from '../format.js';
import { t } from '../i18n/i18n.svelte.js';

/** The hint of the Draw piece tool. */
export function drawHint(draft: DraftSnapshot): string {
  return t(draft.canClose ? 'draw.hintClose' : draft.pointCount > 0 ? 'draw.hintMore' : 'draw.hintFirst');
}

/** The hint of a mark tool (also the Dart and Pleat tools), or null for a tool without one. */
export function markHint(tool: string, line: LineDraftSnapshot): string | null {
  switch (tool) {
    case 'line':
      return t(line.canFinish ? 'mark.lineFinish' : line.pointCount > 0 ? 'mark.lineMore' : 'mark.lineStart');
    case 'cut': {
      const hint = t(line.canFinish ? 'mark.cutFinish' : line.pointCount > 0 ? 'mark.cutMore' : 'mark.cutStart');
      // A piece on the fold: what is not as drawn, or what the fold will show.
      if (line.foldNote === null) return hint;
      return `${t(line.foldNote === 'uneven' ? 'mark.cutUneven' : 'mark.cutCorner')} ${hint}`;
    }
    case 'notch':
      return t('mark.notch');
    case 'grain':
      return t('mark.grain');
    case 'dart':
      return t('dart.hint');
    case 'pleat':
      return t('pleat.hint');
    default:
      return null;
  }
}

/** The hint of the Sew tool for its state. */
export function sewHint(state: SewSnapshot): string {
  if (state.point) return t('sew.hintLast', { side: state.side.toUpperCase() });
  if (state.side === 'a') return t('sew.hintA');
  const length = state.length === null ? '' : `, ${formatLength(state.length)}`;
  return t('sew.hintB', { count: state.segments, length });
}
