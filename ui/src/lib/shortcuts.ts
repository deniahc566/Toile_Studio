/** The keys of a keyboard event that `isShortcutBlocked` reads. */
export type ShortcutKey = Pick<KeyboardEvent, 'key' | 'shiftKey' | 'ctrlKey' | 'metaKey' | 'altKey'>;

/**
 * True when a keyboard shortcut must do nothing: the key goes to a text field, a menu, a list box
 * or a dialog, or (with `event`) a plain Enter or Space goes to a focused button, which it presses.
 * Check it first in every app shortcut handler (the ToolRail does): `isShortcutBlocked(event.target, event)`.
 */
export function isShortcutBlocked(target: EventTarget | null, event?: ShortcutKey): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (isTextField(target)) return true;
  if (event && pressesButton(event) && target.closest('button, [role="button"]')) return true;
  return Boolean(target.closest('[role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]'));
}

function pressesButton(event: ShortcutKey): boolean {
  return (event.key === 'Enter' || event.key === ' ') && !event.shiftKey && !event.ctrlKey && !event.metaKey && !event.altKey;
}

/** True for an element that takes typed text: an input, a text area, a select or an editable element. */
export function isTextField(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName);
}
