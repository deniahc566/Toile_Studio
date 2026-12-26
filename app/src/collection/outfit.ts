// The two fields of the outfit (v2 ticket 34, OutfitBar.svelte).

export type Places = [number | null, number | null];

/**
 * What the fields show: the project's outfit, else what was chosen so far. A design that was
 * deleted meanwhile is not chosen any more.
 */
export function chosenPlaces(outfit: readonly number[], pending: Places, designs: readonly { id: number }[]): Places {
  if (outfit.length === 2) return [outfit[0], outfit[1]];
  const known = (id: number | null) => (designs.some((design) => design.id === id) ? id : null);
  return [known(pending[0]), known(pending[1])];
}
