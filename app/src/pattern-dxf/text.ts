// Texts of a DXF file: old pattern software reads ASCII only, so Vietnamese letters lose their
// marks, and a block name of R12 has at most 31 capitals, digits, "$", "-" and "_".

/** "Thân trước 90°" → "Than truoc 90 deg". */
export function asciiText(text: string): string {
  return (
    text
      .normalize('NFD')
      .replace(/\p{M}+/gu, '')
      .replace(/đ/g, 'd')
      .replace(/Đ/g, 'D')
      .replace(/[·×]/g, 'x')
      .replace(/°/g, ' deg')
      .replace(/[\u2010-\u2015]/g, '-')
      .replace(/[\u2018\u2019]/g, "'")
      .replace(/[\u201c\u201d]/g, '"')
      .replace(/\s+/g, ' ')
      .replace(/[^\x20-\x7e]/gu, '?')
      // "%%" starts a control code in a DXF text.
      .replace(/%{2,}/g, '%')
      .trim()
      .slice(0, 200)
  );
}

const BLOCK_NAME = 31;

/** A block name for a piece and its size, not one of `taken` (which gets it). */
export function blockName(piece: string, size: string | null, taken: Set<string>): string {
  const safe = (text: string) =>
    asciiText(text)
      .toUpperCase()
      .replace(/[^A-Z0-9$-]+/g, '_')
      .replace(/^_+|_+$/g, '');
  const tail = size ? `_${safe(size)}` : '';
  const base = safe(piece) || 'PIECE';
  for (let n = 1; ; n++) {
    const end = n > 1 ? `_${n}${tail}` : tail;
    const name = base.slice(0, Math.max(1, BLOCK_NAME - end.length)) + end;
    if (!taken.has(name)) {
      taken.add(name);
      return name;
    }
  }
}
