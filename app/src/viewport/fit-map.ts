// The fit map of the 3D view (ticket 33): the legend's levels from the engine's one table
// (fitMapScale(), toile_render::FIT_SCALE), and the browser test's hook (window.__toileFitMap).
import type { ClothFit, FitMapScale, FitMapStrip } from '../generated/toile_web.js';
import { locale, plain, t } from '../i18n/i18n.svelte.js';
import { uiText } from '@toile/ui';

export interface FitBin {
  kind: 'ok' | 'tight' | 'over';
  label: string;
  /** The values of the level. */
  range: string;
}

/** The legend's fit levels (their names are the ones of @toile/ui's MapLegend), with their values in %, in the language in use. */
export function fitBins(scale: FitMapScale): FitBin[] {
  const n = (value: number) => plain(Math.round(value * 10) / 10);
  return [
    { kind: 'ok', label: uiText(locale(), 'ui.fits'), range: t('fit.less', { value: n(scale.tight) }) },
    { kind: 'tight', label: uiText(locale(), 'ui.tight'), range: t('fit.between', { low: n(scale.tight), high: n(scale.over) }) },
    { kind: 'over', label: uiText(locale(), 'ui.tooTight'), range: t('fit.more', { value: n(scale.over) }) },
  ];
}

/** The level of a strain (%), as the 3D view shows it. */
export function fitLevel(scale: FitMapScale, strain: number): FitBin['kind'] {
  return strain >= scale.over ? 'over' : strain >= scale.tight ? 'tight' : 'ok';
}

/** The part of the wasm ViewportCanvas that the test hook uses. */
export interface FitMapCanvas {
  readonly fitMap: boolean;
  readClothFit(): Promise<ClothFit>;
  clothStrainReference(positions: Float32Array): Float32Array;
  clothScreenPoints(positions: Float32Array): Float32Array;
  clothSlots(): Float32Array;
  fitMapStrip(warp: number, weft: number, grainDegrees: number, ramp: boolean): Promise<FitMapStrip>;
}

/** The cloth's strain now (window.__toileFitMap.cloth). */
export interface ClothStrain {
  /** The map is on in the canvas. */
  on: boolean;
  /** Per slot: the strain that the map draws (the GPU's kernel; without WebGPU, the page's) and the CPU reference's of the positions it is of, %. */
  gpu: number[];
  cpu: number[];
  /** Per slot: where it is on the canvas (CSS px), x and y, and its distance to the eye (m). */
  screen: number[];
  /** Per slot: its pattern x and y (mm) and its piece's index in the cloth. */
  pattern: number[];
}

/** The browser test's hook (not used by the UI). */
export function fitMapTestHook(canvas: () => FitMapCanvas | null) {
  const current = () => {
    const c = canvas();
    if (!c) throw new Error('No 3D view');
    return c;
  };
  return {
    /** What the map draws of the cloth now, and the CPU reference's strain of the same positions. */
    cloth: async (): Promise<ClothStrain> => {
      const c = current();
      const { positions, strains: gpu } = await c.readClothFit();
      return {
        on: c.fitMap,
        gpu: [...gpu],
        cpu: [...c.clothStrainReference(positions)],
        screen: [...c.clothScreenPoints(positions)],
        pattern: [...c.clothSlots()],
      };
    },
    /** A known stretched strip on the GPU and the CPU (see fitMapStrip). */
    strip: (warp: number, weft: number, grainDegrees: number, ramp: boolean): Promise<FitMapStrip> => current().fitMapStrip(warp, weft, grainDegrees, ramp),
  };
}
