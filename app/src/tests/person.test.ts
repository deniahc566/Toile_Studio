// The person (v2 ticket 22): the fit of the person's module (crates/person-web, no glue) with the
// real files, and the textures for a glTF file: the skin takes the tone, the base layer does not.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { defaultAvatarShape, defaultMannequin } from '../generated/toile_web.js';
import { TONE_FACTORS, SKIN_TONES } from '../person/choice.js';
import { tonedSkin } from '../person/bake.js';
import { bleed, runFit } from '../person/fit.js';
import { openNodeEngine } from './wasm-node.js';

const read = (path: string) => new Uint8Array(readFileSync(fileURLToPath(new URL(path, import.meta.url))));
const asset = (name: string) => read(`../../../crates/avatar/assets/person/${name}`);
const module = new WebAssembly.Module(read('../generated/person/toile_person_web.wasm'));

describe('the person module (v2 ticket 22)', () => {
  it('has no imports, fits a person to the default avatar, and refuses files of the other kind', async () => {
    await openNodeEngine();
    expect(WebAssembly.Module.imports(module)).toEqual([]);
    expect(defaultMannequin('female').kind ?? 'female').toBe('female');
    const shape = defaultAvatarShape();
    const fitted = runFit(module, asset('female.person'), asset('female-bun.hair'), shape);
    expect(new TextDecoder().decode(fitted.subarray(0, 4))).toBe('TPFT');
    expect(fitted.length).toBeGreaterThan(1_000_000);
    expect(() => runFit(module, asset('male.person'), asset('male-short.hair'), shape)).toThrow(/other kind/);
    expect(() => runFit(module, new Uint8Array(12), asset('female-bun.hair'), shape)).toThrow();
  });

  it('carries the color of a cut-out into its transparent pixels', () => {
    const rgba = new Uint8Array([0, 0, 0, 0, 200, 10, 10, 255, 0, 0, 0, 0]);
    bleed(module, { width: 3, rgba });
    expect([...rgba]).toEqual([200, 10, 10, 0, 200, 10, 10, 255, 200, 10, 10, 0]);
  });
});

describe('the skin for a glTF file (v2 ticket 22)', () => {
  // Alpha under the layer's edge (0.8765 of 255): skin; over it: the base layer.
  const skin = { width: 2, height: 1, rgba: new Uint8Array([200, 150, 120, 192, 193, 186, 179, 255]) };

  it('takes the tone outside the base layer only, and is opaque', () => {
    for (const tone of SKIN_TONES) {
      const out = tonedSkin(skin, tone);
      expect([...out.rgba.subarray(4)], tone).toEqual([193, 186, 179, 255]);
      expect(out.rgba[3]).toBe(255);
    }
    expect([...tonedSkin(skin, 'light').rgba.subarray(0, 3)]).toEqual([200, 150, 120]);
    const deep = tonedSkin(skin, 'deep').rgba;
    expect(deep[0]).toBeLessThan(120);
    expect(TONE_FACTORS.deep[0]).toBeGreaterThan(TONE_FACTORS.deep[2]);
  });
});
