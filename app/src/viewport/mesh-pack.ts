// The bundled avatar mesh in a form that compresses well (v2 ticket 20). The build packs
// mannequin.glb (vite/packed-glb-plugin.ts) and the page unpacks it (avatar.ts): the same bytes,
// bit for bit, about 65 KB less to download. A float or an index is stored as its difference from
// the one of the vertex (or index) before, and the bytes of equal weight are put together (all the
// low bytes, ..., all the high bytes). The .glb header and JSON stay as they are: they say where
// the arrays are. No Node or DOM imports: the build and the page both use it.

/** One array of the binary chunk: `words` numbers of `size` bytes, each taken from the one `lag` before. */
interface Section {
  start: number;
  words: number;
  size: 2 | 4;
  lag: number;
}

const FLOAT = 5126;
const UNSIGNED_SHORT = 5123;

/** The arrays of a .glb with tightly packed float vectors and 16-bit indices. */
function sections(glb: Uint8Array): Section[] {
  const view = new DataView(glb.buffer, glb.byteOffset, glb.byteLength);
  const jsonLength = view.getUint32(12, true);
  const json = JSON.parse(new TextDecoder().decode(glb.subarray(20, 20 + jsonLength))) as {
    accessors: { bufferView: number; componentType: number; count: number; type: string }[];
    bufferViews: { byteOffset?: number; byteStride?: number }[];
  };
  const bin = 20 + jsonLength + 8;
  return json.accessors.map((accessor) => {
    const { byteOffset = 0, byteStride } = json.bufferViews[accessor.bufferView]!;
    const start = bin + byteOffset;
    if (byteStride === undefined && accessor.componentType === FLOAT && accessor.type === 'VEC3') {
      return { start, words: accessor.count * 3, size: 4, lag: 3 };
    }
    if (byteStride === undefined && accessor.componentType === UNSIGNED_SHORT && accessor.type === 'SCALAR') {
      return { start, words: accessor.count, size: 2, lag: 1 };
    }
    throw new Error(`The avatar mesh has an array that cannot be packed: ${accessor.type} ${accessor.componentType}.`);
  });
}

export function packGlb(glb: Uint8Array): Uint8Array {
  // A copy (the `slice` of a Node Buffer is not one, and the build gives a Buffer).
  const out = new Uint8Array(glb);
  for (const { start, words, size, lag } of sections(glb)) {
    const from = new DataView(glb.buffer, glb.byteOffset + start, words * size);
    const read = (i: number) => (size === 4 ? from.getUint32(4 * i, true) : from.getUint16(2 * i, true));
    for (let i = 0; i < words; i++) {
      const difference = read(i) - (i < lag ? 0 : read(i - lag));
      for (let byte = 0; byte < size; byte++) out[start + byte * words + i] = difference >>> (8 * byte);
    }
  }
  return out;
}

export function unpackGlb(packed: Uint8Array): Uint8Array {
  const out = new Uint8Array(packed);
  for (const { start, words, size, lag } of sections(packed)) {
    const to = new DataView(out.buffer, start, words * size);
    for (let i = 0; i < words; i++) {
      let difference = 0;
      for (let byte = 0; byte < size; byte++) difference |= packed[start + byte * words + i]! << (8 * byte);
      if (size === 4) to.setUint32(4 * i, difference + (i < lag ? 0 : to.getUint32(4 * (i - lag), true)), true);
      else to.setUint16(2 * i, difference + (i < lag ? 0 : to.getUint16(2 * (i - lag), true)), true);
    }
  }
  return out;
}
