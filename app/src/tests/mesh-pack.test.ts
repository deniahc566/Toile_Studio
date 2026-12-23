import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { describe, expect, it } from 'vitest';
import { packGlb, unpackGlb } from '../viewport/mesh-pack.js';

const here = dirname(fileURLToPath(import.meta.url));
const glb = new Uint8Array(readFileSync(join(here, '../../../crates/avatar/assets/mannequin.glb')));

describe('the packed avatar mesh (v2 ticket 20)', () => {
  it('unpacks to the same bytes as the .glb', () => {
    const packed = packGlb(glb);
    expect(packed.length).toBe(glb.length);
    expect(Buffer.from(unpackGlb(packed)).equals(Buffer.from(glb))).toBe(true);
  });

  it('leaves its input as it is, also a Node Buffer (the build reads the file as one)', () => {
    const file = readFileSync(join(here, '../../../crates/avatar/assets/mannequin.glb'));
    const packed = packGlb(file);
    expect(Buffer.from(file).equals(Buffer.from(glb))).toBe(true);
    expect(Buffer.from(packed).equals(Buffer.from(packGlb(glb)))).toBe(true);
    const kept = Buffer.from(packed);
    expect(Buffer.from(unpackGlb(kept)).equals(Buffer.from(glb))).toBe(true);
    expect(kept.equals(Buffer.from(packed))).toBe(true);
  });

  it('is much smaller to download', () => {
    const size = (bytes: Uint8Array) => gzipSync(bytes, { level: 9 }).length;
    expect(size(packGlb(glb))).toBeLessThan(size(glb) - 50_000);
  });
});
