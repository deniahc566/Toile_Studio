import type { HTMLButtonAttributes } from 'svelte/elements';
interface Props extends Omit<HTMLButtonAttributes, 'children' | 'color'> {
    /** Any CSS color. This is fabric data, not a token. */
    color: string;
    /** "Navy 19-3933". */
    name: string;
    pressed?: boolean;
}
/** A colorway or fabric color. The name (with its code) is the accessible name and the tooltip. */
declare const ColorSwatch: import("svelte").Component<Props, {}, "">;
type ColorSwatch = ReturnType<typeof ColorSwatch>;
export default ColorSwatch;
