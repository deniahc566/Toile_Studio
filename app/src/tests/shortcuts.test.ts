import { describe, expect, it } from 'vitest';
import { isModShortcut, modShortcutLabel } from '../shortcuts.js';

const key = (init: KeyboardEventInit) => new KeyboardEvent('keydown', init);

describe('Mod shortcuts', () => {
  it('use Command on Apple devices and Ctrl on the others', () => {
    expect(isModShortcut(key({ key: 'n', metaKey: true }), 'n', true)).toBe(true);
    expect(isModShortcut(key({ key: 'n', ctrlKey: true }), 'n', true)).toBe(false);
    expect(isModShortcut(key({ key: 'n', ctrlKey: true }), 'n', false)).toBe(true);
    expect(isModShortcut(key({ key: 'n', metaKey: true }), 'n', false)).toBe(false);
  });

  it('do not match with Shift, Alt or another key', () => {
    expect(isModShortcut(key({ key: 'N', ctrlKey: true, shiftKey: true }), 'n', false)).toBe(false);
    expect(isModShortcut(key({ key: 'n', ctrlKey: true, altKey: true }), 'n', false)).toBe(false);
    expect(isModShortcut(key({ key: 'm', ctrlKey: true }), 'n', false)).toBe(false);
    expect(isModShortcut(key({ key: 'n' }), 'n', false)).toBe(false);
  });

  it('show the hint for the platform', () => {
    expect(modShortcutLabel('n', true)).toBe('⌘N');
    expect(modShortcutLabel('n', false)).toBe('Ctrl+N');
  });
});
