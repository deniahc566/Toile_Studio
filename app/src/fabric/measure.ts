// Measure a fabric (ticket 26): pure helpers for MeasureFabricDialog and the Fabric section. The
// engine converts the measurements (toile_engine::measure, `measureFabric()` in wasm); this file
// only holds the form's defaults and the text.
import { locale, num } from '../i18n/i18n.svelte.js';
import type {
  FabricMeasurements,
  FabricProperties,
  MeasuredValues,
  MeasurementField,
} from '../generated/toile_web.js';

/** The mass for the warp and weft strips, g: 100 gf/cm on a 5 cm strip (toile_engine::measure::STRETCH_MASS). */
export const STRETCH_MASS = 500;
/** The mass for the bias strip, g: 5 gf/cm on a 5 cm strip (BIAS_MASS). */
export const BIAS_MASS = 25;
/** The distance between the marks without the mass, mm (MARK_DISTANCE). */
export const MARK_DISTANCE = 100;
/** The fabric type of a new measurement. */
export const DEFAULT_TYPE = 'medium-woven';

/** The day of `date` in local time, YYYY-MM-DD. */
export function isoDate(date: Date): string {
  const two = (n: number) => String(n).padStart(2, '0');
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}

/** A YYYY-MM-DD day for people: "16 Dec 2026" (in the browser's language). */
export function formatDate(iso: string): string {
  const [year, month, day] = iso.split('-').map(Number);
  if (!year || !month || !day) return iso;
  return new Intl.DateTimeFormat(locale(), { dateStyle: 'medium' }).format(new Date(year, month - 1, day));
}

/** A new form: the masses of the method, nothing measured yet (0). */
export function newMeasurements(date: string, fabricType = DEFAULT_TYPE): FabricMeasurements {
  return {
    date,
    fabricType,
    square: 0,
    overhangWarp: 0,
    overhangWeft: 0,
    stretchWarp: { mass: STRETCH_MASS, length: 0 },
    stretchWeft: { mass: STRETCH_MASS, length: 0 },
    bias: { mass: BIAS_MASS, length: 0 },
  };
}

/** The field of each measurement, in form order (the first problem gets the focus). */
export const FIELDS: MeasurementField[] = [
  'square',
  'overhangWarp',
  'overhangWeft',
  'stretchWarpMass',
  'stretchWeftMass',
  'stretchWarpLength',
  'stretchWeftLength',
  'biasMass',
  'biasLength',
];

/** A load in N/m as gf/cm (the unit of the method: 500 g on 5 cm is 100 gf/cm). */
export function gfPerCm(load: number): number {
  return load / (9.80665e-3 / 1e-2);
}

/** A number with `digits` decimals in the language in use, or an em dash if there is none. */
export function fixed(value: number | null | undefined, digits: number): string {
  return value == null ? '—' : num(value, digits);
}

/** A strain (0.03) as a percent with 2 decimals ("3.00", "3,00" in Vietnamese), or an em dash. */
export function percent(strain: number | null | undefined): string {
  return strain == null ? '—' : num(strain * 100, 2);
}

/** The values that the measurements give, as FabricProperties without thickness and friction (null if one is missing). */
export function measuredProperties(values: MeasuredValues): Omit<FabricProperties, 'thickness' | 'friction'> | null {
  const { density, bendWarp, bendWeft, stretchWarp, stretchWeft, shear } = values;
  if (density == null || bendWarp == null || bendWeft == null || stretchWarp == null || stretchWeft == null || shear == null) return null;
  if (values.problems.length > 0) return null;
  return { density, bendWarp, bendWeft, stretchWarp, stretchWeft, shear };
}

/** True if a fabric's values are not the ones its measurements give: the user changed them in the inspector. */
export function changedSinceMeasured(properties: FabricProperties, values: MeasuredValues): boolean {
  const measured = measuredProperties(values);
  if (!measured) return false;
  return (Object.keys(measured) as (keyof typeof measured)[]).some(
    (key) => Math.abs(properties[key] - measured[key]) > 1e-9 * Math.max(1, Math.abs(measured[key])),
  );
}
