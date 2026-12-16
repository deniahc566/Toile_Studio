import type { Snippet } from 'svelte';
import { Tooltip } from 'bits-ui';
import type { TriggerProps } from '../types.js';
interface Props {
    text: string;
    shortcut?: string;
    side?: 'top' | 'right' | 'bottom' | 'left';
    disabled?: boolean;
    trigger: Snippet<[TriggerProps]>;
}
/**
 * The name of a control, and its shortcut, on hover or keyboard focus. Write the command name, or one
 * STE sentence. The trigger snippet gets the props to spread on the element.
 *
 * <Tooltip text="Add a notch" shortcut="N">
 *   {#snippet trigger(props)}<Button {...props}>…</Button>{/snippet}
 * </Tooltip>
 */
declare const Tooltip: import("svelte").Component<Props, {}, "">;
type Tooltip = ReturnType<typeof Tooltip>;
export default Tooltip;
