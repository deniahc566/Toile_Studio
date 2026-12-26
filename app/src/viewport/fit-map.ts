// The fit map of the 3D view (ticket 33): the legend's levels from the engine's one table
// (fitMapScale(), toile_render::FIT_SCALE), and the browser test's hook (window.__toileFitMap).
import type { ClothFit, FitMapScale, FitMapStrip, ProjectSnapshot } from '../generated/toile_web.js';
import { plain, t } from '../i18n/i18n.svelte.js';

/**
 * Which fabrics the pieces that are worn have (the shown design's, or all without one): a knit
 * with a stretch limit, and any other.
 */
export function wornStretch(project: ProjectSnapshot | null | undefined): { knit: boolean; woven: boolean } {
  if (!project) return { knit: false, woven: true };
  const shown = project.designs.find((d) => d.shown);
  const worn = new Set(project.pieces.filter((p) => !shown || shown.pieces.includes(p.id)).map((p) => p.fabric));
  const limited = new Set(project.fabrics.filter((f) => (f.properties.stretchLimit ?? 0) > 0).map((f) => f.id as number | null));
  const list = [...worn].map((id) => limited.has(id ?? null));
  return { knit: list.includes(true), woven: list.length === 0 || list.includes(false) };
}

export interface FitBin {
  kind: 'ok' | 'tight' | 'over';
  /** The values of the level (MapLegend names the level by its kind). */
  range: string;
}

/**
 * The legend's fit levels with their values in %, in the language in use: of the strain, or for a
 * knit (v2 ticket 37) of the share of its stretch limit that it uses.
 */
export function fitBins(all: FitMapScale, knit = false): FitBin[] {
  const scale = knit ? { tight: all.knitTight, over: all.knitOver } : all;
  const n = (value: number) => plain(Math.round(value * 10) / 10);
  return [
    { kind: 'ok', range: t('fit.less', { value: n(scale.tight) }) },
    { kind: 'tight', range: t('fit.between', { low: n(scale.tight), high: n(scale.over) }) },
    { kind: 'over', range: t('fit.more', { value: n(scale.over) }) },
  ];
}

/** The level of a strain (%), as the 3D view shows it. */
export function fitLevel(scale: FitMapScale, value: number): FitBin['kind'] {
  const knit = value >= scale.knitOffset / 2;
  const [strain, tight, over] = knit ? [value - scale.knitOffset, scale.knitTight, scale.knitOver] : [value, scale.tight, scale.over];
  return strain >= over ? 'over' : strain >= tight ? 'tight' : 'ok';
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
