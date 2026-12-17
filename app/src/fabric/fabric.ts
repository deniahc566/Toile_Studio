// The fabric of the selected pieces in the inspector (ticket 18): pure helpers for FabricPanel.
import { fabricTypes, meshEdgeLimit as engineMeshEdgeLimit, type FabricPreset, type FabricProperties, type FabricSnapshot, type PieceSnapshot } from '../generated/toile_web.js';
import { engineText, t, type MessageKey } from '../i18n/i18n.svelte.js';

/** The name of a library preset in the language in use (ticket 39: the catalogs have it, `preset.<key>.name`). */
export function presetName(key: string): string {
  return engineText({ key: `preset.${key}.name` });
}

/**
 * The sources that several presets cite, by the name of their value in the texts (`{alam}` …, ticket
 * 45), and the knits' rule for their bending (ticket 64: `{fitted}` for a knit fitted to its
 * measured drape, `{fit}` for the others).
 */
const SOURCES = {
  alam: { key: 'source.alam2019' },
  knit: { key: 'source.us5427156' },
  jp: { key: 'source.jpH073590' },
  assefa: { key: 'source.assefa2020' },
  fitted: { key: 'source.knitFitted' },
  fit: { key: 'source.knitFit' },
  fast: { key: 'source.csiroFast' },
};

/** Where the values of a library preset come from, and which values are assumed (the catalogs' `preset.<key>.source` and `.assumed`). */
export function presetNotes(key: string): { source: string; assumed: string } {
  return {
    source: engineText({ key: `preset.${key}.source`, values: SOURCES }),
    assumed: engineText({ key: `preset.${key}.assumed`, values: SOURCES }),
  };
}

/** The short heading of a fabric type in the library (`fabricTypeHeading.<key>`, ticket 45). */
export function fabricTypeHeading(key: string): string {
  return engineText({ key: `fabricTypeHeading.${key}` });
}

/** The library presets under each fabric type, in the types' order (the library's order in each). */
export function presetFamilies(presets: readonly FabricPreset[]): { type: string; presets: FabricPreset[] }[] {
  return fabricTypes()
    .map((type) => ({ type: type.key, presets: presets.filter((preset) => preset.family === type.key) }))
    .filter((group) => group.presets.length > 0);
}

/** The name of a fabric type of a measured fabric in the language in use (`fabricType.<key>`). */
export function fabricTypeName(key: string): string {
  return engineText({ key: `fabricType.${key}` });
}

/** Standard gravity, m/s². */
const GRAVITY = 9.80665;

/** The engine's ranges of the fabric values (toile_engine::fabric::FabricValue::range). */
export const RANGES = {
  stretch: [10, 1e6],
  shear: [0.1, 1e5],
  bending: [0.01, 1e4],
  density: [10, 2000],
  thickness: [0.01, 20],
  friction: [0, 2],
} as const;

/** Fabric colors for the swatches: product data, not tokens. The first five are the library's. `name`: a key of the catalogs. */
export const FABRIC_COLORS: { name: MessageKey; color: string }[] = [
  { name: 'color.ecru', color: '#f3f1ea' },
  { name: 'color.champagne', color: '#e8dcc8' },
  { name: 'color.heatherGray', color: '#a7adb5' },
  { name: 'color.charcoal', color: '#4a4f57' },
  { name: 'color.indigo', color: '#34425e' },
  { name: 'color.white', color: '#fbfbf8' },
  { name: 'color.black', color: '#1d1d1f' },
  { name: 'color.navy', color: '#1f2a44' },
  { name: 'color.sky', color: '#9fb8d0' },
  { name: 'color.olive', color: '#5e6b4e' },
  { name: 'color.rust', color: '#8a3b32' },
  { name: 'color.wine', color: '#6b2737' },
];

/** The name of a swatch with its code, in the language in use: "Navy #1f2a44". */
export function swatchName(swatch: { name: MessageKey; color: string }): string {
  return `${t(swatch.name)} ${swatch.color}`;
}

/** A color code as the engine keeps it (#rrggbb, lowercase), or null if it is not one. */
export function parseColor(text: string): string | null {
  const hex = text.trim().replace(/^#/, '');
  if (!/^[0-9a-fA-F]{3}$|^[0-9a-fA-F]{6}$/.test(hex)) return null;
  const full = hex.length === 3 ? [...hex].map((c) => c + c).join('') : hex;
  return `#${full.toLowerCase()}`;
}

/**
 * The fabric of all the given pieces: a fabric ID, null (all have the default fabric), or
 * undefined (they have different fabrics, or there are no pieces).
 */
export function commonFabric(pieces: PieceSnapshot[]): number | null | undefined {
  const ids = new Set(pieces.map((piece) => piece.fabric ?? null));
  return ids.size === 1 ? [...ids][0] : undefined;
}

/** The color and name of a piece's fabric: a fabric of the project, or the default fabric (null). Null while the default is not known. */
export function pieceFabricLook(
  fabric: number | null | undefined,
  fabrics: FabricSnapshot[],
  fallback: { color: string; name: string } | undefined,
): { color: string; name: string } | null {
  const own = fabricById(fabrics, fabric);
  return own ? { color: own.color, name: own.name } : (fallback ?? null);
}

/**
 * True if every value of `a` is the same in `b`, within the rounding of the engine's numbers (a
 * relative 1e-9). `a` can hold only some values (a measurement has no thickness or friction).
 */
export function sameProperties(a: Partial<FabricProperties>, b: FabricProperties): boolean {
  return (Object.keys(a) as (keyof FabricProperties)[]).every((key) => {
    const value = a[key] ?? 0;
    return Math.abs(b[key] - value) <= 1e-9 * Math.max(1, Math.abs(value));
  });
}

/** The fabric of the project with this ID. */
export function fabricById(fabrics: FabricSnapshot[], id: number | null | undefined): FabricSnapshot | null {
  return id == null ? null : (fabrics.find((fabric) => fabric.id === id) ?? null);
}

/** The cantilever bending lengths along the warp and the weft, mm: c = (B / (W g))^(1/3). */
export function bendingLengths(properties: FabricProperties): [number, number] {
  const weight = properties.density * 1e-3 * GRAVITY; // N/m²
  const c = (bend: number) => Math.cbrt((bend * 1e-6) / weight) * 1e3;
  return [c(properties.bendWarp), c(properties.bendWeft)];
}

/**
 * The longest mesh edge length (mm) with which the fabric drapes within 10 points of its drape on
 * a 5 mm mesh: the engine's rule (`FabricProperties::mesh_edge_limit`, tickets 38 and 45, fitted on
 * the drape lab of `crates/sim/tests/lab.rs`, which checks this same rule). With c the longer
 * bending length: 1.8 × c, rounded (a limp fabric drapes too stiffly on a coarser mesh), but 19 mm
 * for c from 19.5 to 31 mm (those drape too softly at 20 mm), at least 5 mm. Which library fabrics
 * warn at the 20 mm default: the engine's test `the_mesh_edge_limits_of_the_library`.
 */
export function meshEdgeLimit(properties: FabricProperties): number {
  return engineMeshEdgeLimit(properties);
}
