import type { Snippet } from 'svelte';
type $$ComponentProps = {
    label: string;
    pair?: boolean;
    children?: Snippet;
};
/**
 * One row of the inspector: a label and its control. A NumberField, Select, Slider or TextField in the
 * row takes the label as its accessible name. `pair` puts two fields side by side: give each an axis
 * dot and an aria-label ("Width"), and put the unit in the row label ("Size (mm)").
 */
declare const Prop: import("svelte").Component<$$ComponentProps, {}, "">;
type Prop = ReturnType<typeof Prop>;
export default Prop;
