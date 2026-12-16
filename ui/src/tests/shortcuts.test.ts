import { describe, expect, it } from 'vitest';
import { isShortcutBlocked } from '../lib/shortcuts.js';

function element(html: string, selector: string): HTMLElement {
  document.body.innerHTML = html;
  return document.querySelector<HTMLElement>(selector)!;
}

describe('isShortcutBlocked', () => {
  it('lets shortcuts through on the page and on buttons', () => {
    expect(isShortcutBlocked(document.body)).toBe(false);
    expect(isShortcutBlocked(element('<button>Draw</button>', 'button'))).toBe(false);
    expect(isShortcutBlocked(null)).toBe(false);
  });

  it('blocks shortcuts in text fields', () => {
    expect(isShortcutBlocked(element('<input />', 'input'))).toBe(true);
    expect(isShortcutBlocked(element('<textarea></textarea>', 'textarea'))).toBe(true);
    expect(isShortcutBlocked(element('<select></select>', 'select'))).toBe(true);
  });

  it('blocks shortcuts in menus, list boxes and dialogs', () => {
    expect(isShortcutBlocked(element('<div role="menu"><div role="menuitem">New</div></div>', '[role=menuitem]'))).toBe(true);
    expect(isShortcutBlocked(element('<ul role="listbox"><li role="option">A</li></ul>', '[role=option]'))).toBe(true);
    expect(isShortcutBlocked(element('<div role="dialog"><button>Close</button></div>', 'button'))).toBe(true);
    expect(isShortcutBlocked(element('<div role="alertdialog"><button>Delete</button></div>', 'button'))).toBe(true);
  });
});
