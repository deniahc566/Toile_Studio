interface Props {
    checked?: boolean;
    label: string;
    disabled?: boolean;
    id?: string;
    onchange?: (checked: boolean) => void;
    class?: string;
}
/** An on/off setting that applies at once: "Show seam allowance". The label says what is on. */
declare const Toggle: import("svelte").Component<Props, {}, "checked">;
type Toggle = ReturnType<typeof Toggle>;
export default Toggle;
