// The sample avatar: a mannequin that Toile generates (crates/avatar, `make-mannequin`), so it is
// ours to ship. Vite copies the file into the build and gives its URL.
import mannequinUrl from '../../../crates/avatar/assets/mannequin.glb?url';

/** Gets the sample avatar glTF binary file. */
export async function loadSampleAvatar(): Promise<Uint8Array> {
  const response = await fetch(mannequinUrl);
  if (!response.ok) throw new Error(`The avatar did not load: ${response.status} ${response.statusText}`);
  return new Uint8Array(await response.arrayBuffer());
}
