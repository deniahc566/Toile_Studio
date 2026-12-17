import { getContext, setContext } from 'svelte';
import { formatNumber, uiText, type Locale, type MessageValues, type UiTextKey } from './i18n.js';

export type Theme = 'dark' | 'light';
export type Density = 'compact' | 'touch';
export type DensitySetting = 'auto' | Density;

export interface ToileSettings {
  theme: Theme;
  density: DensitySetting;
  /** The density in use: `auto` resolves to touch on a coarse pointer (finger), else compact. */
  readonly resolvedDensity: Density;
  /** The language of the interface (ticket 39). */
  readonly locale: Locale;
}

const SETTINGS = Symbol('toile.settings');
const PROP = Symbol('toile.prop');

export function setToileSettings(settings: ToileSettings): void {
  setContext(SETTINGS, settings);
}

/** The theme and density of the nearest ToileProvider, or undefined outside one. */
export function getToileSettings(): ToileSettings | undefined {
  return getContext<ToileSettings | undefined>(SETTINGS);
}

/** A component's built-in texts and numbers in the language of the nearest ToileProvider. */
export interface UiText {
  /** A built-in text ("Close message"), with its values. */
  text(key: UiTextKey, values?: MessageValues): string;
  /** A number with fixed decimals: "3.4", or "3,4" in Vietnamese. */
  number(value: number, decimals: number): string;
}

/**
 * The built-in texts and the number format of the nearest ToileProvider's language (English
 * outside one). The language is read at each call, so a template that calls them follows a
 * change. Call it in a component's script.
 */
export function getUiText(): UiText {
  const settings = getToileSettings();
  const locale = (): Locale => settings?.locale ?? 'en';
  return {
    text: (key, values) => uiText(locale(), key, values),
    number: (value, decimals) => formatNumber(value, decimals, locale()),
  };
}

export interface PropContext {
  /** id of the inspector row's label, so a field inside the row gets its name. */
  labelId: string;
}

export function setPropContext(ctx: PropContext): void {
  setContext(PROP, ctx);
}

export function getPropContext(): PropContext | undefined {
  return getContext<PropContext | undefined>(PROP);
}
