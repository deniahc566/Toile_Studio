// The parts of a design's garment (v2 ticket 08): what a tap on the 3D garment selects. A part is
// the pieces that the detail of one attach point adds (the sleeves, the neckline), or the body:
// all the other pieces of the design. It is data of the snapshot (design.attach[].pieces), so a
// new template needs no code here.
//
// What a tap does (tapSelection): it selects the part under it; a tap on a part that is selected
// selects the one piece under it (the print and the logos are of a piece), and the next tap the
// part again. With Shift, Ctrl or ⌘, it adds the part to the selection or takes it out.
import type { DesignAttach, DesignSnapshot, PieceId } from '../generated/toile_web.js';
import { t, type MessageKey } from '../i18n/i18n.svelte.js';

/** 'body', or an attach kind ('neckline', 'armhole', ...). */
export type PartKind = 'body' | (string & {});

export interface Part {
  kind: PartKind;
  pieces: PieceId[];
  /** The attach point of the part; null for the body. */
  attach: DesignAttach | null;
}

/** The parts of a live design that have pieces: the body first. */
export function partsOf(design: DesignSnapshot): Part[] {
  const detailed = new Set(design.attach.flatMap((a) => a.pieces));
  const parts: Part[] = [{ kind: 'body', pieces: design.pieces.filter((id) => !detailed.has(id)), attach: null }];
  for (const attach of design.attach) parts.push({ kind: attach.kind, pieces: attach.pieces, attach });
  return parts.filter((part) => part.pieces.length > 0);
}

/** The part that `piece` is in, or null (no design, a detached one, or a piece that is not its). */
export function partOfPiece(design: DesignSnapshot | null, piece: PieceId): Part | null {
  if (!design?.live) return null;
  return partsOf(design).find((part) => part.pieces.includes(piece)) ?? null;
}

/** The part that all the selected pieces are in, or null. */
export function partOfSelection(design: DesignSnapshot | null, selected: readonly PieceId[]): Part | null {
  if (selected.length === 0) return null;
  const part = partOfPiece(design, selected[0]);
  return part && selected.every((id) => part.pieces.includes(id)) ? part : null;
}

/** The selection after a tap on `piece` (`add`: Shift, Ctrl or ⌘). */
export function tapSelection(design: DesignSnapshot | null, selected: readonly PieceId[], piece: PieceId, add: boolean): PieceId[] {
  const group = partOfPiece(design, piece)?.pieces ?? [piece];
  if (add) {
    return selected.includes(piece) ? selected.filter((id) => !group.includes(id)) : [...selected.filter((id) => !group.includes(id)), ...group];
  }
  const same = selected.length === group.length && group.every((id) => selected.includes(id));
  return same && group.length > 1 ? [piece] : [...group];
}

const PART_NAMES: Record<string, MessageKey> = {
  body: 'part.body',
  neckline: 'part.neckline',
  armhole: 'part.armhole',
  hem: 'part.hem',
  waist: 'part.waist',
  side: 'part.side',
  chestPocket: 'part.chestPocket',
  pocket: 'part.pocket',
};

/** The name of a part in the language of the user ("Body", "Sleeves"). */
export function partName(kind: PartKind): string {
  return t(PART_NAMES[kind] ?? 'part.body');
}
