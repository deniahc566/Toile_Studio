// The message after a delete (ticket 62: the design system prefers undo to a dialog): what went,
// with Undo. The engine store shows it after every delete command (pieces, points, internal lines,
// notches, a fabric, seams, darts and pleats), whichever control sent it: the inspector's quiet delete buttons, a
// context menu or the Delete key. The message's Undo acts while the project is as the delete left it
// (the same revision); after another change it does nothing (Edit > Undo is for that change).
// The darts and pleats that an edit removes (ticket 47: a point deleted or added in a dart) are in
// the same message, after what the command deleted, so one edit shows one message.
import { removedDartsMessage } from './darts.js';
import type { Command, ProjectSnapshot, Snapshot } from './generated/toile_web.js';
import { t } from './i18n/i18n.svelte.js';

/** The text after `command`, or null if it deleted nothing and removed no dart or pleat. */
export function deletedMessage(command: Command, before: Snapshot | null, after: Snapshot | null): string | null {
  if (!after || before?.revision === after.revision) return null;
  const parts = [deleteText(command, before?.project), removedDartsMessage(command, before, after)];
  const text = parts.filter((part) => part !== null).join(' ');
  return text === '' ? null : text;
}

/** What a delete command deleted, or null if it is not a delete. */
function deleteText(command: Command, project: ProjectSnapshot | null | undefined): string | null {
  switch (command.type) {
    case 'deletePieces': {
      const name = project?.pieces.find((piece) => piece.id === command.pieces[0])?.name ?? '';
      return command.pieces.length === 1 ? t('pieces.deletedOne', { name }) : t('pieces.deletedMany', { count: command.pieces.length });
    }
    case 'deletePoints':
      return t('deleted.points', { count: command.points.length });
    case 'deleteInternalLines':
      return t('deleted.lines', { count: command.lines.length });
    case 'deleteNotches':
      return t('deleted.notches', { count: command.notches.length });
    case 'deleteFabric':
      return t('deleted.fabric', { name: project?.fabrics.find((fabric) => fabric.id === command.fabric)?.name ?? '' });
    case 'deleteSeams':
      return t('deleted.seams', { count: command.seams.length });
    case 'deleteDartsAndPleats': {
      const darts = command.darts?.length ?? 0;
      const pleats = command.pleats?.length ?? 0;
      if (darts > 0 && pleats > 0) return t('deleted.dartsAndPleats', { darts, pleats });
      return darts > 0 ? t('deleted.darts', { count: darts }) : t('deleted.pleats', { count: pleats });
    }
    default:
      return null;
  }
}
