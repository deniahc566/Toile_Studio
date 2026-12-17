import { getContext, setContext } from 'svelte';
import type { Locale } from './i18n.js';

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

/** The language of the nearest ToileProvider (English outside one), read when it is called. Call it in a component's script. */
export function getLocale(): () => Locale {
  const settings = getToileSettings();
  return () => settings?.locale ?? 'en';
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
