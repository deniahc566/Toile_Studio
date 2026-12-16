import { Select } from 'bits-ui';
interface Item {
    value: string;
    label: string;
    disabled?: boolean;
}
interface Props {
    items: Item[];
    value?: string;
    label?: string;
    /** Shown when nothing is selected: "Select a fabric". */
    placeholder?: string;
    disabled?: boolean;
    onchange?: (value: string) => void;
    class?: string;
}
/** One choice from a list that is too long for a segmented control: a fabric, a size, an avatar. */
declare const Select: import("svelte").Component<Props, {}, "value">;
type Select = ReturnType<typeof Select>;
export default Select;
