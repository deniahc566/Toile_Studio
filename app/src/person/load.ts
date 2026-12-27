// The person's files (v2 ticket 22): a body, its hair, its textures and the wasm module that fits
// them. They are not in the first load: the app gets them after the first picture, keeps them in a
// cache of its own (so the person is there offline once loaded) and decodes the textures once.
// Until then, and if a file does not load, the mannequin stays.
import femaleBody from '../../../crates/avatar/assets/person/female.person?url';
import femaleBun from '../../../crates/avatar/assets/person/female-bun.hair?url';
import femaleDetail from '../../../crates/avatar/assets/person/female-detail.webp?url';
import femalePonytail from '../../../crates/avatar/assets/person/female-ponytail.hair?url';
import femaleSkin from '../../../crates/avatar/assets/person/female-skin.webp?url';
import femaleHairTexture from '../../../crates/avatar/assets/person/female-hair.webp?url';
import maleBody from '../../../crates/avatar/assets/person/male.person?url';
import maleDetail from '../../../crates/avatar/assets/person/male-detail.webp?url';
import maleHairTexture from '../../../crates/avatar/assets/person/male-hair.webp?url';
import maleShort from '../../../crates/avatar/assets/person/male-short.hair?url';
import maleSkin from '../../../crates/avatar/assets/person/male-skin.webp?url';
import fitModule from '../generated/person/toile_person_web.wasm?url';
import type { BodyKind } from '../generated/toile_web.js';
import { decodeImage, type Pixels } from '../look/textures.js';
import { HAIR_STYLES, type HairStyle } from './choice.js';
import { bleed } from './fit.js';

export interface PersonFileUrls {
  body: string;
  hair: string;
  skin: string;
  detail: string;
  hairTexture: string;
}

/** The files of a kind of person with this hair (a man has one style). */
export function personUrls(kind: BodyKind, hair: HairStyle): PersonFileUrls {
  return kind === 'male'
    ? { body: maleBody, hair: maleShort, skin: maleSkin, detail: maleDetail, hairTexture: maleHairTexture }
    : { body: femaleBody, hair: hair === 'ponytail' ? femalePonytail : femaleBun, skin: femaleSkin, detail: femaleDetail, hairTexture: femaleHairTexture };
}

/** What the 3D view needs of one kind of person with one style of hair. */
export interface PersonSource {
  kind: BodyKind;
  /** The style of hair it was asked for with (a man has one style). */
  style: HairStyle;
  body: Uint8Array;
  hair: Uint8Array;
  /** The person's fit (crates/person-web), compiled. */
  module: WebAssembly.Module;
  skin: Pixels;
  detail: Pixels;
  hairTexture: Pixels;
}

/** The person's cache: not one of the service worker's (those go with each new build). */
const CACHE = 'toile-person';

async function openCache(): Promise<Cache | null> {
  try {
    return typeof caches === 'undefined' ? null : await caches.open(`${CACHE} ${new URL('./', location.href).href}`);
  } catch {
    // No cache storage (some private modes): the files come from the network each time.
    return null;
  }
}

/** The bytes of a file, from the person's cache or the network (then kept). */
async function fileBytes(url: string): Promise<Uint8Array> {
  const cache = await openCache();
  const kept = await cache?.match(url);
  if (kept) return new Uint8Array(await kept.arrayBuffer());
  const response = await fetch(url);
  if (!response.ok) throw new Error(`The person did not load: ${url}: ${response.status}`);
  const copy = response.clone();
  const bytes = new Uint8Array(await response.arrayBuffer());
  // The first picture of the person does not wait for the disk.
  void cache?.put(url, copy).catch(() => {});
  return bytes;
}

/** Drops the files of older builds from the cache (their names have other hashes). */
async function prune(): Promise<void> {
  const cache = await openCache();
  if (!cache) return;
  const all = [fitModule, ...HAIR_STYLES.flatMap((hair) => [personUrls('female', hair), personUrls('male', hair)].flatMap((urls) => Object.values<string>({ ...urls })))];
  const current = new Set(all.map((url) => new URL(url, location.href).href));
  for (const request of await cache.keys()) if (!current.has(request.url)) await cache.delete(request);
}

const memo = new Map<string, Promise<unknown>>();

/** `make` once for `key`; a failure is not kept, so a later call tries again. */
function once<T>(key: string, make: () => Promise<T>): Promise<T> {
  let made = memo.get(key) as Promise<T> | undefined;
  if (!made) {
    made = make();
    memo.set(key, made);
    made.catch(() => memo.delete(key));
  }
  return made;
}

const bytes = (url: string) => once(url, () => fileBytes(url));
const pixels = (url: string) => once(`pixels ${url}`, async () => decodeImage(await fileBytes(url), 'webp'));
const compiled = () => once('module', async () => WebAssembly.compile((await bytes(fitModule)) as Uint8Array<ArrayBuffer>));
/** A cut-out texture (the eyes, brows and lashes; the hair), ready to filter. */
const cutOut = (url: string) =>
  once(`cut-out ${url}`, async () => {
    const [module, image] = await Promise.all([compiled(), pixels(url)]);
    bleed(module, image);
    return image;
  });

/** Loads the person of `kind` with `hair` (each file once). */
export async function loadPerson(kind: BodyKind, hair: HairStyle): Promise<PersonSource> {
  const urls = personUrls(kind, hair);
  const [body, hairBytes, module, skin, detail, strands] = await Promise.all([
    bytes(urls.body),
    bytes(urls.hair),
    compiled(),
    pixels(urls.skin),
    cutOut(urls.detail),
    cutOut(urls.hairTexture),
  ]);
  // Once a session.
  void once('prune', prune).catch(() => {});
  return { kind, style: hair, body, hair: hairBytes, module, skin, detail, hairTexture: strands };
}
