// The hints at the bottom of the 2D canvas: Draw piece (ticket 03), the mark tools (ticket 08) and
// Select area (ticket 23). `keys` (ticket 43): with a keyboard the hints name the keys (Esc,
// Enter); without one they name the buttons of the draft overlay (DraftActions.svelte), so they
// never tell a person on a tablet to press a key. See input/keyboard.svelte.ts.
import type { DraftSnapshot, LineDraftSnapshot } from '../generated/toile_web.js';
import { t } from '../i18n/i18n.svelte.js';

/** The hint of the Draw piece tool. */
export function drawHint(draft: DraftSnapshot, keys = true): string {
  if (draft.canClose) return t(keys ? 'draw.hintClose' : 'draw.hintCloseTouch');
  if (draft.pointCount > 0) return t(keys ? 'draw.hintMore' : 'draw.hintMoreTouch');
  return t('draw.hintFirst');
}

/** The hint of a mark tool, or null for a tool without one. */
export function markHint(tool: string, line: LineDraftSnapshot, keys = true): string | null {
  switch (tool) {
    case 'line':
      if (line.canFinish) return t(keys ? 'mark.lineFinish' : 'mark.lineFinishTouch');
      if (line.pointCount > 0) return t(keys ? 'mark.lineMore' : 'mark.lineMoreTouch');
      return t('mark.lineStart');
    case 'notch':
      return t('mark.notch');
    case 'grain':
      return t('mark.grain');
    default:
      return null;
  }
}

/** The hint of Select area: the next drag is a marquee. */
export function areaHint(keys = true): string {
  return t(keys ? 'pattern.areaHint' : 'pattern.areaHintTouch');
}
