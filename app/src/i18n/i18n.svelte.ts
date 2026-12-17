// The language of the interface (ticket 39): English or Vietnamese. Every text for the user comes
// from the catalogs `en.ts` and `vi.ts` by its key; the engine gives its messages as a key and
// values (`EngineMessage`). The first start follows the browser's language; the choice is kept on
// this device (localStorage), and `<html lang>` follows it (ToileProvider).
//
// `t()` reads the language, so a component that calls it in its template or in a `$derived` shows
// the new language at once. A text that the app keeps (a toast, a default name) is made in the
// language of the moment it is made.
import { browserLocale, formatCount, formatNumber, formatPlain, interpolate, isLocale, type Locale, type MessageValues } from '@toile/ui';
import { en, type MessageKey } from './en.js';
import { vi } from './vi.js';
import { localMemory, type Memory } from '../pwa/persistence.svelte.js';

export type { MessageKey } from './en.js';
export type { Locale } from '@toile/ui';

export const LOCALE_KEY = 'toile.locale';

export const catalogs: Readonly<Record<Locale, Readonly<Record<MessageKey, string>>>> = { en, vi };

class LocaleState {
  current: Locale = $state('en');
}

const state = new LocaleState();

/** The language in use. */
export function locale(): Locale {
  return state.current;
}

/** The saved language, else the browser's (the first start). */
export function startLocale(
  memory: Memory | null = typeof window === 'undefined' ? null : localMemory(),
  languages: readonly string[] | undefined = typeof navigator === 'undefined' ? undefined : navigator.languages,
): Locale {
  let saved: string | null = null;
  try {
    saved = memory?.getItem(LOCALE_KEY) ?? null;
  } catch {
    // No localStorage: the browser's language.
  }
  state.current = isLocale(saved) ? saved : browserLocale(languages);
  return state.current;
}

/** Changes the language and keeps the choice on this device (if it can). */
export function setLocale(next: Locale, memory: Memory | null = typeof window === 'undefined' ? null : localMemory()): void {
  state.current = next;
  try {
    memory?.setItem(LOCALE_KEY, next);
  } catch {
    // No localStorage or it is full: the language stays for this session.
  }
}

/** The text of `key` in the language in use, with its values. */
export function t(key: MessageKey, values?: MessageValues): string {
  const current = state.current;
  return interpolate(catalogs[current][key], values, current);
}

/** True if `key` is a key of the catalogs. */
export function hasKey(key: string): key is MessageKey {
  return Object.hasOwn(en, key);
}

/** A message of the engine (ticket 39): a key and its values. A value is a number, a text or another key. */
export interface EngineMessage {
  key: string;
  values?: Readonly<Record<string, number | string | { key: string }>>;
}

/** The text of a key that the engine gives; the key itself if the catalogs do not have it (a test finds that). */
function engineKeyText(key: string): string {
  return hasKey(key) ? catalogs[state.current][key] : key;
}

/** The text of a message of the engine, in the language in use. */
export function engineText(message: EngineMessage): string {
  const values: Record<string, string | number> = {};
  for (const [name, value] of Object.entries(message.values ?? {})) {
    values[name] = typeof value === 'object' ? engineKeyText(value.key) : value;
  }
  return interpolate(engineKeyText(message.key), values, state.current);
}

/** The name of a placement point of the avatar by its key ("torso-front": "Front torso"; the catalogs' `placementPoint.<key>`). */
export function placementPointName(key: string): string {
  return engineKeyText(`placementPoint.${key}`);
}

/** The engine's message in an error that it threw (a refused command, a file that does not open), or null. */
export function engineMessage(error: unknown): EngineMessage | null {
  if (typeof error !== 'object' || error === null) return null;
  const { key, values } = error as { key?: unknown; values?: unknown };
  if (typeof key !== 'string') return null;
  return { key, values: typeof values === 'object' && values !== null ? (values as EngineMessage['values']) : {} };
}

/**
 * The text for the user of an error: the engine's message in the language in use, else the text
 * of `fallback`. An error without an engine message is for the console (its text is English).
 */
export function errorText(error: unknown, fallback: MessageKey): string {
  const message = engineMessage(error);
  return message ? engineText(message) : t(fallback);
}

/**
 * Why something failed, for the user in the language in use: the engine's message, an error whose
 * message is a key of the catalogs (the storage's errors, `storage/opfs-store.ts`), else a general
 * text (the error's own text is English, for the console).
 */
export function reasonOf(error: unknown): string {
  const message = engineMessage(error);
  if (message) return engineText(message);
  const text = error instanceof Error ? error.message : String(error);
  if (hasKey(text)) return t(text);
  console.warn(error);
  return t('storage.failed');
}

/** A number as it is in the language in use: "0.15" or "0,15" (a typed measurement). Not for files. */
export function plain(value: number): string {
  return formatPlain(value, state.current);
}

/** A number with fixed decimals in the language in use: "3.4" or "3,4". Not for files. */
export function num(value: number, decimals: number): string {
  return formatNumber(value, decimals, state.current);
}

/** A count as a whole number with a narrow space between groups of three digits: "1 509" (ticket 62). Not for files. */
export function count(value: number): string {
  return formatCount(value);
}
