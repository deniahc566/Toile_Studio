interface Props {
    value?: number;
    min?: number;
    max?: number;
    step?: number;
    label?: string;
    unit?: string;
    disabled?: boolean;
    onchange?: (value: number) => void;
    class?: string;
}
/**
 * A value in a range where the exact number matters less than the feel: opacity, light, playback speed.
 * For measurements use NumberField.
 */
declare const Slider: import("svelte").Component<Props, {}, "value">;
type Slider = ReturnType<typeof Slider>;
export default Slider;
