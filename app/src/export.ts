// "Export project": the .toile file goes to the share sheet on a touch device (iPad: Save to
// Files, AirDrop, Mail), else to a download. A download is also the fallback when sharing fails.

/** The MIME type of a .toile file (its bytes are JSON, but other apps cannot open it). */
export const TOILE_TYPE = 'application/octet-stream';

/** "Front bodice.toile": the project name without the characters that file systems refuse. */
export function projectFileName(name: string): string {
  const safe = name
    .replace(/[\u0000-\u001f\u007f/\\:*?"<>|]+/g, '-')
    .replace(/\s+/g, ' ')
    .replace(/^[\s.]+/, '')
    .slice(0, 100)
    .trim();
  return `${safe || 'Untitled'}.toile`;
}

export type ExportResult = 'shared' | 'downloaded' | 'cancelled';

/**
 * Gives the file to the user. Call it from the click or key handler (the share sheet needs that):
 * it calls `navigator.share` before any `await`.
 */
export async function exportFile(
  bytes: Uint8Array,
  projectName: string,
  win: Window = window,
): Promise<ExportResult> {
  const file = new File([bytes as Uint8Array<ArrayBuffer>], projectFileName(projectName), { type: TOILE_TYPE });
  const nav = win.navigator;
  if (nav.maxTouchPoints > 0 && nav.canShare?.({ files: [file] })) {
    try {
      await nav.share({ files: [file] });
      return 'shared';
    } catch (error) {
      if (error instanceof Error && error.name === 'AbortError') return 'cancelled';
      // Else (no permission, an error of the share target): download it.
    }
  }
  download(file, win);
  return 'downloaded';
}

function download(file: File, win: Window): void {
  const url = URL.createObjectURL(file);
  const link = win.document.createElement('a');
  link.href = url;
  link.download = file.name;
  link.style.display = 'none';
  win.document.body.append(link);
  link.click();
  link.remove();
  // The browser reads the URL after the click; keep it a short time.
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}
