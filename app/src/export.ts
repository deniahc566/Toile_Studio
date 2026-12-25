// "Export project" and "Export glTF": the file goes to the share sheet on a touch device (iPad:
// Save to Files, AirDrop, Mail), else to a download. A download is also the fallback when sharing
// fails (also when the share sheet refuses a file that the page made after a wait, as the glTF
// export does while it reads the cloth back from the GPU).

/** The MIME type of a .toile file (its bytes are JSON, but other apps cannot open it). */
export const TOILE_TYPE = 'application/octet-stream';

/** "Front bodice.toile": the project name without the characters that file systems refuse. */
export function projectFileName(name: string, extension = 'toile'): string {
  const safe = name
    .replace(/[\u0000-\u001f\u007f/\\:*?"<>|]+/g, '-')
    .replace(/\s+/g, ' ')
    .replace(/^[\s.]+/, '')
    .slice(0, 100)
    .trim();
  return `${safe || 'Untitled'}.${extension}`;
}

/** The MIME type of a glTF binary file. */
export const GLB_TYPE = 'model/gltf-binary';

/** The MIME type of a PDF file. */
export const PDF_TYPE = 'application/pdf';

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
  return giveFile(file, win);
}

/** The glTF binary of the draped garment ("Front bodice.glb"), shared or downloaded like the project. */
export async function exportGlbFile(
  bytes: Uint8Array,
  projectName: string,
  win: Window = window,
): Promise<ExportResult> {
  const file = new File([bytes as Uint8Array<ArrayBuffer>], projectFileName(projectName, 'glb'), { type: GLB_TYPE });
  return giveFile(file, win);
}

/** The pattern PDF ("Front bodice.pdf"), shared or downloaded like the project. */
export async function exportPdfFile(
  bytes: Uint8Array,
  projectName: string,
  win: Window = window,
): Promise<ExportResult> {
  const file = new File([bytes as Uint8Array<ArrayBuffer>], projectFileName(projectName, 'pdf'), { type: PDF_TYPE });
  return giveFile(file, win);
}

export async function giveFile(file: File, win: Window = window): Promise<ExportResult> {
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
  downloadFile(file, win);
  return 'downloaded';
}

/** A download of the file (also the mockups', v2 ticket 10). */
export function downloadFile(file: File, win: Window = window): void {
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

/**
 * Exports the draped garment as a glTF binary (the 3D view makes it), with or without the avatar
 * (ticket 20): the File menu of the advanced editor and Export of the design editor (ticket 03).
 * Call it from a click. On an error it shows a message.
 */
export async function exportGltf(
  viewport: { exportGlb(avatar: boolean): Promise<Uint8Array> },
  projectName: string,
  avatar: boolean,
  onerror: (error: unknown) => void,
): Promise<void> {
  try {
    const bytes = await viewport.exportGlb(avatar);
    await exportGlbFile(bytes, projectName);
  } catch (error) {
    console.error(error);
    onerror(error);
  }
}
