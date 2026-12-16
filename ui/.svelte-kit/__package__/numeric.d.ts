/**
 * Number entry for Toile fields.
 *
 * People type values the way a pattern maker writes them: `412`, `412.5`, `412,5`, `400+12`,
 * `2*206`, `16in`, `41.2cm`. `evaluate` reads such text and gives the value in the field's unit,
 * or `null` if the text is not a value. It uses no `eval`.
 */
/** Reads an arithmetic value. `unit` is the field's unit; other length units are converted to it. */
export declare function evaluate(text: string, unit?: string): number | null;
/** Number of decimals that a step needs: 1 → 0, 0.5 → 1, 0.25 → 2. */
export declare function decimalsOf(step: number): number;
/** Rounds in decimal, so 1.005 → 1.01 (a plain `Math.round(v * 100) / 100` gives 1). */
export declare function roundTo(value: number, decimals: number): number;
export declare function clamp(value: number, min?: number, max?: number): number;
/** Fixed decimals, never "-0". */
export declare function format(value: number, decimals: number): string;
