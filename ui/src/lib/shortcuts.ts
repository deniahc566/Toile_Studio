/**
 * True when a keyboard shortcut must do nothing: the key goes to a text field, a menu, a list box
 * or a dialog. Check it first in every app shortcut handler (the ToolRail does).
 */
export function isShortcutBlocked(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (isTextField(target)) return true;
  return Boolean(target.closest('[role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]'));
}

/** True for an element that takes typed text: an input, a text area, a select or an editable element. */
export function isTextField(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName);
}
