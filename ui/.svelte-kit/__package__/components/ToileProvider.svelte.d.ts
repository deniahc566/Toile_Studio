import type { Snippet } from 'svelte';
import { type DensitySetting, type Theme } from '../context.js';
interface Props {
    theme?: Theme;
    /** `auto` uses touch density on a coarse pointer (finger), compact density on a mouse or trackpad. */
    density?: DensitySetting;
    /** Show the messages from `toast()`. Default: true. */
    toaster?: boolean;
    children?: Snippet;
}
/**
 * Root of a Toile app. Sets the theme and the density on <html> (so menus and dialogs that open in a
 * portal get them too), gives tooltips their timing, and shows the messages from `toast()`.
 */
declare const ToileProvider: import("svelte").Component<Props, {}, "theme" | "density">;
type ToileProvider = ReturnType<typeof ToileProvider>;
export default ToileProvider;
