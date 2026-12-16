import { type ToastQueue } from '../toast.svelte.js';
type $$ComponentProps = {
    queue?: ToastQueue;
};
/**
 * Shows the messages from `toast()`. ToileProvider renders one; render it yourself only if you turn
 * that off. Screen readers hear each new message once (danger messages at once, the others politely).
 */
declare const Toaster: import("svelte").Component<$$ComponentProps, {}, "">;
type Toaster = ReturnType<typeof Toaster>;
export default Toaster;
