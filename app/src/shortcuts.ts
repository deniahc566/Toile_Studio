// App keyboard shortcuts with a modifier: Command (⌘) on Apple devices, Ctrl on the others.
// Check isShortcutBlocked(event.target, event) from @toile/ui before you use these.

/** iPadOS Safari says "MacIntel", so this is also true on an iPad. */
export const isApple: boolean =
  typeof navigator !== 'undefined' && /Mac|iPhone|iPad|iPod/.test(navigator.platform || navigator.userAgent);

/** True for Mod + key with no Shift or Alt: ⌘N on Apple devices, Ctrl+N on the others. */
export function isModShortcut(event: KeyboardEvent, key: string, apple = isApple): boolean {
  const mod = apple ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
  return mod && !event.shiftKey && !event.altKey && event.key.toLowerCase() === key.toLowerCase();
}

/** The hint for menus and tooltips: "⌘N" or "Ctrl+N". */
export function modShortcutLabel(key: string, apple = isApple): string {
  return apple ? `⌘${key.toUpperCase()}` : `Ctrl+${key.toUpperCase()}`;
}

/** True for Shift + a digit key with no other modifier (by key position, so any keyboard layout works). */
export function isShiftDigit(event: KeyboardEvent, digit: string): boolean {
  return event.shiftKey && !event.ctrlKey && !event.metaKey && !event.altKey && event.code === `Digit${digit}`;
}

/** True for one of `keys` with no Ctrl, Command or Alt (Shift is free: "+" needs it on many layouts). */
export function isPlainKey(event: KeyboardEvent, keys: string[]): boolean {
  return !event.ctrlKey && !event.metaKey && !event.altKey && keys.includes(event.key);
}

/** The hint for Shift + key: "⇧1" or "Shift+1". */
export function shiftShortcutLabel(key: string, apple = isApple): string {
  return apple ? `⇧${key}` : `Shift+${key}`;
}

/** True for Mod + Shift + key with no Alt: ⇧⌘Z on Apple devices, Ctrl+Shift+Z on the others. */
export function isModShiftShortcut(event: KeyboardEvent, key: string, apple = isApple): boolean {
  const mod = apple ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
  return mod && event.shiftKey && !event.altKey && event.key.toLowerCase() === key.toLowerCase();
}

/** The hint for Mod + Shift + key: "⇧⌘Z" or "Ctrl+Shift+Z". */
export function modShiftShortcutLabel(key: string, apple = isApple): string {
  return apple ? `⇧⌘${key.toUpperCase()}` : `Ctrl+Shift+${key.toUpperCase()}`;
}

/** The hint for the key that deletes the selection: "⌫" or "Del". */
export function deleteShortcutLabel(apple = isApple): string {
  return apple ? '⌫' : 'Del';
}

/** The hint for the Enter key (close a piece, add an internal line): "↩" or "Enter". */
export function enterShortcutLabel(apple = isApple): string {
  return apple ? '↩' : 'Enter';
}

/**
 * True for Mod + Alt + the key at `code` ("KeyI"), with no Shift: ⌥⌘I on Apple devices (the
 * inspector key of Apple's apps), Ctrl+Alt+I on the others. By key position: Option changes
 * `event.key` on a Mac.
 */
export function isModAltCode(event: KeyboardEvent, code: string, apple = isApple): boolean {
  const mod = apple ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
  return mod && event.altKey && !event.shiftKey && event.code === code;
}

/** The hint for Mod + Alt + key: "⌥⌘I" or "Ctrl+Alt+I". */
export function modAltShortcutLabel(key: string, apple = isApple): string {
  return apple ? `⌥⌘${key.toUpperCase()}` : `Ctrl+Alt+${key.toUpperCase()}`;
}
