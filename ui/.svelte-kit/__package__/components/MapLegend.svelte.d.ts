interface Bin {
    kind: 'ok' | 'tight' | 'over';
    label: string;
}
interface Props {
    title: string;
    mode?: 'continuous' | 'fit';
    unit?: string;
    min?: number;
    max?: number;
    /** Number of values under the bar. */
    ticks?: number;
    precision?: number;
    bins?: Bin[];
    class?: string;
}
/**
 * The key of a 3D map. `continuous`: the perceptual color scale with numbers (strain, stress, pressure).
 * `fit`: three fit levels told apart by hatching and lightness, not by red and green.
 */
declare const MapLegend: import("svelte").Component<Props, {}, "">;
type MapLegend = ReturnType<typeof MapLegend>;
export default MapLegend;
