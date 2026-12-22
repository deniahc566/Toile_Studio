// Gives the made files to the user (v2 ticket 10). On a touch device with a share sheet that takes
// files (iPad: Save Image, Save to Files, AirDrop) they go there, all at once. Else they are
// downloaded: one file as it is, several as one zip (Safari on iPad stops several downloads at
// once). Call both from a click: the share sheet needs one, and the images take seconds to make,
// so they are given only after a button, not when they are done.
import { downloadFile, type ExportResult } from '../export.js';
import { zip } from './zip.js';

/** True if the share sheet of a touch device takes these files. */
export function canShare(files: File[], win: Window = window): boolean {
  const nav = win.navigator;
  return nav.maxTouchPoints > 0 && !!nav.canShare?.({ files });
}

/** The share sheet with the files; a download if it cannot take them after all. */
export async function shareFiles(files: File[], zipName: string, win: Window = window): Promise<ExportResult> {
  try {
    await win.navigator.share({ files });
    return 'shared';
  } catch (error) {
    if (error instanceof Error && error.name === 'AbortError') return 'cancelled';
    return downloadFiles(files, zipName, win);
  }
}

/** One download: the file, or a zip of the files. */
export async function downloadFiles(files: File[], zipName: string, win: Window = window): Promise<ExportResult> {
  if (files.length === 1) {
    downloadFile(files[0], win);
    return 'downloaded';
  }
  const entries = await Promise.all(files.map(async (file) => ({ name: file.name, data: new Uint8Array(await file.arrayBuffer()) })));
  downloadFile(new File(zip(entries), zipName, { type: 'application/zip' }), win);
  return 'downloaded';
}
