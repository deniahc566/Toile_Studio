// The person in the 3D view (v2 ticket 22): ViewportView with a fake canvas and a fake person.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Engine, Gpu, Mannequin } from '../generated/toile_web.js';
import type { AvatarJob, AvatarModel } from '../viewport/body-field.js';
import type { PersonChoice } from '../person/choice.js';
import type { PersonSource } from '../person/load.js';
import type { PersonService } from '../person/service.js';
import { ViewportView } from '../viewport/viewport-view.svelte.js';

/** What the last canvas got and does. */
const fake = vi.hoisted(() => ({ persons: [] as (string | null)[], drawn: true, broken: false }));

vi.mock('../generated/toile_web.js', () => {
  class ViewportCanvas {
    setPerson(bytes?: Uint8Array) {
      fake.persons.push(bytes ? new TextDecoder().decode(bytes) : null);
    }
    render() {
      if (fake.broken) throw new Error('no picture');
      return fake.drawn;
    }
    camera = () => ({});
    pointMarkers = () => [];
    garmentHandles = () => [];
    imageIds = () => [];
    placedPieceCount = () => 0;
    setClothMarks() {}
    setSelection() {}
    setFitMap() {}
    setAvatar() {}
    setBody() {}
    setPersonTextures() {}
    setPersonTone() {}
    resize() {}
    free() {}
  }
  return {
    ViewportCanvas,
    PersonFiles: class {},
    avatarMeasured: () => null,
    defaultAvatarShape: () => new Uint8Array([1]),
    defaultMannequin: (kind: string) => ({ kind, height: 168 }),
    defaultFabricPreset: () => ({}),
  };
});

const PERSON: PersonChoice = { model: 'person', tone: 'light', hair: 'bun' };
const pixels = { width: 1, height: 1, rgba: new Uint8Array(4) };

/** A person whose fit says which hair it was made with and for which shape. */
function fakePersons() {
  return {
    load: vi.fn(async (kind, style) => ({ kind, style, skin: pixels, detail: pixels, hairTexture: pixels }) as unknown as PersonSource),
    fit: vi.fn(async (source: PersonSource, shape: Uint8Array) => new TextEncoder().encode(`${source.style} on ${shape[0]}`)),
    images: vi.fn(async () => [new Uint8Array(), new Uint8Array(), new Uint8Array()] as [Uint8Array, Uint8Array, Uint8Array]),
  } satisfies PersonService;
}

/** A view with its canvas, and the avatar of other measurements that the test finishes. */
function open(persons: PersonService) {
  let finish: (model: AvatarModel) => void = () => {};
  const makeAvatar = (): AvatarJob => {
    const model = new Promise<AvatarModel>((resolve) => (finish = resolve));
    return { shape: model.then((done) => done.shape), model };
  };
  const view = new ViewportView(async () => new Uint8Array(), null, undefined, null, makeAvatar, persons);
  view.setPersonChoice(PERSON);
  const close = view.attach(document.createElement('canvas'), {} as Gpu, {} as Engine);
  return { view, close, finish: () => finish({ glb: new Uint8Array(), shape: new Uint8Array([2]), ms: null }) };
}

describe('the person in the 3D view', () => {
  beforeEach(() => Object.assign(fake, { persons: [], drawn: true, broken: false }));

  it('keeps each hair its own fit when the hair changes while a new avatar is made', async () => {
    const persons = fakePersons();
    const { view, close, finish } = open(persons);
    await vi.waitFor(() => expect(fake.persons.at(-1)).toBe('bun on 1'));

    view.setMannequin({ kind: 'female', height: 180 } as Mannequin);
    view.setPersonChoice({ ...PERSON, hair: 'ponytail' });
    await vi.waitFor(() => expect(persons.load).toHaveBeenCalledWith('female', 'ponytail'));
    finish();
    await vi.waitFor(() => expect(view.mannequin?.height).toBe(180));
    await vi.waitFor(() => expect(view.person).toBe('shown'));
    expect(fake.persons.at(-1)).toBe('ponytail on 2');

    view.setPersonChoice(PERSON);
    await vi.waitFor(() => expect(fake.persons.at(-1)).toBe('bun on 2'));
    close();
  });

  it.each([
    ['is closed', (close: () => void) => close()],
    ['fails', () => (fake.broken = true)],
  ])('ends an export when the canvas %s before its first picture', async (_, stop) => {
    const persons = fakePersons();
    fake.drawn = false;
    const { view, close } = open(persons);
    view.onerror = () => {};
    // The avatar is up (the fit would start), and no picture yet.
    await vi.waitFor(() => expect(view.person).toBe('loading'));
    const exported = view.exportGlb(true);
    await new Promise((resolve) => setTimeout(resolve, 50));
    stop(close);
    await expect(exported).rejects.toThrow('The 3D view is not open.');
    expect(persons.load).not.toHaveBeenCalled();
  });
});
