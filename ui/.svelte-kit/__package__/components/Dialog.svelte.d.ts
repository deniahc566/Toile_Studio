import type { Snippet } from 'svelte';
import { Dialog } from 'bits-ui';
import type { TriggerProps } from '../types.js';
interface Props {
    open?: boolean;
    title: string;
    /** One STE sentence under the title. */
    description?: string;
    trigger?: Snippet<[TriggerProps]>;
    children?: Snippet;
    footer?: Snippet;
}
/**
 * A window over the app for a task that needs a few fields: "Export pattern", "Add avatar". The title
 * says the task. Put the commands in `footer`, the main one last. For a question before a command that
 * deletes, use ConfirmDialog.
 */
declare const Dialog: import("svelte").Component<Props, {}, "open">;
type Dialog = ReturnType<typeof Dialog>;
export default Dialog;
