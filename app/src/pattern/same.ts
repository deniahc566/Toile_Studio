// A snapshot from the Rust canvas is a new object at each call. Keep the old one when nothing in it
// changed (ticket 43): a hover then does not wake what reads the state (the overlay, Undo and Redo).

/** True if `a` and `b` have the same keys with the same values (one level deep). */
export function sameFields<T extends object>(a: T, b: T): boolean {
  const keys = Object.keys(a) as (keyof T)[];
  return keys.length === Object.keys(b).length && keys.every((key) => a[key] === b[key]);
}
