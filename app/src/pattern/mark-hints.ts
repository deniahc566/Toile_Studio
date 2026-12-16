// The hints at the bottom of the 2D canvas for the mark tools (ticket 08).
import type { LineDraftSnapshot } from '../generated/toile_web.js';

/** The hint of a tool, or null for a tool without one. */
export function markHint(tool: string, line: LineDraftSnapshot): string | null {
  switch (tool) {
    case 'line':
      return line.canFinish
        ? 'Click the last point or use Enter to add the line. Esc cancels.'
        : line.pointCount > 0
          ? 'Click to add points inside the piece. A line needs 2 or more points. Esc cancels.'
          : 'Click inside a piece or on its outline to start an internal line.';
    case 'notch':
      return 'Click or tap on an outline to add a notch.';
    case 'grain':
      return 'Drag on a piece to draw its grainline.';
    default:
      return null;
  }
}
