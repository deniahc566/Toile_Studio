// Is there a keyboard? (ticket 43) The hints of the 2D tools name the keys (Esc, Enter) only for a
// person who has one; else they name the buttons of the draft overlay ("Select Cancel to stop.").
// A browser cannot ask for a keyboard, so the app looks: a key that goes down outside a text field
// comes from a keyboard (the on-screen keyboard of an iPad types only into text fields). Before the
// first key, the density decides: compact (a mouse or a trackpad) is a computer with a keyboard,
// touch (a finger) is a tablet without one until a key goes down.
import type { Density } from '@toile/ui';

export class KeyboardSeen {
  /** True after the first key outside a text field. */
  seen = $state(false);

  /** Call it for every keydown of the window. */
  note(event: KeyboardEvent): void {
    if (this.seen || isTextField(event.target)) return;
    this.seen = true;
  }
}

/** True if the hints name the keys: a keyboard was seen, or the density is compact. */
export function hintsNameKeys(seen: boolean, density: Density | undefined): boolean {
  return seen || density !== 'touch';
}

function isTextField(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName);
}
