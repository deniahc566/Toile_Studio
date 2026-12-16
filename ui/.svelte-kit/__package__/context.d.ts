export type Theme = 'dark' | 'light';
export type Density = 'compact' | 'touch';
export type DensitySetting = 'auto' | Density;
export interface ToileSettings {
    theme: Theme;
    density: DensitySetting;
    /** The density in use: `auto` resolves to touch on a coarse pointer (finger), else compact. */
    readonly resolvedDensity: Density;
}
export declare function setToileSettings(settings: ToileSettings): void;
/** The theme and density of the nearest ToileProvider, or undefined outside one. */
export declare function getToileSettings(): ToileSettings | undefined;
export interface PropContext {
    /** id of the inspector row's label, so a field inside the row gets its name. */
    labelId: string;
}
export declare function setPropContext(ctx: PropContext): void;
export declare function getPropContext(): PropContext | undefined;
