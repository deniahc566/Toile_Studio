// The number in the words of a fold line (v2 ticket 23): the tags on the pattern and the pattern
// PDF.
import { num } from '../i18n/i18n.svelte.js';

/** A fold angle without its sign (the words say the side), with a decimal only if it has one. */
export function foldDegrees(angle: number): string {
  const degrees = Math.abs(angle);
  return num(degrees, Number.isInteger(degrees) ? 0 : 1);
}
