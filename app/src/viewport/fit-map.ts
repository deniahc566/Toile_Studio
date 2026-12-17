// The fit map of the 3D view (ticket 33): the legend's levels from the engine's one table
// (fitMapScale(), toile_render::FIT_SCALE), and the browser test's hook (window.__toileFitMap).
import type { FitMapScale, FitMapStrip } from '../generated/toile_web.js';
import { t } from '../i18n/i18n.svelte.js';
import { formatPlain, type Locale } from '@toile/ui';

export interface FitBin {
  kind: 'ok' | 'tight' | 'over';
  label: string;
  /** The values of the level. */
  range: string;
}

/** The legend's fit levels, with their values in %, in the language in use. */
export function fitBins(scale: FitMapScale, locale: Locale): FitBin[] {
  const n = (value: number) => formatPlain(Math.round(value * 10) / 10, locale);
  return [
    { kind: 'ok', label: t('fit.fits'), range: t('fit.less', { value: n(scale.tight) }) },
    { kind: 'tight', label: t('fit.tight'), range: t('fit.between', { low: n(scale.tight), high: n(scale.over) }) },
    { kind: 'over', label: t('fit.tooTight'), range: t('fit.more', { value: n(scale.over) }) },
  ];
}

/** The level of a strain (%), as the 3D view shows it. */
export function fitLevel(scale: FitMapScale, strain: number): FitBin['kind'] {
  return strain >= scale.over ? 'over' : strain >= scale.tight ? 'tight' : 'ok';
}

/** The part of the wasm ViewportCanvas that the test hook uses. */
export interface FitMapCanvas {
  readonly fitMap: boolean;
  /** Where the cloth is simulated: on the GPU (WebGPU) or in the cloth worker (ticket 41). */
  readonly solver: 'gpu' | 'cpu';
  readClothPositions(): Promise<Float32Array>;
  readClothStrains(): Promise<Float32Array>;
  clothStrainReference(positions: Float32Array): Float32Array;
  clothScreenPoints(positions: Float32Array): Float32Array;
  clothSlots(): Float32Array;
  fitMapStrip(warp: number, weft: number, grainDegrees: number, ramp: boolean): Promise<FitMapStrip>;
}

/** The cloth's strain now (window.__toileFitMap.cloth). */
export interface ClothStrain {
  /** The map is on in the canvas. */
  on: boolean;
  /** Per slot: the GPU's strain and the CPU reference's at the same positions, %. */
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
    /** The GPU and the CPU strain of the cloth at its positions now. */
    cloth: async (): Promise<ClothStrain> => {
      const c = current();
      let positions: Float32Array;
      let gpu: Float32Array;
      if (c.solver === 'gpu') {
        // Both reads go out in this task, before an animation frame can step the cloth: they see
        // the same positions (awaited one after the other, a frame could step between them).
        [positions, gpu] = await Promise.all([c.readClothPositions(), c.readClothStrains()]);
      } else {
        // On the CPU (ticket 41) the strains are those of the frame shown, and the worker's
        // positions come with the frames sent before them: read the positions first.
        positions = await c.readClothPositions();
        gpu = await c.readClothStrains();
      }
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
