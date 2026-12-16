import type { Snippet } from 'svelte';
import type { HTMLButtonAttributes } from 'svelte/elements';
import type { IconComponent } from '../types.js';
interface Props extends HTMLButtonAttributes {
    variant?: 'default' | 'primary' | 'ghost' | 'danger';
    icon?: IconComponent;
    /** A toggle command: true or false sets aria-pressed. */
    pressed?: boolean;
    ref?: HTMLButtonElement | null;
    children?: Snippet;
}
/**
 * A command. Label it with a verb and a noun in sentence case: "Sew edges", "Export pattern".
 * Use `primary` for the one main command of a view, `danger` for a command that deletes.
 */
declare const Button: import("svelte").Component<Props, {}, "ref">;
type Button = ReturnType<typeof Button>;
export default Button;
