// The person's fit: the wasm module of crates/person-web (no imports, no glue), loaded with the
// person's files. The avatar worker runs it (body-worker.ts).

interface FitExports {
  memory: WebAssembly.Memory;
  alloc(length: number): number;
  bleed(rgba: number, length: number, width: number): void;
  fit_person(body: number, bodyLength: number, hair: number, hairLength: number, shape: number, shapeLength: number): number;
}

/**
 * The person of `body` and `hair` fitted to the avatar of `shape`, as the bytes of
 * ViewportCanvas.setPerson. Throws for a file that cannot be read or is of the other kind.
 */
export function runFit(module: WebAssembly.Module, body: Uint8Array, hair: Uint8Array, shape: Uint8Array): Uint8Array {
  // A new instance each time: it never frees its memory.
  const { memory, alloc, fit_person } = new WebAssembly.Instance(module, {}).exports as unknown as FitExports;
  const [at, hairAt, shapeAt] = [body, hair, shape].map((bytes) => {
    const place = alloc(bytes.length);
    new Uint8Array(memory.buffer, place, bytes.length).set(bytes);
    return place;
  });
  const reply = fit_person(at, body.length, hairAt, hair.length, shapeAt, shape.length) >>> 0;
  const [ok, length] = new Uint32Array(memory.buffer.slice(reply, reply + 8));
  const bytes = new Uint8Array(memory.buffer, reply + 8, length).slice();
  if (!ok) throw new Error(new TextDecoder().decode(bytes));
  return bytes;
}

/**
 * Carries the color of a cut-out texture's opaque pixels into its transparent ones (the eyes,
 * brows and lashes, and the hair), so that the filtering at an edge does not mix in black. After
 * the decode and not in the file: the 2D canvas that decodes (look/textures.ts) keeps no color
 * under a fully transparent pixel.
 */
export function bleed(module: WebAssembly.Module, pixels: { width: number; rgba: Uint8Array }): void {
  const { memory, alloc, bleed } = new WebAssembly.Instance(module, {}).exports as unknown as FitExports;
  const place = alloc(pixels.rgba.length);
  new Uint8Array(memory.buffer, place, pixels.rgba.length).set(pixels.rgba);
  bleed(place, pixels.rgba.length, pixels.width);
  pixels.rgba.set(new Uint8Array(memory.buffer, place, pixels.rgba.length));
}
