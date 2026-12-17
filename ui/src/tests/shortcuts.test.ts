import { describe, expect, it } from 'vitest';
import { isShortcutBlocked, isTextField } from '../lib/shortcuts.js';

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

describe('isShortcutBlocked with the key', () => {
  const key = (k: string, init: KeyboardEventInit = {}) => new KeyboardEvent('keydown', { key: k, ...init });
  it('a plain Enter or Space on a focused button presses that button', () => {
    const button = element('<button>Cancel</button>', 'button');
    expect(isShortcutBlocked(button, key('Enter'))).toBe(true);
    expect(isShortcutBlocked(button, key(' '))).toBe(true);
    expect(isShortcutBlocked(element('<div role="button" tabindex="0">Cancel</div>', 'div'), key('Enter'))).toBe(true);
    expect(isShortcutBlocked(button, key(' ', { shiftKey: true })), 'Shift+Space is a shortcut').toBe(false);
    expect(isShortcutBlocked(button, key('Escape'))).toBe(false);
    expect(isShortcutBlocked(document.body, key('Enter'))).toBe(false);
  });
});

describe('isTextField', () => {
  it('is true for the elements that take typed text', () => {
    expect(isTextField(element('<input />', 'input'))).toBe(true);
    expect(isTextField(element('<textarea></textarea>', 'textarea'))).toBe(true);
    expect(isTextField(element('<select></select>', 'select'))).toBe(true);
    const editable = element('<div contenteditable="true">x</div>', 'div');
    // jsdom has no isContentEditable: the property stands in for the browser's.
    Object.defineProperty(editable, 'isContentEditable', { value: true });
    expect(isTextField(editable)).toBe(true);
    expect(isTextField(element('<button>Draw</button>', 'button'))).toBe(false);
    expect(isTextField(document.body)).toBe(false);
    expect(isTextField(null)).toBe(false);
  });
});
