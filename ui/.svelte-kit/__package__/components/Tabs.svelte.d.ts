import type { Snippet } from 'svelte';
import { Tabs } from 'bits-ui';
interface Item {
    value: string;
    label: string;
    disabled?: boolean;
}
interface Props {
    items: Item[];
    value?: string;
    /** Accessible name of the tab list. */
    label: string;
    panel: Snippet<[string]>;
    onchange?: (value: string) => void;
    class?: string;
}
/**
 * Views of one thing that people switch between: Property, Fabric, Avatar. The `panel` snippet gets the
 * value of each tab and renders its content.
 */
declare const Tabs: import("svelte").Component<Props, {}, "value">;
type Tabs = ReturnType<typeof Tabs>;
export default Tabs;
