import { describe, expect, it } from 'vitest';
import { isModShortcut, isPlainKey, isShiftDigit, modShortcutLabel, shiftShortcutLabel } from '../shortcuts.js';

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

describe('zoom shortcuts', () => {
  it('Shift + digit by key position, with no other modifier', () => {
    expect(isShiftDigit(key({ key: '!', code: 'Digit1', shiftKey: true }), '1')).toBe(true);
    expect(isShiftDigit(key({ key: '1', code: 'Digit1' }), '1')).toBe(false);
    expect(isShiftDigit(key({ key: '!', code: 'Digit1', shiftKey: true, ctrlKey: true }), '1')).toBe(false);
    expect(isShiftDigit(key({ key: ')', code: 'Digit0', shiftKey: true }), '1')).toBe(false);
  });

  it('plain keys allow Shift but not Ctrl, Command or Alt', () => {
    expect(isPlainKey(key({ key: '+', shiftKey: true }), ['+', '='])).toBe(true);
    expect(isPlainKey(key({ key: '=' }), ['+', '='])).toBe(true);
    expect(isPlainKey(key({ key: '=', ctrlKey: true }), ['+', '='])).toBe(false);
    expect(isPlainKey(key({ key: '-', metaKey: true }), ['-'])).toBe(false);
  });

  it('show the Shift hint for the platform', () => {
    expect(shiftShortcutLabel('1', true)).toBe('⇧1');
    expect(shiftShortcutLabel('1', false)).toBe('Shift+1');
  });
});
