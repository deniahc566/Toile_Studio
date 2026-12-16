import type { Snippet } from 'svelte';
import { ContextMenu } from 'bits-ui';
interface Props {
    open?: boolean;
    /** The area that opens the menu. */
    children: Snippet;
    menu: Snippet;
    class?: string;
    disabled?: boolean;
}
/**
 * Commands for the thing under the pointer. Opens on right click, on long press (500 ms) with a finger
 * or Apple Pencil, and on Shift + F10 or the Menu key when the area has focus. Put MenuItem in `menu`.
 * Every command here must also be in the menu bar or the inspector.
 */
declare const ContextMenu: import("svelte").Component<Props, {}, "open">;
type ContextMenu = ReturnType<typeof ContextMenu>;
export default ContextMenu;
