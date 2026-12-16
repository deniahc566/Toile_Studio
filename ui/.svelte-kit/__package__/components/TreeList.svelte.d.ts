import type { IconComponent } from '../types.js';
export interface TreeNode {
    id: string;
    label: string;
    icon?: IconComponent;
    /** Short data at the right, in mono: "S2", "412 mm". */
    meta?: string;
    children?: TreeNode[];
}
interface Props {
    items: TreeNode[];
    selected?: string[];
    expanded?: string[];
    /** Accessible name: "Pieces". */
    label: string;
    /** Enter or double click on a row. */
    onactivate?: (id: string) => void;
    class?: string;
}
/**
 * The pieces, seams or layers of a garment as a tree. Click selects; Shift-click selects a range;
 * Cmd/Ctrl-click adds or removes one. Keys: arrows move (Shift extends the selection, Cmd/Ctrl moves
 * without selecting), Right opens, Left closes or goes to the parent, Home and End, Space selects,
 * Enter activates.
 */
declare const TreeList: import("svelte").Component<Props, {}, "selected" | "expanded">;
type TreeList = ReturnType<typeof TreeList>;
export default TreeList;
