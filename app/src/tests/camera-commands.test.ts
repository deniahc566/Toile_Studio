import { describe, expect, it } from 'vitest';
import { cameraCommandFor } from '../viewport/camera-commands.js';

const key = (code: string, mods: Partial<KeyboardEvent> = {}) =>
  cameraCommandFor({ code, shiftKey: false, ctrlKey: false, metaKey: false, altKey: false, ...mods });

describe('camera shortcuts', () => {
  it('maps the digits 0 to 4 (and the number pad) to the camera commands', () => {
    expect(key('Digit0')?.label).toBe('Reset camera');
    expect(key('Digit1')?.preset).toBe('front');
    expect(key('Numpad2')?.preset).toBe('back');
    expect(key('Digit3')?.preset).toBe('left');
    expect(key('Digit4')?.preset).toBe('right');
    expect(key('Digit5')).toBeNull();
    expect(key('KeyA')).toBeNull();
  });

  it('leaves Shift + digit (2D zoom) and other modifiers alone', () => {
    expect(key('Digit1', { shiftKey: true })).toBeNull();
    expect(key('Digit0', { ctrlKey: true })).toBeNull();
    expect(key('Digit2', { metaKey: true })).toBeNull();
    expect(key('Digit3', { altKey: true })).toBeNull();
  });
});
