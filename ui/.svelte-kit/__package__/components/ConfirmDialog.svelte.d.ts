interface Props {
    open?: boolean;
    title: string;
    description: string;
    confirmLabel: string;
    cancelLabel?: string;
    tone?: 'primary' | 'danger';
    onconfirm?: () => void;
    oncancel?: () => void;
}
/**
 * A question before a command that cannot be undone, or that deletes work. The title says what happens
 * ("Delete the piece"), the description says the result, and the confirm label repeats the command
 * ("Delete piece"). Never "OK" or "Yes".
 */
declare const ConfirmDialog: import("svelte").Component<Props, {}, "open">;
type ConfirmDialog = ReturnType<typeof ConfirmDialog>;
export default ConfirmDialog;
