// Measurements as the inspector shows them, in the language in use (ticket 39: "412,5 mm" in
// Vietnamese). The engine gives mm and mm². Files keep a decimal point: not these.
import { num } from './i18n/i18n.svelte.js';

/** "412.5 mm": one decimal. */
export function formatLength(mm: number): string {
  return `${num(mm, 1)} mm`;
}

/** "740.0 cm²": pattern pieces are easier to read in cm² than in mm². */
export function formatArea(mm2: number): string {
  return `${num(mm2 / 100, 1)} cm²`;
}

/** "Add piece" -> "add piece", for "Undo add piece". */
export function lowerFirst(text: string): string {
  return text.charAt(0).toLowerCase() + text.slice(1);
}
