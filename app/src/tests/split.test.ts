import { describe, expect, it } from 'vitest';
import { DEFAULT_SPLIT, KEY_STEP, KEY_STEP_LARGE, MIN_PANE, clampSplit, splitAfterKey, splitAt, splitLimits } from '../layout/split.js';

describe('split', () => {
  it('keeps each pane at least MIN_PANE wide', () => {
    expect(splitLimits(1200)).toEqual({ min: MIN_PANE / 1200, max: 1 - MIN_PANE / 1200 });
    expect(clampSplit(0.01, 1200)).toBeCloseTo(0.2);
    expect(clampSplit(0.99, 1200)).toBeCloseTo(0.8);
    expect(clampSplit(0.3, 1200)).toBe(0.3);
  });

  it('is half and half when there is no room to move, and for a bad value', () => {
    expect(splitLimits(400)).toEqual({ min: DEFAULT_SPLIT, max: DEFAULT_SPLIT });
    expect(splitLimits(0)).toEqual({ min: DEFAULT_SPLIT, max: DEFAULT_SPLIT });
    expect(clampSplit(0.2, 400)).toBe(DEFAULT_SPLIT);
    expect(clampSplit(Number.NaN, 1200)).toBe(DEFAULT_SPLIT);
  });

  it('follows the pointer', () => {
    expect(splitAt(300, 1000)).toBe(0.3);
    expect(splitAt(-50, 1000)).toBeCloseTo(0.24);
    expect(splitAt(5000, 1000)).toBeCloseTo(0.76);
  });

  it('moves with the arrow keys, Home and End', () => {
    expect(splitAfterKey('ArrowRight', false, 0.5, 1000)).toBeCloseTo(0.5 + KEY_STEP);
    expect(splitAfterKey('ArrowLeft', true, 0.5, 1000)).toBeCloseTo(0.5 - KEY_STEP_LARGE);
    expect(splitAfterKey('ArrowUp', false, 0.75, 1000)).toBeCloseTo(0.76);
    expect(splitAfterKey('Home', false, 0.5, 1000)).toBeCloseTo(0.24);
    expect(splitAfterKey('End', false, 0.5, 1000)).toBeCloseTo(0.76);
    expect(splitAfterKey('a', false, 0.5, 1000)).toBeNull();
  });
});
