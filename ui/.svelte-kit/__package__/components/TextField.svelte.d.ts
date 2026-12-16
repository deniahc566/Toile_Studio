import type { HTMLInputAttributes } from 'svelte/elements';
interface Props extends Omit<HTMLInputAttributes, 'value'> {
    value?: string;
    label?: string;
    help?: string;
    /** STE sentence that says what is wrong and what to do: "The name is empty. Type a name." */
    error?: string;
}
/** One line of text: a name, a search. `help` says what is valid; `error` replaces it and marks the field. */
declare const TextField: import("svelte").Component<Props, {}, "value">;
type TextField = ReturnType<typeof TextField>;
export default TextField;
