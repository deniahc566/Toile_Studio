// Which part of the browser test runs a check (SHARD=<k>/<n>; CI runs the parts on n machines at once).
//
// A few checks drape several garments in software and take minutes, so their times are here: "every
// n-th check" once gave one part 63 minutes and another 18. The slow checks are dealt out first, the
// longest to the part with the least time so far; then each other check, in the order of the test,
// goes to the part with the least. Every machine computes the same split. A wrong or missing time
// only makes the parts less even: every check still runs once.

/** Seconds on a CI runner (2026-12-22) by the start of the check's name. Add a check that takes more than about 2 minutes. */
const SLOW = [
  ['Skirt template (v2 ticket 06)', 600],
  ['v2 ticket 12, the collection: the strip', 560],
  ['Details (v2 ticket 18)', 600],
  ['Details (v2 ticket 05): a boat neck', 490],
  ['Dress template (v2 ticket 06)', 480],
  ['Shirt template (v2 ticket 07)', 420],
  ['Fabric (ticket 30): the sample bodice', 320],
  ['Export mockup images and 360° video (v2 ticket 10), WebGPU', 300],
  ['v2 ticket 17: buttons and zippers', 330], // two: WebGPU and WebGL2
  ['File > Open sample, Simulate', 175],
  ['Handles on the garment (v2 ticket 08)', 140],
  ['self-collision (ticket 46)', 125],
  ['New from template > T-shirt', 115],
  ['The folded bodice (ticket 36)', 115],
];
/** The mean of the others. */
const USUAL = 13;

/** A function that gives the part (from 0 to `of` - 1) of each check, called with the names in order. */
export function partOf(of) {
  const load = new Array(of).fill(0);
  const least = (seconds) => {
    const part = load.indexOf(Math.min(...load));
    load[part] += seconds;
    return part;
  };
  const slow = SLOW.toSorted((a, b) => b[1] - a[1]).map(([start, seconds]) => ({ start, part: least(seconds) }));
  return (name) => slow.find(({ start }) => name.startsWith(start))?.part ?? least(USUAL);
}
