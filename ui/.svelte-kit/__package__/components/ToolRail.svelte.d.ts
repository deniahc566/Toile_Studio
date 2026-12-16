import type { IconComponent } from '../types.js';
export interface Tool {
    id: string;
    /** Verb or verb + noun: "Select", "Add notch". */
    label: string;
    icon: IconComponent;
    /** One key: "V". */
    shortcut?: string;
}
interface Props {
    tools: (Tool | 'separator')[];
    value?: string;
    /** Accessible name: "2D tools". */
    label: string;
    /** Listen for the tools' shortcut keys on the window. Default: true. */
    shortcuts?: boolean;
    onchange?: (id: string) => void;
    class?: string;
}
/**
 * The tools of the 2D or the 3D window, in a vertical bar. One tool is active. Arrow keys move between
 * tools; each tool's single-key shortcut selects it from anywhere outside a text field. Compact density
 * shows icons with tooltips; touch density also shows labels.
 */
declare const ToolRail: import("svelte").Component<Props, {}, "value">;
type ToolRail = ReturnType<typeof ToolRail>;
export default ToolRail;
