// My fabrics (ticket 35): the fabrics of the user, kept on the device for all projects (see
// storage/opfs-store.ts). A project fabric goes in as a copy, and a copy goes back into a project:
// the project keeps its own fabric, so a rename or a delete in My fabrics changes no project.
import type { EngineStore } from '../engine.svelte.js';
import { defaultFabricPreset, fabricPresets, type Command, type FabricSnapshot, type PieceId } from '../generated/toile_web.js';
import { newFabricId, type MyFabric } from '../storage/types.js';

/** A copy of a project fabric for My fabrics, with a name that no fabric in `taken` has. */
export function myFabricFrom(fabric: FabricSnapshot, taken: MyFabric[], now: number = Date.now()): MyFabric {
  return {
    id: newFabricId(),
    name: freeName(fabric.name, taken.map((f) => f.name)),
    color: fabric.color,
    properties: { ...fabric.properties },
    preset: fabric.preset,
    measurements: fabric.measurements ? structuredClone(fabric.measurements) : null,
    ...(fabric.quilt ? { quilt: { ...fabric.quilt } } : {}),
    added: now,
  };
}

/** `name`, or "name 2", "name 3" … (as the engine names a fabric of the project). */
export function freeName(name: string, taken: string[]): string {
  for (let n = 1; ; n++) {
    const candidate = n === 1 ? name : `${name} ${n}`;
    if (!taken.includes(candidate)) return candidate;
  }
}

/** The date to show for a fabric: the day it was measured, or else the day it was added (YYYY-MM-DD). */
export function fabricDate(fabric: MyFabric): string {
  return fabric.measurements?.date ?? new Date(fabric.added).toISOString().slice(0, 10);
}

/**
 * Adds a copy of a fabric of My fabrics to the project and puts it on `pieces` (none: only adds
 * it): one undo step. The engine has no command for a copy with its own values, so this sends
 * the commands for a new fabric (`addFabric` or `addMeasuredFabric`) and `editFabric` for its
 * name, color and values, in a gesture. Returns the ID of the new project fabric, or null.
 */
export function addMyFabric(engine: EngineStore, fabric: MyFabric, pieces: PieceId[]): number | null {
  const project = () => engine.snapshot?.project;
  const before = project();
  if (!before) return null;
  const known = new Set(before.fabrics.map((f) => f.id));
  const base: Command = fabric.measurements
    ? {
        type: 'addMeasuredFabric',
        name: fabric.name,
        measurements: fabric.measurements,
        thickness: fabric.properties.thickness,
        friction: fabric.properties.friction,
        pieces: [],
      }
    : { type: 'addFabric', preset: basePreset(fabric), name: fabric.name, pieces: [] };
  if (!engine.dispatch({ type: 'beginGesture' })) return null;
  let id: number | null = null;
  if (engine.dispatch(base)) {
    id = project()?.fabrics.find((f) => !known.has(f.id))?.id ?? null;
  }
  const ok =
    id !== null &&
    engine.dispatch({ type: 'editFabric', fabric: id, name: freeName(fabric.name, before.fabrics.map((f) => f.name)), color: fabric.color, properties: fabric.properties }) &&
    (!fabric.quilt || engine.dispatch({ type: 'setFabricQuilt', fabric: id, quilt: fabric.quilt })) &&
    (pieces.length === 0 || engine.dispatch({ type: 'setPieceFabric', pieces, fabric: id }));
  if (!ok) {
    engine.dispatch({ type: 'cancelGesture' });
    return null;
  }
  engine.dispatch({ type: 'commitGesture' });
  return id;
}

/** The library fabric that a copy starts from: its own, or the default one if it is not in the library. */
function basePreset(fabric: MyFabric): string {
  const keys = fabricPresets().map((p) => p.key);
  return fabric.preset && keys.includes(fabric.preset) ? fabric.preset : defaultFabricPreset();
}
