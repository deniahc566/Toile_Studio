import type { Snippet } from 'svelte';
import type { TriggerProps } from '../types.js';
interface Props {
    open?: boolean;
    /** Accessible name of the default trigger (an icon button) and its tooltip. */
    label?: string;
    trigger?: Snippet<[TriggerProps]>;
    align?: 'start' | 'center' | 'end';
    side?: 'top' | 'right' | 'bottom' | 'left';
    children: Snippet;
}
/**
 * A list of commands that opens from a button. Put MenuItem, MenuGroup and MenuSeparator in it.
 *
 * <Menu label="More">
 *   <MenuItem label="Duplicate piece" shortcut="⌘D" onSelect={duplicate} />
 * </Menu>
 *
 * For your own trigger, use the `trigger` snippet and spread its props on a button.
 */
declare const Menu: import("svelte").Component<Props, {}, "open">;
type Menu = ReturnType<typeof Menu>;
export default Menu;
