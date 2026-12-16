import type { HTMLButtonAttributes } from 'svelte/elements';
import type { IconComponent } from '../types.js';
interface Props extends Omit<HTMLButtonAttributes, 'children'> {
    icon: IconComponent;
    /** A short verb or verb + noun: "Undo", "Add notch". */
    label: string;
    shortcut?: string;
    variant?: 'default' | 'ghost' | 'primary' | 'danger';
    pressed?: boolean;
    tooltipSide?: 'top' | 'right' | 'bottom' | 'left';
}
/** A command shown as an icon only. `label` is its accessible name and its tooltip, with the shortcut. */
declare const IconButton: import("svelte").Component<Props, {}, "">;
type IconButton = ReturnType<typeof IconButton>;
export default IconButton;
