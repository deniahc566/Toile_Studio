// Which part of the browser test runs a check (SHARD=<k>/<n>; CI runs the parts on n machines at once).
//
// A few checks drape several garments in software and take minutes, so their times are here: "every
// n-th check" once gave one part 63 minutes and another 18. The slow checks are dealt out first, the
// longest to the part with the least time so far; then each other check, in the order of the test,
// goes to the part with the least. Every machine computes the same split. A wrong or missing time
// only makes the parts less even: every check still runs once.

/**
 * Seconds by the start of the check's name, on a slow CI runner: the runners differ by a factor of 2,
 * so each is the longer time of two runs (2026-12-22 and -23). Add a check that takes more than about
 * 2 minutes.
 */
const SLOW = [
  ['Skirt template (v2 ticket 06): the A-line', 1200],
  ['Details (v2 ticket 18)', 955],
  ['Box pleats (v2 ticket 24)', 800], // one run of 556 on a shared development machine
  ['v2 ticket 12, the collection: the strip', 560],
  ['Details (v2 ticket 05): a boat neck', 500],
  ['Dress template (v2 ticket 06): the shift', 480],
  ['v2 ticket 17: buttons and zippers', 430], // two: WebGPU and WebGL2
  ['Shirt template (v2 ticket 07): the shirt card', 770],
  ['Fabric (ticket 30): the sample bodice', 320],
  ['Export mockup images and 360° video (v2 ticket 10), WebGPU', 300],
  ['New from template > T-shirt', 240],
  ['fold angle (v2 tickets 21 and 23)', 220],
  ['The folded bodice (ticket 36)', 200],
  ['v2 ticket 30: a yoke', 280],
  ['Male body (v2 ticket 16)', 175],
  ['File > Open sample, Simulate', 175],
  ['The darted bodice (ticket 47)', 175],
  ['fold angle (v2 ticket 23): a hem folded flat', 180],
  ['the sample bodice simulates to rest on a larger avatar', 155],
  ['Handles on the garment (v2 ticket 08)', 140],
  ['v2 ticket 17: the frame time', 225],
  ['self-collision (ticket 46)', 125],
  ['v2 ticket 30: a neck facing', 122],
  // Not measured on a CI runner: 1.3 times the time on a shared machine (2026-12-25).
  ['Final pictures (v2 ticket 32)', 350],
  ['v2 ticket 33: the T-shirt graded by hand', 175],
  ['v2 ticket 26: the chest pocket of the shirt', 985],
  ['v2 ticket 26: a chest pocket on the T-shirt', 325],
  ['v2 ticket 26: a neck facing traced', 130],
  ['Shirt template (v2 ticket 21) without WebGPU', 190],
  ['edit a point of the sample bodice while it simulates', 165],
  ['v2 ticket 28: a yoke drawn with taps', 160],
  ['The cloth follows each change (v2 ticket 04), without WebGPU', 122],
  ['The cloth follows each change (v2 ticket 04), WebGPU', 180],
  ['Selection on the garment (v2 ticket 08)', 145],
  ['v2 ticket 29: move the bust dart to the shoulder', 345],
  ['v2 ticket 25: the turned hems', 300], // 234 on a shared machine
  ['v2 ticket 37, leggings: the card', 190], // on this machine: 93 to 187 s
  ['v2 ticket 27: the lining of the dress', 60], // 22 s on a shared machine
  // Not measured on a CI runner: times on a shared machine (2026-12-26).
  ['v2 ticket 34: an outfit', 210],
  ['v2 ticket 34, WebGPU', 320],
  ['v2 ticket 35, the collarless jacket on the CPU', 150],
];
/** The mean of the others. */
const USUAL = 17;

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
