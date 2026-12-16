// App keyboard shortcuts with a modifier: Command (⌘) on Apple devices, Ctrl on the others.
// Check isShortcutBlocked(event.target) from @toile/ui before you use these.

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
