// The fabric of the selected pieces in the inspector (ticket 18): pure helpers for FabricPanel.
import type { FabricProperties, FabricSnapshot, PieceSnapshot } from '../generated/toile_web.js';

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

/** Fabric colors for the swatches: product data, not tokens. The first five are the library's. */
export const FABRIC_COLORS: { name: string; color: string }[] = [
  { name: 'Ecru', color: '#f3f1ea' },
  { name: 'Champagne', color: '#e8dcc8' },
  { name: 'Heather gray', color: '#a7adb5' },
  { name: 'Charcoal', color: '#4a4f57' },
  { name: 'Indigo', color: '#34425e' },
  { name: 'White', color: '#fbfbf8' },
  { name: 'Black', color: '#1d1d1f' },
  { name: 'Navy', color: '#1f2a44' },
  { name: 'Sky', color: '#9fb8d0' },
  { name: 'Olive', color: '#5e6b4e' },
  { name: 'Rust', color: '#8a3b32' },
  { name: 'Wine', color: '#6b2737' },
];

/** The name of a swatch with its code: "Navy #1f2a44". */
export function swatchName(swatch: { name: string; color: string }): string {
  return `${swatch.name} ${swatch.color}`;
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
