import type { Snippet } from 'svelte';
interface Props {
    title: string;
    open?: boolean;
    level?: 2 | 3 | 4;
    children?: Snippet;
}
/**
 * A titled block of properties that opens and closes: "Piece", "Fabric", "Simulation". The title is a
 * heading (h3 by default), so a screen reader can move between sections.
 */
declare const InspectorSection: import("svelte").Component<Props, {}, "open">;
type InspectorSection = ReturnType<typeof InspectorSection>;
export default InspectorSection;
