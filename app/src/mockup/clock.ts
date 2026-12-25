// The estimate of the time that an export still takes (v2 ticket 32), from the time so far.

/** After this many seconds the rate is steady enough to say. */
const SETTLED = 3;

export class Clock {
  #now: () => number;
  #start: number;

  constructor(now: () => number = () => performance.now()) {
    this.#now = now;
    this.#start = now();
  }

  /** The seconds left with `share` (0 to 1) of the work done, or undefined while it is too early to say. */
  left(share: number): number | undefined {
    const seconds = (this.#now() - this.#start) / 1000;
    if (seconds < SETTLED || share <= 0) return undefined;
    return (seconds * (1 - share)) / share;
  }
}
