import { describe, expect, it } from 'vitest';
import { browserLocale, formatNumber, formatPlain, interpolate, uiCatalogs, uiText } from '../lib/i18n.js';
import { evaluate } from '../lib/numeric.js';

describe('languages (ticket 39)', () => {
  it('both catalogs have every built-in text, in NFC', () => {
    const en = Object.keys(uiCatalogs.en).sort();
    expect(Object.keys(uiCatalogs.vi).sort()).toEqual(en);
    for (const catalog of Object.values(uiCatalogs)) {
      for (const text of Object.values(catalog)) {
        expect(text.trim()).not.toBe('');
        expect(text).toBe(text.normalize('NFC'));
      }
    }
  });

  it('the first start follows the browser', () => {
    expect(browserLocale(['vi'])).toBe('vi');
    expect(browserLocale(['vi-VN', 'en'])).toBe('vi');
    expect(browserLocale(['en-US', 'vi'])).toBe('en');
    expect(browserLocale(['fr'])).toBe('en');
    expect(browserLocale([])).toBe('en');
    expect(browserLocale(undefined)).toBe('en');
  });

  it('numbers have a decimal comma in Vietnamese', () => {
    expect(formatNumber(3.4, 1, 'en')).toBe('3.4');
    expect(formatNumber(3.4, 1, 'vi')).toBe('3,4');
    expect(formatNumber(-0.01, 1, 'vi')).toBe('0,0');
    expect(formatNumber(12, 0, 'vi')).toBe('12');
    expect(formatPlain(0.01, 'vi')).toBe('0,01');
    expect(formatPlain(1000000, 'vi')).toBe('1000000');
    expect(formatPlain(-0, 'en')).toBe('0');
    // A field takes a comma and a point in both languages.
    expect(evaluate('3,4')).toBe(3.4);
    expect(evaluate('3.4')).toBe(3.4);
  });

  it('fills values and plurals', () => {
    expect(interpolate('{count} {count|piece|pieces}', { count: 1 }, 'en')).toBe('1 piece');
    expect(interpolate('{count} {count|piece|pieces}', { count: 2 }, 'en')).toBe('2 pieces');
    expect(interpolate('Chênh lệch: {delta} mm.', { delta: 3.4 }, 'vi')).toBe('Chênh lệch: 3,4 mm.');
    expect(interpolate('{name} and {missing}', { name: 'A' }, 'en')).toBe('A and {missing}');
    expect(uiText('vi', 'ui.opening', { name: 'Toile' })).toBe('Đang mở Toile');
  });
});
