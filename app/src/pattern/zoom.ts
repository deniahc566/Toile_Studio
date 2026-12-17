import { num } from '../i18n/i18n.svelte.js';

/** The zoom for the status bar: "145 %", or "8.5 %" below 10 % ("8,5 %" in Vietnamese). */
export function formatZoom(zoom: number): string {
  const percent = zoom * 100;
  return `${percent < 10 ? num(percent, 1) : Math.round(percent).toString()} %`;
}
