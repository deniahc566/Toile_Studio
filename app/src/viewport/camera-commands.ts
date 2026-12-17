// The camera commands of the View menu and their shortcuts: plain digit keys (by key position, so
// any keyboard layout works; the number pad too). Shift + digit is the 2D zoom.
import type { ViewPreset } from '../generated/toile_web.js';
import type { MessageKey } from '../i18n/i18n.svelte.js';

export interface CameraCommand {
  /** The key of its label in the catalogs. */
  label: MessageKey;
  /** The digit key. */
  shortcut: string;
  /** null: Reset camera. */
  preset: ViewPreset | null;
}

export const cameraCommands: readonly CameraCommand[] = [
  { label: 'camera.reset', shortcut: '0', preset: null },
  { label: 'camera.front', shortcut: '1', preset: 'front' },
  { label: 'camera.back', shortcut: '2', preset: 'back' },
  { label: 'camera.left', shortcut: '3', preset: 'left' },
  { label: 'camera.right', shortcut: '4', preset: 'right' },
];

/** The camera command of a key, or null. Check isShortcutBlocked() and `repeat` before. */
export function cameraCommandFor(
  event: Pick<KeyboardEvent, 'code' | 'shiftKey' | 'ctrlKey' | 'metaKey' | 'altKey'>,
): CameraCommand | null {
  if (event.shiftKey || event.ctrlKey || event.metaKey || event.altKey) return null;
  const digit = /^(?:Digit|Numpad)([0-9])$/.exec(event.code)?.[1];
  return cameraCommands.find((command) => command.shortcut === digit) ?? null;
}
