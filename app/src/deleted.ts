// The message after a delete (ticket 62: the design system prefers undo to a dialog): what went,
// with Undo. The engine store shows it after every delete command (pieces, points, internal lines,
// notches, a fabric, seams), whichever control sent it: the inspector's quiet delete buttons, a
// context menu or the Delete key. The message's Undo acts while the project is as the delete left it
// (the same revision); after another change it does nothing (Edit > Undo is for that change).
import type { Command, Snapshot } from './generated/toile_web.js';
import { t } from './i18n/i18n.svelte.js';

/** The text after `command`, or null if it is not a delete or deleted nothing. */
export function deletedMessage(command: Command, before: Snapshot | null, after: Snapshot | null): string | null {
  if (!after || before?.revision === after.revision) return null;
  const project = before?.project;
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
    default:
      return null;
  }
}
