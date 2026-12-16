import type { Snippet } from 'svelte';
interface Item {
    label: string;
    value: string;
}
interface Props {
    state?: 'idle' | 'running' | 'settled' | 'error';
    /** "Drape active", "Drape settled", "Drape stopped. A seam is open." */
    stateLabel: string;
    items?: Item[];
    children?: Snippet;
    class?: string;
}
/**
 * The line at the bottom of the window: the drape state, then counts and measurements in mono.
 * Only the state is a live region; the numbers are not read out each time they change.
 */
declare const StatusBar: import("svelte").Component<Props, {}, "">;
type StatusBar = ReturnType<typeof StatusBar>;
export default StatusBar;
