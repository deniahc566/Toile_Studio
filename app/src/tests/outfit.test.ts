import { describe, expect, it } from 'vitest';
import { chosenPlaces } from '../collection/outfit.js';

describe('the fields of the outfit (v2 ticket 34)', () => {
  const designs = [{ id: 1 }, { id: 2 }];

  it('show the outfit of the project, else what was chosen so far', () => {
    expect(chosenPlaces([2, 1], [null, null], designs)).toEqual([2, 1]);
    expect(chosenPlaces([], [1, null], designs)).toEqual([1, null]);
  });

  it('forget a design that was deleted', () => {
    expect(chosenPlaces([], [3, 2], designs)).toEqual([null, 2]);
  });
});
