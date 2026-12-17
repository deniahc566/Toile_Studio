// The hints at the bottom of the 2D canvas for the mark tools (ticket 08).
import type { LineDraftSnapshot } from '../generated/toile_web.js';
import { t } from '../i18n/i18n.svelte.js';

/** The hint of a tool, or null for a tool without one. */
export function markHint(tool: string, line: LineDraftSnapshot): string | null {
  switch (tool) {
    case 'line':
      return t(line.canFinish ? 'mark.lineFinish' : line.pointCount > 0 ? 'mark.lineMore' : 'mark.lineStart');
    case 'notch':
      return t('mark.notch');
    case 'grain':
      return t('mark.grain');
    default:
      return null;
  }
}
