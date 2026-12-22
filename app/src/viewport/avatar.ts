// The default avatar: a mannequin that Toile generates (crates/avatar, `make-mannequin`), so it is
// ours to ship. Its mesh is a file that Vite copies into the build; its measurements and its shape
// and placement points (ticket 44) are in the engine module (read once each).
import mannequinUrl from '../../../crates/avatar/assets/mannequin.glb?url';
import { defaultAvatarShape, defaultMannequin, type BodyKind, type Mannequin } from '../generated/toile_web.js';

/** Gets the default avatar's glTF binary file. */
export async function loadSampleAvatar(): Promise<Uint8Array> {
  const response = await fetch(mannequinUrl);
  if (!response.ok) throw new Error(`The avatar did not load: ${response.status} ${response.statusText}`);
  return new Uint8Array(await response.arrayBuffer());
}

const measurements: Partial<Record<BodyKind, Mannequin>> = {};
let shape: Uint8Array | null = null;

/**
 * The default measurements of a kind of body, cm: the female ones are the mannequin of project
 * files of version 10 or older, the default avatar (its mesh is the bundled file). The male ones
 * (v2 ticket 16) have no bundled mesh: the body worker makes it. Needs the engine module.
 */
export function sampleMannequin(kind: BodyKind = 'female'): Mannequin {
  return (measurements[kind] ??= defaultMannequin(kind));
}

/** The default avatar's shape and placement points (the bytes for ViewportCanvas.setAvatar). Needs the engine module. */
export function sampleAvatarShape(): Uint8Array {
  shape ??= defaultAvatarShape();
  return shape;
}
