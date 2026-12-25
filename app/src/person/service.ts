// What the 3D view needs to show a person (v2 ticket 22); the tests give their own.
import type { BodyKind } from '../generated/toile_web.js';
import { fitPersonModel } from '../viewport/body-field.js';
import { personImages } from './bake.js';
import type { HairStyle, SkinTone } from './choice.js';
import { loadPerson, type PersonSource } from './load.js';

export interface PersonService {
  /** The files of a kind of person with this hair. */
  load(kind: BodyKind, hair: HairStyle): Promise<PersonSource>;
  /** The person fitted to the avatar of `shape`, for ViewportCanvas.setPerson. */
  fit(source: PersonSource, shape: Uint8Array): Promise<Uint8Array>;
  /** Its textures as the image files of a glTF file: skin, details, hair. */
  images(source: PersonSource, tone: SkinTone): Promise<[Uint8Array, Uint8Array, Uint8Array]>;
}

export const appPersons: PersonService = {
  load: loadPerson,
  fit: (source, shape) => fitPersonModel(source.module, source.body, source.hair, shape),
  images: personImages,
};
