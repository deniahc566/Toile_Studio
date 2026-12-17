/**
 * The languages of the Toile interface (ticket 39): English (ASD-STE100) and Vietnamese (the simple
 * Vietnamese rules of the design system's writing guide).
 *
 * - `interpolate` fills a text of a catalog with its values: `{name}` takes a value as it is (a
 *   number is written in the language: "3,4" in Vietnamese); `{count|piece|pieces}` takes the
 *   first word if `count` is 1, else the second (English plurals; Vietnamese has none).
 * - `formatNumber` writes a number with fixed decimals in the language (`format` with a decimal
 *   comma in Vietnamese). Files (`.toile`, DXF, glTF) keep a decimal point: do not use these for them.
 * - The components of this library take their built-in texts ("Close message") from `uiText`,
 *   in the language of the nearest ToileProvider.
 */
import { format } from './numeric.js';

export type Locale = 'en' | 'vi';
export const LOCALES: readonly Locale[] = ['en', 'vi'];

/** The language of the first start: Vietnamese if the browser's first language is Vietnamese, else English. */
export function browserLocale(languages: readonly string[] | undefined): Locale {
  const first = languages?.[0]?.toLowerCase() ?? '';
  return first === 'vi' || first.startsWith('vi-') ? 'vi' : 'en';
}

export function isLocale(value: unknown): value is Locale {
  return value === 'en' || value === 'vi';
}

/** A number with fixed decimals: "3.4" in English, "3,4" in Vietnamese. Never "-0". */
export function formatNumber(value: number, decimals: number, locale: Locale): string {
  const text = format(value, decimals);
  return locale === 'vi' ? text.replace('.', ',') : text;
}

/** The space between groups of three digits: a narrow no-break space (U+202F), as SI writes it. */
export const THOUSANDS = '\u202f';

/**
 * A count (vertices, triangles, ms) as a whole number, with a narrow space between groups of three
 * digits from 1 000 (ticket 62): "1 509" in both languages, so it is not read as a decimal ("1.509"
 * is 1,509 in Vietnamese and 1.509 in English).
 */
export function formatCount(value: number): string {
  const text = String(Math.round(Math.abs(value)));
  const grouped = text.length > 3 ? text.replace(/\B(?=(\d{3})+$)/g, THOUSANDS) : text;
  return value < 0 && Math.round(value) !== 0 ? `−${grouped}` : grouped;
}

/** A number as it is (the shortest text that gives it back): "0.01" in English, "0,01" in Vietnamese. */
export function formatPlain(value: number, locale: Locale): string {
  const text = Object.is(value, -0) ? '0' : String(value);
  return locale === 'vi' ? text.replace('.', ',') : text;
}

export type MessageValue = string | number;
export type MessageValues = Readonly<Record<string, MessageValue>>;

/**
 * Fills `{name}` and `{name|one|other}` in `template` (see the module notes). A name without a
 * value stays as it is, so a missing value shows in a test.
 */
export function interpolate(template: string, values: MessageValues | undefined, locale: Locale): string {
  if (!values) return template;
  return template.replace(/\{(\w+)(?:\|([^|{}]*)\|([^|{}]*))?\}/g, (whole, name: string, one?: string, other?: string) => {
    const value = values[name];
    if (value === undefined) return whole;
    if (one !== undefined) return value === 1 ? one : (other ?? '');
    return typeof value === 'number' ? formatPlain(value, locale) : value;
  });
}

const en = {
  'ui.messages': 'Messages',
  'ui.closeMessage': 'Close message',
  'ui.cancel': 'Cancel',
  'ui.properties': 'Properties',
  'ui.more': 'More',
  'ui.selectOption': 'Select an option',
  'ui.search': 'Search',
  'ui.noMatch': 'No option has "{query}".',
  'ui.fits': 'Fits',
  'ui.tight': 'Tight',
  'ui.tooTight': 'Too tight',
  'ui.opening': '{name} starts',
  'ui.splashLine': 'Draft the pattern. Sew it. See it drape.',
} as const;

export type UiTextKey = keyof typeof en;

const vi: Record<UiTextKey, string> = {
  'ui.messages': 'Thông báo',
  'ui.closeMessage': 'Đóng thông báo',
  'ui.cancel': 'Huỷ',
  'ui.properties': 'Thuộc tính',
  'ui.more': 'Lệnh khác',
  'ui.selectOption': 'Chọn một mục',
  'ui.search': 'Tìm',
  'ui.noMatch': 'Không có mục nào có "{query}".',
  'ui.fits': 'Vừa',
  'ui.tight': 'Chật',
  'ui.tooTight': 'Quá chật',
  'ui.opening': 'Đang mở {name}',
  'ui.splashLine': 'Vẽ rập. May rập. Xem vải rủ.',
};

/** The built-in texts of the components, by language (tests check that both have every key). */
export const uiCatalogs: Readonly<Record<Locale, Readonly<Record<UiTextKey, string>>>> = { en, vi };

/** A built-in text of the components in `locale`. */
export function uiText(locale: Locale, key: UiTextKey, values?: MessageValues): string {
  return interpolate(uiCatalogs[locale][key], values, locale);
}
