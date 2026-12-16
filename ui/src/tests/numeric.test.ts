import { describe, expect, it } from 'vitest';
import { clamp, decimalsOf, evaluate, format, roundTo } from '../lib/numeric.js';

describe('evaluate', () => {
  it('reads plain numbers, with a dot or a comma', () => {
    expect(evaluate('412')).toBe(412);
    expect(evaluate('412.5')).toBe(412.5);
    expect(evaluate('412,5')).toBe(412.5);
    expect(evaluate('.5')).toBe(0.5);
  });
  it('does arithmetic with precedence and parentheses', () => {
    expect(evaluate('400+12')).toBe(412);
    expect(evaluate('2*206')).toBe(412);
    expect(evaluate('400 + 12 * 2')).toBe(424);
    expect(evaluate('(400 + 12) / 2')).toBe(206);
    expect(evaluate('-12 + 2')).toBe(-10);
    expect(evaluate('3×4')).toBe(12);
  });
  it('converts length units to the field unit', () => {
    expect(evaluate('16in', 'mm')).toBeCloseTo(406.4);
    expect(evaluate('41.2cm', 'mm')).toBeCloseTo(412);
    expect(evaluate('1m - 5cm', 'mm')).toBeCloseTo(950);
    expect(evaluate('254mm', 'in')).toBeCloseTo(10);
    expect(evaluate('12 mm', 'mm')).toBe(12);
  });
  it('accepts the field unit and refuses other units', () => {
    expect(evaluate('45°', '°')).toBe(45);
    expect(evaluate('80%', '%')).toBe(80);
    expect(evaluate('80%', 'mm')).toBeNull();
    expect(evaluate('12mm', '%')).toBeNull();
  });
  it('gives null for text that is not a value', () => {
    for (const bad of ['', 'abc', '12+', '(1+2', '1+2)', '1/0', 'alert(1)', '1..2']) {
      expect(evaluate(bad, 'mm'), bad).toBeNull();
    }
  });
});

describe('format and rounding', () => {
  it('counts the decimals of a step', () => {
    expect(decimalsOf(1)).toBe(0);
    expect(decimalsOf(0.5)).toBe(1);
    expect(decimalsOf(0.25)).toBe(2);
    expect(decimalsOf(1e-7)).toBe(7);
  });
  it('rounds, clamps and formats without -0', () => {
    expect(roundTo(1.005, 2)).toBe(1.01);
    expect(roundTo(412.25, 1)).toBe(412.3);
    expect(roundTo(-2.5, 0)).toBe(-2);
    expect(roundTo(1e-7, 8)).toBe(1e-7);
    expect(clamp(50, 0, 40)).toBe(40);
    expect(clamp(-5, 0)).toBe(0);
    expect(format(412, 1)).toBe('412.0');
    expect(format(-0.01, 1)).toBe('0.0');
    expect(format(-0.04, 0)).toBe('0');
  });
});
