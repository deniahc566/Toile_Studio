import { getContext, setContext } from 'svelte';
const SETTINGS = Symbol('toile.settings');
const PROP = Symbol('toile.prop');
export function setToileSettings(settings) {
    setContext(SETTINGS, settings);
}
/** The theme and density of the nearest ToileProvider, or undefined outside one. */
export function getToileSettings() {
    return getContext(SETTINGS);
}
export function setPropContext(ctx) {
    setContext(PROP, ctx);
}
export function getPropContext() {
    return getContext(PROP);
}
