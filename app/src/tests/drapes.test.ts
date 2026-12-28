import { describe, expect, it } from 'vitest';
import { keepShownDrape, type CollectionHost } from '../collection/drapes.js';

// The design on screen is kept for a line sheet (v2 ticket 12). The cloth keeps no drape in the
// first stage of a staged drape (v2 ticket 47).
describe('keepShownDrape', () => {
  /** A host whose cloth is paused; `staging`: still in the first stage. */
  function host(staging: boolean) {
    const events: string[] = [];
    const simulation = {
      state: 'paused',
      errorKey: null,
      underFailed: false,
      under: false,
      staging,
      play() {
        events.push('play');
        simulation.state = 'rest';
        simulation.staging = false;
      },
      async keepShown() {
        events.push(simulation.staging ? 'nothing kept' : 'kept');
      },
    };
    const value = {
      simulation,
      drapes: () => true,
      engine: () => ({ outfitWaits: () => undefined }),
      canvas: () => ({ hasCloth: true, clothSync: () => 'current' }),
      imagesReady: () => true,
    } as unknown as CollectionHost;
    return { value, events };
  }

  it('lets a cloth paused in its first stage come to rest, then keeps it', async () => {
    const { value, events } = host(true);
    await keepShownDrape(value, new AbortController().signal);
    expect(events).toEqual(['play', 'kept']);
  });

  it('keeps a paused cloth as it is after that', async () => {
    const { value, events } = host(false);
    await keepShownDrape(value, new AbortController().signal);
    expect(events).toEqual(['kept']);
  });
});
