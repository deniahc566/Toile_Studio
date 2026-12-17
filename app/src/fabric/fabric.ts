// The fabric of the selected pieces in the inspector (ticket 18): pure helpers for FabricPanel.
import type { FabricProperties, FabricSnapshot, PieceSnapshot } from '../generated/toile_web.js';
import { engineText, t, type MessageKey } from '../i18n/i18n.svelte.js';

/** The name of a library preset in the language in use (ticket 39: the catalogs have it, `preset.<key>.name`). */
export function presetName(key: string): string {
  return engineText({ key: `preset.${key}.name` });
}

/** Where the values of a library preset come from, and which values are assumed (the catalogs' `preset.<key>.source` and `.assumed`). */
export function presetNotes(key: string): { source: string; assumed: string } {
  return { source: engineText({ key: `preset.${key}.source` }), assumed: engineText({ key: `preset.${key}.assumed` }) };
}

/** The heading of a family of library presets in the language in use (`presetFamily.<family>`, ticket 45). */
export function presetFamilyName(family: string): string {
  return engineText({ key: `presetFamily.${family}` });
}

/** The library presets by family, in the library's order (the families in order, lightest first in each). */
export function presetFamilies<P extends { family: string }>(presets: readonly P[]): { family: string; presets: P[] }[] {
  const list: { family: string; presets: P[] }[] = [];
  for (const preset of presets) {
    let group = list.find((g) => g.family === preset.family);
    if (!group) list.push((group = { family: preset.family, presets: [] }));
    group.presets.push(preset);
  }
  return list;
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

/** The smallest mesh edge length, mm (toile_engine::MIN_MESH_EDGE_LENGTH). */
const MIN_EDGE = 5;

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
 * The longest mesh edge length (mm) with which the fabric drapes as it should: 1.8 × its longer
 * bending length, rounded to the mm, at least the smallest edge. From the drape lab tests of
 * ticket 38 (`crates/sim/tests/lab.rs`, `mesh_edge_limit`): every library fabric drapes within 10
 * points of its 5 mm drape at 10 and 20 mm; on coarser meshes the drape is too stiff. The limits:
 * cotton jersey 20 mm, silk satin 28, wool suiting 29, cotton poplin 34, denim 65 (see the README
 * for the drapes between).
 */
export function meshEdgeLimit(properties: FabricProperties): number {
  const [warp, weft] = bendingLengths(properties);
  return Math.max(MIN_EDGE, Math.round(1.8 * Math.max(warp, weft)));
}
