import type { HTMLInputAttributes } from 'svelte/elements';
type Axis = 'warp' | 'weft' | 'bias';
interface Props extends Omit<HTMLInputAttributes, 'value' | 'min' | 'max' | 'step' | 'type' | 'onchange' | 'oninput'> {
    value?: number;
    min?: number;
    max?: number;
    step?: number;
    /** Decimals shown. Default: the decimals of `step`. */
    precision?: number;
    /** mm, cm, in, %, °. Other length units that people type are converted to it. */
    unit?: string;
    /** Short label on the scrub handle: "W", "H", "X". */
    label?: string;
    /** Colors the label dot: warp (cobalt), weft (orange), bias (violet). */
    axis?: Axis;
    /** Called each time the value changes (key, scrub, Enter, blur). */
    onchange?: (value: number) => void;
}
/**
 * A measurement. Type a value or an expression (`400+12`, `16in`, `41.2cm`), drag the label to scrub,
 * or use the arrow keys: Shift × 10, Alt × 0.1, Page Up and Page Down × 10. Enter applies the value,
 * Escape puts back the last one.
 */
declare const NumberField: import("svelte").Component<Props, {}, "value">;
type NumberField = ReturnType<typeof NumberField>;
export default NumberField;
