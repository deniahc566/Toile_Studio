import type { IconComponent } from '../types.js';
interface Item {
    value: string;
    label: string;
    icon?: IconComponent;
    /** Show the icon only. The label is then the accessible name. */
    iconOnly?: boolean;
    disabled?: boolean;
}
interface Props {
    items: Item[];
    value?: string;
    /** Accessible name of the group: "View". */
    label: string;
    disabled?: boolean;
    onchange?: (value: string) => void;
    class?: string;
}
/**
 * One choice from two to five options that are always visible: "2D | 3D | Both". There is always one
 * choice; a click on the current choice does not clear it.
 */
declare const SegmentedControl: import("svelte").Component<Props, {}, "value">;
type SegmentedControl = ReturnType<typeof SegmentedControl>;
export default SegmentedControl;
