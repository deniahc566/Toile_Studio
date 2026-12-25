// Darts and pleats (ticket 47) as the UI sees them: the message when an edit removed some (the
// engine store shows it with the message after a delete, deleted.ts). A dart is three outline
// points in a row, a pleat four or seven; an edit that puts a point between them or deletes one
// removes the dart or the pleat in the same step (its points stay on the outline).
import { t } from './i18n/i18n.svelte.js';
import type { Command, Snapshot } from './generated/toile_web.js';

/** The commands that remove darts and pleats on purpose (deleted.ts says so; a princess seam is made of them, v2 ticket 29), or that change the project as a whole. */
const QUIET = ['undo', 'redo', 'newProject', 'showDesign', 'deleteDesign', 'deleteDartsAndPleats', 'princessSeam'];

/** The message when an edit removed darts or pleats, or null if none was removed (or the command removes them on purpose). */
export function removedDartsMessage(command: Command, before: Snapshot | null, after: Snapshot | null): string | null {
  if (QUIET.includes(command.type)) return null;
  const pieces = new Map((after?.project?.pieces ?? []).map((piece) => [piece.id, piece]));
  let darts = 0;
  let pleats = 0;
  for (const piece of before?.project?.pieces ?? []) {
    const now = pieces.get(piece.id);
    if (!now) continue;
    const kept = new Set(now.darts.map((dart) => dart.id));
    const keptPleats = new Set(now.pleats.map((pleat) => pleat.id));
    darts += piece.darts.filter((dart) => !kept.has(dart.id)).length;
    pleats += piece.pleats.filter((pleat) => !keptPleats.has(pleat.id)).length;
  }
  const messages = [];
  if (darts > 0) messages.push(t('darts.removed', { count: darts }));
  if (pleats > 0) messages.push(t('pleats.removed', { count: pleats }));
  return messages.length > 0 ? messages.join(' ') : null;
}
