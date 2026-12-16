// The camera commands of the View menu and their shortcuts: plain digit keys (by key position, so
// any keyboard layout works; the number pad too). Shift + digit is the 2D zoom.
import type { ViewPreset } from '../generated/toile_web.js';

export interface CameraCommand {
  label: string;
  /** The digit key. */
  shortcut: string;
  /** null: Reset camera. */
  preset: ViewPreset | null;
}

export const cameraCommands: readonly CameraCommand[] = [
  { label: 'Reset camera', shortcut: '0', preset: null },
  { label: 'Front view', shortcut: '1', preset: 'front' },
  { label: 'Back view', shortcut: '2', preset: 'back' },
  { label: 'Left view', shortcut: '3', preset: 'left' },
  { label: 'Right view', shortcut: '4', preset: 'right' },
];

/** The camera command of a key, or null. Check isShortcutBlocked() and `repeat` before. */
export function cameraCommandFor(
  event: Pick<KeyboardEvent, 'code' | 'shiftKey' | 'ctrlKey' | 'metaKey' | 'altKey'>,
): CameraCommand | null {
  if (event.shiftKey || event.ctrlKey || event.metaKey || event.altKey) return null;
  const digit = /^(?:Digit|Numpad)([0-9])$/.exec(event.code)?.[1];
  return cameraCommands.find((command) => command.shortcut === digit) ?? null;
}
